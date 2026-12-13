// Piper TTS worker.
//
// Piper models are loaded and run on a dedicated thread so the egui UI stays
// responsive while a model warms up or a long passage is being synthesised.
// The UI sends a request and polls for events; cancellation works through a
// generation counter, so a stale render can never start playing after the user
// asked for something else.

use piper_rs::Piper;
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::mpsc::{Receiver, Sender, channel};

use crate::i18n::{self, Language};
use crate::voices::Voice;

/// Values passed to `Piper::create`. `None` keeps the model's own default.
#[derive(Clone, Copy, Debug)]
pub struct SynthOptions {
    /// Piper calls this `length_scale`: larger is slower.
    pub length_scale: Option<f32>,
    pub noise_scale: Option<f32>,
    pub noise_w: Option<f32>,
    pub speaker_id: Option<i64>,
}

#[derive(Clone, Debug)]
pub enum TtsAction {
    /// Synthesise and hand the samples back for playback.
    Speak,
    /// Synthesise and write a 16-bit mono WAV file.
    Export(PathBuf),
}

struct TtsRequest {
    generation: u64,
    text: String,
    onnx: PathBuf,
    config: PathBuf,
    options: SynthOptions,
    action: TtsAction,
    language: Language,
}

#[derive(Debug)]
pub enum TtsEvent {
    /// A model is being loaded into memory.
    Loading {
        generation: u64,
        voice: String,
    },
    /// One sentence/chunk of `total` has been rendered.
    Progress {
        generation: u64,
        done: usize,
        total: usize,
    },
    /// Speech samples ready for playback (mono f32 PCM).
    Samples {
        generation: u64,
        samples: Vec<f32>,
        sample_rate: u32,
    },
    /// A WAV export finished.
    Exported {
        generation: u64,
        path: PathBuf,
        duration_secs: f32,
    },
    Error {
        generation: u64,
        message: String,
    },
}

/// Handle to the background TTS worker.
pub struct TtsService {
    requests: Sender<TtsRequest>,
    results: Receiver<TtsEvent>,
    epoch: Arc<AtomicU64>,
}

impl TtsService {
    pub fn new() -> Self {
        let (requests, request_rx) = channel();
        let (result_tx, results) = channel();
        let epoch = Arc::new(AtomicU64::new(0));
        let worker_epoch = Arc::clone(&epoch);
        std::thread::Builder::new()
            .name("vorbesc-tts".to_string())
            .spawn(move || run_worker(request_rx, result_tx, worker_epoch))
            .expect("TTS iş parçacığı başlatılamadı");
        Self {
            requests,
            results,
            epoch,
        }
    }

    /// Queues a new synthesis request and returns its generation id. Sending a
    /// request also invalidates any older one that is still running.
    pub fn request(
        &self,
        text: String,
        voice: &Voice,
        options: SynthOptions,
        action: TtsAction,
        language: Language,
    ) -> u64 {
        let generation = self.epoch.fetch_add(1, Ordering::SeqCst) + 1;
        let request = TtsRequest {
            generation,
            text,
            onnx: voice.onnx.clone(),
            config: voice.config.clone(),
            options,
            action,
            language,
        };
        let _ = self.requests.send(request);
        generation
    }

    /// Invalidates the running request. Its result will be ignored.
    pub fn cancel(&self) {
        self.epoch.fetch_add(1, Ordering::SeqCst);
    }

    /// Drains every event that arrived since the last frame.
    pub fn poll(&self) -> Vec<TtsEvent> {
        let mut events = Vec::new();
        while let Ok(event) = self.results.try_recv() {
            events.push(event);
        }
        events
    }
}

fn is_cancelled(epoch: &AtomicU64, generation: u64) -> bool {
    epoch.load(Ordering::SeqCst) != generation
}

