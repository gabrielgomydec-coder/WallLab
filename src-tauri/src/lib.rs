use std::{ fs, path::PathBuf, os::windows::ffi::OsStrExt };
use serde::{Deserialize, Serialize};
use tauri::{AppHandle, Manager, WebviewUrl, WebviewWindowBuilder, WindowEvent};
use tauri::menu::{Menu, MenuItem};
use tauri::tray::TrayIconBuilder;
use tauri_plugin_autostart::{MacosLauncher, ManagerExt};
use windows_sys::Win32::UI::WindowsAndMessaging::{
    SystemParametersInfoW,
    SPI_SETDESKWALLPAPER,
    SPIF_UPDATEINIFILE,
    SPIF_SENDCHANGE,
};

#[repr(C)]
struct WindowRect {
    left: i32,
    top: i32,
    right: i32,
    bottom: i32,
}

#[link(name = "user32")]
unsafe extern "system" {
    fn FindWindowW(class_name: *const u16, window_name: *const u16) -> isize;
    fn FindWindowExW(parent: isize, child_after: isize, class_name: *const u16, window_name: *const u16) -> isize;
    fn SendMessageTimeoutW(hwnd: isize, msg: u32, wparam: usize, lparam: isize, flags: u32, timeout: u32, result: *mut usize) -> isize;
    fn EnumWindows(callback: Option<unsafe extern "system" fn(isize, isize) -> i32>, parameter: isize) -> i32;
    fn SetParent(child: isize, new_parent: isize) -> isize;
    fn GetWindowLongPtrW(hwnd: isize, index: i32) -> isize;
    fn SetWindowLongPtrW(hwnd: isize, index: i32, value: isize) -> isize;
    fn SetLayeredWindowAttributes(hwnd: isize, color_key: u32, alpha: u8, flags: u32) -> i32;
    fn SetWindowPos(hwnd: isize, insert_after: isize, x: i32, y: i32, width: i32, height: i32, flags: u32) -> i32;
    fn GetSystemMetrics(index: i32) -> i32;
    fn GetForegroundWindow() -> isize;
    fn GetClassNameW(hwnd: isize, class_name: *mut u16, max_count: i32) -> i32;
    fn GetWindowRect(hwnd: isize, rect: *mut WindowRect) -> i32;
    fn ShowWindow(hwnd: isize, command: i32) -> i32;
}

const GWL_STYLE: i32 = -16;
const GWL_EXSTYLE: i32 = -20;
const WS_CHILD: isize = 0x4000_0000;
const WS_VISIBLE: isize = 0x1000_0000;
const WS_EX_LAYERED: isize = 0x0008_0000;
const LWA_ALPHA: u32 = 0x0000_0002;
const SWP_NOZORDER: u32 = 0x0004;
const SWP_NOACTIVATE: u32 = 0x0010;
const SWP_FRAMECHANGED: u32 = 0x0020;
const SWP_SHOWWINDOW: u32 = 0x0040;
const SW_HIDE: i32 = 0;
const SW_SHOWNA: i32 = 8;
const WS_CAPTION: isize = 0x00C0_0000;
const WS_THICKFRAME: isize = 0x0004_0000;

unsafe extern "system" fn find_desktop_worker(top: isize, parameter: isize) -> i32 {
    let shell_class: Vec<u16> = "SHELLDLL_DefView".encode_utf16().chain(std::iter::once(0)).collect();
    let worker_class: Vec<u16> = "WorkerW".encode_utf16().chain(std::iter::once(0)).collect();
    let shell_view = unsafe { FindWindowExW(top, 0, shell_class.as_ptr(), std::ptr::null()) };
    if shell_view != 0 {
        let worker = unsafe { FindWindowExW(0, top, worker_class.as_ptr(), std::ptr::null()) };
        if worker != 0 { unsafe { *(parameter as *mut isize) = worker; } return 0; }
    }
    1
}

fn foreground_app_is_fullscreen() -> bool {
    let foreground = unsafe { GetForegroundWindow() };
    if foreground == 0 {
        return false;
    }

    // The Windows desktop itself fills the monitor and has no normal frame.
    // It must never be mistaken for a fullscreen application.
    let mut class_buffer = [0u16; 256];
    let class_length = unsafe {
        GetClassNameW(foreground, class_buffer.as_mut_ptr(), class_buffer.len() as i32)
    };
    if class_length > 0 {
        let class_name = String::from_utf16_lossy(&class_buffer[..class_length as usize]);
        if matches!(
            class_name.as_str(),
            "Progman" | "WorkerW" | "Shell_TrayWnd" | "Shell_SecondaryTrayWnd"
        ) {
            return false;
        }
    }

    let mut rect = WindowRect { left: 0, top: 0, right: 0, bottom: 0 };
    if unsafe { GetWindowRect(foreground, &mut rect) } == 0 {
        return false;
    }

    let screen_width = unsafe { GetSystemMetrics(0) };
    let screen_height = unsafe { GetSystemMetrics(1) };
    if screen_width <= 0 || screen_height <= 0 {
        return false;
    }

    let fills_primary_monitor =
        rect.left <= 1 &&
        rect.top <= 1 &&
        rect.right >= screen_width - 1 &&
        rect.bottom >= screen_height - 1;

    let style = unsafe { GetWindowLongPtrW(foreground, GWL_STYLE) };
    let has_normal_window_frame = (style & (WS_CAPTION | WS_THICKFRAME)) != 0;

    fills_primary_monitor && !has_normal_window_frame
}

