// Ingen konsollvindu i Windows-utgivelser.
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

fn main() {
    skolecas_app_lib::run();
}
