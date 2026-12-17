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

use std::fs;
use std::io::Write;
use std::path::{Path, PathBuf};
use std::sync::Mutex;

use aes_gcm::aead::{Aead, KeyInit, Payload};
use aes_gcm::{Aes256Gcm, Nonce};
use argon2::{Algorithm, Argon2, Params, Version as Argon2Version};
use base64::Engine as _;
use base64::engine::general_purpose::STANDARD as BASE64;
use rand::RngCore;
use rand::rngs::OsRng;
use serde::{Deserialize, Serialize};
use tauri::{AppHandle, Manager, State};
use zeroize::{Zeroize, Zeroizing};

const VAULT_FILE_NAME: &str = "vault.json";
const VAULT_VERSION: u32 = 2;
const LEGACY_VAULT_VERSION: u32 = 1;
const KDF_ALGORITHM: &str = "argon2id";
const CIPHER_ALGORITHM: &str = "aes-256-gcm";

const SALT_LEN: usize = 16;
const KEY_LEN: usize = 32;
const NONCE_LEN: usize = 12;
const MAX_PASSWORD_BYTES: usize = 1024;
const EXPECTED_SECURITY_QUESTIONS: usize = 3;
const MAX_QUESTION_CHARS: usize = 200;
const MAX_ANSWER_CHARS: usize = 200;
const MAX_ANSWER_BYTES: usize = 1024;
const MAX_NOTE_TITLE_CHARS: usize = 200;
const MAX_NOTE_BODY_BYTES: usize = 1024 * 1024;
const MAX_IMPORT_FILE_BYTES: usize = MAX_NOTE_BODY_BYTES + 4096;
const MAX_NOTES: usize = 10_000;

// OWASP 推荐的 Argon2id 最低参数（19 MiB 内存，2 次迭代）。
const DEFAULT_MEMORY_KIB: u32 = 19_456;
const DEFAULT_ITERATIONS: u32 = 2;
const DEFAULT_PARALLELISM: u32 = 1;

