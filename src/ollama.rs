// Ollama chat worker.
//
// The whole network layer lives on a dedicated thread with its own tokio
// runtime: a slow model must never block the egui frame loop. The UI sends
// requests through a channel and drains streamed tokens from another one,
// exactly like `tts.rs` does for Piper. The worker keeps the join handle of the
// running chat so a new message or the Stop button can abort it immediately.

use std::sync::Arc;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::mpsc::{Receiver, Sender, channel};
use std::time::Duration;

use futures_util::StreamExt;
use serde::{Deserialize, Serialize};

use crate::i18n::{self, Language};

/// One entry of the conversation sent to `/api/chat`. Ollama is stateless, so
/// the complete (trimmed) history travels with every request.
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct ChatMessage {
    pub role: String,
    pub content: String,
}

impl ChatMessage {
    pub fn new(role: &str, content: impl Into<String>) -> Self {
        Self {
            role: role.to_string(),
            content: content.into(),
        }
    }
}

#[derive(Serialize)]
struct ChatRequest<'a> {
    model: &'a str,
    messages: &'a [ChatMessage],
    stream: bool,
    options: ChatOptions,
}

#[derive(Serialize)]
struct ChatOptions {
    num_ctx: u32,
}

#[derive(Deserialize)]
struct ChatChunk {
    message: Option<ChunkMessage>,
    #[serde(default)]
    done: bool,
    error: Option<String>,
}

#[derive(Deserialize)]
struct ChunkMessage {
    #[serde(default)]
    content: String,
}

#[derive(Deserialize)]
struct TagsResponse {
    #[serde(default)]
    models: Vec<TagModel>,
}

#[derive(Deserialize)]
struct TagModel {
    name: String,
}

#[derive(Debug)]
pub enum AiEvent {
    /// A piece of the assistant reply.
    Token { generation: u64, text: String },
    /// The stream finished cleanly.
    Done { generation: u64 },
    /// Connection, HTTP, model or streaming failure.
    Error { generation: u64, message: String },
    /// Result of `GET /api/tags`; `error` is set when Ollama is unreachable.
    Models {
        request: u64,
        models: Vec<String>,
        error: Option<String>,
    },
}

enum Command {
    Chat {
        generation: u64,
        url: String,
        model: String,
        messages: Vec<ChatMessage>,
        num_ctx: u32,
        language: Language,
    },
    Cancel,
    ListModels {
        request: u64,
        url: String,
        language: Language,
    },
}

/// Handle to the background Ollama worker.
pub struct AiService {
    commands: Sender<Command>,
    events: Receiver<AiEvent>,
    chat_epoch: Arc<AtomicU64>,
    models_epoch: Arc<AtomicU64>,
}

impl AiService {
    pub fn new(language: Language) -> Self {
        let (commands, command_rx) = channel();
        let (event_tx, events) = channel();
        std::thread::Builder::new()
            .name("vorbesc-ai".to_string())
            .spawn(move || run_worker(command_rx, event_tx, language))
            .expect("AI iş parçacığı başlatılamadı");
        Self {
            commands,
            events,
            chat_epoch: Arc::new(AtomicU64::new(0)),
            models_epoch: Arc::new(AtomicU64::new(0)),
        }
    }

    /// Queues a chat request and returns its generation id. Any previous
    /// generation is invalidated, so late tokens are ignored by the UI.
    pub fn chat(
        &self,
        url: &str,
        model: &str,
        messages: Vec<ChatMessage>,
        num_ctx: u32,
        language: Language,
    ) -> u64 {
        let generation = self.chat_epoch.fetch_add(1, Ordering::SeqCst) + 1;
        let _ = self.commands.send(Command::Chat {
            generation,
            url: url.to_string(),
            model: model.to_string(),
            messages,
            num_ctx,
            language,
        });
        generation
    }

    /// Aborts the running chat on the worker side. The generation is accepted
    /// so callers can hand back the id they got from [`Self::chat`]; the epoch
    /// bump already makes its late events stale for the UI.
    pub fn cancel(&self, _generation: u64) {
        self.chat_epoch.fetch_add(1, Ordering::SeqCst);
        let _ = self.commands.send(Command::Cancel);
    }

    /// Fetches the installed model names (`GET /api/tags`).
    pub fn list_models(&self, url: &str, language: Language) -> u64 {
        let request = self.models_epoch.fetch_add(1, Ordering::SeqCst) + 1;
        let _ = self.commands.send(Command::ListModels {
            request,
            url: url.to_string(),
            language,
        });
        request
    }

