//! The HeyMouse settings app: one window, drawn by the web view, that reads
//! from and writes to the HeyMouse service.

mod apps;
mod checks;
mod edit;
mod presets;
mod service;
mod settings;

use tauri::{async_runtime, Manager, State};
use zbus::Connection;

/// The session bus, opened once. `None` if there isn't one, in which case
/// the window shows the service as not running.
struct Bus(Option<Connection>);

#[tauri::command]
async fn snapshot(bus: State<'_, Bus>) -> Result<service::Snapshot, service::Problem> {
    match &bus.0 {
        Some(bus) => service::snapshot(bus).await,
        None => Ok(service::Snapshot::default()),
    }
}

#[tauri::command]
async fn summary(bus: State<'_, Bus>) -> Result<Option<settings::Summary>, service::Problem> {
    match &bus.0 {
        Some(bus) => service::summary(bus).await,
        None => Ok(None),
    }
}

#[tauri::command]
async fn settings(bus: State<'_, Bus>) -> Result<Option<edit::Settings>, service::Problem> {
    match &bus.0 {
        Some(bus) => service::settings(bus).await,
        None => Ok(None),
    }
}

#[tauri::command]
async fn edit(bus: State<'_, Bus>, edit: edit::Edit) -> Result<edit::Settings, service::Problem> {
    match &bus.0 {
        Some(bus) => service::edit(bus, edit).await,
        None => Err(service::Problem::new(
            "There's no session bus, so nothing was changed.",
        )),
    }
}

#[tauri::command]
async fn play_haptic(bus: State<'_, Bus>, pattern: String) -> Result<(), service::Problem> {
    match &bus.0 {
        Some(bus) => service::play_haptic(bus, &pattern).await,
        None => Err(service::Problem::new(
            "There's no session bus, so nothing played.",
        )),
    }
}

#[tauri::command]
async fn recent_apps(bus: State<'_, Bus>) -> Result<Vec<apps::RecentApp>, service::Problem> {
    match &bus.0 {
        Some(bus) => service::recent_apps(bus).await,
        None => Ok(Vec::new()),
    }
}

#[tauri::command]
async fn checks() -> checks::Checks {
    // Reading sysfs blocks; keep it off the window's thread.
    async_runtime::spawn_blocking(checks::run)
        .await
        .unwrap_or_default()
}

/// Opens the desktop's Bluetooth settings, for pairing a mouse. GNOME only
/// for now; other desktops get an error the window shows.
#[tauri::command]
fn open_bluetooth_settings() -> Result<(), String> {
    std::process::Command::new("gnome-control-center")
        .arg("bluetooth")
        .spawn()
        .map(drop)
        .map_err(|_| "Open Settings, then Bluetooth.".to_string())
}

pub fn run() {
    tauri::Builder::default()
        .invoke_handler(tauri::generate_handler![
            snapshot,
            summary,
            settings,
            edit,
            play_haptic,
            recent_apps,
            checks,
            open_bluetooth_settings
        ])
        .setup(|app| {
            let bus = async_runtime::block_on(Connection::session()).ok();
            if let Some(bus) = bus.clone() {
                let handle = app.handle().clone();
                async_runtime::spawn(async move {
                    if let Err(e) = service::forward_signals(handle, bus).await {
                        eprintln!("heymouse-app: stopped following the service: {e:?}");
                    }
                });
            }
            app.manage(Bus(bus));
            Ok(())
        })
        .run(tauri::generate_context!())
        .expect("error while running the HeyMouse app");
}