fn monitor_fullscreen_wallpaper(app: AppHandle) {
    std::thread::spawn(move || {
        let mut hidden_for_fullscreen = false;
        let mut last_player_hwnd = 0isize;

        loop {
            std::thread::sleep(std::time::Duration::from_millis(500));

            let Some(player) = app.get_webview_window("wallpaper-player") else {
                hidden_for_fullscreen = false;
                last_player_hwnd = 0;
                continue;
            };

            let Ok(hwnd) = player.hwnd() else {
                continue;
            };
            let hwnd = hwnd.0 as isize;
            let fullscreen = foreground_app_is_fullscreen();

            if hwnd != last_player_hwnd || fullscreen != hidden_for_fullscreen {
                if fullscreen {
                    let _ = player.eval("document.querySelector('video')?.pause();");
                    unsafe { ShowWindow(hwnd, SW_HIDE); }
                } else {
                    unsafe { ShowWindow(hwnd, SW_SHOWNA); }
                    let _ = player.eval("document.querySelector('video')?.play();");
                }
                last_player_hwnd = hwnd;
                hidden_for_fullscreen = fullscreen;
            }
        }
    });
}

fn desktop_worker_window() -> Result<isize, String> {
    let class: Vec<u16> = "Progman".encode_utf16().chain(std::iter::once(0)).collect();
    let progman = unsafe { FindWindowW(class.as_ptr(), std::ptr::null()) };
    if progman == 0 { return Err("Windows desktop window (Progman) was not found.".into()); }
    let mut result = 0usize;
    unsafe { SendMessageTimeoutW(progman, 0x052C, 0xD, 1, 0, 1000, &mut result); }
    let mut worker = 0isize;
    unsafe { EnumWindows(Some(find_desktop_worker), (&mut worker as *mut isize) as isize); }
    if worker == 0 {
        let worker_class: Vec<u16> = "WorkerW".encode_utf16().chain(std::iter::once(0)).collect();
        worker = unsafe { FindWindowExW(progman, 0, worker_class.as_ptr(), std::ptr::null()) };
    }
    if worker == 0 { return Err("Windows did not expose a compatible WorkerW desktop layer. Your existing desktop background was left unchanged.".into()); }
    Ok(worker)
}

fn encode_query_value(value: &str) -> String {
    let mut output = String::new();
    for byte in value.bytes() {
        if byte.is_ascii_alphanumeric() || b"-_.~".contains(&byte) { output.push(byte as char); }
        else { output.push_str(&format!("%{byte:02X}")); }
    }
    output
}

#[derive(Debug, Clone, Serialize, Deserialize)]
struct Wallpaper {
    name: String,
    category: String,
    style: String,
    path: Option<String>,
    favorite: bool,
}

fn active_wallpaper_file(app: &AppHandle) -> Result<PathBuf, String> {
    let directory = app.path().app_data_dir().map_err(|error| error.to_string())?;
    fs::create_dir_all(&directory).map_err(|error| error.to_string())?;
    Ok(directory.join("active_wallpaper.txt"))
}

fn save_active_wallpaper_file(app: &AppHandle, path: Option<String>) -> Result<(), String> {
    let file = active_wallpaper_file(app)?;
    match path {
        Some(path) if !path.trim().is_empty() => {
            let temporary = file.with_extension("tmp");
            fs::write(&temporary, path).map_err(|error| error.to_string())?;
            fs::rename(&temporary, &file).map_err(|error| error.to_string())?;
        }
        _ => {
            if file.exists() {
                fs::remove_file(file).map_err(|error| error.to_string())?;
            }
        }
    }
    Ok(())
}

#[tauri::command]
fn load_active_wallpaper(app: AppHandle) -> Result<Option<String>, String> {
    let file = active_wallpaper_file(&app)?;
    if !file.exists() {
        return Ok(None);
    }
    let path = fs::read_to_string(file).map_err(|error| error.to_string())?;
    let path = path.trim().to_string();
    if path.is_empty() { Ok(None) } else { Ok(Some(path)) }
}

