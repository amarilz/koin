mod files;

use super::{Console, Flow, FlowError, format_cents, parse_cents};
use crate::{
    audio_services::{ollama, whisper},
    startup::AudioProcesses,
};
use anyhow::Context;
use chrono::{DateTime, Local, NaiveDate};
use koin::{CategoryType, Store, voice::Recording};
use std::io::{BufRead, Write};

pub(super) fn run(
    console: &mut Console<impl BufRead, impl Write>,
    store: &mut Store,
    audio_processes: &mut AudioProcesses,
) -> Flow<()> {
    let entries = [
        "Record from microphone",
        "Review recordings",
        "Process pending recordings",
        "Start Ollama",
        "Import audio files",
    ];
    let mut selected = 0;
    loop {
        let action = console.menu("Audio", &entries, &mut selected)?;
        let outcome = match action {
            0 => record(console, store),
            1 => review_recordings(console, store),
            2 => process_pending(console, store),
            3 => audio_processes.start_ollama(console),
            4 => import_files(console, store),
            _ => return Ok(()),
        };
        match outcome {
            Ok(()) | Err(FlowError::Cancel) => {}
            Err(FlowError::Exit) => return Err(FlowError::Exit),
            Err(FlowError::Failure(error)) => console.line(format_args!("Error: {error:#}"))?,
        }
        console.show_results()?;
    }
}

fn record(console: &mut Console<impl BufRead, impl Write>, store: &mut Store) -> Flow<()> {
    let screen = console
        .screen
        .as_mut()
        .context("Recording requires an interactive terminal")?;
    let (wav, duration_ms) = screen.record()?;
    let id = store.add_recording(&wav, "audio/wav", duration_ms)?;
    console.section("Audio recording");
    if prepare_recording(console, store, id, "")? {
        review(console, store, id)?;
    }
    Ok(())
}

fn import_files(console: &mut Console<impl BufRead, impl Write>, store: &Store) -> Flow<()> {
    let paths = files::select(console)?;
    console.section("Audio import");
    if paths.is_empty() {
        console.line("No audio files selected.")?;
        return Ok(());
    }

    let mut saved = Vec::new();
    for path in paths {
        match files::save(store, &path) {
            Ok(id) => {
                saved.push((
                    id,
                    path.file_name()
                        .unwrap_or(path.as_os_str())
                        .to_string_lossy()
                        .into_owned(),
                ));
                console.line(format_args!(
                    "Imported {} as recording #{id}.",
                    path.display()
                ))?;
            }
            Err(error) => console.line(format_args!(
                "Could not import {}: {error:#}",
                path.display()
            ))?,
        }
    }
    let mut reviewable = 0;
    let total = saved.len();
    for (index, (id, name)) in saved.into_iter().enumerate() {
        let progress = format!("{} of {total}  ·  {name}\n", index + 1);
        if prepare_recording(console, store, id, &progress)? {
            reviewable += 1;
        }
    }
    if reviewable > 0 {
        console.line(format_args!(
            "Ready for review: {reviewable}. Open Review recordings."
        ))?;
    }
    Ok(())
}

fn prepare_recording(
    console: &mut Console<impl BufRead, impl Write>,
    store: &Store,
    id: i64,
    progress: &str,
) -> Flow<bool> {
    activity(console, &format!("{progress}Transcribing with Whisper…"))?;
    if let Err(error) = whisper().and_then(|client| store.transcribe_recording(id, &client)) {
        console.line(format_args!(
            "Recording #{id} saved. Transcription pending: {error:#}"
        ))?;
        return Ok(false);
    }
    activity(
        console,
        &format!("{progress}Extracting transaction with Ollama…"),
    )?;
    if let Err(error) = ollama().and_then(|client| store.extract_recording(id, &client)) {
        console.line(format_args!(
            "Recording #{id} transcript saved. Extraction pending: {error:#}"
        ))?;
    }
    Ok(true)
}

fn process_pending(console: &mut Console<impl BufRead, impl Write>, store: &Store) -> Flow<()> {
    console.section("Audio processing");
    let transcriber = whisper()?;
    let extractor = ollama()?;
    activity(console, "Processing pending recordings…")?;
    let failures = store.process_pending(&transcriber, &extractor)?;
    if failures.is_empty() {
        console.line("No pending recordings remain.")?;
    }
    for failure in failures {
        console.line(format_args!(
            "Recording #{} is still pending: {:#}",
            failure.recording_id, failure.error
        ))?;
    }
    Ok(())
}

fn activity(console: &mut Console<impl BufRead, impl Write>, message: &str) -> Flow<()> {
    if let Some(screen) = &mut console.screen {
        screen.activity(&screen.title.clone(), message, "")?;
    } else {
        console.line(message)?;
        console.output.flush()?;
    }
    Ok(())
}

