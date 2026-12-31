use crate::{Store, voice::MAX_RECORDING_SIZE};
use anyhow::{Context, Result, ensure};
use chrono::{Local, NaiveDateTime, TimeZone};
use std::{
    fs,
    io::{Cursor, Read},
    path::Path,
};

pub fn import_audio(store: &Store, path: &Path) -> Result<i64> {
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
