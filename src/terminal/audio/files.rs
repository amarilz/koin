use super::{Console, Flow, FlowError};
use anyhow::{Context, Result, ensure};
use chrono::{Local, NaiveDateTime, TimeZone};
use koin::{Store, voice::MAX_RECORDING_SIZE};
use std::{
    env, fs,
    io::{BufRead, Cursor, Read, Write},
    path::{Path, PathBuf},
};

pub(super) fn select(console: &mut Console<impl BufRead, impl Write>) -> Flow<Vec<PathBuf>> {
    if console.screen.is_none() {
        let mut files = Vec::new();
        loop {
            let path = console.prompt("Audio file path (empty to import)")?;
            if path.is_empty() {
                return Ok(files);
            }
            let path = PathBuf::from(path);
            if !files.contains(&path) {
                files.push(path);
            }
        }
    }

    let mut directory = env::current_dir()?;
    let mut files = Vec::new();
    let mut selected = 0;
    loop {
        let mut entries = Vec::new();
        for entry in fs::read_dir(&directory)? {
            let entry = entry?;
            let path = entry.path();
            let is_directory = path.is_dir();
            if is_directory || (path.is_file() && mime_type(&path).is_some()) {
                entries.push((!is_directory, entry.file_name(), path));
            }
        }
        entries.sort();
        let mut labels = vec![
            format!("Import selected files ({})", files.len()),
            "Parent folder".to_owned(),
        ];
        for (is_file, name, path) in &entries {
            let name = name.to_string_lossy();
            labels.push(if *is_file {
                let mark = if files.contains(path) { "x" } else { " " };
                format!("[{mark}] {name}")
            } else {
                format!("{name}/")
            });
        }
        let title = format!("Import audio · {}", directory.display());
        match console.menu(&title, &labels, &mut selected)? {
            0 => return Ok(files),
            1 => {
                if let Some(parent) = directory.parent() {
                    directory = parent.to_path_buf();
                    selected = 0;
                }
            }
            choice => {
                let Some((is_file, _, path)) = entries.get(choice - 2) else {
                    return Err(FlowError::Cancel);
                };
                if !is_file {
                    directory = path.clone();
                    selected = 0;
                } else if let Some(index) = files.iter().position(|file| file == path) {
                    files.remove(index);
                } else {
                    files.push(path.clone());
                }
            }
        }
    }
}

pub(super) fn save(store: &Store, path: &Path) -> Result<i64> {
    let mime = mime_type(path).context("Unsupported audio extension")?;
    ensure!(
        fs::metadata(path)?.is_file(),
        "Expected a regular audio file"
    );
    let file = fs::File::open(path)?;
    let mut bytes = Vec::new();
    file.take(MAX_RECORDING_SIZE as u64 + 1)
        .read_to_end(&mut bytes)?;
    ensure!(
        !bytes.is_empty() && bytes.len() <= MAX_RECORDING_SIZE,
        "Audio must be between 1 byte and 25 MiB"
    );
    let duration_ms = if mime == "audio/wav" {
        let wav = hound::WavReader::new(Cursor::new(&bytes)).context("Invalid WAV file")?;
        ensure!(
            wav.spec().sample_rate > 0 && wav.duration() > 0,
            "Empty or invalid WAV file"
        );
        i64::from(wav.duration()) * 1_000 / i64::from(wav.spec().sample_rate)
    } else {
        0
    };
    match recording_time(path) {
        Some(timestamp) => store.add_recording_at(&bytes, mime, duration_ms, timestamp),
        None => store.add_recording(&bytes, mime, duration_ms),
    }
}

fn recording_time(path: &Path) -> Option<i64> {
    let digits = path.file_stem()?.to_str()?.strip_prefix("recording_")?;
    if digits.len() != 14 || !digits.bytes().all(|b| b.is_ascii_digit()) {
        return None;
    }
    let time = NaiveDateTime::parse_from_str(digits, "%Y%m%d%H%M%S").ok()?;
    Local
        .from_local_datetime(&time)
        .earliest()
        .map(|value| value.timestamp_millis())
}

fn mime_type(path: &Path) -> Option<&'static str> {
    match path.extension()?.to_str()?.to_ascii_lowercase().as_str() {
        "wav" => Some("audio/wav"),
        "mp3" => Some("audio/mpeg"),
        "m4a" | "mp4" => Some("audio/mp4"),
        "aac" => Some("audio/aac"),
        "flac" => Some("audio/flac"),
        "ogg" | "opus" => Some("audio/ogg"),
        "webm" => Some("audio/webm"),
        _ => None,
    }
}
