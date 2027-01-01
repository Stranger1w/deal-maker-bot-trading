// AES-GCM encryption for Binance credentials and exchange API signing.
// Server-side only - secrets never leave the Rust layer.

use aes_gcm::{
    aead::{Aead, KeyInit, OsRng},
    Aes256Gcm, Nonce,
};
use base64::{engine::general_purpose, Engine as _};
use hmac::{Hmac, Mac};
use sha2::{Digest, Sha256, Sha512};
use std::env;
use tauri::command;

// Re-export RngCore for aes_gcm::aead::OsRng.fill_bytes()
use aes_gcm::aead::rand_core::RngCore;


type HmacSha256 = Hmac<Sha256>;
type HmacSha512 = Hmac<Sha512>;

const KEY_SIZE: usize = 32;
const NONCE_SIZE: usize = 12;

fn get_encryption_key() -> anyhow::Result<[u8; KEY_SIZE]> {
    let raw = env::var("CREDENTIALS_ENCRYPTION_KEY")
        .map_err(|_| anyhow::anyhow!("CREDENTIALS_ENCRYPTION_KEY missing"))?;

    let mut hasher = Sha256::new();
    hasher.update(raw.as_bytes());
    let result = hasher.finalize();
    let mut key = [0u8; KEY_SIZE];
    key.copy_from_slice(&result[..KEY_SIZE]);
    Ok(key)
}

fn get_previous_encryption_key() -> Option<[u8; KEY_SIZE]> {
    let raw = env::var("CREDENTIALS_ENCRYPTION_KEY_PREVIOUS").ok()?;
    let mut hasher = Sha256::new();
    hasher.update(raw.as_bytes());
    let result = hasher.finalize();
    let mut key = [0u8; KEY_SIZE];
    key.copy_from_slice(&result[..KEY_SIZE]);
    Some(key)
}

#[command]
pub fn encrypt_secret(plaintext: String) -> Result<String, String> {
    let key_bytes = get_encryption_key().map_err(|e| e.to_string())?;
    let cipher = Aes256Gcm::new(&key_bytes.into());

    let mut nonce_bytes = [0u8; NONCE_SIZE];
    OsRng.fill_bytes(&mut nonce_bytes);
    let nonce = Nonce::from_slice(&nonce_bytes);

    let ciphertext = cipher
        .encrypt(nonce, plaintext.as_bytes())
        .map_err(|e| format!("Encryption failed: {}", e))?;

    // Pack nonce + ciphertext
    let mut packed = Vec::with_capacity(NONCE_SIZE + ciphertext.len());
    packed.extend_from_slice(&nonce_bytes);
    packed.extend_from_slice(&ciphertext);

    Ok(general_purpose::STANDARD.encode(packed))
}

fn decrypt_with_key(key_bytes: &[u8; KEY_SIZE], payload: &str) -> anyhow::Result<String> {
    let packed = general_purpose::STANDARD
        .decode(payload)
        .map_err(|e| anyhow::anyhow!("Base64 decode failed: {}", e))?;

    if packed.len() < NONCE_SIZE {
        anyhow::bail!("Invalid payload: too short");
    }

    let (nonce_bytes, ciphertext) = packed.split_at(NONCE_SIZE);
    let nonce = Nonce::from_slice(nonce_bytes);
    let cipher = Aes256Gcm::new(key_bytes.into());

    let plaintext = cipher
        .decrypt(nonce, ciphertext)
        .map_err(|e| anyhow::anyhow!("Decryption failed: {}", e))?;

    String::from_utf8(plaintext).map_err(|e| anyhow::anyhow!("UTF-8 decode failed: {}", e))
}

#[command]
pub fn decrypt_secret(payload: String) -> Result<String, String> {
    // Try current key first
    let key_bytes = get_encryption_key().map_err(|e| e.to_string())?;

    match decrypt_with_key(&key_bytes, &payload) {
        Ok(plaintext) => Ok(plaintext),
        Err(_) => {
            // Try previous key (rotation support)
            if let Some(prev_key) = get_previous_encryption_key() {
                decrypt_with_key(&prev_key, &payload).map_err(|e| e.to_string())
            } else {
                Err("Decryption failed with both current and previous keys".to_string())
            }
        }
    }
}

// HMAC-SHA256 for Binance/Bybit
#[command]
pub async fn sign_binance_query(query: String, api_secret: String) -> Result<String, String> {
    let mut mac = <HmacSha256 as KeyInit>::new_from_slice(api_secret.as_bytes())
        .map_err(|e| format!("Invalid key: {}", e))?;
    mac.update(query.as_bytes());
    let result = mac.finalize().into_bytes();
    Ok(hex::encode(result))
}

// OKX signing: HMAC_SHA256(timestamp + method + requestPath + body, secretKey)
#[command]
pub async fn sign_okx_query(
    query: String,
    api_secret: String,
    timestamp: String,
    method: String,
    path: String,
) -> Result<String, String> {
    let message = format!("{}{}{}{}", timestamp, method, path, query);
    let mut mac = <HmacSha256 as KeyInit>::new_from_slice(api_secret.as_bytes())
        .map_err(|e| format!("Invalid key: {}", e))?;
    mac.update(message.as_bytes());
    let result = mac.finalize().into_bytes();
    Ok(hex::encode(result))
}

// Bybit uses same as Binance
#[command]
pub async fn sign_bybit_query(query: String, api_secret: String) -> Result<String, String> {
    sign_binance_query(query, api_secret).await
}

// Coinbase: HMAC-SHA256 with base64-encoded secret
#[command]
pub async fn sign_coinbase_query(
    timestamp: String,
    method: String,
    request_path: String,
    body: String,
    api_secret: String,
) -> Result<String, String> {
    let message = format!("{}{}{}{}", timestamp, method, request_path, body);

    let secret_bytes = general_purpose::STANDARD
        .decode(&api_secret)
        .map_err(|e| format!("Base64 decode failed: {}", e))?;

    let mut mac = <HmacSha256 as KeyInit>::new_from_slice(&secret_bytes)
        .map_err(|e| format!("Invalid key: {}", e))?;
    mac.update(message.as_bytes());
    let result = mac.finalize().into_bytes();
    Ok(general_purpose::STANDARD.encode(result))
}

// Kraken: HMAC-SHA512 with base64-encoded secret
#[command]
pub async fn sign_kraken_query(
    nonce: String,
    _path: String,
    body: String,
    api_secret: String,
) -> Result<String, String> {
    // Build post data: nonce + URL-encoded body
    let mut post_data = format!("nonce={}", nonce);
    if !body.is_empty() {
        // Parse body as URL-encoded and append
        for pair in body.split('&') {
            if let Some((k, v)) = pair.split_once('=') {
                post_data.push('&');
                post_data.push_str(k);
                post_data.push('=');
                post_data.push_str(v);
            }
        }
    }

    let message = format!("{}{}", nonce, post_data);

    let secret_bytes = general_purpose::STANDARD
        .decode(&api_secret)
        .map_err(|e| format!("Base64 decode failed: {}", e))?;

    let mut mac = <HmacSha512 as KeyInit>::new_from_slice(&secret_bytes)
        .map_err(|e| format!("Invalid key: {}", e))?;
    mac.update(message.as_bytes());
    let result = mac.finalize().into_bytes();
    Ok(general_purpose::STANDARD.encode(result))
}