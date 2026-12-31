# Koin

Koin is a personal finance desktop app for macOS and Linux built with Rust, Tauri, React and TypeScript. It stores accounts, transactions and voice recordings in a local SQLite database. The interface is in Italian.

## Install on macOS

Run the following commands from the repository root, where `Cargo.toml` and `package.json` are located.

### Build the universal DMG locally

1. Install [Homebrew](https://brew.sh/) and [Rust with rustup](https://rustup.rs/). If the Xcode Command Line Tools are missing, run `xcode-select --install` and finish the installation.
2. Install Node.js and npm.

   ```sh
   brew install node
   ```

3. Install both macOS Rust targets and the locked npm dependencies, then build the DMG.

   ```sh
   rustup target add aarch64-apple-darwin x86_64-apple-darwin
   npm ci
   bash scripts/build-dmg.sh
   ```

   The script builds the frontend and app, signs the bundle ad hoc and verifies the disk image, signature, architectures and version. The DMG supports Apple silicon and Intel Macs.

### Install and open Koin

1. Open the locally built DMG for the current version.

   ```sh
   version=$(cat VERSION)
   open "target/universal-apple-darwin/release/bundle/dmg/Koin_${version}_universal.dmg"
   ```

2. Quit Koin if it is running. Drag **Koin** into **Applications** and choose **Replace** if updating. Eject the disk image.
3. Open **Koin** from **Applications**. If macOS blocks the first launch, follow [Apple’s instructions](https://support.apple.com/en-us/102445) for opening an app you trust.

## Install on Linux

Download the x86_64 DEB or AppImage from GitHub Releases. On Ubuntu 22.04 or later, install the DEB with `sudo apt install ./Koin_*_amd64.deb`. For the AppImage, run `chmod +x Koin_*_amd64.AppImage` and then `./Koin_*_amd64.AppImage`.

## Getting started

Koin reopens the database saved by the terminal app. On first launch, select **Crea database** or **Apri database**. Use **Database** to switch files.

Create an account in **Conti e movimenti** and add income and expense categories in **Categorie**. Use the same screen to record transactions, transfer money and filter history. **Riconcilia saldo** adjusts an account to its actual balance. **Report** shows expenses by category and monthly net amounts for the 12 months ending in the selected month.

## Voice notes

In **Audio**, select **Registra** and then **Ferma e salva**, or use **Importa audio** to select files. Koin stores the audio in SQLite before processing. Supported formats include WAV, MP3, M4A, MP4, AAC, FLAC, OGG, OPUS and WEBM (up to 25 MiB per file).

After opening the first database, Koin starts local Whisper automatically and asks whether to start Ollama if the local service is unavailable. You can also start either service later under **Servizi locali**. Choose **Trascrivi e analizza** to process pending recordings or retry failed requests. Choose **Rivedi** to listen, check the transcript and edit the suggested transaction before saving.

For local transcription, install Docker Compose, the `whisper-transcription-service:1.0.0` image and the Whisper model `large-v3-turbo.pt` in `~/.cache/whisper`. Set `WHISPER_MODELS_DIR` to change the model directory. Install Ollama with the configured model. Koin stops the services it started when you quit.

| Environment variable | Default |
| --- | --- |
| `TRANSCRIPTION_SERVICE_URL` | `http://127.0.0.1:8000/transcribe` |
| `OLLAMA_BASE_URL` | `http://127.0.0.1:11434` |
| `OLLAMA_MODEL` | `qwen3.5-9b` |

## Development and releases

Run `npm ci` and `npm run tauri -- dev` to launch the app. Run `npm run lint` and `npm run test:all` to check the frontend and run the Rust tests. For Linux build dependencies see the [release workflow](.github/workflows/release.yaml). Run `bash scripts/build-linux.sh` to build both Linux packages.

Update `VERSION`, run `npm run sync-version` and commit the synchronized manifests and lockfiles. On main, GitHub Actions publishes each new version once as `v<version>` with Conventional Commit notes, a universal DMG, a DEB and an AppImage.
