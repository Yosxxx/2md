mod claude;
mod dirs;
mod files;
mod helper;
mod settings;

use std::path::{Path, PathBuf};

use tauri::{AppHandle, Manager, State};
use tauri_plugin_dialog::DialogExt;

use claude::Target;
use helper::Cancel;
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

#[tauri::command]
async fn choose_file(app: AppHandle) -> Option<String> {
    let file = app.dialog().file().blocking_pick_file()?;
    Some(file.into_path().ok()?.to_string_lossy().into_owned())
}

#[tauri::command]
async fn convert_file(
    app: AppHandle,
    cancel: State<'_, Cancel>,
    path: String,
) -> Result<Option<String>, String> {
    helper::convert(&helper::path(&app)?, &path, &cancel).await
}

#[tauri::command]
fn cancel_convert(cancel: State<'_, Cancel>) {
    cancel.0.notify_waiters();
}

/// Returns false when the user closes the dialog without saving.
#[tauri::command]
async fn save_markdown(app: AppHandle, source: String, text: String) -> Result<bool, String> {
    let stem = Path::new(&source).file_stem().unwrap_or_default().to_string_lossy();
    let chosen = app
        .dialog()
        .file()
        .set_file_name(format!("{stem}.md"))
        .add_filter("Markdown", &["md"])
        .blocking_save_file();
    let Some(file) = chosen else {
        return Ok(false);
    };
    let path = file.into_path().map_err(|err| err.to_string())?;
    std::fs::write(&path, text).map_err(|err| format!("Could not save the file: {err}"))?;
    Ok(true)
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
async fn claude_targets(app: AppHandle) -> Result<Vec<Target>, String> {
    let helper = helper::path(&app)?;
    blocking(move || Ok(claude::targets(&helper))).await
}

#[tauri::command]
async fn connect_claude(app: AppHandle, id: String) -> Result<Vec<Target>, String> {
    let helper = helper::path(&app)?;
    blocking(move || {
        claude::connect(&id, &helper, &settings_file()?)?;
        Ok(claude::targets(&helper))
    })
    .await
}

#[tauri::command]
async fn disconnect_claude(app: AppHandle, id: String) -> Result<Vec<Target>, String> {
    let helper = helper::path(&app)?;
    blocking(move || {
        claude::disconnect(&id)?;
        Ok(claude::targets(&helper))
    })
    .await
}

pub fn disconnect_all() {
    claude::disconnect_all();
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
        .invoke_handler(tauri::generate_handler![
            choose_file,
            convert_file,
            cancel_convert,
            save_markdown,
            get_settings,
            add_folder,
            remove_folder,
            claude_targets,
            connect_claude,
            disconnect_claude,
        ])
        .run(tauri::generate_context!())
        .expect("could not start the app");
}
