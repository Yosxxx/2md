mod ai_apps;
mod dirs;
mod files;
mod helper;
mod results;
mod settings;
mod wallpaper;

use std::path::PathBuf;

use serde::Serialize;
use tauri::ipc::Channel;
use tauri::{AppHandle, Manager, State};
use tauri_plugin_dialog::DialogExt;

use ai_apps::{AiApp, Server};
use helper::{Cancel, Event};
use results::{Document, Results};
use settings::Settings;

fn settings_file() -> Result<PathBuf, String> {
    dirs::settings_file().ok_or_else(|| "Could not find your user folder.".into())
}

/// Run file and process work off the main thread, so the window never freezes.
async fn blocking<T: Send + 'static>(
    work: impl FnOnce() -> Result<T, String> + Send + 'static,
) -> Result<T, String> {
    tauri::async_runtime::spawn_blocking(work)
        .await
        .map_err(|err| err.to_string())?
}

/// Enough text for the small picture of a page on each file.
const PREVIEW_LENGTH: usize = 700;

/// Progress of a batch, as the window sees it.
#[derive(Clone, Serialize)]
#[serde(rename_all = "camelCase", tag = "type")]
enum Progress {
    Found { files: Vec<FoundFile> },
    Started { id: u32 },
    Reading { id: u32, percent: u8 },
    Done { id: u32, preview: String },
    Failed { id: u32, message: String },
}

#[derive(Clone, Serialize)]
struct FoundFile {
    id: u32,
    path: String,
}

#[tauri::command]
async fn choose_files(app: AppHandle) -> Vec<String> {
    app.dialog()
        .file()
        .blocking_pick_files()
        .into_iter()
        .flatten()
        .filter_map(|file| file.into_path().ok())
        .map(|path| path.to_string_lossy().into_owned())
        .collect()
}

/// Returns false when the user cancelled.
#[tauri::command]
async fn convert_files(
    cancel: State<'_, Cancel>,
    results: State<'_, Results>,
    paths: Vec<String>,
    progress: Channel<Progress>,
) -> Result<bool, String> {
    let mut first = 0;
    let mut sources = Vec::new();
    let id = |first: u32, index: usize| first + index as u32;

    helper::convert(&helper::path()?, paths, &cancel, |event| {
        let update = match event {
            Event::Found(files) => {
                first = results.reserve(files.len());
                sources = files;
                let files = sources.iter().enumerate();
                Progress::Found {
                    files: files
                        .map(|(index, path)| FoundFile { id: id(first, index), path: path.clone() })
                        .collect(),
                }
            }
            Event::Started(index) => Progress::Started { id: id(first, index) },
            Event::Reading(index, percent) => Progress::Reading { id: id(first, index), percent },
            Event::Done(index, text) => {
                let preview = text.chars().take(PREVIEW_LENGTH).collect();
                let source = sources[index].clone();
                results.put(id(first, index), Document { source, text });
                Progress::Done { id: id(first, index), preview }
            }
            Event::Failed(index, message) => Progress::Failed { id: id(first, index), message },
        };
        // Sending only fails when the window is closing.
        let _ = progress.send(update);
    })
    .await
}

#[tauri::command]
fn cancel_convert(cancel: State<'_, Cancel>) {
    cancel.0.notify_waiters();
}

#[tauri::command]
async fn get_text(results: State<'_, Results>, id: u32) -> Result<String, String> {
    results.with(id, |document| document.text.clone())
}

#[tauri::command]
fn discard_results(results: State<'_, Results>, ids: Vec<u32>) {
    results.discard(&ids);
}

/// Returns false when the user closes the dialog without saving.
#[tauri::command]
async fn save_one(app: AppHandle, results: State<'_, Results>, id: u32) -> Result<bool, String> {
    let name = results.with(id, |document| results::markdown_name(&document.source))?;
    let chosen = app
        .dialog()
        .file()
        .set_file_name(name)
        .add_filter("Markdown", &["md"])
        .blocking_save_file();
    let Some(file) = chosen else {
        return Ok(false);
    };
    let path = file.into_path().map_err(|err| err.to_string())?;
    results
        .with(id, |document| std::fs::write(&path, &document.text))?
        .map_err(|err| format!("Could not save the file: {err}"))?;
    Ok(true)
}

