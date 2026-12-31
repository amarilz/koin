# Koin

Koin is a personal finance desktop app for macOS and Linux built with Rust, Tauri, React and TypeScript. It stores accounts, transactions and voice recordings in a local SQLite database. The interface is in English. TinyASR transcribes Italian and English speech locally.

## Install on macOS

Run the following commands from the repository root, where `Cargo.toml` and `package.json` are located.

### Build the universal DMG locally

Install [Homebrew](https://brew.sh/) and [Rust with rustup](https://rustup.rs/), then run one command to build, verify and open the DMG.

```sh
bash scripts/build-and-open-dmg.sh
```

The script checks the Xcode Command Line Tools, installs Node.js with Homebrew if needed, adds both macOS Rust targets and installs the locked npm dependencies. If the Xcode installer opens, finish installation and rerun the script.

The build signs the app ad hoc and verifies the disk image, signature, architectures and version before opening it in Finder. The DMG supports Apple silicon and Intel Macs.

### Install and open Koin

1. Quit Koin if it is running. Drag **Koin** into **Applications** and choose **Replace** if updating. Eject the disk image.
2. Open **Koin** from **Applications**. If macOS blocks the first launch, follow [Apple’s instructions](https://support.apple.com/en-us/102445) for opening an app you trust.

## Install on Linux

Download the x86_64 DEB or AppImage from GitHub Releases. On Ubuntu 22.04 or later, install the DEB with `sudo apt install ./Koin_*_amd64.deb`. For the AppImage, run `chmod +x Koin_*_amd64.AppImage` and then `./Koin_*_amd64.AppImage`.

## Getting started

Koin reopens the database saved by the terminal app. On first launch, select **Create database** or **Open database**. Use **Database** to switch files.

Create an account in **Accounts & transactions** and add income and expense categories in **Categories**. Use the same screen to record transactions, transfer money and filter history. **Reconcile balance** adjusts an account to its actual balance. **Report** shows expenses by category and monthly net amounts for the current month and the preceding 11 months.

## Voice notes

In **Audio**, select **Record** and then **Stop and save**, or use **Import audio** to select files. Koin stores the audio in SQLite before processing. Supported formats include WAV, MP3, M4A, MP4, AAC, FLAC, OGG, OPUS and WEBM (up to 25 MiB per file).

After opening the first database, Koin asks whether to start Ollama if the local service is unavailable. You can also start Ollama later under **Local services**. Choose **Transcribe and analyze** to process pending recordings or retry failed requests. Choose **Review** to listen, check the transcript and edit the suggested transaction before saving.

Koin includes the [TinyASR and TinyLID models](https://github.com/dkaraush/tinyasr/blob/c2e03f26442ab2e4b9e14c3919a85eede2f86d84/README.md) (Apache 2.0) and detects the language of each recording. WAV files need no additional software. For compressed imports, install FFmpeg on your PATH (on macOS, Homebrew also works). Compressed recordings are limited to one hour. Install Ollama with the configured model for transaction extraction. Koin stops Ollama on exit if it started the process.

| Environment variable | Default |
| --- | --- |
| `OLLAMA_BASE_URL` | `http://127.0.0.1:11434` |
| `OLLAMA_MODEL` | `qwen3.5-9b` |

## Development and releases

The first Rust build uses Git and curl to fetch the pinned TinyASR revision and verify the model checksums. To use local copies, set `KOIN_MODEL_DIR` to the directory containing the three compressed models listed in `build.rs`.

Run `npm ci` and `npm run tauri -- dev` to launch the app. Run `npm run lint` and `npm run test:all` to check the frontend and run the Rust tests. For Linux build dependencies see the [release workflow](.github/workflows/release.yaml). Run `bash scripts/build-linux.sh` to build both Linux packages.

Update `VERSION`, run `npm run sync-version` and commit the synchronized manifests and lockfiles. On main, GitHub Actions publishes each new version once as `v<version>` with Conventional Commit notes, a universal DMG, a DEB and an AppImage.