    /// Drains every event that arrived since the last frame.
    pub fn poll(&self) -> Vec<AiEvent> {
        let mut events = Vec::new();
        while let Ok(event) = self.events.try_recv() {
            events.push(event);
        }
        events
    }
}

fn run_worker(commands: Receiver<Command>, events: Sender<AiEvent>, language: Language) {
    let runtime = match tokio::runtime::Builder::new_multi_thread()
        .enable_all()
        .build()
    {
        Ok(runtime) => runtime,
        Err(error) => {
            let _ = events.send(AiEvent::Error {
                generation: 0,
                message: i18n::format(
                    language,
                    "Tokio çalışma zamanı başlatılamadı: {error}",
                    &[("error", &error.to_string())],
                ),
            });
            return;
        }
    };
    let handle = runtime.handle().clone();
    let client = reqwest::Client::builder()
        .connect_timeout(Duration::from_secs(5))
        .build()
        .unwrap_or_default();

    // Join handle of the chat task that is currently streaming.
    let mut current: Option<tokio::task::JoinHandle<()>> = None;

    while let Ok(command) = commands.recv() {
        match command {
            Command::Chat {
                generation,
                url,
                model,
                messages,
                num_ctx,
                language,
            } => {
                if let Some(task) = current.take() {
                    task.abort();
                }
                let client = client.clone();
                let events = events.clone();
                current = Some(handle.spawn(stream_chat(
                    client, url, model, messages, num_ctx, generation, language, events,
                )));
            }
            Command::Cancel => {
                if let Some(task) = current.take() {
                    task.abort();
                }
            }
            Command::ListModels {
                request,
                url,
                language,
            } => {
                let client = client.clone();
                let events = events.clone();
                handle.spawn(async move {
                    fetch_models(client, url, request, language, events).await;
                });
            }
        }
    }
}

async fn stream_chat(
    client: reqwest::Client,
    url: String,
    model: String,
    messages: Vec<ChatMessage>,
    num_ctx: u32,
    generation: u64,
    language: Language,
    events: Sender<AiEvent>,
) {
    let endpoint = format!("{}/api/chat", url.trim_end_matches('/'));
    let request = ChatRequest {
        model: &model,
        messages: &messages,
        stream: true,
        options: ChatOptions { num_ctx },
    };

    let response = match client.post(&endpoint).json(&request).send().await {
        Ok(response) => response,
        Err(error) => {
            let message = describe_send_error(&error, &url, language);
            send_error(&events, generation, message);
            return;
        }
    };

    if !response.status().is_success() {
        let status = response.status();
        let body = response.text().await.unwrap_or_default();
        send_error(
            &events,
            generation,
            describe_http_error(status, &body, &model, language),
        );
        return;
    }

    let mut stream = response.bytes_stream();
    let mut buffer: Vec<u8> = Vec::new();

    while let Some(chunk) = stream.next().await {
        let bytes = match chunk {
            Ok(bytes) => bytes,
            Err(error) => {
                send_error(
                    &events,
                    generation,
                    i18n::format(
                        language,
                        "Yanıt akışı kesildi: {error}",
                        &[("error", &error.to_string())],
                    ),
                );
                return;
            }
        };
        buffer.extend_from_slice(&bytes);

        // NDJSON: one JSON object per line; a chunk can end mid-line.
        while let Some(position) = buffer.iter().position(|&byte| byte == b'\n') {
            let line: Vec<u8> = buffer.drain(..=position).collect();
            match parse_line(&line, language) {
                Line::Token(text) => {
                    let _ = events.send(AiEvent::Token { generation, text });
                }
                Line::Done => {
                    let _ = events.send(AiEvent::Done { generation });
                    return;
                }
                Line::Error(message) => {
                    send_error(&events, generation, message);
                    return;
                }
                Line::Ignore => {}
            }
        }
    }

    // A well-behaved server terminated with `done: true` above. If the socket
    // closed early, flush the last line and still close the UI's stream state.
    if !buffer.is_empty() {
        match parse_line(&buffer, language) {
            Line::Token(text) => {
                let _ = events.send(AiEvent::Token { generation, text });
            }
            Line::Error(message) => {
                send_error(&events, generation, message);
                return;
            }
            Line::Done | Line::Ignore => {}
        }
    }
    let _ = events.send(AiEvent::Done { generation });
}

