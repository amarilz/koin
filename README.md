# Koin

Koin is a personal finance app for the terminal. Track account balances, record
income and expenses, transfer money between accounts, and review monthly reports.
Your data is stored locally in SQLite. You can also record a voice note or import
audio files, then review and confirm the suggested transaction.

## Getting started

Install Koin from the repository with Rust and Cargo:

```sh
cargo install --path .
koin
```

On Linux, installation requires the ALSA development headers. On first launch,
choose a SQLite file to create or open. Koin remembers your choice.
Use the arrow keys and Enter to navigate, and Esc to go back or exit.

## Voice notes

Whisper transcribes the recording and Ollama suggests a transaction. Choose
**Audio → Record from microphone** to record locally, or **Audio → Import audio files**
to browse folders and select one or more files. Press **Enter** to toggle a file,
then choose **Import selected files**. Koin copies the selected audio into SQLite
before processing, so failed processing can be retried from **Process pending recordings**.
Supported extensions are WAV, MP3, M4A, MP4, AAC, FLAC, OGG, OPUS, and WEBM (up to 25 MiB per file).
Use **Audio → Review recordings**
to review and confirm the result. During review, press **Tab** to focus **Play audio** and **Enter** to play
the original recording. The transcript stays visible. Playback uses `ffplay` (included with FFmpeg), with
`afplay` as a fallback on macOS.

For local transcription, have Docker Compose, the
`whisper-transcription-service:1.0.0` image, and the Whisper model
`large-v3-turbo.pt` in `~/.cache/whisper`. Use `WHISPER_MODELS_DIR` to change
the model directory. Koin starts Whisper automatically and asks whether to
start Ollama if it is unavailable. You can also start Ollama later from the
**Audio** menu. Koin shuts down the audio services it started when you exit.

| Environment variable | Default |
| --- | --- |
| `TRANSCRIPTION_SERVICE_URL` | `http://127.0.0.1:8000/transcribe` |
| `OLLAMA_BASE_URL` | `http://127.0.0.1:11434` |
| `OLLAMA_MODEL` | `qwen3.5-9b` |

## Versioning

After editing `VERSION`, run `python3 scripts/sync-version.py` to synchronize
Cargo metadata. GitHub releases use the version tag.