#[tauri::command]
fn save_active_wallpaper(app: AppHandle, path: Option<String>) -> Result<(), String> {
    save_active_wallpaper_file(&app, path)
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

#[tauri::command]
async fn start_animated_wallpaper(app: AppHandle, path: String) -> Result<(), String> {
    if !PathBuf::from(&path).is_file() { return Err("Animated wallpaper file not found.".into()); }
    if let Some(existing) = app.get_webview_window("wallpaper-player") { let _ = existing.close(); }
    let worker = desktop_worker_window()?;
    let page = format!("index.html?player=1&path={}", encode_query_value(&path));
    let player = WebviewWindowBuilder::new(&app, "wallpaper-player", WebviewUrl::App(page.into()))
        .title("WallLab Wallpaper").inner_size(1920.0, 1080.0).position(0.0, 0.0)
        .decorations(false).resizable(false).skip_taskbar(true).always_on_top(false)
        .shadow(false).visible(false).build()
        .map_err(|error| format!("Could not create wallpaper player: {error}"))?;
    let hwnd = player.hwnd().map_err(|error| error.to_string())?.0 as isize;
    unsafe {
        SetParent(hwnd, worker);
        SetWindowLongPtrW(hwnd, GWL_STYLE, WS_CHILD | WS_VISIBLE);
        let old_ex_style = GetWindowLongPtrW(hwnd, GWL_EXSTYLE);
        SetWindowLongPtrW(hwnd, GWL_EXSTYLE, old_ex_style | WS_EX_LAYERED);
        SetLayeredWindowAttributes(hwnd, 0, 255, LWA_ALPHA);
        let width = GetSystemMetrics(0).max(1);
        let height = GetSystemMetrics(1).max(1);
        if SetWindowPos(hwnd, 0, 0, 0, width, height, SWP_NOZORDER | SWP_NOACTIVATE | SWP_FRAMECHANGED | SWP_SHOWWINDOW) == 0 {
            let _ = player.close();
            return Err("Windows could not position the wallpaper behind desktop icons.".into());
        }
    }
    Ok(())
}

#[tauri::command]
fn stop_animated_wallpaper(app: AppHandle) -> Result<(), String> {
    if let Some(player) = app.get_webview_window("wallpaper-player") { player.close().map_err(|error| error.to_string())?; }
    Ok(())
}

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    tauri::Builder::default()
        .plugin(tauri_plugin_dialog::init())
        .plugin(tauri_plugin_opener::init())
        .plugin(tauri_plugin_autostart::init(
            MacosLauncher::LaunchAgent,
            Some(vec!["--tray"]),
        ))
        .setup(|app| {
            monitor_fullscreen_wallpaper(app.handle().clone());

            let open_item = MenuItem::with_id(app, "open", "Open WallLab", true, None::<&str>)?;
            let stop_item = MenuItem::with_id(app, "stop", "Stop wallpaper", true, None::<&str>)?;
            let exit_item = MenuItem::with_id(app, "exit", "Exit WallLab", true, None::<&str>)?;
            let menu = Menu::with_items(app, &[&open_item, &stop_item, &exit_item])?;

            let tray = TrayIconBuilder::new()
                .icon(app.default_window_icon().cloned().ok_or("Default app icon is missing")?)
                .tooltip("WallLab")
                .menu(&menu)
                .show_menu_on_left_click(false)
                .on_menu_event(|app, event| match event.id().as_ref() {
                    "open" => {
                        if let Some(window) = app.get_webview_window("main") {
                            let _ = window.show();
                            let _ = window.set_focus();
                        }
                    }
                    "stop" => {
                        if let Some(player) = app.get_webview_window("wallpaper-player") {
                            let _ = player.close();
                        }
                        let _ = save_active_wallpaper_file(app, None);
                    }
                    "exit" => app.exit(0),
                    _ => {}
                })
                .build(app)?;
            app.manage(tray);

            if let Some(window) = app.get_webview_window("main") {
                let window_for_event = window.clone();
                window.on_window_event(move |event| {
                    if let WindowEvent::CloseRequested { api, .. } = event {
                        api.prevent_close();
                        let _ = window_for_event.hide();
                    }
                });
            }

            // Register WallLab to launch with Windows, starting minimized to the tray.
            let _ = app.autolaunch().enable();

            // The --tray argument is supplied only to automatic startup.
            if std::env::args().any(|arg| arg == "--tray") {
                if let Some(window) = app.get_webview_window("main") {
                    let _ = window.hide();
                }
            }

            Ok(())
        })
        .invoke_handler(tauri::generate_handler![
            load_wallpapers,
            save_wallpapers,
            load_active_wallpaper,
            save_active_wallpaper,
            allow_wallpaper,
            set_wallpaper,
            start_animated_wallpaper,
            stop_animated_wallpaper
        ])
        .run(tauri::generate_context!())
        .expect("error while running tauri application");
}
