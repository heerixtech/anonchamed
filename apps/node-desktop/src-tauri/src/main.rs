#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

use anyhow::{Context, Result};
use resource_node::managed::{self, Session, Settings, Snapshot};
use serde::Serialize;
use std::{
    fs::{self, File, OpenOptions},
    io::{ErrorKind, Write},
    path::PathBuf,
};
use tauri::{
    ipc::{InvokeBody, Request},
    Manager, RunEvent, State,
};
use tokio::sync::Mutex;

type Reply<T> = std::result::Result<T, String>;

#[derive(Clone, Serialize)]
#[serde(rename_all = "camelCase")]
struct Dashboard {
    settings: Settings,
    phase: &'static str,
    snapshot: Option<Snapshot>,
    error: Option<String>,
    data_directory: String,
}

struct Controller {
    config_path: PathBuf,
    data_directory: PathBuf,
    config: Settings,
    session: Option<Session>,
    offline: Option<Snapshot>,
    observed: bool,
    error: Option<String>,
    exiting: bool,
    _lock: File,
}

impl Controller {
    fn load(root: PathBuf) -> Result<Self> {
        fs::create_dir_all(&root)?;
        let lock = OpenOptions::new()
            .create(true)
            .truncate(false)
            .read(true)
            .write(true)
            .open(root.join("desktop.lock"))?;
        lock.try_lock()
            .context("The desktop operator console already owns this directory")?;
        let config_path = root.join("node-settings.json");
        let (config, error) = match resource_node::store::read_bounded(&config_path, 32 * 1024) {
            Ok(bytes) => match serde_json::from_slice::<Settings>(&bytes) {
                Ok(settings) => (settings, None),
                Err(error) => (
                    Settings::default(),
                    Some(format!("Cannot read saved settings: {error}")),
                ),
            },
            Err(error) if error.kind() == ErrorKind::NotFound => (Settings::default(), None),
            Err(error) => (
                Settings::default(),
                Some(format!("Cannot read saved settings: {error}")),
            ),
        };
        Ok(Self {
            config_path,
            data_directory: root.join("resources"),
            config,
            session: None,
            offline: None,
            observed: false,
            error,
            exiting: false,
            _lock: lock,
        })
    }

    fn dashboard(&self) -> Dashboard {
        let active = self.session.as_ref().map(Session::snapshot);
        let phase = match &active {
            Some(snapshot) if snapshot.listen.is_some() => "running",
            Some(_) => "starting",
            None => "stopped",
        };
        Dashboard {
            settings: self.config.clone(),
            phase,
            snapshot: active.or_else(|| self.offline.clone()),
            error: self.error.clone(),
            data_directory: self.data_directory.display().to_string(),
        }
    }

    async fn stop(&mut self) {
        if let Some(session) = self.session.take() {
            match session.stop().await {
                Ok(snapshot) => self.offline = Some(snapshot),
                Err(error) => {
                    self.error = Some(format!("{error:#}"));
                    self.observed = false;
                }
            }
        }
    }

    fn require_stopped(&self) -> Reply<()> {
        if self.exiting {
            return Err("The application is closing.".to_owned());
        }
        if self.session.is_some() {
            return Err("Stop the resource node first.".to_owned());
        }
        Ok(())
    }
}

#[tauri::command]
async fn dashboard(state: State<'_, Mutex<Controller>>) -> Reply<Dashboard> {
    let mut state = state.lock().await;
    if state.session.as_ref().is_some_and(Session::finished) {
        state.stop().await;
    }
    if state.session.is_none() && !state.observed && !state.exiting {
        state.observed = true;
        match managed::inspect(state.data_directory.clone(), state.config.clone()).await {
            Ok(snapshot) => state.offline = Some(snapshot),
            Err(error) => {
                state.offline = None;
                state.error = Some(format!("{error:#}"));
            }
        }
    }
    Ok(state.dashboard())
}

#[tauri::command]
async fn save_settings(
    state: State<'_, Mutex<Controller>>,
    settings: Settings,
) -> Reply<Dashboard> {
    let mut state = state.lock().await;
    state.require_stopped()?;
    settings.validate().map_err(display_error)?;
    let snapshot = managed::inspect(state.data_directory.clone(), settings.clone())
        .await
        .map_err(display_error)?;
    let mut file = tempfile::NamedTempFile::new_in(
        state.config_path.parent().expect("settings have a parent"),
    )
    .map_err(display_error)?;
    serde_json::to_writer_pretty(&mut file, &settings).map_err(display_error)?;
    file.flush().map_err(display_error)?;
    file.as_file().sync_all().map_err(display_error)?;
    file.persist(&state.config_path).map_err(display_error)?;
    state.config = settings;
    state.offline = Some(snapshot);
    state.observed = true;
    state.error = None;
    Ok(state.dashboard())
}

#[tauri::command]
async fn start_node(state: State<'_, Mutex<Controller>>) -> Reply<Dashboard> {
    let mut state = state.lock().await;
    state.require_stopped()?;
    let session = Session::start(state.data_directory.clone(), state.config.clone())
        .await
        .map_err(display_error)?;
    state.session = Some(session);
    state.error = None;
    Ok(state.dashboard())
}

#[tauri::command]
async fn stop_node(state: State<'_, Mutex<Controller>>) -> Reply<Dashboard> {
    let mut state = state.lock().await;
    state.stop().await;
    Ok(state.dashboard())
}

#[tauri::command]
async fn import_object(
    state: State<'_, Mutex<Controller>>,
    request: Request<'_>,
) -> Reply<(String, Dashboard)> {
    let InvokeBody::Raw(bytes) = request.body() else {
        return Err("Expected binary file data.".to_owned());
    };
    if bytes.is_empty() || bytes.len() > 1024 * 1024 {
        return Err("Choose a nonempty file of at most 1 MiB.".to_owned());
    }
    let mut state = state.lock().await;
    state.require_stopped()?;
    let (digest, snapshot) = managed::import(
        state.data_directory.clone(),
        state.config.clone(),
        bytes.clone(),
    )
    .await
    .map_err(display_error)?;
    state.offline = Some(snapshot);
    state.observed = true;
    state.error = None;
    Ok((digest, state.dashboard()))
}

fn display_error(error: impl std::fmt::Display) -> String {
    format!("{error:#}")
}

fn main() {
    let app = tauri::Builder::default()
        .setup(|app| {
            let root = app.path().app_local_data_dir()?;
            app.manage(Mutex::new(Controller::load(root)?));
            Ok(())
        })
        .invoke_handler(tauri::generate_handler![
            dashboard,
            save_settings,
            start_node,
            stop_node,
            import_object
        ])
        .build(tauri::generate_context!())
        .expect("desktop application setup failed");
    app.run(|app, event| {
        if let RunEvent::ExitRequested {
            code: None, api, ..
        } = event
        {
            api.prevent_exit();
            let app = app.clone();
            tauri::async_runtime::spawn(async move {
                let state = app.state::<Mutex<Controller>>();
                let mut control = state.lock().await;
                if control.exiting {
                    return;
                }
                control.exiting = true;
                control.stop().await;
                drop(control);
                app.exit(0);
            });
        }
    });
}