fn review_recordings(
    console: &mut Console<impl BufRead, impl Write>,
    store: &mut Store,
) -> Flow<()> {
    console.section("Review recordings");
    let recordings = store.reviewable_recordings()?;
    if recordings.is_empty() {
        console.line("No transcribed recordings to review.")?;
        return Ok(());
    }
    let labels: Vec<_> = recordings
        .iter()
        .map(|recording| {
            let date = DateTime::from_timestamp_millis(recording.created_at_ms)
                .map(|date| {
                    date.with_timezone(&Local)
                        .format("%Y-%m-%d %H:%M")
                        .to_string()
                })
                .unwrap_or_default();
            let text: String = recording
                .transcription
                .split_whitespace()
                .collect::<Vec<_>>()
                .join(" ")
                .chars()
                .take(60)
                .collect();
            format!("#{}  {date}  {text}", recording.id)
        })
        .collect();
    let index = console.select("Recordings to review", &labels)?;
    review(console, store, recordings[index].id)
}

fn review(console: &mut Console<impl BufRead, impl Write>, store: &mut Store, id: i64) -> Flow<()> {
    let recording = store.recording_for_review(id)?;
    let title = format!("Recording #{id}");
    let entries = ["Review and confirm transaction", "Discard recording"];
    let mut selected = 0;
    loop {
        console.section(&title);
        match console.menu(&title, &entries, &mut selected)? {
            0 => {
                let (audio, mime) = store
                    .review_audio(id)
                    .context("Could not load original audio")?;
                let transcript = if recording.transcription.trim().is_empty() {
                    "Empty transcript.".to_owned()
                } else {
                    recording.transcription.clone()
                };
                if console.screen.is_none() {
                    console.line(&transcript)?;
                    console.line("Enter /transcript or /play at any review prompt.")?;
                }
                console.set_review_media(Some(std::rc::Rc::new(super::ReviewMedia {
                    transcript,
                    audio,
                    mime,
                })));
                let result = review_movement(console, store, &recording);
                console.set_review_media(None);
                match result {
                    Ok(true) => return Ok(()),
                    Ok(false) | Err(FlowError::Cancel) => continue,
                    Err(FlowError::Exit) => return Err(FlowError::Exit),
                    Err(FlowError::Failure(error)) => {
                        console.line(format_args!("Error: {error:#}"))?;
                        console.show_results()?;
                    }
                }
            }
            1 => match console.select("Discard this recording?", &["Discard"]) {
                Ok(_) => {
                    store.discard_recording(id)?;
                    console.line("Recording discarded.")?;
                    return Ok(());
                }
                Err(FlowError::Cancel) => {}
                Err(error) => return Err(error),
            },
            _ => return Ok(()),
        }
    }
}

