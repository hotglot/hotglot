// Release builds on Windows are GUI apps: no console window next to the main one.
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

fn main() {
    hotglot_lib::run()
}