fn run_worker(requests: Receiver<TtsRequest>, events: Sender<TtsEvent>, epoch: Arc<AtomicU64>) {
    // The last model stays loaded; switching voices reloads it.
    let mut cached: Option<(PathBuf, Piper)> = None;

    while let Ok(request) = requests.recv() {
        let TtsRequest {
            generation,
            text,
            onnx,
            config,
            options,
            action,
            language,
        } = request;

        if is_cancelled(&epoch, generation) {
            continue;
        }

        let voice_name = onnx
            .file_stem()
            .and_then(|stem| stem.to_str())
            .unwrap_or("ses")
            .to_string();

        if !config.is_file() {
            let _ = events.send(TtsEvent::Error {
                generation,
                message: i18n::format(
                    language,
                    "“{voice}” için model ayarı bulunamadı. Beklenen dosya: {path}",
                    &[
                        ("voice", &voice_name),
                        ("path", &config.display().to_string()),
                    ],
                ),
            });
            continue;
        }

        let needs_load = cached.as_ref().map(|(path, _)| path.as_path()) != Some(onnx.as_path());
        if needs_load {
            let _ = events.send(TtsEvent::Loading {
                generation,
                voice: voice_name.clone(),
            });
            match Piper::new(&onnx, &config) {
                Ok(piper) => cached = Some((onnx.clone(), piper)),
                Err(error) => {
                    let _ = events.send(TtsEvent::Error {
                        generation,
                        message: i18n::format(
                            language,
                            "“{voice}” modeli yüklenemedi: {error}",
                            &[("voice", &voice_name), ("error", &error.to_string())],
                        ),
                    });
                    continue;
                }
            }
        }

        let Some((_, piper)) = cached.as_mut() else {
            let _ = events.send(TtsEvent::Error {
                generation,
                message: i18n::tr(language, "TTS modeli kullanılamıyor.").to_string(),
            });
            continue;
        };

        let chunks = split_text(&text);
        if chunks.is_empty() {
            let _ = events.send(TtsEvent::Error {
                generation,
                message: i18n::tr(language, "Okunacak metin boş.").to_string(),
            });
            continue;
        }

        let mut samples: Vec<f32> = Vec::new();
        let mut sample_rate = 0u32;
        let mut failed: Option<String> = None;

        for (index, chunk) in chunks.iter().enumerate() {
            if is_cancelled(&epoch, generation) {
                break;
            }
            match piper.create(
                chunk,
                false,
                options.speaker_id,
                options.length_scale,
                options.noise_scale,
                options.noise_w,
            ) {
                Ok((rendered, rate)) => {
                    if sample_rate == 0 {
                        sample_rate = rate;
                    }
                    // A short pause between chunks makes chunked speech sound
                    // natural instead of clipped.
                    if index > 0 && !samples.is_empty() {
                        let gap = (sample_rate as f32 * 0.12).round() as usize;
                        samples.extend(std::iter::repeat_n(0.0f32, gap));
                    }
                    samples.extend_from_slice(&rendered);
                }
                Err(error) => {
                    failed = Some(i18n::format(
                        language,
                        "Sentez hatası: {error}",
                        &[("error", &error.to_string())],
                    ));
                    break;
                }
            }
            let _ = events.send(TtsEvent::Progress {
                generation,
                done: index + 1,
                total: chunks.len(),
            });
        }

        if is_cancelled(&epoch, generation) {
            continue;
        }

        if let Some(message) = failed {
            let _ = events.send(TtsEvent::Error {
                generation,
                message,
            });
            continue;
        }

        let duration_secs = if sample_rate > 0 {
            samples.len() as f32 / sample_rate as f32
        } else {
            0.0
        };

        match action {
            TtsAction::Speak => {
                let _ = events.send(TtsEvent::Samples {
                    generation,
                    samples,
                    sample_rate,
                });
            }
            TtsAction::Export(path) => match write_wav(&path, &samples, sample_rate, language) {
                Ok(()) => {
                    let _ = events.send(TtsEvent::Exported {
                        generation,
                        path,
                        duration_secs,
                    });
                }
                Err(message) => {
                    let _ = events.send(TtsEvent::Error {
                        generation,
                        message,
                    });
                }
            },
        }
    }
}

/// Splits text into synthesis chunks so long passages do not exceed the model's
/// comfortable sequence length. Roman numerals such as "ş." stay untouched; a
/// chunk is only closed on punctuation or at a word boundary.
fn split_text(text: &str) -> Vec<String> {
    const MAX_CHARS: usize = 400;
    const MIN_SENTENCE_CHARS: usize = 80;

    let mut chunks = Vec::new();
    let mut current = String::new();

    for paragraph in text.split('\n') {
        let paragraph = paragraph.trim();
        if paragraph.is_empty() {
            continue;
        }
        for word in paragraph.split_whitespace() {
            let current_len = current.chars().count();
            let word_len = word.chars().count();
            if current_len > 0 && current_len + 1 + word_len > MAX_CHARS {
                chunks.push(std::mem::take(&mut current));
            }
            if !current.is_empty() {
                current.push(' ');
            }
            current.push_str(word);

            let trimmed = word.trim_end_matches(['"', '\'', ')', ']', '”', '’', '»']);
            if trimmed.ends_with(['.', '!', '?', '…', ':'])
                && current.chars().count() >= MIN_SENTENCE_CHARS
            {
                chunks.push(std::mem::take(&mut current));
            }
        }
        if !current.is_empty() {
            chunks.push(std::mem::take(&mut current));
        }
    }

    if !current.is_empty() {
        chunks.push(current);
    }
    chunks
}

/// Writes 16-bit mono PCM, clamping samples into the valid range.
fn write_wav(
    path: &Path,
    samples: &[f32],
    sample_rate: u32,
    language: Language,
) -> Result<(), String> {
    if let Some(parent) = path.parent()
        && !parent.as_os_str().is_empty()
    {
        fs::create_dir_all(parent).map_err(|error| {
            i18n::format(
                language,
                "WAV klasörü oluşturulamadı: {error}",
                &[("error", &error.to_string())],
            )
        })?;
    }
    let spec = hound::WavSpec {
        channels: 1,
        sample_rate,
        bits_per_sample: 16,
        sample_format: hound::SampleFormat::Int,
    };
    let mut writer = hound::WavWriter::create(path, spec).map_err(|error| {
        i18n::format(
            language,
            "WAV oluşturulamadı: {error}",
            &[("error", &error.to_string())],
        )
    })?;
    for &sample in samples {
        let value = (sample.clamp(-1.0, 1.0) * i16::MAX as f32).round() as i16;
        writer.write_sample(value).map_err(|error| {
            i18n::format(
                language,
                "WAV yazılamadı: {error}",
                &[("error", &error.to_string())],
            )
        })?;
    }
    writer.finalize().map_err(|error| {
        i18n::format(
            language,
            "WAV tamamlanamadı: {error}",
            &[("error", &error.to_string())],
        )
    })
}
