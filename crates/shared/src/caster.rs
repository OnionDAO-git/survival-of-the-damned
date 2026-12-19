//! Fixed-size bearer value carried only inside the registration message, never a URL.
use serde::{Deserialize, Serialize};

#[derive(Clone, Serialize, Deserialize)]
pub struct CasterCredential(pub [u8; 32]);

impl CasterCredential {
    pub fn parse(text: &str) -> Option<Self> {
        let bytes = text.as_bytes().try_into().ok()?;
        text.bytes().all(|b| b.is_ascii_hexdigit()).then_some(Self(bytes))
    }
}

impl std::fmt::Debug for CasterCredential {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("[redacted]")
    }
}
