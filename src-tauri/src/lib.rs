
use std::{
    fs,
    path::PathBuf,
    os::windows::ffi::OsStrExt,
};

use serde::{Deserialize, Serialize};
use tauri::{AppHandle, Manager};
use windows_sys::Win32::UI::WindowsAndMessaging::{
    SystemParametersInfoW,
    SPI_SETDESKWALLPAPER,
    SPIF_UPDATEINIFILE,
    SPIF_SENDCHANGE,
};

#[derive(Debug, Clone, Serialize, Deserialize)]
struct Wallpaper {
    name: String,
    category: String,
    style: String,
    path: Option<String>,
    favorite: bool,
}

fn library_file(app: &AppHandle) -> Result<PathBuf, String> {
    let directory = app
        .path()
        .app_data_dir()
        .map_err(|error| error.to_string())?;

    fs::create_dir_all(&directory)
        .map_err(|error| error.to_string())?;

    Ok(directory.join("wallpapers.json"))
}

#[tauri::command]
fn load_wallpapers(app: AppHandle) -> Result<Vec<Wallpaper>, String> {
    let file = library_file(&app)?;

    if !file.exists() {
        return Ok(Vec::new());
    }

    let content = fs::read_to_string(file)
        .map_err(|error| error.to_string())?;

    serde_json::from_str(&content)
        .map_err(|error| error.to_string())
}

#[tauri::command]
fn save_wallpapers(
    app: AppHandle,
    wallpapers: Vec<Wallpaper>,
) -> Result<(), String> {
    let file = library_file(&app)?;
    let temporary = file.with_extension("tmp");

    let content = serde_json::to_string_pretty(&wallpapers)
        .map_err(|error| error.to_string())?;

    fs::write(&temporary, content)
        .map_err(|error| error.to_string())?;

    fs::rename(&temporary, &file)
        .map_err(|error| error.to_string())?;

    Ok(())
}

#[tauri::command]
fn allow_wallpaper(app: AppHandle, path: String) -> Result<(), String> {
    let file = PathBuf::from(&path);

    if !file.is_file() {
        return Err("Wallpaper file not found.".into());
    }

    app.asset_protocol_scope()
        .allow_file(file)
        .map_err(|error| error.to_string())
}

#[tauri::command]
fn set_wallpaper(path: String) -> Result<(), String> {
    let file = PathBuf::from(&path);

    if !file.is_file() {
        return Err("Wallpaper file not found.".into());
    }

    let mut wide_path: Vec<u16> = file
        .as_os_str()
        .encode_wide()
        .chain(std::iter::once(0))
        .collect();

    let result = unsafe {
        SystemParametersInfoW(
            SPI_SETDESKWALLPAPER,
            0,
            wide_path.as_mut_ptr().cast(),
            SPIF_UPDATEINIFILE | SPIF_SENDCHANGE,
        )
    };

    if result == 0 {
        return Err("Windows could not apply the wallpaper.".into());
    }

    Ok(())
}

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    tauri::Builder::default()
        .plugin(tauri_plugin_dialog::init())
        .plugin(tauri_plugin_opener::init())
        .invoke_handler(tauri::generate_handler![
            load_wallpapers,
            save_wallpapers,
            allow_wallpaper,
            set_wallpaper
        ])
        .run(tauri::generate_context!())
        .expect("error while running tauri application");
}
