//! The X11 focus bridge: tells the service which app is in front on X11
//! desktops (Cinnamon, Xfce, MATE, KDE on X11, GNOME on Xorg).
//!
//! The window manager keeps the focused window in the root window's
//! `_NET_ACTIVE_WINDOW` property (EWMH). The bridge listens for changes to
//! that property and reads the window's `WM_CLASS`, whose second part is
//! the app's class, like `firefox` or `Google-chrome`. The profile engine
//! compares it with app profiles (see `heymouse-config`'s matching rules).
//!
//! It only reads. It never changes a window or a property, never grabs
//! input and doesn't see window titles, so it learns nothing about what
//! is on screen beyond the app's class.
//!
//! On Wayland there is no such property; there the GNOME Shell extension
//! reports focus instead, and this bridge doesn't start. On GNOME on Xorg
//! both can run; the extension's report wins, since it gives the app's
//! proper id, so this bridge stays quiet once the extension has spoken.

use std::sync::mpsc::Sender;
use std::thread;
use std::time::Duration;

use x11rb::connection::Connection;
use x11rb::protocol::xproto::{
    AtomEnum, ChangeWindowAttributesAux, ConnectionExt as _, EventMask, Window,
};
use x11rb::protocol::Event;

use crate::dbus::Command;
use crate::shared::{Focus, Shared};

/// The name this bridge reports under.
pub const SOURCE: &str = "x11";

/// Whether this session is one the bridge can watch.
pub fn wanted(display: Option<&str>, session_type: Option<&str>) -> bool {
    display.is_some_and(|d| !d.is_empty())
        && !session_type.is_some_and(|t| t.eq_ignore_ascii_case("wayland"))
}

/// The app class from a `WM_CLASS` value: two strings, each ending in a
/// zero byte, instance then class. The class is preferred; the instance
/// is used if the class is missing.
pub fn parse_wm_class(value: &[u8]) -> Option<String> {
    let mut parts = value
        .split(|&b| b == 0)
        .map(|p| String::from_utf8_lossy(p).trim().to_string());
    let instance = parts.next().unwrap_or_default();
    let class = parts.next().unwrap_or_default();
    let name = if class.is_empty() { instance } else { class };
    // Same limit and rule as reports over D-Bus.
    (!name.is_empty() && name.len() <= 256 && !name.chars().any(char::is_control)).then_some(name)
}

/// Starts the bridge on its own thread if this is an X11 session. It
/// reconnects if the X server goes away and comes back, and stops when the
/// service loop is gone.
pub fn spawn(shared: Shared, commands: Sender<Command>) {
    let display = std::env::var("DISPLAY").ok();
    let session = std::env::var("XDG_SESSION_TYPE").ok();
    if !wanted(display.as_deref(), session.as_deref()) {
        return;
    }
    let started = thread::Builder::new()
        .name("x11-focus".into())
        .spawn(move || {
            let mut said = false;
            loop {
                match watch(&shared, &commands) {
                    Ok(Stop::ServiceGone) => return,
                    Ok(Stop::ServerGone) => {}
                    Err(e) => {
                        if !said {
                            eprintln!("X11 focus: {e}; trying again every 5 s");
                            said = true;
                        }
                    }
                }
                thread::sleep(Duration::from_secs(5));
            }
        });
    if let Err(e) = started {
        eprintln!("X11 focus: could not start: {e}");
    }
}

enum Stop {
    ServiceGone,
    ServerGone,
}

/// The GNOME Shell extension's source name; see the module docs.
const GNOME_SHELL: &str = "gnome-shell";

/// Records the focus and wakes the loop if it changed. Returns false once
/// the loop is gone.
fn report(shared: &Shared, commands: &Sender<Command>, app_id: String) -> bool {
    let focus = Focus {
        source: SOURCE.into(),
        app_id,
        site: String::new(),
    };
    let changed = {
        let mut state = shared.lock();
        state.focus.source != GNOME_SHELL && state.set_focus(focus)
    };
    if changed {
        return commands.send(Command::FocusChanged).is_ok();
    }
    true
}

