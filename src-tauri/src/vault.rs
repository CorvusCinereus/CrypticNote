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
const VAULT_VERSION: u32 = 1;
const KDF_ALGORITHM: &str = "argon2id";
const CIPHER_ALGORITHM: &str = "aes-256-gcm";

const SALT_LEN: usize = 16;
const KEY_LEN: usize = 32;
const NONCE_LEN: usize = 12;

const MIN_PASSWORD_CHARS: usize = 12;
const MAX_PASSWORD_BYTES: usize = 1024;
const EXPECTED_SECURITY_QUESTIONS: usize = 3;
const MAX_QUESTION_CHARS: usize = 200;
const MAX_ANSWER_CHARS: usize = 200;

// OWASP 推荐的 Argon2id 最低参数（19 MiB 内存，2 次迭代）。
const DEFAULT_MEMORY_KIB: u32 = 19_456;
const DEFAULT_ITERATIONS: u32 = 2;
const DEFAULT_PARALLELISM: u32 = 1;

const AAD_DATA_KEY: &[u8] = b"crypticnote:v1:data-key";
const AAD_QUESTION_PREFIX: &str = "crypticnote:v1:security-question";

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

#[derive(Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
struct VaultFile {
    version: u32,
    kdf: KdfRecord,
    key_wrapper: EncryptedBlob,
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
    question: EncryptedBlob,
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

fn unlock_vault_at(path: &Path, request: UnlockVaultRequest) -> Result<(), String> {
    let master_password = Zeroizing::new(request.master_password);
    if master_password.trim().is_empty() {
        return Err("主密码不能为空".to_string());
    }
    if master_password.len() > MAX_PASSWORD_BYTES {
        return Err("主密码过长".to_string());
    }

    let bytes = fs::read(path).map_err(|e| format!("读取加密笔记本失败: {e}"))?;
    let vault: VaultFile =
        serde_json::from_slice(&bytes).map_err(|e| format!("加密笔记本格式无效: {e}"))?;

    if vault.version != VAULT_VERSION {
        return Err("不支持的加密笔记本版本".to_string());
    }
    if vault.kdf.algorithm != KDF_ALGORITHM {
        return Err("不支持的密钥派生算法".to_string());
    }

    let salt = BASE64
        .decode(&vault.kdf.salt)
        .map_err(|_| "无效的密钥盐值".to_string())?;
    if salt.len() != SALT_LEN {
        return Err("无效的密钥盐值长度".to_string());
    }

    let mut kek = derive_key(
        master_password.as_str(),
        &salt,
        vault.kdf.memory_kib,
        vault.kdf.iterations,
        vault.kdf.parallelism,
    )?;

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

    let master_password = Zeroizing::new(request.master_password);

    let mut kdf_salt = [0u8; SALT_LEN];
    OsRng.fill_bytes(&mut kdf_salt);

    let mut kek = derive_key(
        master_password.as_str(),
        &kdf_salt,
        DEFAULT_MEMORY_KIB,
        DEFAULT_ITERATIONS,
        DEFAULT_PARALLELISM,
    )?;

    // 随机数据密钥用于加密笔记本正文与安全问题。
    // 只有用主密码派生出的 KEK 才能解开它，因此主密码本身不需要可逆保存。
    let mut data_key = [0u8; KEY_LEN];
    OsRng.fill_bytes(&mut data_key);

    let key_wrapper = encrypt_blob(&kek, &data_key, AAD_DATA_KEY)?;

    let mut security_questions = Vec::with_capacity(request.security_questions.len());
    for (index, qa) in request.security_questions.into_iter().enumerate() {
        let question = qa.question.trim().to_string();
        let aad = format!("{AAD_QUESTION_PREFIX}:{index}");
        let encrypted_question = encrypt_blob(&data_key, question.as_bytes(), aad.as_bytes())?;
        let answer_hash = hash_answer(qa.answer.trim())?;

        security_questions.push(SecurityQuestionRecord {
            question: encrypted_question,
            answer: answer_hash,
        });
    }

    let kdf_salt_encoded = BASE64.encode(kdf_salt);
    kdf_salt.zeroize();
    kek.zeroize();
    data_key.zeroize();

    Ok(VaultFile {
        version: VAULT_VERSION,
        kdf: KdfRecord {
            algorithm: KDF_ALGORITHM.to_string(),
            salt: kdf_salt_encoded,
            memory_kib: DEFAULT_MEMORY_KIB,
            iterations: DEFAULT_ITERATIONS,
            parallelism: DEFAULT_PARALLELISM,
        },
        key_wrapper,
        security_questions,
    })
}

fn validate_request(request: &CreateVaultRequest) -> Result<(), String> {
    if request.master_password.trim().is_empty() {
        return Err("主密码不能为空".to_string());
    }
    if request.master_password.chars().count() < MIN_PASSWORD_CHARS {
        return Err(format!("主密码至少需要 {MIN_PASSWORD_CHARS} 位"));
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
        let data_key: [u8; KEY_LEN] = data_key.try_into().unwrap();

        let aad = format!("{AAD_QUESTION_PREFIX}:0");
        let question = decrypt_blob(
            &data_key,
            &vault.security_questions[0].question,
            aad.as_bytes(),
        )
        .unwrap();
        assert_eq!(String::from_utf8(question).unwrap(), "第一所学校？");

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
        request.master_password = "short".to_string();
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
        assert_eq!(saved["version"], 1);
        assert!(saved.get("masterPassword").is_none());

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
}
