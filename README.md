# Koin

Koin is a personal finance app for the terminal. Track account balances, record
income and expenses, transfer money between accounts, and review monthly reports.
Your data is stored locally in SQLite. You can also record a voice note or send
one from iOS or Android, then review and confirm the suggested transaction.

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
**Audio → Record from microphone** to record locally, or send audio from
iOS or Android on the same network to `http://COMPUTER_IP:8080/forms/recordings`.
Use `GET /health` to check the connection and **Audio → Review recordings**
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

## iOS client

The SwiftUI app records and plays voice notes, stores pending recordings locally,
and deletes them after a successful upload. It requires iOS 27 or later and
a compatible Xcode installation.

Open `ios/koin.xcodeproj` in Xcode and configure the computer's IP address in
the app settings. To install privately using AltStore Classic:

1. Select **Any iOS Device (arm64)** in Xcode and choose **Product → Archive**.
2. Run `./ios/build-ipa.sh` from the repository root to package the latest
   Koin archive into `ios/dist/Koin.ipa`.
3. With AltServer running, open the IPA in **AltStore Classic → My Apps → +**
   on your iPhone.

Use **Refresh All** in AltStore to renew the installation when needed.

## Versioning

Both apps share the version in `VERSION`. After editing it, run
`python3 scripts/sync-version.py` to synchronize Cargo metadata. Xcode reads
the version during the build. GitHub releases use the shared version tag.