type Result<T> = std::result::Result<T, Box<dyn std::error::Error>>;

fn watch(shared: &Shared, commands: &Sender<Command>) -> Result<Stop> {
    let (conn, screen) = x11rb::connect(None)?;
    let root = conn.setup().roots[screen].root;
    let active = conn
        .intern_atom(false, b"_NET_ACTIVE_WINDOW")?
        .reply()?
        .atom;
    conn.change_window_attributes(
        root,
        &ChangeWindowAttributesAux::new().event_mask(EventMask::PROPERTY_CHANGE),
    )?
    .check()?;
    println!("X11 focus: watching the active window");

    let mut last: Option<String> = None;
    let mut check = |conn: &x11rb::rust_connection::RustConnection| -> Result<bool> {
        let app = active_app(conn, root, active)?;
        if last.as_ref() != Some(&app) {
            last = Some(app.clone());
            return Ok(report(shared, commands, app));
        }
        Ok(true)
    };
    if !check(&conn)? {
        return Ok(Stop::ServiceGone);
    }
    loop {
        let event = match conn.wait_for_event() {
            Ok(e) => e,
            Err(_) => return Ok(Stop::ServerGone),
        };
        if let Event::PropertyNotify(e) = event {
            if e.window == root && e.atom == active && !check(&conn)? {
                return Ok(Stop::ServiceGone);
            }
        }
    }
}

