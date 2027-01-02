mod amount;
mod audio_services;
mod microphone;
mod settings;
mod startup;

use anyhow::{Context, Result, ensure};
use chrono::{Local, NaiveDate};
use koin::{
    CategoryType, HistoryCategory, HistoryFilter, Movement, Store, Transfer, voice::Extraction,
};
use serde::Deserialize;
use serde_json::{Value, json};
use std::{
    fs,
    path::{Path, PathBuf},
    sync::{Mutex, mpsc},
    thread,
};
use tauri::{Manager, RunEvent, State};

type Recorder = (mpsc::Sender<()>, thread::JoinHandle<Result<(Vec<u8>, i64)>>);

#[derive(Default)]
struct Desktop {
    store: Option<Store>,
    path: PathBuf,
    services: startup::AudioProcesses,
    recorder: Option<Recorder>,
}

#[derive(Deserialize)]
#[serde(tag = "action", rename_all = "snake_case")]
enum Request {
    Restore,
    Open {
        create: bool,
    },
    Account {
        name: String,
        currency: String,
        amount: String,
    },
    Reconcile {
        id: i64,
        amount: String,
    },
    Category {
        name: String,
        kind: CategoryType,
    },
    Movement {
        account: String,
        to: String,
        category: String,
        kind: CategoryType,
        date: NaiveDate,
        amount: String,
        description: String,
    },
    History {
        account: Option<i64>,
        category: Option<i64>,
        from: Option<NaiveDate>,
        through: Option<NaiveDate>,
    },
    Report,
    Import,
    Record,
    Stop,
    Process,
    StartOllama,
    Logs,
    Discard {
        id: i64,
    },
    Confirm {
        id: i64,
        review: Extraction,
    },
}

fn cents(value: &str) -> Result<i64> {
    amount::parse_cents(value.trim()).context("Enter an amount with at most two decimal places")
}

impl Desktop {
    fn open(&mut self, path: PathBuf, create: bool, remember: bool) -> Result<()> {
        ensure!(self.recorder.is_none(), "Stop recording first");
        let store = if create {
            Store::create_new(&path)?
        } else {
            Store::open_existing(&path)?
        };
        if remember {
            settings::save_database_path(&settings::settings_path()?, &path)?;
        }
        self.store = Some(store);
        self.path = path;
        Ok(())
    }

