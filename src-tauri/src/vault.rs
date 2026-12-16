use std::fs;
use std::io::Write;
use std::path::{Path, PathBuf};

use aes_gcm::aead::{Aead, KeyInit, Payload};
use aes_gcm::{Aes256Gcm, Nonce};
use argon2::{Algorithm, Argon2, Params, Version as Argon2Version};
use base64::Engine as _;
use base64::engine::general_purpose::STANDARD as BASE64;
use rand::RngCore;
use rand::rngs::OsRng;
use serde::{Deserialize, Serialize};
use tauri::{AppHandle, Manager};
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

// OWASP 推荐的 Argon2id 最低参数（19 MiB 内存，2 次迭代）。
const DEFAULT_MEMORY_KIB: u32 = 19_456;
const DEFAULT_ITERATIONS: u32 = 2;
const DEFAULT_PARALLELISM: u32 = 1;

const AAD_DATA_KEY: &[u8] = b"crypticnote:v1:data-key";
const AAD_RECOVERY_KEY: &[u8] = b"crypticnote:v2:recovery-key";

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
pub fn create_vault(app: AppHandle, request: CreateVaultRequest) -> Result<(), String> {
    let dir = app_data_dir(&app)?;
    create_vault_in_dir(&dir, request)
}

#[tauri::command]
pub fn unlock_vault(app: AppHandle, request: UnlockVaultRequest) -> Result<(), String> {
    let path = vault_path(&app)?;
    unlock_vault_at(&path, request)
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
pub fn reset_vault(app: AppHandle, request: ResetVaultRequest) -> Result<(), String> {
    let path = vault_path(&app)?;
    reset_vault_at(&path, request)
}

fn vault_path(app: &AppHandle) -> Result<PathBuf, String> {
    Ok(app_data_dir(app)?.join(VAULT_FILE_NAME))
}

fn app_data_dir(app: &AppHandle) -> Result<PathBuf, String> {
    app.path()
        .app_data_dir()
        .map_err(|e| format!("无法获取应用数据目录: {e}"))
}

fn create_vault_in_dir(dir: &Path, request: CreateVaultRequest) -> Result<(), String> {
    let path = dir.join(VAULT_FILE_NAME);
    if path.exists() {
        return Err("加密笔记本已存在，无法重复创建".to_string());
    }

    let vault = build_vault(request)?;
    let json = serde_json::to_vec_pretty(&vault).map_err(|e| format!("序列化加密数据失败: {e}"))?;

    fs::create_dir_all(dir).map_err(|e| format!("创建应用数据目录失败: {e}"))?;
    write_atomic_private(&path, &json)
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

fn unlock_vault_at(path: &Path, request: UnlockVaultRequest) -> Result<(), String> {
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
        Ok(mut data_key) => {
            data_key.zeroize();
            Ok(())
        }
        Err(_) => Err("主密码错误".to_string()),
    }
}

fn build_vault(request: CreateVaultRequest) -> Result<VaultFile, String> {
    validate_request(&request)?;

    // 随机数据密钥用于加密笔记本正文；主密码与安全问题答案各自包裹同一把数据密钥，
    // 因此重置主密码时无需解密笔记内容，也不会丢失数据。
    let mut data_key = Zeroizing::new([0u8; KEY_LEN]);
    OsRng.fill_bytes(&mut *data_key);

    build_vault_record(request, &data_key)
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
        return Err(format!("请回答全部 {EXPECTED_SECURITY_QUESTIONS} 个安全问题"));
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

fn reset_vault_at(path: &Path, request: ResetVaultRequest) -> Result<(), String> {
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
    let new_vault = match recovered_key.as_deref() {
        Some(data_key) => build_vault_record(build_request, data_key)?,
        None => build_vault(build_request)?,
    };
    let json = serde_json::to_vec_pretty(&new_vault)
        .map_err(|e| format!("序列化加密数据失败: {e}"))?;
    write_atomic_private(path, &json)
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
        let vault = build_vault(sample_request()).unwrap();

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

        assert!(unlock_vault_at(
            &path,
            UnlockVaultRequest {
                master_password: "   ".to_string(),
            },
        )
        .is_err());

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
        assert_eq!(prompts, vec!["第一所学校？", "最爱的一本书？", "出生城市？"]);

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

        assert!(verify_answers_at(
            &path,
            VerifyAnswersRequest {
                answers: vec![
                    "morning hill".to_string(),
                    "   ".to_string(),
                    "杭州".to_string(),
                ],
            },
        )
        .is_err());

        assert!(verify_answers_at(
            &path,
            VerifyAnswersRequest {
                answers: vec!["morning hill".to_string()],
            },
        )
        .is_err());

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
        let before_key = derive_kdf_key("correct-horse-battery", &before.kdf, &before_salt).unwrap();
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

        assert!(unlock_vault_at(
            &path,
            UnlockVaultRequest {
                master_password: "correct-horse-battery".to_string(),
            },
        )
        .is_err());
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
        assert!(verify_answers_at(
            &path,
            VerifyAnswersRequest {
                answers: vec![
                    "morning hill".to_string(),
                    "山海经".to_string(),
                    "杭州".to_string(),
                ],
            },
        )
        .is_err());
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

        assert!(unlock_vault_at(
            &path,
            UnlockVaultRequest {
                master_password: "correct-horse-battery".to_string(),
            },
        )
        .is_err());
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
}
