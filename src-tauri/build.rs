fn main() {
    // `generate_context!` krever at mappen finnes, også før frontenden er bygget.
    std::fs::create_dir_all("../ui/dist").expect("kunne ikke opprette ui/dist");
    tauri_build::build();
}