fn review_movement(
    console: &mut Console<impl BufRead, impl Write>,
    store: &mut Store,
    recording: &Recording,
) -> Flow<bool> {
    const KINDS: [&str; 3] = ["INCOME", "EXPENSE", "TRANSFER"];
    const TYPES: [&str; 3] = ["Income", "Expense", "Transfer"];
    let mut draft = recording.extraction.clone().unwrap_or_default();
    let mut kind = KINDS
        .iter()
        .position(|k| Some(*k) == draft.category_type.as_deref());
    let accounts = store.accounts()?;
    let names: Vec<_> = accounts
        .iter()
        .map(|account| account.name.as_str())
        .collect();
    let categories = store.categories()?;
    let mut amount = draft
        .amount
        .filter(|v| *v > 0.0 && *v <= 1e12)
        .map(|v| (v * 100.0).round() as i64)
        .filter(|v| *v > 0);
    let mut date = DateTime::from_timestamp_millis(recording.created_at_ms)
        .map(|time| time.with_timezone(&Local).date_naive())
        .or_else(|| {
            draft
                .occurred_at
                .as_deref()
                .and_then(|value| NaiveDate::parse_from_str(value, "%Y-%m-%d").ok())
        })
        .unwrap_or_else(|| Local::now().date_naive());
    let interactive = console.screen.is_some();
    let title = format!("Audio / Review recording #{}", recording.id);
    let mut selected = 0;
    loop {
        console.section(&title);
        let transfer = kind == Some(2);
        let targets: Vec<_> = if transfer {
            names
                .iter()
                .copied()
                .filter(|name| Some(*name) != draft.account_name.as_deref())
                .collect()
        } else {
            categories
                .iter()
                .filter(|category| {
                    matches!(
                        (kind, category.kind),
                        (Some(0), CategoryType::Income) | (Some(1), CategoryType::Expense)
                    )
                })
                .map(|category| category.name.as_str())
                .collect()
        };
        let target = if transfer {
            &draft.account_to
        } else {
            &draft.category_name
        };
        let target_label = if transfer { "Destination" } else { "Category" };
        let account = names
            .iter()
            .copied()
            .find(|name| Some(*name) == draft.account_name.as_deref());
        let destination = targets
            .iter()
            .copied()
            .find(|name| Some(*name) == target.as_deref());
        let amount_text = amount.map(format_cents);
        let fields = [
            format!(
                "Type          {}",
                kind.map(|i| TYPES[i]).unwrap_or("Select…")
            ),
            format!("Account       {}", account.unwrap_or("Select…")),
            format!("{target_label:<14}{}", destination.unwrap_or("Select…")),
            format!(
                "Amount        {}",
                amount_text.as_deref().unwrap_or("Enter amount…")
            ),
            format!("Date          {date}"),
            format!(
                "Description   {}",
                draft
                    .description
                    .as_deref()
                    .filter(|v| !v.is_empty())
                    .unwrap_or("—")
            ),
            "Save transaction".to_owned(),
        ];
        if interactive {
            let choice = console.menu(&title, &fields, &mut selected)?;
            if choice == fields.len() {
                return Ok(false);
            }
        }
        let edit = (|| -> Flow<bool> {
            match selected {
                0 => {
                    let mut choice = kind.unwrap_or_default();
                    let index = console.menu("Transaction type", &TYPES, &mut choice)?;
                    if index == TYPES.len() {
                        return Err(FlowError::Cancel);
                    }
                    if kind.is_some() && kind != Some(index) {
                        draft.category_name = None;
                        draft.account_to = None;
                    }
                    kind = Some(index);
                }
                1 => {
                    if names.is_empty() {
                        console.line("Create an account before reviewing this transaction.")?;
                        if !interactive {
                            return Err(FlowError::Cancel);
                        }
                        return Ok(false);
                    }
                    draft.account_name =
                        Some(select_existing(console, "Account", &names, account)?);
                }
                2 => {
                    if targets.is_empty() {
                        console.line(if kind.is_none() {
                            "Select a transaction type first."
                        } else if transfer {
                            "Create a second account for this transfer."
                        } else {
                            "Create a category for this transaction type first."
                        })?;
                        if !interactive {
                            return Err(FlowError::Cancel);
                        }
                        return Ok(false);
                    }
                    let value = select_existing(console, target_label, &targets, destination)?;
                    if transfer {
                        draft.account_to = Some(value);
                    } else {
                        draft.category_name = Some(value);
                    }
                }
                3 => loop {
                    let value = input(console, "Amount", amount_text.as_deref())?;
                    if let Some(cents) =
                        parse_cents(&value).filter(|v| *v > 0 && *v <= 100_000_000_000_000)
                    {
                        amount = Some(cents);
                        break;
                    }
                    console.line("Enter a positive amount with at most two decimal places.")?;
                },
                4 => loop {
                    let label = "Date (YYYY-MM-DD)";
                    let value = if let Some(screen) = &mut console.screen {
                        screen.prompt_date(label, date)?
                    } else {
                        input(console, label, Some(&date.to_string()))?
                    };
                    if let Ok(parsed) = NaiveDate::parse_from_str(&value, "%Y-%m-%d")
                        && parsed.to_string() == value
                    {
                        date = parsed;
                        break;
                    }
                    console.line("Use YYYY-MM-DD.")?;
                },
                5 => {
                    draft.description = Some(input(
                        console,
                        "Description (optional)",
                        draft.description.as_deref(),
                    )?)
                }
                _ => {
                    if let Some(missing) = [
                        kind.is_none(),
                        account.is_none(),
                        destination.is_none(),
                        amount.is_none(),
                    ]
                    .iter()
                    .position(|missing| *missing)
                    {
                        selected = missing;
                        console.line("Complete the highlighted field before saving.")?;
                        if !interactive {
                            return Err(FlowError::Cancel);
                        }
                        return Ok(false);
                    }
                    if !interactive {
                        for field in &fields[..6] {
                            console.line(field)?;
                        }
                        console.select("Confirm this transaction?", &["Save transaction"])?;
                    }
                    draft.category_type = kind.map(|i| KINDS[i].to_owned());
                    draft.amount = amount.map(|cents| cents as f64 / 100.0);
                    draft.occurred_at = Some(date.to_string());
                    let transaction = store.confirm_recording(recording.id, &draft)?;
                    console.line(format_args!("Transaction recorded (#{transaction})."))?;
                    return Ok(true);
                }
            }
            if !interactive {
                selected += 1;
            }
            Ok(false)
        })();
        match edit {
            Ok(true) => return Ok(true),
            Ok(false) => {}
            Err(FlowError::Cancel) if interactive => {}
            Err(FlowError::Failure(error)) if interactive => {
                console.line(format_args!("Error: {error:#}"))?
            }
            Err(error) => return Err(error),
        }
    }
}

fn select_existing(
    console: &mut Console<impl BufRead, impl Write>,
    title: &str,
    choices: &[&str],
    suggestion: Option<&str>,
) -> Flow<String> {
    let mut selected = choices
        .iter()
        .position(|choice| Some(*choice) == suggestion.map(str::trim))
        .unwrap_or(0);
    let choice = console.menu(title, choices, &mut selected)?;
    choices
        .get(choice)
        .map(|name| (*name).to_owned())
        .ok_or(FlowError::Cancel)
}

fn input(
    console: &mut Console<impl BufRead, impl Write>,
    label: &str,
    initial: Option<&str>,
) -> Flow<String> {
    let initial = initial.unwrap_or_default();
    if let Some(screen) = &mut console.screen {
        return screen.prompt(label, initial);
    }
    if initial.is_empty() {
        return console.prompt(label);
    }
    let value = console.prompt(format_args!("{label} [{initial}]"))?;
    Ok(if value.is_empty() {
        initial.to_owned()
    } else {
        value
    })
}