enum Line {
    Token(String),
    Done,
    Error(String),
    Ignore,
}

fn parse_line(line: &[u8], language: Language) -> Line {
    let line = line.strip_suffix(b"\n").unwrap_or(line);
    let line = line.strip_suffix(b"\r").unwrap_or(line);
    if line.iter().all(u8::is_ascii_whitespace) {
        return Line::Ignore;
    }
    let Ok(chunk) = serde_json::from_slice::<ChatChunk>(line) else {
        return Line::Ignore;
    };
    if let Some(error) = chunk.error {
        return Line::Error(i18n::format(
            language,
            "Ollama hata döndürdü: {error}",
            &[("error", &error)],
        ));
    }
    if let Some(message) = chunk.message
        && !message.content.is_empty()
    {
        return Line::Token(message.content);
    }
    if chunk.done {
        return Line::Done;
    }
    Line::Ignore
}

async fn fetch_models(
    client: reqwest::Client,
    url: String,
    request: u64,
    language: Language,
    events: Sender<AiEvent>,
) {
    let endpoint = format!("{}/api/tags", url.trim_end_matches('/'));
    let result = client
        .get(&endpoint)
        .timeout(Duration::from_secs(6))
        .send()
        .await;

    match result {
        Ok(response) if response.status().is_success() => {
            match response.json::<TagsResponse>().await {
                Ok(tags) => {
                    let mut models: Vec<String> =
                        tags.models.into_iter().map(|tag| tag.name).collect();
                    models.sort();
                    models.dedup();
                    let _ = events.send(AiEvent::Models {
                        request,
                        models,
                        error: None,
                    });
                }
                Err(error) => {
                    let _ = events.send(AiEvent::Models {
                        request,
                        models: Vec::new(),
                        error: Some(i18n::format(
                            language,
                            "Model listesi okunamadı: {error}",
                            &[("error", &error.to_string())],
                        )),
                    });
                }
            }
        }
        Ok(response) => {
            let status = response.status();
            let _ = events.send(AiEvent::Models {
                request,
                models: Vec::new(),
                error: Some(i18n::format(
                    language,
                    "Ollama model listesi: HTTP {status}",
                    &[("status", &status.to_string())],
                )),
            });
        }
        Err(error) => {
            let _ = events.send(AiEvent::Models {
                request,
                models: Vec::new(),
                error: Some(describe_send_error(&error, &url, language)),
            });
        }
    }
}

fn describe_send_error(error: &reqwest::Error, url: &str, language: Language) -> String {
    if error.is_timeout() {
        i18n::format(
            language,
            "Ollama isteği zaman aşımına uğradı ({url}). Model yükleniyor olabilir; tekrar deneyin.",
            &[("url", url)],
        )
    } else if error.is_connect() {
        i18n::format(
            language,
            "Ollama'ya bağlanılamadı ({url}). Ollama çalışıyor mu? Terminalde `ollama serve` deneyin.",
            &[("url", url)],
        )
    } else {
        i18n::format(
            language,
            "Ollama isteği başarısız: {error}",
            &[("error", &error.to_string())],
        )
    }
}

fn describe_http_error(
    status: reqwest::StatusCode,
    body: &str,
    model: &str,
    language: Language,
) -> String {
    let body = body.trim();
    if status == reqwest::StatusCode::NOT_FOUND {
        i18n::format(
            language,
            "“{model}” modeli bulunamadı. Terminalde `ollama pull {model}` çalıştırın.",
            &[("model", model)],
        )
    } else if body.to_lowercase().contains("memory") {
        i18n::format(
            language,
            "Ollama belleği yetersiz görünüyor (HTTP {status}). Daha küçük bir model ya da daha düşük bağlam boyutu deneyin.\n{body}",
            &[("status", &status.to_string()), ("body", body)],
        )
    } else if body.is_empty() {
        i18n::format(
            language,
            "Ollama yanıtı: HTTP {status}.",
            &[("status", &status.to_string())],
        )
    } else {
        i18n::format(
            language,
            "Ollama yanıtı: HTTP {status}.\n{body}",
            &[("status", &status.to_string()), ("body", body)],
        )
    }
}

fn send_error(events: &Sender<AiEvent>, generation: u64, message: String) {
    let _ = events.send(AiEvent::Error {
        generation,
        message,
    });
}
