#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

#[tauri::command]
fn save_docx(path: String, contents: Vec<u8>) -> Result<(), String> {
    std::fs::write(&path, contents)
        .map_err(|error| format!("Não foi possível salvar o documento: {error}"))
}

fn main() {
    tauri::Builder::default()
        .plugin(tauri_plugin_dialog::init())
        .invoke_handler(tauri::generate_handler![save_docx])
        .run(tauri::generate_context!())
        .expect("Não foi possível iniciar o Gerador de Relatório - Farmácia Popular");
}
