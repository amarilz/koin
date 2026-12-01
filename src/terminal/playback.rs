use super::Flow;
use koin::voice::recording_extension;
use std::{
    io::{self, Write},
    process::{Child, Command, ExitStatus, Stdio},
};

struct Player(Child);

impl Drop for Player {
    fn drop(&mut self) {
        let _ = self.0.kill();
        let _ = self.0.wait();
    }
}

pub(super) fn play(
    audio: &[u8],
    mime: &str,
    mut wait: impl FnMut(&mut Child) -> Flow<ExitStatus>,
) -> Flow<()> {
    let suffix = format!(".{}", recording_extension(mime));
    let mut file = tempfile::Builder::new()
        .prefix("koin-audio-")
        .suffix(&suffix)
        .tempfile()?;
    file.write_all(audio)?;
    let file = file.into_temp_path();

    let players: &[(&str, &[&str])] = if cfg!(target_os = "macos") {
        &[
            ("ffplay", &["-nodisp", "-autoexit", "-loglevel", "error"]),
            ("/usr/bin/afplay", &[]),
        ]
    } else {
        &[("ffplay", &["-nodisp", "-autoexit", "-loglevel", "error"])]
    };
    let mut failures = Vec::new();
    for (program, flags) in players {
        let child = Command::new(program)
            .args(*flags)
            .arg(file.as_os_str())
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .spawn();
        let mut player = match child {
            Ok(child) => Player(child),
            Err(error) if error.kind() == io::ErrorKind::NotFound => continue,
            Err(error) => {
                failures.push(format!("{program}: {error}"));
                continue;
            }
        };
        let status = wait(&mut player.0)?;
        if status.success() {
            return Ok(());
        }
        failures.push(format!("{program}: {status}"));
    }
    let error = if failures.is_empty() {
        "No audio player found. Install ffplay (part of FFmpeg).".to_owned()
    } else {
        format!(
            "Could not play {mime}: {}. Check that the player supports this format and that audio output is available.",
            failures.join("; ")
        )
    };
    Err(anyhow::anyhow!(error).into())
}