/// Returns the folder, or nothing when the user closes the dialog.
#[tauri::command]
async fn save_all(
    app: AppHandle,
    results: State<'_, Results>,
    ids: Vec<u32>,
) -> Result<Option<String>, String> {
    let Some(folder) = app.dialog().file().blocking_pick_folder() else {
        return Ok(None);
    };
    let folder = folder.into_path().map_err(|err| err.to_string())?;
    for id in ids {
        results.with(id, |document| {
            results::save_new(&folder, &document.source, &document.text)
        })??;
    }
    Ok(Some(folder.to_string_lossy().into_owned()))
}

#[tauri::command]
async fn get_settings() -> Result<Settings, String> {
    blocking(|| settings::load(&settings_file()?)).await
}

#[tauri::command]
async fn add_folder(app: AppHandle) -> Result<Settings, String> {
    let path = settings_file()?;
    match app.dialog().file().blocking_pick_folder() {
        Some(folder) => {
            let folder = folder.into_path().map_err(|err| err.to_string())?;
            settings::add_folder(&path, &folder.to_string_lossy())
        }
        None => settings::load(&path),
    }
}

#[tauri::command]
async fn remove_folder(folder: String) -> Result<Settings, String> {
    blocking(move || settings::remove_folder(&settings_file()?, &folder)).await
}

#[tauri::command]
async fn reset_settings() -> Result<Settings, String> {
    blocking(|| settings::reset(&settings_file()?)).await
}

fn server() -> Result<Server, String> {
    Ok(Server { helper: helper::path()?, settings: settings_file()? })
}

#[tauri::command]
async fn ai_apps() -> Result<Vec<AiApp>, String> {
    blocking(|| Ok(ai_apps::list(&server()?))).await
}

#[tauri::command]
async fn connect_app(id: String) -> Result<Vec<AiApp>, String> {
    blocking(move || {
        let server = server()?;
        ai_apps::connect(&id, &server)?;
        Ok(ai_apps::list(&server))
    })
    .await
}

#[tauri::command]
async fn disconnect_app(id: String) -> Result<Vec<AiApp>, String> {
    blocking(move || {
        ai_apps::disconnect(&id)?;
        Ok(ai_apps::list(&server()?))
    })
    .await
}

#[tauri::command]
fn manual_setup() -> Result<String, String> {
    Ok(server()?.manual_setup())
}

/// Changes when the picture on the desktop does. `None` when there is no picture.
#[tauri::command]
async fn wallpaper_version() -> Result<Option<u64>, String> {
    blocking(|| Ok(wallpaper::version())).await
}

#[tauri::command]
async fn wallpaper() -> Result<tauri::ipc::Response, String> {
    let picture = blocking(|| wallpaper::read().ok_or_else(|| "There is no picture.".into())).await?;
    Ok(tauri::ipc::Response::new(picture))
}

/// For the installer: these run without opening a window.
pub fn run_setup_step(args: &[String]) -> bool {
    let has = |name: &str| args.iter().any(|arg| arg == name);
    if has("--disconnect-all") {
        ai_apps::disconnect_all(has("--forget"));
    } else if has("--reconnect") {
        if let Ok(server) = server() {
            ai_apps::reconnect(&server);
        }
    } else {
        return false;
    }
    true
}

pub fn run() {
    let mut builder = tauri::Builder::default();
    // Two windows could overwrite each other's settings. Test copies have their own.
    if dirs::test_home().is_none() {
        builder = builder.plugin(tauri_plugin_single_instance::init(|app, _args, _cwd| {
            if let Some(window) = app.get_webview_window("main") {
                let _ = window.unminimize();
                let _ = window.set_focus();
            }
        }));
    }
    builder
        .plugin(tauri_plugin_dialog::init())
        .manage(Cancel::default())
        .manage(Results::default())
        .invoke_handler(tauri::generate_handler![
            choose_files,
            convert_files,
            cancel_convert,
            get_text,
            discard_results,
            save_one,
            save_all,
            get_settings,
            add_folder,
            remove_folder,
            reset_settings,
            ai_apps,
            connect_app,
            disconnect_app,
            manual_setup,
            wallpaper_version,
            wallpaper,
        ])
        .run(tauri::generate_context!())
        .expect("could not start the app");
}
