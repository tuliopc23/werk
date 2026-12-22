//! Invites: a relay and a code. The web app's `lib/party/{invite,crypto}.ts`.

use std::num::NonZeroU32;

use base64::Engine;
use base64::engine::general_purpose::URL_SAFE_NO_PAD;
use ring::rand::SecureRandom;
use ring::{aead, pbkdf2, rand};
use serde::de::DeserializeOwned;
use serde_json::Value;

const ALPHABET: &[u8; 32] = b"0123456789ABCDEFGHJKMNPQRSTVWXYZ";
const CODE_LENGTH: usize = 10;
const SALT: &[u8] = b"aiostreams-party-1";
const ITERATIONS: u32 = 100_000;

/// The relay a server without its own suggests.
pub const DEFAULT_RELAY: &str = "https://aiostreams.viren070.me";

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Invite {
    pub relay: String,
    pub code: String,
}

impl Invite {
    pub fn link(&self) -> String {
        format!("{}/party/join#{}", self.relay, self.code)
    }
}

pub fn new_code() -> String {
    let mut bytes = [0; CODE_LENGTH];
    // A code is a secret: without randomness there is none.
    if rand::SystemRandom::new().fill(&mut bytes).is_err() {
        return String::new();
    }
    bytes
        .iter()
        .map(|b| char::from(ALPHABET[usize::from(b & 31)]))
        .collect()
}

/// Reads a code as typed: any case, with dashes or spaces, and O, I and L as
/// the digits they look like.
pub fn normalise_code(input: &str) -> Option<String> {
    let code: String = input
        .to_uppercase()
        .chars()
        .filter(|c| !c.is_whitespace() && *c != '-')
        .map(|c| match c {
            'O' => '0',
            'I' | 'L' => '1',
            c => c,
        })
        .collect();
    let known = code.bytes().all(|b| ALPHABET.contains(&b));
    (code.len() == CODE_LENGTH && known).then_some(code)
}

pub fn format_code(code: &str) -> String {
    let (first, second) = code.split_at(code.len().min(5));
    format!("{first}-{second}")
}

/// A relay's address as typed or linked: its server, which may sit under a
/// path, without the relay's own path or a media server's.
pub fn relay_base(input: &str) -> Option<String> {
    let text = input.trim();
    if text.is_empty() {
        return None;
    }
    let lower = text.to_ascii_lowercase();
    let full = if lower.starts_with("http://") || lower.starts_with("https://") {
        text.to_owned()
    } else {
        format!("https://{text}")
    };
    let url = url::Url::parse(&full).ok()?;
    url.host_str()?;
    let mut parts: Vec<&str> = url.path().split('/').filter(|p| !p.is_empty()).collect();
    if let Some(at) = parts
        .iter()
        .position(|p| p.eq_ignore_ascii_case("party") || p.eq_ignore_ascii_case("jellyfin"))
    {
        parts.truncate(at);
    }
    let origin = url.origin().ascii_serialization();
    Some(if parts.is_empty() {
        origin
    } else {
        format!("{origin}/{}", parts.join("/"))
    })
}

/// An invite link, or a bare code for the relay given.
pub fn parse_invite(text: &str, relay: Option<&str>) -> Option<Invite> {
    let text = text.trim();
    if let Some((from, code)) = text.split_once("/party/join") {
        let code = code.trim_start_matches('/').strip_prefix('#')?;
        return Some(Invite {
            relay: relay_base(from)?,
            code: normalise_code(code)?,
        });
    }
    Some(Invite {
        relay: relay?.to_owned(),
        code: normalise_code(text)?,
    })
}

/// A code's id on a relay and the key to what is sealed under it.
#[derive(Clone)]
pub struct Keys {
    pub id: String,
    key: [u8; 32],
}

impl Keys {
    /// Slow on purpose: the relay knows the id, and finding the code behind it
    /// means trying every one. Run it off the drawing thread.
    pub fn of(code: &str) -> Keys {
        let mut bits = [0; 48];
        if let Some(rounds) = NonZeroU32::new(ITERATIONS) {
            pbkdf2::derive(
                pbkdf2::PBKDF2_HMAC_SHA256,
                rounds,
                SALT,
                code.as_bytes(),
                &mut bits,
            );
        }
        let mut key = [0; 32];
        key.copy_from_slice(&bits[16..]);
        Keys {
            id: URL_SAFE_NO_PAD.encode(&bits[..16]),
            key,
        }
    }

    fn cipher(&self) -> Option<aead::LessSafeKey> {
        aead::UnboundKey::new(&aead::AES_256_GCM, &self.key)
            .ok()
            .map(aead::LessSafeKey::new)
    }

    fn seal_with(&self, nonce: [u8; 12], value: &Value) -> Option<String> {
        let mut data = serde_json::to_vec(value).ok()?;
        self.cipher()?
            .seal_in_place_append_tag(
                aead::Nonce::assume_unique_for_key(nonce),
                aead::Aad::empty(),
                &mut data,
            )
            .ok()?;
        let mut out = nonce.to_vec();
        out.extend(data);
        Some(URL_SAFE_NO_PAD.encode(out))
    }

    pub fn seal(&self, value: &Value) -> Option<String> {
        let mut nonce = [0; 12];
        rand::SystemRandom::new().fill(&mut nonce).ok()?;
        self.seal_with(nonce, value)
    }

    /// What `seal` sealed, or nothing for anything not sealed with this key.
    pub fn unseal<T: DeserializeOwned>(&self, sealed: &str) -> Option<T> {
        let bytes = URL_SAFE_NO_PAD.decode(sealed).ok()?;
        let (nonce, data) = bytes.split_at_checked(12)?;
        let mut data = data.to_vec();
        let plain = self
            .cipher()?
            .open_in_place(
                aead::Nonce::try_assume_unique_for_key(nonce).ok()?,
                aead::Aad::empty(),
                &mut data,
            )
            .ok()?;
        serde_json::from_slice(plain).ok()
    }
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::*;

    /// Sealed by the web app's scheme, with Node.
    #[test]
    fn keys_and_sealing_match_the_web() {
        let keys = Keys::of("ABCDE12345");
        assert_eq!(keys.id, "siIjjyZ7WTYPRsFaGOm-GQ");
        let nonce = [0, 1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11];
        let sealed = "AAECAwQFBgcICQoLJFFRbdygA3tXlIsSF_WrTyWWPMdX";
        assert_eq!(
            keys.seal_with(nonce, &json!("Ann")).as_deref(),
            Some(sealed)
        );
        assert_eq!(keys.unseal::<String>(sealed).as_deref(), Some("Ann"));
        assert_eq!(Keys::of("ABCDE12346").unseal::<String>(sealed), None);
        assert_eq!(keys.unseal::<String>("nonsense"), None);
    }

    #[test]
    fn invites_are_read_as_typed_or_linked() {
        assert_eq!(normalise_code("abcde-o1il9").as_deref(), Some("ABCDE01119"));
        assert_eq!(normalise_code("short"), None);
        assert_eq!(format_code("ABCDE12345"), "ABCDE-12345");
        assert_eq!(
            relay_base("host.tv/sub/jellyfin/x").as_deref(),
            Some("https://host.tv/sub")
        );
        let invite = parse_invite("http://h:3000/party/join#ABCDE-12345", None);
        let invite = invite.as_ref().map(Invite::link);
        assert_eq!(
            invite.as_deref(),
            Some("http://h:3000/party/join#ABCDE12345")
        );
        assert_eq!(parse_invite("ABCDE12345", None), None);
        assert_eq!(new_code().len(), 10);
    }
}
