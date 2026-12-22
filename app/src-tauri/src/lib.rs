//! The HeyMouse settings app: one window, drawn by the web view, that reads
//! from and writes to the HeyMouse service.

mod accel;
mod apps;
mod checks;
mod edit;
mod icons;
mod prefs;
mod presets;
mod service;
mod settings;
mod system;
mod tray;

use tauri::{async_runtime, AppHandle, Manager, State, WindowEvent};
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

/// "Check again" on the no-mouse screen: start the service if it's off.
#[tauri::command]
async fn start_service(bus: State<'_, Bus>) -> Result<(), service::Problem> {
    if let Some(bus) = &bus.0 {
        service::start(bus).await;
    }
    Ok(())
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
async fn installed_apps(bus: State<'_, Bus>) -> Result<Vec<apps::App>, service::Problem> {
    // The icons come next, so read the themes meanwhile.
    async_runtime::spawn_blocking(icons::warm);
    match &bus.0 {
        Some(bus) => service::installed_apps(bus).await,
        None => Err(service::Problem::new("There's no session bus.")),
    }
}

/// A launcher's icon as a `data:` URL, or nothing when it has none we can
/// draw.
#[tauri::command]
async fn app_icon(icon: String) -> Option<String> {
    async_runtime::spawn_blocking(move || icons::data_url(&icon))
        .await
        .ok()
        .flatten()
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

#[tauri::command]
fn get_prefs(app: AppHandle) -> prefs::Prefs {
    prefs::read(&app)
}

/// Shows or hides the top bar icon and keeps the choice.
#[tauri::command]
fn set_tray(app: AppHandle, on: bool) -> Result<prefs::Prefs, String> {
    let mut next = prefs::read(&app);
    next.tray = on;
    prefs::write(&app, &next)?;
    tray::set_visible(&app, on);
    Ok(next)
}

/// Whether the top bar icon could be made on this computer.
#[tauri::command]
fn tray_available(app: AppHandle) -> bool {
    app.tray_by_id("main").is_some()
}

#[tauri::command]
async fn login_start() -> system::LoginStart {
    async_runtime::spawn_blocking(system::login_start)
        .await
        .unwrap_or(system::LoginStart {
            available: false,
            enabled: false,
        })
}

#[tauri::command]
async fn set_login_start(on: bool) -> Result<system::LoginStart, String> {
    async_runtime::spawn_blocking(move || system::set_login_start(on))
        .await
        .map_err(|_| "Couldn't reach systemctl.".to_string())?
}

#[tauri::command]
async fn pointer_acceleration() -> accel::Acceleration {
    async_runtime::spawn_blocking(accel::get)
        .await
        .unwrap_or(accel::Acceleration {
            available: false,
            on: false,
        })
}

#[tauri::command]
async fn set_pointer_acceleration(on: bool) -> Result<accel::Acceleration, String> {
    async_runtime::spawn_blocking(move || accel::set(on))
        .await
        .map_err(|_| "Couldn't reach your desktop's settings.".to_string())?
}

#[tauri::command]
async fn enable_extension() -> Result<(), String> {
    async_runtime::spawn_blocking(system::enable_extension)
        .await
        .map_err(|_| "Couldn't reach GNOME's settings.".to_string())?
}

/// Which made-up sync state the Sync screen shows, for screenshots of a
/// screen whose service isn't built yet. Only debug builds read
/// HEYMOUSE_SYNC_PREVIEW; the packaged app always shows the real state.
#[tauri::command]
fn sync_preview() -> String {
    if cfg!(debug_assertions) {
        std::env::var("HEYMOUSE_SYNC_PREVIEW").unwrap_or_default()
    } else {
        String::new()
    }
}

#[tauri::command]
async fn desktop_info(bus: State<'_, Bus>) -> Result<system::Desktop, ()> {
    let source = match &bus.0 {
        Some(bus) => service::focus_source(bus).await,
        None => String::new(),
    };
    Ok(
        async_runtime::spawn_blocking(move || system::desktop(source))
            .await
            .unwrap_or_default(),
    )
}

/// Plain text for a bug report: versions, desktop, and the mice HeyMouse
/// sees.
#[tauri::command]
async fn device_report(app: AppHandle, bus: State<'_, Bus>) -> Result<String, ()> {
    let (snapshot, source) = match &bus.0 {
        Some(bus) => (
            service::snapshot(bus).await.unwrap_or_default(),
            service::focus_source(bus).await,
        ),
        None => (service::Snapshot::default(), String::new()),
    };
    let version = app.package_info().version.to_string();
    Ok(async_runtime::spawn_blocking(move || {
        let checks = checks::run();
        let desktop = system::desktop(source);
        system::report(&system::ReportInput {
            app_version: &version,
            snapshot: &snapshot,
            checks: &checks,
            desktop: &desktop,
            os: system::os_name(),
            kernel: system::kernel(),
        })
    })
    .await
    .unwrap_or_default())
}

#[tauri::command]
fn open_page(which: String) -> Result<(), String> {
    system::open_page(&which)
}

/// The first time the app opens with the service installed, it turns on
/// "start at login", so mouse settings apply from the next login on. The
/// person can turn it off in Settings, and it stays off.
fn login_start_once(app: &AppHandle) {
    if prefs::read(app).login_set {
        return;
    }
    let now = system::login_start();
    if !now.available {
        // Running from source: try again once the package is installed.
        return;
    }
    if !now.enabled {
        if let Err(e) = system::set_login_start(true) {
            eprintln!("heymouse-app: couldn't turn on start at login: {e}");
            return;
        }
    }
    // Read again: the person may have changed a setting meanwhile.
    let mut p = prefs::read(app);
    p.login_set = true;
    let _ = prefs::write(app, &p);
}

/// The first time the app opens on GNOME with its extension installed, it
/// turns the extension on, so profiles can follow the app in front without
/// anyone typing a command. If the person turns it off later, it stays off.
fn extension_once(app: &AppHandle) {
    if prefs::read(app).extension_set {
        return;
    }
    if !system::is_gnome() || !system::extension_installed() {
        // Not GNOME, or the extension isn't installed yet: try again next
        // time.
        return;
    }
    if let Err(e) = system::enable_extension() {
        eprintln!("heymouse-app: couldn't turn on the GNOME extension: {e}");
        return;
    }
    let mut p = prefs::read(app);
    p.extension_set = true;
    let _ = prefs::write(app, &p);
}

/// One-time setup on first open, in order, so the two never write the
/// settings file at the same moment.
fn first_open(app: AppHandle) {
    async_runtime::spawn_blocking(move || {
        login_start_once(&app);
        extension_once(&app);
    });
}

pub fn run() {
    tauri::Builder::default()
        // A second launch brings the open window forward instead of
        // starting another HeyMouse.
        .plugin(tauri_plugin_single_instance::init(|app, _, _| {
            tray::show_window(app)
        }))
        .invoke_handler(tauri::generate_handler![
            snapshot,
            start_service,
            sync_preview,
            summary,
            settings,
            edit,
            play_haptic,
            installed_apps,
            app_icon,
            checks,
            open_bluetooth_settings,
            get_prefs,
            set_tray,
            tray_available,
            login_start,
            set_login_start,
            enable_extension,
            pointer_acceleration,
            set_pointer_acceleration,
            desktop_info,
            device_report,
            open_page
        ])
        .on_window_event(|window, event| {
            // With the icon in the top bar, closing the window keeps
            // HeyMouse there; Quit is in the icon's menu.
            if let WindowEvent::CloseRequested { api, .. } = event {
                if tray::is_shown(window.app_handle()) {
                    api.prevent_close();
                    let _ = window.hide();
                }
            }
        })
        .setup(|app| {
            let visible = prefs::read(app.handle()).tray;
            first_open(app.handle().clone());
            if let Err(e) = tray::create(app.handle(), visible) {
                eprintln!("heymouse-app: no top bar icon: {e}");
            }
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
