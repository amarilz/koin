use super::{Transcriber, recording_extension};
use anyhow::{Context, Result, anyhow, ensure};
use flate2::read::GzDecoder;
use std::{
    io::{Cursor, Read, Write},
    process::{Command, Stdio},
    sync::OnceLock,
};
use tinyasr::{Files, Models, Transcription, lid};

pub struct TinyAsr;

struct Recognizer {
    speech: Models,
    language: lid::Model,
}

fn unpack(data: &[u8]) -> Result<Vec<u8>> {
    let mut bytes = Vec::new();
    GzDecoder::new(data).read_to_end(&mut bytes)?;
    Ok(bytes)
}

impl Recognizer {
    fn load() -> Result<Self> {
        let vad = unpack(include_bytes!(concat!(
            env!("OUT_DIR"),
            "/silero_vad.onnx.gz"
        )))?;
        let mut language = lid::Model::from_bytes(&unpack(include_bytes!(concat!(
            env!("OUT_DIR"),
            "/tinylid.bin.gz"
        )))?)
        .map_err(|error| anyhow!(error))?;
        language.set_vad(&vad).map_err(|error| anyhow!(error))?;
        let mut speech = Models::load(Files {
            asr: &unpack(include_bytes!(concat!(
                env!("OUT_DIR"),
                "/en-es-it-pt.tzf.gz"
            )))?,
            vad: &vad,
        })
        .map_err(|error| anyhow!(error))?;
        let threads = std::thread::available_parallelism().map_or(1, |n| n.get().min(4));
        language.set_threads(threads);
        speech.set_threads(threads);
        Ok(Self { speech, language })
    }

    fn recognize(&self, pcm: &[f32]) -> Result<String> {
        let (language, _) = self
            .language
            .detect(pcm, &["it", "en"])
            .context("No speech detected")?;
        let mut recognition =
            Transcription::new(&self.speech, &language, 0).map_err(|error| anyhow!(error))?;
        let mut text = String::new();
        for chunk in pcm.chunks(16_000) {
            recognition.push(chunk);
            append_words(&mut text, &mut recognition);
        }
        recognition.finish();
        append_words(&mut text, &mut recognition);
        ensure!(!text.trim().is_empty(), "Empty transcription");
        Ok(text)
    }
}

fn append_words(text: &mut String, recognition: &mut Transcription<'_>) {
    for word in recognition.by_ref().flatten() {
        if !text.is_empty() && !word.join {
            text.push(' ');
        }
        text.push_str(&word.text);
    }
}

impl Transcriber for TinyAsr {
    fn transcribe(&self, audio: &[u8], mime_type: &str) -> Result<String> {
        static RECOGNIZER: OnceLock<Result<Recognizer>> = OnceLock::new();
        let pcm = match recording_extension(mime_type) {
            "wav" => wav(audio)?,
            extension => decode_import(audio, extension)?,
        };
        ensure!(!pcm.is_empty(), "Empty recording");
        let engine = RECOGNIZER
            .get_or_init(Recognizer::load)
            .as_ref()
            .map_err(|error| anyhow!("Cannot load TinyASR: {error:#}"))?;
        engine.recognize(&pcm)
    }
}

fn wav(audio: &[u8]) -> Result<Vec<f32>> {
    let mut reader = hound::WavReader::new(Cursor::new(audio)).context("Invalid WAV file")?;
    let spec = reader.spec();
    let channels = usize::from(spec.channels);
    ensure!(
        channels > 0 && lid::RATES.contains(&spec.sample_rate),
        "Invalid WAV format"
    );
    ensure!(reader.len() as usize <= audio.len(), "Invalid WAV length");
    let mut mono = Vec::new();
    let mut sum = 0.0;
    let scale = 2f32.powi(i32::from(spec.bits_per_sample) - 1);
    let mut add = |index: usize, sample: f32| {
        sum += sample;
        if (index + 1).is_multiple_of(channels) {
            mono.push(sum / channels as f32);
            sum = 0.0;
        }
    };
    match spec.sample_format {
        hound::SampleFormat::Int => {
            for (index, sample) in reader.samples::<i32>().enumerate() {
                add(index, sample? as f32 / scale);
            }
        }
        hound::SampleFormat::Float => {
            for (index, sample) in reader.samples::<f32>().enumerate() {
                add(index, sample?);
            }
        }
    }
    ensure!(
        mono.iter().all(|sample| sample.is_finite()),
        "Invalid WAV samples"
    );
    if spec.sample_rate == 16_000 {
        return Ok(mono);
    }
    Ok(lid::resample(&mono, spec.sample_rate, 16_000))
}

fn decode_import(audio: &[u8], extension: &str) -> Result<Vec<f32>> {
    let format = match extension {
        "mp4" => "mov",
        "webm" => "matroska",
        "ogg" | "flac" | "mp3" | "aac" => extension,
        _ => anyhow::bail!("Unsupported audio format"),
    };
    // MP4 can require seeking to metadata at the end of the file.
    let mut input = tempfile::NamedTempFile::new()?;
    input.write_all(audio)?;
    let mut command = Command::new("ffmpeg");
    #[cfg(target_os = "macos")]
    for path in ["/opt/homebrew/bin/ffmpeg", "/usr/local/bin/ffmpeg"] {
        if std::path::Path::new(path).is_file() {
            command = Command::new(path);
            break;
        }
    }
    let output = command
        .args([
            "-nostdin",
            "-v",
            "error",
            "-xerror",
            "-protocol_whitelist",
            "file",
            "-f",
            format,
            "-i",
        ])
        .arg(input.path())
        .args([
            "-map", "0:a:0", "-ac", "1", "-ar", "16000", "-t", "3601", "-f", "f32le", "pipe:1",
        ])
        .stderr(Stdio::null())
        .output()
        .context("Install FFmpeg to transcribe compressed audio")?;
    ensure!(output.status.success(), "Cannot decode imported audio");
    ensure!(
        output.stdout.len() <= 3600 * 16_000 * 4,
        "Imported audio exceeds one hour"
    );
    let (samples, remainder) = output.stdout.as_chunks::<4>();
    ensure!(remainder.is_empty(), "Invalid PCM output");
    Ok(samples.iter().copied().map(f32::from_le_bytes).collect())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn stereo_wav_is_mixed_and_resampled_to_16khz() -> Result<()> {
        let mut bytes = Cursor::new(Vec::new());
        let mut writer = hound::WavWriter::new(
            &mut bytes,
            hound::WavSpec {
                channels: 2,
                sample_rate: 48_000,
                bits_per_sample: 16,
                sample_format: hound::SampleFormat::Int,
            },
        )?;
        for _ in 0..480 {
            writer.write_sample(16384_i16)?;
            writer.write_sample(0_i16)?;
        }
        writer.finalize()?;
        let samples = wav(bytes.get_ref())?;
        assert_eq!(samples.len(), 160);
        assert!((samples[80] - 0.25).abs() < 0.001);
        Ok(())
    }
}
