//! Prints the settings the window's browser demo shows, as the `settings`
//! command returns them, into `src/lib/demo-settings.json`:
//!
//!     cargo run --example demo_settings > ../src/lib/demo-settings.json

#[path = "../src/edit.rs"]
#[allow(dead_code)]
mod edit;
#[path = "../src/presets.rs"]
#[allow(dead_code)]
mod presets;

const APP_PROFILES: &str = r#"
[profiles.code]
name = "VS Code"
kind = "app"
match = "code"
buttons = { back = "key:Ctrl+Z" }

[profiles.files]
name = "Files"
kind = "app"
match = "nautilus"

[profiles.firefox]
name = "Firefox"
kind = "app"
match = "firefox"
"#;

fn main() {
    let text = heymouse_config::Config::default().to_toml() + APP_PROFILES;
    let config = heymouse_config::Config::from_toml(&text).expect("the demo settings read");
    let s = edit::settings(config, "all".into());
    println!(
        "{}",
        serde_json::to_string_pretty(&s).expect("settings serialize")
    );
}
