// CrypticNote - 本地优先的加密笔记本
// Copyright (C) 2026 CorvusCinereus
//
// This file is part of CrypticNote.
//
// CrypticNote is free software: you can redistribute it and/or modify
// it under the terms of the GNU General Public License as published by
// the Free Software Foundation, version 3 of the License.
//
// CrypticNote is distributed in the hope that it will be useful,
// but WITHOUT ANY WARRANTY; without even the implied warranty of
// MERCHANTABILITY or FITNESS FOR A PARTICULAR PURPOSE.  See the
// GNU General Public License for more details.
//
// You should have received a copy of the GNU General Public License
// along with CrypticNote.  If not, see <https://www.gnu.org/licenses/>.

mod vault;

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    tauri::Builder::default()
        .plugin(tauri_plugin_dialog::init())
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
            vault::delete_note,
            vault::export_note,
            vault::import_notes
        ])
        .run(tauri::generate_context!())
        .expect("error while running tauri application");
}
