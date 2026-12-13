# Vorbesc

A lightweight desktop text-to-speech application powered by Piper TTS.
The interface uses **eframe/egui**; speech synthesis and playback use
**piper-rs** and **rodio**. The main panel provides streamed chat with models
on a local **Ollama** server. **Speak** and **Notebook** are tabs in the shared
right-hand panel, opened from the slim icon rail.

## Features

- The main panel contains **AI Chat**. **Speak** and **Notebook** are available
  as tabs in the right-hand panel, which can be opened or closed from the icon
  rail or the **Menu**.
- The **Notebook** tab provides Markdown notes, a vertical formatting toolbar
  (bold, italic, headings, lists, code, links, horizontal rules, and tables),
  and an edit/preview toggle. New notes prompt for a file name and receive the
  `.md` extension. Deleting a note requires confirmation. Notes are stored as
  `.md` files under `%APPDATA%\vorbesc\notes\`, saved automatically after
  editing stops, and the last open note is restored at startup. Romanian
  character buttons (`ă â î ș ț Ă Â Î Ș Ț`) are available while editing.
- The **Menu** in the upper-right provides **Settings**, **About**, theme,
  panel visibility, and interface language options.
- The multiline text editor supports UTF-8 (including Romanian `ă â î ș ț`)
  and pasting from the clipboard (`Ctrl+V` or the **Paste** button).
- Romanian character buttons (`ă â î ș ț Ă Â Î Ș Ț`) below the text editor
  insert the selected character at the cursor or replace the current selection.
- Voice selectors list `.onnx` voices in the `voices/` folder. A different
  voice folder can be selected in Settings.
- Start speech with **Speak** or `Ctrl+Enter`; stop synthesis or playback with
  **Stop**.
- **Save as WAV…** writes the same text to a 16-bit mono WAV file.
- The **AI** panel streams requests to Ollama's `/api/chat` endpoint. Replies
  render as Markdown (including bold, italics, lists, and syntax-highlighted
  code blocks). HTML replies are rendered as well; tables use readable minimum
  column widths, and wide tables can be scrolled horizontally. Romanian character
  buttons below the message box insert characters at the cursor. **Stop**
  cancels a streaming response; **Clear chat** removes the conversation
  history.
- Settings include voice selection and voice folder, speech rate, `noise_scale`,
  `noise_w`, speaker ID, volume, dark/light theme, interface language, Ollama
  server, model, `num_ctx`, and system prompt.
- The application remembers the window position and size.
- Settings are stored in `%APPDATA%\vorbesc\settings.toml`.

## Interface language

The interface is available in **Turkish**, **English**, and **Romanian**.
Choose a language from **Menu → Interface language**. The preference is saved
to `%APPDATA%\vorbesc\settings.toml` and restored when the application starts.
English is the default; an explicitly saved language choice is retained, and
the legacy Turkish default is migrated to English.

## AI (Ollama)

The AI panel connects to a running Ollama server (default:
`http://localhost:11434`). On startup, the application checks the server with
`GET /api/tags`; the connection state is shown in the top bar. **Refresh**
updates both the connection state and model list.

The default model is `gemma4:e2b`. If it is not installed:

```powershell
ollama pull gemma4:e2b
ollama serve   # Ollama usually runs in the background already
```

Networking runs on a separate thread with its own Tokio runtime, so the UI
thread never waits for a request. Responses are read as NDJSON, and each
received chunk requests a UI repaint. Chat history is saved to
`%APPDATA%\vorbesc\chat-history.json` and restored at startup. **Clear chat**
removes both the displayed and saved history. Select text in a response and
right-click to send it to the Speak panel with **Speak** or copy it with
**Copy**. Selected chat text is highlighted in orange. To fit the context
window, requests include only recent messages, based on the `num_ctx` token
budget. Connection failures, missing models (HTTP 404), timeouts, and
insufficient-memory errors are reported in the selected interface language.

In the chat editor, `Enter` inserts a new line and `Ctrl+Enter` sends the
message. Romanian character buttons below the message box insert a character
at the cursor, replacing any selected text. In the Speak panel, `Ctrl+Enter`
starts speech.

## Notebook

The **Notebook** tab in the right-hand panel works with Markdown files. Each
note is a separate `.md` file in `%APPDATA%\vorbesc\notes\`. Select a note from
the dropdown; use `+` to create one (enter a file name and location; `.md` is
added automatically), or use the folder button to import a Markdown file.
**Save as** writes a copy to a selected file and continues editing that copy.
The **Delete note** button removes the current note after confirmation.

The vertical toolbar applies **bold**, *italic*, strikethrough, headings,
bulleted/numbered lists, inline code, code blocks, and links to selected text.
The **horizontal rule** button inserts `---` at the cursor; the **table**
button inserts a two-column template and selects its first heading. **Preview**
shows the formatted note.

Notes are saved automatically shortly after editing stops, or immediately
with `Ctrl+S`. The last open note is restored when the application starts.

## Voice files

Each voice consists of two files placed together in the voice folder:

```
voices/
  ro_RO-mihai-medium.onnx
  ro_RO-mihai-medium.onnx.json
```

Models are available from
[rhasspy/piper-voices](https://huggingface.co/rhasspy/piper-voices)
(`ro/ro_RO/...` for Romanian). A voice without its `.onnx.json` configuration
file cannot be used; the application displays a warning in the status bar.

By default, the application scans the `voices/` directory in the working
directory. Choose another folder in **Settings → Voice files**. Leaving the
field empty uses the default folder; relative paths are resolved from the
working directory. Press **Refresh** after changing the folder.

## Build and run

```powershell
cargo run
cargo build --release
```

The first build downloads ONNX Runtime binaries and may take several minutes.
The `ort-sys` build script can occasionally fail on its first download on
Windows; if it does, run `cargo build` again.

## Notes

- `vendor/piper-rs` is a small copy of piper-rs 0.2.0. The published version
  reads `phoneme_id_map` as `HashMap<char, _>`, which prevented models with
  multi-character phonemes (for example, Romanian `aɪ`) from loading. This
  copy preserves the public API and uses the longest phoneme match.
- The first load of a voice model normally takes a few seconds. The model
  remains in memory for subsequent requests.
- Long text is split into roughly 400-character chunks at sentence/word
  boundaries, with a short pause between chunks.