/// The class of the focused window, or empty when nothing is focused.
fn active_app(conn: &impl Connection, root: Window, active: u32) -> Result<String> {
    let reply = conn
        .get_property(false, root, active, AtomEnum::WINDOW, 0, 1)?
        .reply()?;
    let Some(window) = reply.value32().and_then(|mut v| v.next()) else {
        return Ok(String::new());
    };
    if window == 0 {
        return Ok(String::new());
    }
    // The window may close between the two reads; that's just "nothing".
    let Ok(cookie) = conn.get_property(false, window, AtomEnum::WM_CLASS, AtomEnum::STRING, 0, 128)
    else {
        return Ok(String::new());
    };
    Ok(match cookie.reply() {
        Ok(r) => parse_wm_class(&r.value).unwrap_or_default(),
        Err(_) => String::new(),
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_on_x11() {
        assert!(wanted(Some(":0"), Some("x11")));
        assert!(wanted(Some(":0"), None));
        assert!(!wanted(Some(":0"), Some("wayland")));
        assert!(!wanted(None, Some("x11")));
        assert!(!wanted(Some(""), Some("x11")));
    }

    #[test]
    fn wm_class_prefers_the_class() {
        assert_eq!(
            parse_wm_class(b"Navigator\0firefox\0").as_deref(),
            Some("firefox")
        );
        assert_eq!(
            parse_wm_class(b"google-chrome\0Google-chrome\0").as_deref(),
            Some("Google-chrome")
        );
        assert_eq!(parse_wm_class(b"xterm\0\0").as_deref(), Some("xterm"));
        assert_eq!(parse_wm_class(b"code").as_deref(), Some("code"));
        assert_eq!(parse_wm_class(b""), None);
        assert_eq!(parse_wm_class(b"a\0b\nc\0"), None);
    }

    fn shared() -> Shared {
        use crate::shared::State;
        let dir = std::env::temp_dir().join(format!("heymoused-x11r-{}", std::process::id()));
        Shared::new(State {
            path: dir.join("config.toml"),
            config: heymouse_config::Config::default(),
            devices: Vec::new(),
            focus: Focus::default(),
            recent_apps: Vec::new(),
            active: Default::default(),
            conflicts: Vec::new(),
        })
    }

    #[test]
    fn steps_aside_for_the_gnome_extension() {
        let shared = shared();
        let (tx, rx) = std::sync::mpsc::channel();
        assert!(report(&shared, &tx, "firefox".into()));
        assert!(matches!(rx.try_recv(), Ok(Command::FocusChanged)));
        assert!(report(&shared, &tx, "firefox".into()));
        assert!(rx.try_recv().is_err(), "same app twice is not news");

        shared.lock().set_focus(Focus {
            source: GNOME_SHELL.into(),
            app_id: "org.gnome.Terminal.desktop".into(),
            site: String::new(),
        });
        assert!(report(&shared, &tx, "Gnome-terminal".into()));
        assert!(rx.try_recv().is_err());
        assert_eq!(shared.lock().focus.app_id, "org.gnome.Terminal.desktop");

        drop(rx);
        shared.lock().focus = Focus::default();
        assert!(!report(&shared, &tx, "code".into()), "loop gone");
    }

    /// Plays a tiny window manager on a real X server and checks that the
    /// bridge follows it. Needs a display, so it doesn't run by default:
    ///
    /// ```sh
    /// Xvfb :99 & DISPLAY=:99 cargo test -p heymoused x11 -- --ignored
    /// ```
    #[test]
    #[ignore = "needs an X server (DISPLAY)"]
    fn follows_the_active_window() {
        use crate::shared::State;
        use heymouse_config::Config;
        use std::sync::mpsc;
        use x11rb::protocol::xproto::{CreateWindowAux, PropMode, WindowClass};
        use x11rb::wrapper::ConnectionExt as _;

        let (wm, screen) = x11rb::connect(None).expect("an X server on DISPLAY");
        let root = wm.setup().roots[screen].root;
        let active = wm
            .intern_atom(false, b"_NET_ACTIVE_WINDOW")
            .unwrap()
            .reply()
            .unwrap()
            .atom;
        let window = |class: &[u8]| {
            let id = wm.generate_id().unwrap();
            wm.create_window(
                0,
                id,
                root,
                0,
                0,
                10,
                10,
                0,
                WindowClass::INPUT_OUTPUT,
                0,
                &CreateWindowAux::new(),
            )
            .unwrap();
            wm.change_property8(
                PropMode::REPLACE,
                id,
                AtomEnum::WM_CLASS,
                AtomEnum::STRING,
                class,
            )
            .unwrap();
            id
        };
        let firefox = window(b"Navigator\0firefox\0");
        let terminal = window(b"gnome-terminal-server\0Gnome-terminal\0");
        let focus = |w: Window| {
            wm.change_property32(PropMode::REPLACE, root, active, AtomEnum::WINDOW, &[w])
                .unwrap();
            wm.flush().unwrap();
        };
        focus(firefox);

        let dir = std::env::temp_dir().join(format!("heymoused-x11-{}", std::process::id()));
        let shared = Shared::new(State {
            path: dir.join("config.toml"),
            config: Config::default(),
            devices: Vec::new(),
            focus: Focus::default(),
            recent_apps: Vec::new(),
            active: Default::default(),
            conflicts: Vec::new(),
        });
        let (tx, rx) = mpsc::channel();
        let bridge = shared.clone();
        thread::spawn(move || {
            let _ = watch(&bridge, &tx);
        });

        let app = |rx: &mpsc::Receiver<Command>| {
            let cmd = rx
                .recv_timeout(Duration::from_secs(5))
                .expect("a focus change");
            assert!(matches!(cmd, Command::FocusChanged));
            let f = shared.lock().focus.clone();
            assert_eq!(f.source, "x11");
            f.app_id
        };
        assert_eq!(app(&rx), "firefox");
        focus(terminal);
        assert_eq!(app(&rx), "Gnome-terminal");
        focus(0);
        assert_eq!(app(&rx), "");
        // Same window again: nothing new to say.
        focus(0);
        assert!(rx.recv_timeout(Duration::from_millis(300)).is_err());
    }
}