    fn execute(&mut self, request: Request) -> Result<Value> {
        let first_open = self.store.is_none();
        match request {
            Request::Restore => {
                let path = settings::settings_path()?;
                if !path.try_exists()? {
                    return Ok(Value::Null);
                }
                let saved: PathBuf = serde_json::from_slice(&fs::read(path)?)?;
                ensure!(saved.is_absolute(), "Invalid saved database path");
                self.open(saved, false, false)?;
            }
            Request::Open { create } => {
                let dialog =
                    rfd::FileDialog::new().add_filter("SQLite", &["sqlite", "sqlite3", "db"]);
                let path = if create {
                    dialog.set_file_name("koin.sqlite").save_file()
                } else {
                    dialog.pick_file()
                };
                let Some(path) = path else {
                    return Ok(Value::Null);
                };
                self.open(path, create, true)?;
            }
            _ => {}
        }
        let store = self.store.as_mut().context("Open a database first")?;
        let (mut notice, offer_ollama) = if first_open {
            self.services.initialize()
        } else {
            (String::new(), false)
        };
        match request {
            Request::Restore | Request::Open { .. } => {}
            Request::Account {
                name,
                currency,
                amount,
            } => {
                store.create_account(name.trim(), currency.trim(), cents(&amount)?)?;
            }
            Request::Reconcile { id, amount } => {
                store.reconcile_account_balance(id, cents(&amount)?)?
            }
            Request::Category { name, kind } => {
                store.create_category(name.trim(), kind)?;
            }
            Request::Movement {
                account,
                to,
                category,
                kind,
                date,
                amount,
                description,
            } => {
                let amount = cents(&amount)?;
                ensure!(amount > 0, "Enter a positive amount");
                let description = Some(description.trim()).filter(|s| !s.is_empty());
                if kind == CategoryType::Transfer {
                    store.transfer(Transfer {
                        from: &account,
                        to: &to,
                        date,
                        amount,
                        description,
                    })?;
                } else {
                    store.add_movement(Movement {
                        account: &account,
                        category: &category,
                        kind,
                        date,
                        amount: if kind == CategoryType::Expense {
                            -amount
                        } else {
                            amount
                        },
                        description,
                    })?;
                }
            }
            Request::History {
                account,
                category,
                from,
                through,
            } => {
                let category = category.map(|id| {
                    if id == 0 {
                        HistoryCategory::Transfers
                    } else {
                        HistoryCategory::Category(id)
                    }
                });
                return Ok(json!(store.history(HistoryFilter {
                    account_id: account,
                    category,
                    from,
                    through
                })?));
            }
            Request::Report => return Ok(json!(store.monthly_report(Local::now().date_naive())?)),
            Request::Import => {
                let paths = rfd::FileDialog::new()
                    .add_filter(
                        "Audio",
                        &[
                            "wav", "mp3", "m4a", "mp4", "aac", "flac", "ogg", "opus", "webm",
                        ],
                    )
                    .pick_files();
                for path in paths.unwrap_or_default() {
                    if let Err(error) = koin::import_audio(store, &path) {
                        notice.push_str(&format!("{}: {error:#}\n", path.display()));
                    }
                }
            }
            Request::Record => {
                ensure!(self.recorder.is_none(), "Already recording");
                let (stop, rx) = mpsc::channel();
                let (ready, started) = mpsc::channel();
                let worker = thread::spawn(move || {
                    let mic = microphone::Microphone::start()?;
                    ready.send(())?;
                    while let Err(mpsc::RecvTimeoutError::Timeout) =
                        rx.recv_timeout(std::time::Duration::from_millis(100))
                    {
                        if mic.is_full()? {
                            break;
                        }
                    }
                    mic.finish()
                });
                if started.recv().is_err() {
                    worker
                        .join()
                        .map_err(|_| anyhow::anyhow!("Microphone failed"))??;
                } else {
                    self.recorder = Some((stop, worker));
                }
            }
            Request::Stop => {
                let (stop, worker) = self.recorder.take().context("No active recording")?;
                drop(stop);
                let (data, duration) = worker
                    .join()
                    .map_err(|_| anyhow::anyhow!("Microphone failed"))??;
                store.add_recording(&data, "audio/wav", duration)?;
            }
            Request::StartOllama => {
                self.services.start()?;
                notice = "Ollama ready".into();
            }
            Request::Logs => return Ok(json!(self.services.logs.snapshot())),
            Request::Process => {
                for failure in
                    store.process_pending(&koin::voice::TinyAsr, &audio_services::ollama()?)?
                {
                    notice.push_str(&format!("#{}: {:#}\n", failure.recording_id, failure.error));
                }
            }
            Request::Discard { id } => store.discard_recording(id)?,
            Request::Confirm { id, review } => {
                store.confirm_recording(id, &review)?;
            }
        }
        let categories: Vec<_> = store
            .categories()?
            .into_iter()
            .map(|c| json!({"id": c.id, "name": c.name, "type": c.kind}))
            .collect();
        Ok(json!({
            "path": self.path,
            "accounts": store.accounts()?,
            "categories": categories,
            "entries": store.recent_entries(30)?,
            "recordings": store.reviewable_recordings()?,
            "awaitingTranscription": store.awaiting_transcription()?,
            "recording": self.recorder.is_some(),
            "notice": notice,
            "offerOllama": offer_ollama,
            "today": Local::now().date_naive()
        }))
    }
}

#[tauri::command]
async fn execute(state: State<'_, Mutex<Desktop>>, request: Request) -> Result<Value, String> {
    state
        .lock()
        .map_err(|e| e.to_string())?
        .execute(request)
        .map_err(|e| format!("{e:#}"))
}

#[tauri::command]
async fn audio(state: State<'_, Mutex<Desktop>>, id: i64) -> Result<tauri::ipc::Response, String> {
    let state = state.lock().map_err(|e| e.to_string())?;
    let (bytes, _) = state
        .store
        .as_ref()
        .ok_or("No database")?
        .review_audio(id)
        .map_err(|e| e.to_string())?;
    Ok(tauri::ipc::Response::new(bytes))
}

fn main() {
    tauri::Builder::default()
        .manage(Mutex::new(Desktop::default()))
        .invoke_handler(tauri::generate_handler![execute, audio])
        .build(tauri::generate_context!())
        .expect("Failed to start Koin")
        .run(|app, event| {
            if matches!(event, RunEvent::Exit) {
                let state = app.state::<Mutex<Desktop>>();
                let mut desktop = state.lock().unwrap_or_else(|error| error.into_inner());
                drop(std::mem::take(&mut desktop.services));
            }
        });
}
