// No console window on Windows builds; does nothing on Linux.
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

fn main() {
    heymouse_app_lib::run()
}
