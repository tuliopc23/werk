use std::num::NonZeroU32;
use std::time::Duration;

use base64::Engine as _;
use base64::engine::general_purpose::URL_SAFE_NO_PAD;
use qrcode::QrCode;
use ring::aead::{AES_256_GCM, Aad, LessSafeKey, Nonce, UnboundKey};
use ring::pbkdf2;
use ring::rand::{SecureRandom, SystemRandom};
use serde::{Deserialize, Serialize, de::DeserializeOwned};
use url::Url;

use crate::CoreError;

/// Crockford Base32 alphabet matching `packages/web/src/lib/party/invite.ts`.
pub const CROCKFORD_ALPHABET: &[u8; 32] = b"0123456789ABCDEFGHJKMNPQRSTVWXYZ";
pub const CODE_LENGTH: usize = 10;
pub const PAIR_SALT: &[u8] = b"werk-pair-2";
pub const PAIR_ITERATIONS: u32 = 600_000;
pub const PAIR_POLL_INTERVAL: Duration = Duration::from_secs(2);
pub const PAIR_TTL: Duration = Duration::from_secs(5 * 60);

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DerivedCodeKeys {
    /// 16-byte relay ID encoded as 22-char base64url (no padding).
    pub id: String,
    /// 32-byte AES-256-GCM key.
    pub key: [u8; 32],
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum PairState {
    Empty,
    Waiting,
    Taken,
    SignedIn,
    Failed,
}

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PairSettings {
    pub theme: Option<String>,
    pub sound: Option<bool>,
    pub quality: Option<u64>,
    pub back: Option<String>,
    pub dialogue_boost: Option<u8>,
    pub night_mode: Option<bool>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct PairPayload {
    pub v: u8,
    pub base: String,
    pub name: String,
    pub logo: Option<String>,
    pub username: String,
    pub password: String,
    #[serde(default)]
    pub settings: Option<PairSettings>,
}

/// Bit-matrix for rendering a crisp vector QR code in Slint without image blur.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct QrMatrix {
    pub size: usize,
    pub modules: Vec<bool>,
}

/// Generates a 10-character Crockford Base32 pairing code using `ring::rand::SystemRandom`.
pub fn new_code() -> Result<String, CoreError> {
    let rng = SystemRandom::new();
    let mut bytes = [0u8; CODE_LENGTH];
    rng.fill(&mut bytes)
        .map_err(|_| CoreError::Crypto("rng failure".into()))?;
    let mut out = String::with_capacity(CODE_LENGTH);
    for b in bytes {
        out.push(CROCKFORD_ALPHABET[(b & 31) as usize] as char);
    }
    Ok(out)
}

/// Normalises user input: uppercase, strips whitespace/dashes, maps O->0 and I/L->1.
pub fn normalise_code(input: &str) -> Option<String> {
    let mut out = String::with_capacity(CODE_LENGTH);
    for ch in input.chars() {
        if ch.is_whitespace() || ch == '-' {
            continue;
        }
        let mapped = match ch.to_ascii_uppercase() {
            'O' => '0',
            'I' | 'L' => '1',
            c => c,
        };
        if !mapped.is_ascii() || !CROCKFORD_ALPHABET.contains(&(mapped as u8)) {
            return None;
        }
        out.push(mapped);
    }
    if out.len() == CODE_LENGTH {
        Some(out)
    } else {
        None
    }
}

pub fn format_code(code: &str) -> String {
    if code.len() == CODE_LENGTH {
        format!("{}-{}", &code[..5], &code[5..])
    } else {
        code.to_owned()
    }
}

pub fn pair_link(pair_page_url: &str, code: &str) -> String {
    let trimmed = pair_page_url.trim_end_matches('/');
    format!("{trimmed}/#/pair?c={code}")
}

/// Derives 16-byte relay ID + 32-byte AES-256 key via PBKDF2-HMAC-SHA256.
/// Byte-for-byte compatible with `codeKeys()` in `packages/web/src/lib/party/crypto.ts`.
pub fn derive_code_keys(code: &str, salt: &[u8], iterations: u32) -> DerivedCodeKeys {
    let mut bits = [0u8; 48];
    let iters = NonZeroU32::new(iterations.max(1)).expect("non-zero iterations");
    pbkdf2::derive(
        pbkdf2::PBKDF2_HMAC_SHA256,
        iters,
        salt,
        code.as_bytes(),
        &mut bits,
    );
    let id = URL_SAFE_NO_PAD.encode(&bits[..16]);
    let mut key = [0u8; 32];
    key.copy_from_slice(&bits[16..48]);
    DerivedCodeKeys { id, key }
}

pub fn pair_keys(code: &str) -> DerivedCodeKeys {
    derive_code_keys(code, PAIR_SALT, PAIR_ITERATIONS)
}

/// Seals a JSON payload under AES-256-GCM with a random 12-byte nonce prepended,
/// encoded as base64url (no padding). Wire-compatible with `@noble/ciphers` `gcm()`.
pub fn seal<T: Serialize>(key: &[u8; 32], value: &T) -> Result<String, CoreError> {
    let rng = SystemRandom::new();
    let mut nonce_bytes = [0u8; 12];
    rng.fill(&mut nonce_bytes)
        .map_err(|_| CoreError::Crypto("nonce rng failed".into()))?;
    seal_with_nonce(key, &nonce_bytes, value)
}

pub fn seal_with_nonce<T: Serialize>(
    key: &[u8; 32],
    nonce_bytes: &[u8; 12],
    value: &T,
) -> Result<String, CoreError> {
    let unbound = UnboundKey::new(&AES_256_GCM, key)
        .map_err(|_| CoreError::Crypto("invalid aes key".into()))?;
    let less_safe = LessSafeKey::new(unbound);
    let nonce = Nonce::assume_unique_for_key(*nonce_bytes);
    let mut in_out = serde_json::to_vec(value)?;
    less_safe
        .seal_in_place_append_tag(nonce, Aad::empty(), &mut in_out)
        .map_err(|_| CoreError::Crypto("aes-gcm seal failed".into()))?;

    let mut combined = Vec::with_capacity(12 + in_out.len());
    combined.extend_from_slice(nonce_bytes);
    combined.extend_from_slice(&in_out);
    Ok(URL_SAFE_NO_PAD.encode(combined))
}

/// Unseals a base64url AES-256-GCM ciphertext produced by `seal()` or the web client.
pub fn unseal<T: DeserializeOwned>(key: &[u8; 32], sealed: &str) -> Option<T> {
    let bytes = URL_SAFE_NO_PAD.decode(sealed.as_bytes()).ok()?;
    if bytes.len() <= 12 + 16 {
        return None;
    }
    let mut nonce_bytes = [0u8; 12];
    nonce_bytes.copy_from_slice(&bytes[..12]);
    let mut ciphertext = bytes[12..].to_vec();

    let unbound = UnboundKey::new(&AES_256_GCM, key).ok()?;
    let less_safe = LessSafeKey::new(unbound);
    let nonce = Nonce::assume_unique_for_key(nonce_bytes);
    let plaintext = less_safe
        .open_in_place(nonce, Aad::empty(), &mut ciphertext)
        .ok()?;
    serde_json::from_slice(plaintext).ok()
}

pub fn render_qr_matrix(content: &str) -> Result<QrMatrix, CoreError> {
    let qr = QrCode::new(content.as_bytes())
        .map_err(|e| CoreError::Crypto(format!("qr encode failed: {e}")))?;
    let size = qr.width();
    let modules = qr
        .to_colors()
        .into_iter()
        .map(|c| matches!(c, qrcode::Color::Dark))
        .collect();
    Ok(QrMatrix { size, modules })
}

fn is_valid_http_base(raw: &str) -> bool {
    Url::parse(raw)
        .map(|u| matches!(u.scheme(), "http" | "https"))
        .unwrap_or(false)
}

/// Single non-blocking poll of the pairing relay (`GET <relay>/v1/{id}`).
pub async fn poll_pairing_once(
    http: &reqwest::Client,
    relay_base: &str,
    keys: &DerivedCodeKeys,
) -> Result<Option<PairPayload>, CoreError> {
    let url = format!("{}/v1/{}", relay_base.trim_end_matches('/'), keys.id);
    let res = http.get(url).send().await?;
    if res.status().as_u16() != 200 {
        return Ok(None);
    }
    #[derive(Deserialize)]
    struct BoxResp {
        sealed: String,
    }
    let body: BoxResp = res.json().await?;
    let payload: Option<PairPayload> = unseal(&keys.key, &body.sealed);
    Ok(payload.filter(|p| p.v == 1 && is_valid_http_base(&p.base)))
}

pub async fn report_pairing_result(
    http: &reqwest::Client,
    relay_base: &str,
    keys: &DerivedCodeKeys,
    ok: bool,
) -> Result<(), CoreError> {
    let url = format!(
        "{}/v1/{}/result",
        relay_base.trim_end_matches('/'),
        keys.id
    );
    let _ = http
        .post(url)
        .json(&serde_json::json!({ "ok": ok }))
        .send()
        .await?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn crockford_code_generation_and_normalisation() {
        let code = new_code().unwrap();
        assert_eq!(code.len(), CODE_LENGTH);
        assert_eq!(format_code(&code).len(), 11);
        assert_eq!(normalise_code("abcde-fghil"), Some("ABCDEFGH11".into()));
        assert_eq!(normalise_code("o0000 11111"), Some("0000011111".into()));
        assert_eq!(normalise_code("short"), None);
    }

    #[test]
    fn pbkdf2_and_aes256gcm_seal_unseal_roundtrip() {
        let keys = derive_code_keys("23456789AB", PAIR_SALT, 1_000);
        assert_eq!(keys.id.len(), 22);

        let scheme = "http";
        let payload = PairPayload {
            v: 1,
            base: format!("{scheme}://localhost:8096/jellyfin"),
            name: "Werk Home".into(),
            logo: None,
            username: "tulio".into(),
            password: "app-password".into(),
            settings: Some(PairSettings {
                theme: Some("dark".into()),
                sound: Some(true),
                ..Default::default()
            }),
        };
        assert!(is_valid_http_base(&payload.base));

        let sealed = seal(&keys.key, &payload).unwrap();
        let restored: PairPayload = unseal(&keys.key, &sealed).expect("unseal");
        assert_eq!(restored, payload);

        let wrong = derive_code_keys("ZZZZZZZZZZ", PAIR_SALT, 1_000);
        assert!(unseal::<PairPayload>(&wrong.key, &sealed).is_none());
    }

    #[test]
    fn renders_qr_matrix_for_pair_link() {
        let scheme = "http";
        let page = format!("{scheme}://localhost:8080");
        let link = pair_link(&page, "23456789AB");
        assert!(link.ends_with("/#/pair?c=23456789AB"));
        let qr = render_qr_matrix(&link).unwrap();
        assert!(qr.size >= 21);
        assert_eq!(qr.modules.len(), qr.size * qr.size);
    }
}
