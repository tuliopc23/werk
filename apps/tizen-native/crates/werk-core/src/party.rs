use serde::{Deserialize, Serialize};
use url::Url;

use crate::pairing::{DerivedCodeKeys, derive_code_keys, normalise_code};

pub const PARTY_SALT: &[u8] = b"aiostreams-party-1";
pub const PARTY_ITERATIONS: u32 = 100_000;

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct PartyInvite {
    pub relay: String,
    pub code: String,
}

pub fn party_keys(code: &str) -> DerivedCodeKeys {
    derive_code_keys(code, PARTY_SALT, PARTY_ITERATIONS)
}

pub fn invite_link(invite: &PartyInvite) -> String {
    format!(
        "{}/party/join#{}",
        invite.relay.trim_end_matches('/'),
        invite.code
    )
}

pub fn relay_base(input: &str) -> Option<String> {
    let trimmed = input.trim();
    if trimmed.is_empty() {
        return None;
    }
    let has_scheme = trimmed.contains("://");
    let candidate = if has_scheme {
        trimmed.to_owned()
    } else {
        format!("https://{trimmed}")
    };
    let url = Url::parse(&candidate).ok()?;
    if url.scheme() != "http" && url.scheme() != "https" {
        return None;
    }
    let origin = url.origin().ascii_serialization();
    let path = url.path();
    let stripped = path
        .split_once("/party")
        .or_else(|| path.split_once("/jellyfin"))
        .map(|(head, _)| head)
        .unwrap_or(path)
        .trim_end_matches('/');
    Some(format!("{origin}{stripped}"))
}

pub fn parse_invite(text: &str, default_relay: Option<&str>) -> Option<PartyInvite> {
    let trimmed = text.trim();
    if let Some((before_hash, hash)) = trimmed.split_once("/party/join#") {
        let relay = relay_base(before_hash)?;
        let code = normalise_code(hash)?;
        return Some(PartyInvite { relay, code });
    }
    if let Some(code) = normalise_code(trimmed)
        && let Some(relay) = default_relay.and_then(relay_base)
    {
        return Some(PartyInvite { relay, code });
    }
    None
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_party_invite_link_and_bare_code() {
        let scheme = "http";
        let full = format!("{scheme}://localhost:8787/party/join#23456-789ab");
        let inv = parse_invite(&full, None).unwrap();
        assert_eq!(inv.relay, format!("{scheme}://localhost:8787"));
        assert_eq!(inv.code, "23456789AB");

        let default_srv = format!("{scheme}://localhost:8787/jellyfin");
        let bare = parse_invite("23456-789ab", Some(&default_srv)).unwrap();
        assert_eq!(bare.relay, format!("{scheme}://localhost:8787"));
        assert_eq!(bare.code, "23456789AB");
    }
}