const AAD_DATA_KEY: &[u8] = b"crypticnote:v1:data-key";
const AAD_RECOVERY_KEY: &[u8] = b"crypticnote:v2:recovery-key";
const AAD_NOTE_TITLE: &str = "crypticnote:v2:note-title";
const AAD_NOTE_BODY: &str = "crypticnote:v2:note-body";

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CreateVaultRequest {
    master_password: String,
    security_questions: Vec<SecurityQuestionInput>,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SecurityQuestionInput {
    question: String,
    answer: String,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct UnlockVaultRequest {
    master_password: String,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct VerifyAnswersRequest {
    answers: Vec<String>,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ResetVaultRequest {
    answers: Vec<String>,
    master_password: String,
    security_questions: Vec<SecurityQuestionInput>,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SaveNoteRequest {
    #[serde(default)]
    id: Option<String>,
    title: String,
    body: String,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct NoteIdRequest {
    id: String,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ExportNoteRequest {
    id: String,
    path: String,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ImportNotesRequest {
    paths: Vec<String>,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct NoteSummary {
    id: String,
    title: String,
}

/// 解锁后保存在内存中的数据密钥；笔记的标题与正文都用它加密。
#[derive(Default)]
pub struct VaultSession(Mutex<Option<Zeroizing<[u8; KEY_LEN]>>>);

#[derive(Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
struct VaultFile {
    version: u32,
    kdf: KdfRecord,
    key_wrapper: EncryptedBlob,
    /// v2+: 用安全问题答案派生出的密钥包裹同一把数据密钥，用于找回密码。
    #[serde(default)]
    recovery_kdf: Option<KdfRecord>,
    #[serde(default)]
    recovery_wrapper: Option<EncryptedBlob>,
    security_questions: Vec<SecurityQuestionRecord>,
    #[serde(default)]
    notes: Vec<EncryptedNote>,
}

#[derive(Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
struct EncryptedNote {
    id: String,
    title: EncryptedBlob,
    body: EncryptedBlob,
}

#[derive(Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
struct KdfRecord {
    algorithm: String,
    salt: String,
    memory_kib: u32,
    iterations: u32,
    parallelism: u32,
}

#[derive(Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
struct EncryptedBlob {
    algorithm: String,
    nonce: String,
    ciphertext: String,
}

#[derive(Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
struct SecurityQuestionRecord {
    /// 问题文本以明文保存：找回密码时必须在解锁前展示给用户，问题本身不作为机密。
    #[serde(default)]
    prompt: String,
    answer: AnswerHashRecord,
}

#[derive(Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
struct AnswerHashRecord {
    algorithm: String,
    salt: String,
    hash: String,
    memory_kib: u32,
    iterations: u32,
    parallelism: u32,
}

#[tauri::command]
pub fn vault_exists(app: AppHandle) -> Result<bool, String> {
    Ok(vault_path(&app)?.exists())
}

#[tauri::command]
pub fn create_vault(
    app: AppHandle,
    state: State<'_, VaultSession>,
    request: CreateVaultRequest,
) -> Result<(), String> {
    let dir = app_data_dir(&app)?;
    let data_key = create_vault_in_dir(&dir, request)?;
    set_session_key(&state, data_key)
}

#[tauri::command]
pub fn unlock_vault(
    app: AppHandle,
    state: State<'_, VaultSession>,
    request: UnlockVaultRequest,
) -> Result<(), String> {
    let path = vault_path(&app)?;
    let data_key = unlock_vault_at(&path, request)?;
    set_session_key(&state, data_key)
}

/// 返回明文的安全问题，供找回密码页在解锁前展示。
#[tauri::command]
pub fn security_questions(app: AppHandle) -> Result<Vec<String>, String> {
    let path = vault_path(&app)?;
    let vault = read_vault(&path)?;
    Ok(vault
        .security_questions
        .into_iter()
        .map(|record| record.prompt)
        .collect())
}

/// 校验三个安全问题的答案，全部匹配才返回 Ok。
#[tauri::command]
pub fn verify_security_answers(
    app: AppHandle,
    request: VerifyAnswersRequest,
) -> Result<(), String> {
    let path = vault_path(&app)?;
    verify_answers_at(&path, request)
}

/// 校验答案后，用新的主密码与安全问题重新包裹数据密钥，不丢失已加密的笔记。
#[tauri::command]
pub fn reset_vault(
    app: AppHandle,
    state: State<'_, VaultSession>,
    request: ResetVaultRequest,
) -> Result<(), String> {
    let path = vault_path(&app)?;
    let data_key = reset_vault_at(&path, request)?;
    set_session_key(&state, data_key)
}

/// 列出全部笔记的标题（标题同样以数据密钥加密，仅在解锁后解密）。
#[tauri::command]
pub fn list_notes(
    app: AppHandle,
    state: State<'_, VaultSession>,
) -> Result<Vec<NoteSummary>, String> {
    let path = vault_path(&app)?;
    with_data_key(&state, |data_key| list_notes_at(&path, data_key))
}

#[tauri::command]
pub fn read_note(
    app: AppHandle,
    state: State<'_, VaultSession>,
    request: NoteIdRequest,
) -> Result<String, String> {
    let path = vault_path(&app)?;
    with_data_key(&state, |data_key| {
        read_note_at(&path, data_key, &request.id)
    })
}

#[tauri::command]
pub fn save_note(
    app: AppHandle,
    state: State<'_, VaultSession>,
    request: SaveNoteRequest,
) -> Result<NoteSummary, String> {
    let path = vault_path(&app)?;
    with_data_key(&state, |data_key| save_note_at(&path, data_key, request))
}

#[tauri::command]
pub fn delete_note(
    app: AppHandle,
    state: State<'_, VaultSession>,
    request: NoteIdRequest,
) -> Result<(), String> {
    let path = vault_path(&app)?;
    with_data_key(&state, |_data_key| delete_note_at(&path, &request.id))
}

/// 将指定笔记解密后以明文 Markdown 写出，导出的文件无需密码即可阅读。
#[tauri::command]
pub fn export_note(
    app: AppHandle,
    state: State<'_, VaultSession>,
    request: ExportNoteRequest,
) -> Result<(), String> {
    let path = vault_path(&app)?;
    let export_path = PathBuf::from(request.path.trim());
    if export_path.as_os_str().is_empty() {
        return Err("导出路径不能为空".to_string());
    }
    with_data_key(&state, |data_key| {
        export_note_at(&path, data_key, &request.id, &export_path)
    })
}

/// 读取明文笔记文件，并用当前会话的数据密钥加密后写入加密笔记本。
#[tauri::command]
pub fn import_notes(
    app: AppHandle,
    state: State<'_, VaultSession>,
    request: ImportNotesRequest,
) -> Result<Vec<NoteSummary>, String> {
    let path = vault_path(&app)?;
    let paths: Vec<PathBuf> = request
        .paths
        .into_iter()
        .map(|item| PathBuf::from(item.trim()))
        .filter(|item| !item.as_os_str().is_empty())
        .collect();
    with_data_key(&state, |data_key| {
        import_note_files_at(&path, data_key, &paths)
    })
}

fn set_session_key(state: &State<'_, VaultSession>, data_key: [u8; KEY_LEN]) -> Result<(), String> {
    let mut guard = state.0.lock().map_err(|_| "笔记本状态不可用".to_string())?;
    *guard = Some(Zeroizing::new(data_key));
    Ok(())
}

/// 在持有会话密钥期间执行操作；锁也顺带串行化了 vault 文件的读改写。
fn with_data_key<T>(
    state: &State<'_, VaultSession>,
    action: impl FnOnce(&[u8; KEY_LEN]) -> Result<T, String>,
) -> Result<T, String> {
    let guard = state.0.lock().map_err(|_| "笔记本状态不可用".to_string())?;
    match guard.as_ref() {
        Some(data_key) => action(data_key),
        None => Err("笔记本已锁定，请重新解锁".to_string()),
    }
}

fn vault_path(app: &AppHandle) -> Result<PathBuf, String> {
    Ok(app_data_dir(app)?.join(VAULT_FILE_NAME))
}

fn app_data_dir(app: &AppHandle) -> Result<PathBuf, String> {
    app.path()
        .app_data_dir()
        .map_err(|e| format!("无法获取应用数据目录: {e}"))
}

fn create_vault_in_dir(dir: &Path, request: CreateVaultRequest) -> Result<[u8; KEY_LEN], String> {
    let path = dir.join(VAULT_FILE_NAME);
    if path.exists() {
        return Err("加密笔记本已存在，无法重复创建".to_string());
    }

    let (vault, data_key) = build_vault(request)?;

    fs::create_dir_all(dir).map_err(|e| format!("创建应用数据目录失败: {e}"))?;
    write_vault(&path, &vault)?;
    Ok(data_key)
}

fn write_vault(path: &Path, vault: &VaultFile) -> Result<(), String> {
    let json = serde_json::to_vec_pretty(vault).map_err(|e| format!("序列化加密数据失败: {e}"))?;
    write_atomic_private(path, &json)
}

fn read_vault(path: &Path) -> Result<VaultFile, String> {
    let bytes = fs::read(path).map_err(|e| format!("读取加密笔记本失败: {e}"))?;
    let vault: VaultFile =
        serde_json::from_slice(&bytes).map_err(|e| format!("加密笔记本格式无效: {e}"))?;

    if vault.version != LEGACY_VAULT_VERSION && vault.version != VAULT_VERSION {
        return Err("不支持的加密笔记本版本".to_string());
    }
    Ok(vault)
}

fn unlock_vault_at(path: &Path, request: UnlockVaultRequest) -> Result<[u8; KEY_LEN], String> {
    let master_password = Zeroizing::new(request.master_password);
    if master_password.trim().is_empty() {
        return Err("主密码不能为空".to_string());
    }
    if master_password.len() > MAX_PASSWORD_BYTES {
        return Err("主密码过长".to_string());
    }

    let vault = read_vault(path)?;
    let salt = decode_kdf_salt(&vault.kdf)?;

    let mut kek = derive_kdf_key(master_password.as_str(), &vault.kdf, &salt)?;

    // 解密数据密钥即可验证主密码是否正确。
    let result = decrypt_blob(&kek, &vault.key_wrapper, AAD_DATA_KEY);
    kek.zeroize();

    match result {
        Ok(data_key) => data_key
            .try_into()
            .map_err(|_| "无效的数据密钥长度".to_string()),
        Err(_) => Err("主密码错误".to_string()),
    }
}

fn build_vault(request: CreateVaultRequest) -> Result<(VaultFile, [u8; KEY_LEN]), String> {
    // 随机数据密钥用于加密笔记本正文；主密码与安全问题答案各自包裹同一把数据密钥，
    // 因此重置主密码时无需解密笔记内容，也不会丢失数据。
    let mut data_key = Zeroizing::new([0u8; KEY_LEN]);
    OsRng.fill_bytes(&mut *data_key);

    let vault = build_vault_record(request, &data_key)?;
    Ok((vault, *data_key))
}

fn build_vault_record(
    request: CreateVaultRequest,
    data_key: &[u8; KEY_LEN],
) -> Result<VaultFile, String> {
    validate_request(&request)?;

    let master_password = Zeroizing::new(request.master_password);
    let (kdf, mut kdf_salt) = new_kdf_record()?;
    let mut kek = derive_kdf_key(master_password.as_str(), &kdf, &kdf_salt)?;
    let key_wrapper = encrypt_blob(&kek, data_key, AAD_DATA_KEY)?;
    kek.zeroize();
    kdf_salt.zeroize();

    let recovery_secret = Zeroizing::new(recovery_secret(
        request
            .security_questions
            .iter()
            .map(|qa| qa.answer.as_str()),
    ));
    let (recovery_kdf, mut recovery_salt) = new_kdf_record()?;
    let mut recovery_key = derive_kdf_key(recovery_secret.as_str(), &recovery_kdf, &recovery_salt)?;
    let recovery_wrapper = encrypt_blob(&recovery_key, data_key, AAD_RECOVERY_KEY)?;
    recovery_key.zeroize();
    recovery_salt.zeroize();

    let mut security_questions = Vec::with_capacity(request.security_questions.len());
    for qa in request.security_questions.into_iter() {
        let prompt = qa.question.trim().to_string();
        let answer_hash = hash_answer(qa.answer.trim())?;

        security_questions.push(SecurityQuestionRecord {
            prompt,
            answer: answer_hash,
        });
    }

    Ok(VaultFile {
        version: VAULT_VERSION,
        kdf,
        key_wrapper,
        recovery_kdf: Some(recovery_kdf),
        recovery_wrapper: Some(recovery_wrapper),
        security_questions,
        notes: Vec::new(),
    })
}

fn new_kdf_record() -> Result<(KdfRecord, [u8; SALT_LEN]), String> {
    let mut salt = [0u8; SALT_LEN];
    OsRng.fill_bytes(&mut salt);

    let record = KdfRecord {
        algorithm: KDF_ALGORITHM.to_string(),
        salt: BASE64.encode(salt),
        memory_kib: DEFAULT_MEMORY_KIB,
        iterations: DEFAULT_ITERATIONS,
        parallelism: DEFAULT_PARALLELISM,
    };

    Ok((record, salt))
}

fn decode_kdf_salt(record: &KdfRecord) -> Result<[u8; SALT_LEN], String> {
    if record.algorithm != KDF_ALGORITHM {
        return Err("不支持的密钥派生算法".to_string());
    }

    let salt = BASE64
        .decode(&record.salt)
        .map_err(|_| "无效的密钥盐值".to_string())?;
    salt.try_into()
        .map_err(|_| "无效的密钥盐值长度".to_string())
}

fn derive_kdf_key(
    secret: &str,
    kdf: &KdfRecord,
    salt: &[u8; SALT_LEN],
) -> Result<[u8; KEY_LEN], String> {
    derive_key(
        secret,
        salt,
        kdf.memory_kib,
        kdf.iterations,
        kdf.parallelism,
    )
}

fn validate_request(request: &CreateVaultRequest) -> Result<(), String> {
    if request.master_password.trim().is_empty() {
        return Err("主密码不能为空".to_string());
    }
    if request.master_password.len() > MAX_PASSWORD_BYTES {
        return Err("主密码过长".to_string());
    }
    if request.security_questions.len() != EXPECTED_SECURITY_QUESTIONS {
        return Err(format!("需要设置 {EXPECTED_SECURITY_QUESTIONS} 个安全问题"));
    }

    for (index, qa) in request.security_questions.iter().enumerate() {
        let number = index + 1;
        let question = qa.question.trim();
        let answer = qa.answer.trim();

        if question.is_empty() {
            return Err(format!("第 {number} 个安全问题不能为空"));
        }
        if answer.is_empty() {
            return Err(format!("第 {number} 个安全问题的答案不能为空"));
        }
        if question.chars().count() > MAX_QUESTION_CHARS {
            return Err(format!(
                "第 {number} 个安全问题不能超过 {MAX_QUESTION_CHARS} 个字符"
            ));
        }
        if answer.chars().count() > MAX_ANSWER_CHARS {
            return Err(format!(
                "第 {number} 个安全问题的答案不能超过 {MAX_ANSWER_CHARS} 个字符"
            ));
        }
    }

    Ok(())
}

fn verify_answers_at(path: &Path, request: VerifyAnswersRequest) -> Result<(), String> {
    let vault = read_vault(path)?;
    let answers = Zeroizing::new(request.answers);
    verify_answers_against(&vault.security_questions, &answers)
}

fn verify_answers_against(
    records: &[SecurityQuestionRecord],
    answers: &[String],
) -> Result<(), String> {
    if records.len() != EXPECTED_SECURITY_QUESTIONS {
        return Err("加密笔记本中的安全问题数量无效".to_string());
    }
    if answers.len() != records.len() {
        return Err(format!(
            "请回答全部 {EXPECTED_SECURITY_QUESTIONS} 个安全问题"
        ));
    }

    for (index, (record, answer)) in records.iter().zip(answers).enumerate() {
        let number = index + 1;
        if answer.trim().is_empty() {
            return Err(format!("第 {number} 个安全问题的答案不能为空"));
        }
        if answer.len() > MAX_ANSWER_BYTES {
            return Err("答案过长".to_string());
        }
        // 不指出具体是哪一问答错，避免泄露信息。
        if !answer_matches(&record.answer, answer)? {
            return Err("安全问题答案不正确".to_string());
        }
    }

    Ok(())
}

fn reset_vault_at(path: &Path, request: ResetVaultRequest) -> Result<[u8; KEY_LEN], String> {
    let ResetVaultRequest {
        answers,
        master_password,
        security_questions,
    } = request;
    let answers = Zeroizing::new(answers);

    let vault = read_vault(path)?;
    verify_answers_against(&vault.security_questions, &answers)?;

    // v2 用答案派生的密钥解出同一把数据密钥，再用新的主密码与答案重新包裹，笔记不会丢失。
    let recovered_key = match (vault.recovery_kdf.as_ref(), vault.recovery_wrapper.as_ref()) {
        (Some(recovery_kdf), Some(recovery_wrapper)) => {
            let recovery_salt = decode_kdf_salt(recovery_kdf)?;
            let secret = Zeroizing::new(recovery_secret(
                answers.iter().map(|answer| answer.as_str()),
            ));
            let mut recovery_key = derive_kdf_key(secret.as_str(), recovery_kdf, &recovery_salt)?;
            let decrypted = decrypt_blob(&recovery_key, recovery_wrapper, AAD_RECOVERY_KEY);
            recovery_key.zeroize();

            let bytes = decrypted.map_err(|_| "无法解开恢复密钥".to_string())?;
            let data_key: [u8; KEY_LEN] = bytes
                .try_into()
                .map_err(|_| "无效的数据密钥长度".to_string())?;
            Some(Zeroizing::new(data_key))
        }
        // 旧版 v1 vault 没有恢复密钥，无法找回数据密钥：验证答案通过后直接重建一个新的空 vault。
        _ => None,
    };

    let build_request = CreateVaultRequest {
        master_password,
        security_questions,
    };
    let (mut new_vault, data_key) = match recovered_key.as_deref() {
        Some(data_key) => (build_vault_record(build_request, data_key)?, *data_key),
        None => build_vault(build_request)?,
    };
    // 数据密钥没变，旧笔记仍然可以用新主密码解开的同一把密钥解密。
    if recovered_key.is_some() {
        new_vault.notes = vault.notes;
    }
    write_vault(path, &new_vault)?;
    Ok(data_key)
}

fn list_notes_at(path: &Path, data_key: &[u8; KEY_LEN]) -> Result<Vec<NoteSummary>, String> {
    let vault = read_vault(path)?;
    vault
        .notes
        .iter()
        .map(|note| {
            Ok(NoteSummary {
                id: note.id.clone(),
                title: decrypt_note_field(data_key, &note.title, AAD_NOTE_TITLE, &note.id)?,
            })
        })
        .collect()
}

fn read_note_at(path: &Path, data_key: &[u8; KEY_LEN], id: &str) -> Result<String, String> {
    let vault = read_vault(path)?;
    let note = find_note(&vault, id)?;
    decrypt_note_field(data_key, &note.body, AAD_NOTE_BODY, &note.id)
}

fn save_note_at(
    path: &Path,
    data_key: &[u8; KEY_LEN],
    request: SaveNoteRequest,
) -> Result<NoteSummary, String> {
    let title = request.title.trim().to_string();
    validate_note(&title, &request.body)?;

    let mut vault = read_vault(path)?;
    let id = match request
        .id
        .as_deref()
        .map(str::trim)
        .filter(|id| !id.is_empty())
    {
        Some(id) => {
            if find_note(&vault, id).is_err() {
                return Err("笔记不存在".to_string());
            }
            id.to_string()
        }
        None => new_note_id(),
    };

    let title_blob = encrypt_note_field(data_key, title.as_bytes(), AAD_NOTE_TITLE, &id)?;
    let body_blob = encrypt_note_field(data_key, request.body.as_bytes(), AAD_NOTE_BODY, &id)?;

    match vault.notes.iter_mut().find(|note| note.id == id) {
        Some(note) => {
            note.title = title_blob;
            note.body = body_blob;
        }
        None => {
            if vault.notes.len() >= MAX_NOTES {
                return Err("笔记数量已达上限".to_string());
            }
            vault.notes.push(EncryptedNote {
                id: id.clone(),
                title: title_blob,
                body: body_blob,
            });
        }
    }

    write_vault(path, &vault)?;
    Ok(NoteSummary { id, title })
}

fn export_note_at(
    vault_path: &Path,
    data_key: &[u8; KEY_LEN],
    id: &str,
    export_path: &Path,
) -> Result<(), String> {
    let vault = read_vault(vault_path)?;
    let note = find_note(&vault, id)?;
    let title = decrypt_note_field(data_key, &note.title, AAD_NOTE_TITLE, &note.id)?;
    let body = decrypt_note_field(data_key, &note.body, AAD_NOTE_BODY, &note.id)?;
    let contents = format_export_note(&title, &body);
    fs::write(export_path, contents).map_err(|e| format!("写入导出文件失败: {e}"))
}

fn format_export_note(title: &str, body: &str) -> String {
    // 标题在界面中是单行输入，这里仍将换行替换为空格，保证 Markdown 标题行可读。
    let single_line_title = title.replace(['\r', '\n'], " ");
    format!("# {single_line_title}\n\n{body}")
}

fn parse_imported_note(file_path: &Path, content: &str) -> Result<(String, String), String> {
    let content = content.strip_prefix('\u{feff}').unwrap_or(content);
    let (first_line, rest) = match content.find('\n') {
        Some(index) => (&content[..index], &content[index + 1..]),
        None => (content, ""),
    };
    let first_line = first_line.strip_suffix('\r').unwrap_or(first_line);

    if let Some(heading) = first_line.strip_prefix("# ") {
        let title = heading.trim();
        if !title.is_empty() {
            let body = rest
                .strip_prefix("\r\n")
                .or_else(|| rest.strip_prefix('\n'))
                .unwrap_or(rest);
            return Ok((title.to_string(), body.to_string()));
        }
    }

    let fallback_title = file_path
        .file_stem()
        .and_then(|stem| stem.to_str())
        .map(str::trim)
        .filter(|stem| !stem.is_empty())
        .unwrap_or("导入的笔记");
    let title: String = fallback_title.chars().take(MAX_NOTE_TITLE_CHARS).collect();
    Ok((title, content.to_string()))
}

fn import_note_files_at(
    vault_path: &Path,
    data_key: &[u8; KEY_LEN],
    paths: &[PathBuf],
) -> Result<Vec<NoteSummary>, String> {
    if paths.is_empty() {
        return Err("请选择要导入的笔记文件".to_string());
    }

    let mut parsed_notes = Vec::with_capacity(paths.len());
    for file_path in paths {
        let metadata =
            fs::metadata(file_path).map_err(|e| format!("读取导入文件失败: {e}"))?;
        if !metadata.is_file() {
            return Err("导入路径不是文件".to_string());
        }
        if metadata.len() > MAX_IMPORT_FILE_BYTES as u64 {
            return Err("导入文件过大".to_string());
        }
        let bytes = fs::read(file_path).map_err(|e| format!("读取导入文件失败: {e}"))?;
        let content = String::from_utf8(bytes).map_err(|_| "导入文件不是有效的 UTF-8 文本".to_string())?;
        let (title, body) = parse_imported_note(file_path, &content)?;
        let title = title.trim().to_string();
        validate_note(&title, &body)?;
        parsed_notes.push((title, body));
    }

    let mut vault = read_vault(vault_path)?;
    if vault.notes.len().saturating_add(parsed_notes.len()) > MAX_NOTES {
        return Err("笔记数量已达上限".to_string());
    }

    let mut summaries = Vec::with_capacity(parsed_notes.len());
    for (title, body) in parsed_notes {
        let id = new_note_id();
        let title_blob = encrypt_note_field(data_key, title.as_bytes(), AAD_NOTE_TITLE, &id)?;
        let body_blob = encrypt_note_field(data_key, body.as_bytes(), AAD_NOTE_BODY, &id)?;
        vault.notes.push(EncryptedNote {
            id: id.clone(),
            title: title_blob,
            body: body_blob,
        });
        summaries.push(NoteSummary { id, title });
    }

    write_vault(vault_path, &vault)?;
    Ok(summaries)
}

fn delete_note_at(path: &Path, id: &str) -> Result<(), String> {
    let mut vault = read_vault(path)?;
    let before = vault.notes.len();
    vault.notes.retain(|note| note.id != id);
    if vault.notes.len() == before {
        return Err("笔记不存在".to_string());
    }
    write_vault(path, &vault)
}

fn find_note<'a>(vault: &'a VaultFile, id: &str) -> Result<&'a EncryptedNote, String> {
    vault
        .notes
        .iter()
        .find(|note| note.id == id)
        .ok_or_else(|| "笔记不存在".to_string())
}

fn validate_note(title: &str, body: &str) -> Result<(), String> {
    if title.is_empty() {
        return Err("笔记标题不能为空".to_string());
    }
    if title.chars().count() > MAX_NOTE_TITLE_CHARS {
        return Err(format!("笔记标题不能超过 {MAX_NOTE_TITLE_CHARS} 个字符"));
    }
    if body.len() > MAX_NOTE_BODY_BYTES {
        return Err("笔记内容过长".to_string());
    }
    Ok(())
}

fn new_note_id() -> String {
    let mut bytes = [0u8; 16];
    OsRng.fill_bytes(&mut bytes);
    BASE64.encode(bytes).replace(['/', '+'], "_")
}

fn note_aad(label: &str, id: &str) -> Vec<u8> {
    format!("{label}:{id}").into_bytes()
}

fn encrypt_note_field(
    key: &[u8; KEY_LEN],
    plaintext: &[u8],
    label: &str,
    id: &str,
) -> Result<EncryptedBlob, String> {
    encrypt_blob(key, plaintext, &note_aad(label, id))
}

fn decrypt_note_field(
    key: &[u8; KEY_LEN],
    blob: &EncryptedBlob,
    label: &str,
    id: &str,
) -> Result<String, String> {
    let bytes = decrypt_blob(key, blob, &note_aad(label, id))?;
    String::from_utf8(bytes).map_err(|_| "笔记内容编码无效".to_string())
}

/// 三个答案各自规范化后用换行拼接；规范化后的答案不含换行，拼接无歧义。
fn recovery_secret<'a>(answers: impl IntoIterator<Item = &'a str>) -> String {
    answers
        .into_iter()
        .map(normalize_answer)
        .collect::<Vec<_>>()
        .join("\n")
}

fn answer_matches(record: &AnswerHashRecord, answer: &str) -> Result<bool, String> {
    if record.algorithm != KDF_ALGORITHM {
        return Err("不支持的答案哈希算法".to_string());
    }

    let salt = BASE64
        .decode(&record.salt)
        .map_err(|_| "无效的答案盐值".to_string())?;
    if salt.len() != SALT_LEN {
        return Err("无效的答案盐值长度".to_string());
    }

    let expected = BASE64
        .decode(&record.hash)
        .map_err(|_| "无效的答案哈希".to_string())?;

    let normalized = Zeroizing::new(normalize_answer(answer));
    let mut actual = derive_key(
        normalized.as_str(),
        &salt,
        record.memory_kib,
        record.iterations,
        record.parallelism,
    )?;

    let matches = constant_time_eq(&actual, &expected);
    actual.zeroize();
    Ok(matches)
}

fn constant_time_eq(left: &[u8], right: &[u8]) -> bool {
    if left.len() != right.len() {
        return false;
    }

    let mut diff = 0u8;
    for (a, b) in left.iter().zip(right) {
        diff |= a ^ b;
    }
    diff == 0
}

fn normalize_answer(answer: &str) -> String {
    answer
        .split_whitespace()
        .collect::<Vec<_>>()
        .join(" ")
        .to_lowercase()
}

fn hash_answer(answer: &str) -> Result<AnswerHashRecord, String> {
    let normalized = Zeroizing::new(normalize_answer(answer));

    let mut salt = [0u8; SALT_LEN];
    OsRng.fill_bytes(&mut salt);

    let mut hash = derive_key(
        normalized.as_str(),
        &salt,
        DEFAULT_MEMORY_KIB,
        DEFAULT_ITERATIONS,
        DEFAULT_PARALLELISM,
    )?;

    let record = AnswerHashRecord {
        algorithm: KDF_ALGORITHM.to_string(),
        salt: BASE64.encode(salt),
        hash: BASE64.encode(hash),
        memory_kib: DEFAULT_MEMORY_KIB,
        iterations: DEFAULT_ITERATIONS,
        parallelism: DEFAULT_PARALLELISM,
    };

    salt.zeroize();
    hash.zeroize();

    Ok(record)
}

fn derive_key(
    password: &str,
    salt: &[u8],
    memory_kib: u32,
    iterations: u32,
    parallelism: u32,
) -> Result<[u8; KEY_LEN], String> {
    let params = Params::new(memory_kib, iterations, parallelism, Some(KEY_LEN))
        .map_err(|e| format!("无效的密钥派生参数: {e}"))?;
    let argon2 = Argon2::new(Algorithm::Argon2id, Argon2Version::V0x13, params);

    let mut key = [0u8; KEY_LEN];
    argon2
        .hash_password_into(password.as_bytes(), salt, &mut key)
        .map_err(|e| format!("密钥派生失败: {e}"))?;
    Ok(key)
}

fn encrypt_blob(
    key: &[u8; KEY_LEN],
    plaintext: &[u8],
    aad: &[u8],
) -> Result<EncryptedBlob, String> {
    let cipher = Aes256Gcm::new_from_slice(key).map_err(|_| "初始化加密器失败".to_string())?;

    let mut nonce_bytes = [0u8; NONCE_LEN];
    OsRng.fill_bytes(&mut nonce_bytes);
    let nonce = Nonce::from_slice(&nonce_bytes);

    let ciphertext = cipher
        .encrypt(
            nonce,
            Payload {
                msg: plaintext,
                aad,
            },
        )
        .map_err(|_| "加密数据失败".to_string())?;

    let blob = EncryptedBlob {
        algorithm: CIPHER_ALGORITHM.to_string(),
        nonce: BASE64.encode(nonce_bytes),
        ciphertext: BASE64.encode(ciphertext),
    };

    nonce_bytes.zeroize();
    Ok(blob)
}

fn write_atomic_private(path: &Path, contents: &[u8]) -> Result<(), String> {
    let dir = path
        .parent()
        .ok_or_else(|| "无效的数据文件路径".to_string())?;

    let mut random = [0u8; 8];
    OsRng.fill_bytes(&mut random);
    let tmp_path = dir.join(format!(
        ".vault-{}.tmp",
        BASE64.encode(random).replace(['/', '+'], "_")
    ));
    random.zeroize();

    let mut options = fs::OpenOptions::new();
    options.write(true).create_new(true);
    #[cfg(unix)]
    {
        use std::os::unix::fs::OpenOptionsExt;
        options.mode(0o600);
    }

    let mut file = options
        .open(&tmp_path)
        .map_err(|e| format!("创建临时数据文件失败: {e}"))?;

    if let Err(e) = file.write_all(contents).and_then(|_| file.sync_all()) {
        drop(file);
        let _ = fs::remove_file(&tmp_path);
        return Err(format!("写入加密数据失败: {e}"));
    }
    drop(file);

    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        if let Err(e) = fs::set_permissions(&tmp_path, fs::Permissions::from_mode(0o600)) {
            let _ = fs::remove_file(&tmp_path);
            return Err(format!("设置数据文件权限失败: {e}"));
        }
    }

    if let Err(e) = fs::rename(&tmp_path, path) {
        let _ = fs::remove_file(&tmp_path);
        return Err(format!("保存加密数据失败: {e}"));
    }

    Ok(())
}

fn decrypt_blob(key: &[u8; KEY_LEN], blob: &EncryptedBlob, aad: &[u8]) -> Result<Vec<u8>, String> {
    if blob.algorithm != CIPHER_ALGORITHM {
        return Err("不支持的加密算法".to_string());
    }

    let nonce_bytes = BASE64
        .decode(&blob.nonce)
        .map_err(|_| "无效的 nonce".to_string())?;
    let ciphertext = BASE64
        .decode(&blob.ciphertext)
        .map_err(|_| "无效的密文".to_string())?;
    if nonce_bytes.len() != NONCE_LEN {
        return Err("无效的 nonce 长度".to_string());
    }

    let cipher = Aes256Gcm::new_from_slice(key).map_err(|_| "初始化解密器失败".to_string())?;
    cipher
        .decrypt(
            Nonce::from_slice(&nonce_bytes),
            Payload {
                msg: &ciphertext,
                aad,
            },
        )
        .map_err(|_| "解密失败".to_string())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample_request() -> CreateVaultRequest {
        CreateVaultRequest {
            master_password: "correct-horse-battery".to_string(),
            security_questions: vec![
                SecurityQuestionInput {
                    question: "第一所学校？".to_string(),
                    answer: "  Morning   Hill ".to_string(),
                },
                SecurityQuestionInput {
                    question: "最爱的一本书？".to_string(),
                    answer: "山海经".to_string(),
                },
                SecurityQuestionInput {
                    question: "出生城市？".to_string(),
                    answer: "杭州".to_string(),
                },
            ],
        }
    }

    #[test]
    fn encrypts_and_hashes_vault_contents() {
        let (vault, _) = build_vault(sample_request()).unwrap();

        assert_eq!(vault.version, VAULT_VERSION);
        assert_eq!(vault.security_questions.len(), 3);

        let salt = BASE64.decode(&vault.kdf.salt).unwrap();
        let mut key = derive_key(
            "correct-horse-battery",
            &salt,
            vault.kdf.memory_kib,
            vault.kdf.iterations,
            vault.kdf.parallelism,
        )
        .unwrap();
        let data_key = decrypt_blob(&key, &vault.key_wrapper, AAD_DATA_KEY).unwrap();
        key.zeroize();
        assert_eq!(data_key.len(), KEY_LEN);

        assert_eq!(vault.security_questions[0].prompt, "第一所学校？");

        let recovery_kdf = vault.recovery_kdf.as_ref().unwrap();
        let recovery_salt = decode_kdf_salt(recovery_kdf).unwrap();
        let secret = recovery_secret(["  Morning   Hill ", "山海经", "杭州"]);
        assert_eq!(secret, "morning hill\n山海经\n杭州");
        let recovery_key = derive_kdf_key(&secret, recovery_kdf, &recovery_salt).unwrap();
        let recovered = decrypt_blob(
            &recovery_key,
            vault.recovery_wrapper.as_ref().unwrap(),
            AAD_RECOVERY_KEY,
        )
        .unwrap();
        assert_eq!(recovered, data_key);

        let answer_record = &vault.security_questions[0].answer;
        let answer_salt = BASE64.decode(&answer_record.salt).unwrap();
        let normalized = normalize_answer("  Morning   Hill ");
        assert_eq!(normalized, "morning hill");
        let mut expected = derive_key(
            &normalized,
            &answer_salt,
            answer_record.memory_kib,
            answer_record.iterations,
            answer_record.parallelism,
        )
        .unwrap();
        assert_eq!(BASE64.encode(expected), answer_record.hash);
        expected.zeroize();

        let wrong_salt = BASE64.decode(&vault.kdf.salt).unwrap();
        let wrong_key = derive_key(
            "wrong-password-123",
            &wrong_salt,
            vault.kdf.memory_kib,
            vault.kdf.iterations,
            vault.kdf.parallelism,
        )
        .unwrap();
        assert!(decrypt_blob(&wrong_key, &vault.key_wrapper, AAD_DATA_KEY).is_err());
    }

    #[test]
    fn rejects_invalid_input_and_existing_vault() {
        let mut request = sample_request();
        request.master_password = "   ".to_string();
        assert!(build_vault(request).is_err());

        let mut request = sample_request();
        request.security_questions.pop();
        assert!(build_vault(request).is_err());

        let dir = std::env::temp_dir().join(format!(
            "crypticnote-test-{}-{}",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        ));
        create_vault_in_dir(&dir, sample_request()).unwrap();
        let path = dir.join(VAULT_FILE_NAME);
        assert!(path.exists());
        let saved: serde_json::Value = serde_json::from_slice(&fs::read(&path).unwrap()).unwrap();
        assert_eq!(saved["version"], 2);
        assert!(saved.get("masterPassword").is_none());
        assert!(saved.get("recoveryWrapper").is_some());

        assert!(create_vault_in_dir(&dir, sample_request()).is_err());
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn unlocks_with_correct_password_only() {
        let dir = std::env::temp_dir().join(format!(
            "crypticnote-test-unlock-{}-{}",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        ));
        create_vault_in_dir(&dir, sample_request()).unwrap();
        let path = dir.join(VAULT_FILE_NAME);

        unlock_vault_at(
            &path,
            UnlockVaultRequest {
                master_password: "correct-horse-battery".to_string(),
            },
        )
        .unwrap();

        let err = unlock_vault_at(
            &path,
            UnlockVaultRequest {
                master_password: "wrong-password-123".to_string(),
            },
        )
        .unwrap_err();
        assert_eq!(err, "主密码错误");

        assert!(
            unlock_vault_at(
                &path,
                UnlockVaultRequest {
                    master_password: "   ".to_string(),
                },
            )
            .is_err()
        );

        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn verifies_security_answers_only_when_all_match() {
        let dir = std::env::temp_dir().join(format!(
            "crypticnote-test-answers-{}-{}",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        ));
        create_vault_in_dir(&dir, sample_request()).unwrap();
        let path = dir.join(VAULT_FILE_NAME);

        let prompts: Vec<String> = read_vault(&path)
            .unwrap()
            .security_questions
            .into_iter()
            .map(|record| record.prompt)
            .collect();
        assert_eq!(
            prompts,
            vec!["第一所学校？", "最爱的一本书？", "出生城市？"]
        );

        // 答案规范化：空白折叠、大小写不敏感。
        verify_answers_at(
            &path,
            VerifyAnswersRequest {
                answers: vec![
                    " morning HILL ".to_string(),
                    "山海经".to_string(),
                    "杭州".to_string(),
                ],
            },
        )
        .unwrap();

        let err = verify_answers_at(
            &path,
            VerifyAnswersRequest {
                answers: vec![
                    "morning hill".to_string(),
                    "山海经".to_string(),
                    "上海".to_string(),
                ],
            },
        )
        .unwrap_err();
        assert_eq!(err, "安全问题答案不正确");

        assert!(
            verify_answers_at(
                &path,
                VerifyAnswersRequest {
                    answers: vec![
                        "morning hill".to_string(),
                        "   ".to_string(),
                        "杭州".to_string(),
                    ],
                },
            )
            .is_err()
        );

        assert!(
            verify_answers_at(
                &path,
                VerifyAnswersRequest {
                    answers: vec!["morning hill".to_string()],
                },
            )
            .is_err()
        );

        let _ = fs::remove_dir_all(&dir);
    }

    fn new_questions() -> Vec<SecurityQuestionInput> {
        vec![
            SecurityQuestionInput {
                question: "新的问题一？".to_string(),
                answer: "新答案一".to_string(),
            },
            SecurityQuestionInput {
                question: "新的问题二？".to_string(),
                answer: "新答案二".to_string(),
            },
            SecurityQuestionInput {
                question: "新的问题三？".to_string(),
                answer: "新答案三".to_string(),
            },
        ]
    }

    #[test]
    fn resets_password_without_changing_data_key() {
        let dir = std::env::temp_dir().join(format!(
            "crypticnote-test-reset-{}-{}",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        ));
        create_vault_in_dir(&dir, sample_request()).unwrap();
        let path = dir.join(VAULT_FILE_NAME);

        let before = read_vault(&path).unwrap();
        let before_salt = decode_kdf_salt(&before.kdf).unwrap();
        let before_key =
            derive_kdf_key("correct-horse-battery", &before.kdf, &before_salt).unwrap();
        let before_data_key = decrypt_blob(&before_key, &before.key_wrapper, AAD_DATA_KEY).unwrap();

        // 答案错误时拒绝重置，原主密码仍然有效。
        let err = reset_vault_at(
            &path,
            ResetVaultRequest {
                answers: vec![
                    "morning hill".to_string(),
                    "山海经".to_string(),
                    "北京".to_string(),
                ],
                master_password: "new-master-password".to_string(),
                security_questions: new_questions(),
            },
        )
        .unwrap_err();
        assert_eq!(err, "安全问题答案不正确");
        unlock_vault_at(
            &path,
            UnlockVaultRequest {
                master_password: "correct-horse-battery".to_string(),
            },
        )
        .unwrap();

        // 正确答案可重置主密码与安全问题，且数据密钥保持不变。
        reset_vault_at(
            &path,
            ResetVaultRequest {
                answers: vec![
                    "  MORNING hill ".to_string(),
                    "山海经".to_string(),
                    "杭州".to_string(),
                ],
                master_password: "new-master-password".to_string(),
                security_questions: new_questions(),
            },
        )
        .unwrap();

        assert!(
            unlock_vault_at(
                &path,
                UnlockVaultRequest {
                    master_password: "correct-horse-battery".to_string(),
                },
            )
            .is_err()
        );
        unlock_vault_at(
            &path,
            UnlockVaultRequest {
                master_password: "new-master-password".to_string(),
            },
        )
        .unwrap();

        let after = read_vault(&path).unwrap();
        let after_salt = decode_kdf_salt(&after.kdf).unwrap();
        let after_key = derive_kdf_key("new-master-password", &after.kdf, &after_salt).unwrap();
        let after_data_key = decrypt_blob(&after_key, &after.key_wrapper, AAD_DATA_KEY).unwrap();
        assert_eq!(after_data_key, before_data_key);
        assert_eq!(after.security_questions[0].prompt, "新的问题一？");

        // 旧答案失效，新答案可验证。
        assert!(
            verify_answers_at(
                &path,
                VerifyAnswersRequest {
                    answers: vec![
                        "morning hill".to_string(),
                        "山海经".to_string(),
                        "杭州".to_string(),
                    ],
                },
            )
            .is_err()
        );
        verify_answers_at(
            &path,
            VerifyAnswersRequest {
                answers: vec![
                    "新答案一".to_string(),
                    "新答案二".to_string(),
                    "新答案三".to_string(),
                ],
            },
        )
        .unwrap();

        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn resets_legacy_v1_by_rebuilding_vault() {
        let dir = std::env::temp_dir().join(format!(
            "crypticnote-test-legacy-{}-{}",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        ));
        create_vault_in_dir(&dir, sample_request()).unwrap();
        let path = dir.join(VAULT_FILE_NAME);

        let mut saved: serde_json::Value =
            serde_json::from_slice(&fs::read(&path).unwrap()).unwrap();
        saved["version"] = serde_json::json!(LEGACY_VAULT_VERSION);
        let object = saved.as_object_mut().unwrap();
        object.remove("recoveryKdf");
        object.remove("recoveryWrapper");
        fs::write(&path, serde_json::to_vec(&saved).unwrap()).unwrap();

        unlock_vault_at(
            &path,
            UnlockVaultRequest {
                master_password: "correct-horse-battery".to_string(),
            },
        )
        .unwrap();

        let answers = vec![
            "morning hill".to_string(),
            "山海经".to_string(),
            "杭州".to_string(),
        ];
        verify_answers_at(&path, VerifyAnswersRequest { answers }).unwrap();

        // 旧版 vault 无恢复密钥：验证答案通过后重建为新 vault。
        reset_vault_at(
            &path,
            ResetVaultRequest {
                answers: vec![
                    "morning hill".to_string(),
                    "山海经".to_string(),
                    "杭州".to_string(),
                ],
                master_password: "new-master-password".to_string(),
                security_questions: new_questions(),
            },
        )
        .unwrap();

        assert!(
            unlock_vault_at(
                &path,
                UnlockVaultRequest {
                    master_password: "correct-horse-battery".to_string(),
                },
            )
            .is_err()
        );
        unlock_vault_at(
            &path,
            UnlockVaultRequest {
                master_password: "new-master-password".to_string(),
            },
        )
        .unwrap();

        let rebuilt = read_vault(&path).unwrap();
        assert_eq!(rebuilt.version, VAULT_VERSION);
        assert!(rebuilt.recovery_wrapper.is_some());
        assert_eq!(rebuilt.security_questions[0].prompt, "新的问题一？");

        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn notes_are_encrypted_and_survive_password_reset() {
        let dir = std::env::temp_dir().join(format!(
            "crypticnote-test-notes-{}-{}",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        ));
        let data_key = create_vault_in_dir(&dir, sample_request()).unwrap();
        let path = dir.join(VAULT_FILE_NAME);

        let created = save_note_at(
            &path,
            &data_key,
            SaveNoteRequest {
                id: None,
                title: "日记".to_string(),
                body: "今天下雨，宜读书。".to_string(),
            },
        )
        .unwrap();

        // 磁盘上的 vault.json 不应出现笔记明文。
        let raw = fs::read_to_string(&path).unwrap();
        assert!(!raw.contains("日记"));
        assert!(!raw.contains("今天下雨"));
        assert!(!raw.contains("今天下雨，宜读书。"));

        assert_eq!(
            read_note_at(&path, &data_key, &created.id).unwrap(),
            "今天下雨，宜读书。"
        );
        let listed = list_notes_at(&path, &data_key).unwrap();
        assert_eq!(listed.len(), 1);
        assert_eq!(listed[0].title, "日记");

        // 更新已有笔记，不会产生新条目。
        save_note_at(
            &path,
            &data_key,
            SaveNoteRequest {
                id: Some(created.id.clone()),
                title: "日记（二）".to_string(),
                body: "雨停了。".to_string(),
            },
        )
        .unwrap();
        assert_eq!(list_notes_at(&path, &data_key).unwrap().len(), 1);
        assert_eq!(
            read_note_at(&path, &data_key, &created.id).unwrap(),
            "雨停了。"
        );

        // 错误密钥无法解密。
        assert!(read_note_at(&path, &[7u8; KEY_LEN], &created.id).is_err());

        // 重置主密码后数据密钥不变，笔记仍可解密。
        reset_vault_at(
            &path,
            ResetVaultRequest {
                answers: vec![
                    "morning hill".to_string(),
                    "山海经".to_string(),
                    "杭州".to_string(),
                ],
                master_password: "new-master-password".to_string(),
                security_questions: new_questions(),
            },
        )
        .unwrap();
        assert_eq!(
            read_note_at(&path, &data_key, &created.id).unwrap(),
            "雨停了。"
        );

        delete_note_at(&path, &created.id).unwrap();
        assert!(list_notes_at(&path, &data_key).unwrap().is_empty());
        assert!(delete_note_at(&path, &created.id).is_err());

        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn exports_plaintext_note_readable_without_password() {
        let dir = std::env::temp_dir().join(format!(
            "crypticnote-test-export-{}-{}",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        ));
        let data_key = create_vault_in_dir(&dir, sample_request()).unwrap();
        let path = dir.join(VAULT_FILE_NAME);

        let created = save_note_at(
            &path,
            &data_key,
            SaveNoteRequest {
                id: None,
                title: "旅行计划".to_string(),
                body: "## 周末\n\n- 登山\n- 看书".to_string(),
            },
        )
        .unwrap();

        let export_path = dir.join("旅行计划.md");
        export_note_at(&path, &data_key, &created.id, &export_path).unwrap();

        let exported = fs::read_to_string(&export_path).unwrap();
        assert!(exported.contains("旅行计划"));
        assert!(exported.contains("## 周末"));
        assert!(exported.contains("- 登山"));

        // 错误的密钥无法导出笔记；不存在的笔记也不能导出。
        assert!(export_note_at(&path, &[9u8; KEY_LEN], &created.id, &export_path).is_err());
        assert!(
            export_note_at(&path, &data_key, "missing", &export_path).is_err()
        );

        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn imports_notes_and_encrypts_before_storing() {
        let dir = std::env::temp_dir().join(format!(
            "crypticnote-test-import-{}-{}",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        ));
        let data_key = create_vault_in_dir(&dir, sample_request()).unwrap();
        let path = dir.join(VAULT_FILE_NAME);

        let markdown_path = dir.join("导入的笔记.md");
        fs::write(
            &markdown_path,
            "# 导出格式\n\n第一行\n第二行\n",
        )
        .unwrap();
        let plain_path = dir.join("随手记.txt");
        fs::write(&plain_path, "没有标题的纯文本").unwrap();

        let imported = import_note_files_at(
            &path,
            &data_key,
            &[markdown_path.clone(), plain_path.clone()],
        )
        .unwrap();
        assert_eq!(imported.len(), 2);
        assert_eq!(imported[0].title, "导出格式");
        assert_eq!(imported[1].title, "随手记");

        // 导入后的笔记正文与标题都只以密文形式进入 vault.json。
        let raw_vault = fs::read_to_string(&path).unwrap();
        assert!(!raw_vault.contains("导出格式"));
        assert!(!raw_vault.contains("第一行"));
        assert!(!raw_vault.contains("没有标题的纯文本"));
        assert!(!raw_vault.contains("随手记"));

        // 只有持有正确数据密钥（由主密码解锁后得到）才能读回明文。
        assert_eq!(
            read_note_at(&path, &data_key, &imported[0].id).unwrap(),
            "第一行\n第二行\n"
        );
        assert_eq!(
            read_note_at(&path, &data_key, &imported[1].id).unwrap(),
            "没有标题的纯文本"
        );
        assert!(read_note_at(&path, &[3u8; KEY_LEN], &imported[0].id).is_err());

        // 导入的笔记同样能通过导出命令还原为明文文件。
        let export_path = dir.join("再次导出.md");
        export_note_at(&path, &data_key, &imported[0].id, &export_path).unwrap();
        let exported = fs::read_to_string(&export_path).unwrap();
        assert!(exported.contains("# 导出格式"));
        assert!(exported.contains("第一行\n第二行\n"));

        // 空列表与不存在的文件会报错。
        assert!(import_note_files_at(&path, &data_key, &[]).is_err());
        assert!(
            import_note_files_at(&path, &data_key, &[dir.join("missing.md")]).is_err()
        );

        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn imported_notes_survive_password_reset() {
        let dir = std::env::temp_dir().join(format!(
            "crypticnote-test-import-reset-{}-{}",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        ));
        let data_key = create_vault_in_dir(&dir, sample_request()).unwrap();
        let path = dir.join(VAULT_FILE_NAME);

        let import_path = dir.join("导入.md");
        fs::write(&import_path, "# 导入后重置\n\n内容仍可读").unwrap();
        let imported = import_note_files_at(&path, &data_key, &[import_path]).unwrap();

        reset_vault_at(
            &path,
            ResetVaultRequest {
                answers: vec![
                    "morning hill".to_string(),
                    "山海经".to_string(),
                    "杭州".to_string(),
                ],
                master_password: "new-master-password".to_string(),
                security_questions: new_questions(),
            },
        )
        .unwrap();

        let unlocked_key = unlock_vault_at(
            &path,
            UnlockVaultRequest {
                master_password: "new-master-password".to_string(),
            },
        )
        .unwrap();
        assert_eq!(
            read_note_at(&path, &unlocked_key, &imported[0].id).unwrap(),
            "内容仍可读"
        );

        let _ = fs::remove_dir_all(&dir);
    }
}
