mod vault;

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    tauri::Builder::default()
        .manage(vault::VaultSession::default())
        .plugin(tauri_plugin_store::Builder::new().build())
        .plugin(tauri_plugin_opener::init())
        .invoke_handler(tauri::generate_handler![
            vault::create_vault,
            vault::unlock_vault,
            vault::vault_exists,
            vault::security_questions,
            vault::verify_security_answers,
            vault::reset_vault,
            vault::list_notes,
            vault::read_note,
            vault::save_note,
            vault::delete_note
        ])
        .run(tauri::generate_context!())
        .expect("error while running tauri application");
}
