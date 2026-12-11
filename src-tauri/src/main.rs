// Ingen konsollvindu i Windows-utgivelser.
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]
// unwrap/expect bare i src, ikke i hjelpekode under tests/ og examples/ (S13, orkestratorens forslag).
#![warn(clippy::unwrap_used, clippy::expect_used)]

fn main() {
    skolecas_app_lib::run();
}
