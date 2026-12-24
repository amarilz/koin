mod files;

use super::{Console, Flow, FlowError, format_cents, kind_label, parse_cents};
use crate::{
    audio_services::{ollama, whisper},
    startup::AudioProcesses,
};
use anyhow::Context;
use chrono::{DateTime, Local, NaiveDate};
use koin::{
    CategoryType, Store,
    voice::{Extraction, Recording},
};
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
    if prepare_recording(console, store, id)? {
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
                saved.push(id);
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
    for id in saved {
        if prepare_recording(console, store, id)? {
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
) -> Flow<bool> {
    activity(console, "Transcribing with Whisper…")?;
    if let Err(error) = whisper().and_then(|client| store.transcribe_recording(id, &client)) {
        console.line(format_args!(
            "Recording #{id} saved. Transcription pending: {error:#}"
        ))?;
        return Ok(false);
    }
    activity(console, "Extracting transaction with Ollama…")?;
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
    let empty = Extraction::default();
    let suggestion = recording.extraction.as_ref().unwrap_or(&empty);
    console.section("Review transaction");
    let mut selection = KINDS
        .iter()
        .position(|kind| Some(*kind) == suggestion.category_type.as_deref())
        .unwrap_or(0);
    let kind = console.menu(
        "Transaction type",
        &["Income", "Expense", "Transfer"],
        &mut selection,
    )?;
    let Some(kind) = KINDS.get(kind).copied() else {
        return Ok(false);
    };
    let accounts = store.accounts()?;
    let required_accounts = if kind == "TRANSFER" { 2 } else { 1 };
    if accounts.len() < required_accounts {
        console.line(if required_accounts == 2 {
            "Create at least two accounts before reviewing a transfer."
        } else {
            "Create an account before reviewing this transaction."
        })?;
        console.show_results()?;
        return Ok(false);
    }
    let names = accounts
        .iter()
        .map(|account| account.name.as_str())
        .collect::<Vec<_>>();
    let account = select_existing(
        console,
        "Account",
        &names,
        suggestion.account_name.as_deref(),
    )?;
    let (account_to, category) = if kind == "TRANSFER" {
        let destinations = names
            .into_iter()
            .filter(|name| *name != account)
            .collect::<Vec<_>>();
        let destination = select_existing(
            console,
            "Destination account",
            &destinations,
            suggestion.account_to.as_deref(),
        )?;
        (Some(destination), None)
    } else {
        let category_type = if kind == "INCOME" {
            CategoryType::Income
        } else {
            CategoryType::Expense
        };
        let categories = store.categories()?;
        let names = categories
            .iter()
            .filter(|category| category.kind == category_type)
            .map(|category| category.name.as_str())
            .collect::<Vec<_>>();
        if names.is_empty() {
            console.line(format_args!(
                "Create a category of type {} before reviewing this transaction.",
                kind_label(category_type)
            ))?;
            console.show_results()?;
            return Ok(false);
        }
        let category = select_existing(
            console,
            "Category",
            &names,
            suggestion.category_name.as_deref(),
        )?;
        (None, Some(category))
    };
    let proposed_amount = suggestion
        .amount
        .filter(|amount| *amount > 0.0 && *amount <= 1e12)
        .map(|amount| format_cents((amount * 100.0).round() as i64));
    let amount = loop {
        let value = input(console, "Amount", proposed_amount.as_deref())?;
        if let Some(amount) =
            parse_cents(&value).filter(|amount| *amount > 0 && *amount <= 100_000_000_000_000)
        {
            break amount;
        }
        console.line("Enter a positive amount with at most two decimal places.")?;
    };
    let initial_date = suggestion
        .occurred_at
        .as_deref()
        .and_then(|date| NaiveDate::parse_from_str(date, "%Y-%m-%d").ok())
        .unwrap_or_else(|| Local::now().date_naive());
    let initial_date_text = initial_date.to_string();
    let date = loop {
        let label = "Date (YYYY-MM-DD)";
        let value = if let Some(screen) = &mut console.screen {
            screen.prompt_date(label, initial_date)?
        } else {
            input(console, label, Some(&initial_date_text))?
        };
        if NaiveDate::parse_from_str(&value, "%Y-%m-%d").is_ok_and(|date| date.to_string() == value)
        {
            break value;
        }
        console.line("Use YYYY-MM-DD.")?;
    };
    let description = input(
        console,
        "Description (optional)",
        suggestion.description.as_deref(),
    )?;
    console.line(format_args!(
        "{date}   {account}   {}",
        format_cents(amount)
    ))?;
    if let Some(target) = account_to.as_ref().or(category.as_ref()) {
        console.line(target)?;
    }
    console.select("Confirm this transaction?", &["Save transaction"])?;
    let transaction = store.confirm_recording(
        recording.id,
        &Extraction {
            account_name: Some(account),
            account_to,
            category_type: Some(kind.to_owned()),
            category_name: category,
            amount: Some(amount as f64 / 100.0),
            occurred_at: Some(date),
            description: Some(description),
        },
    )?;
    console.line(format_args!("Transaction recorded (#{transaction})."))?;
    Ok(true)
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
