//! Optional in-memory credential supplied by the browser's private caster dialog.
use crate::common::ClientConfig;
use sotd_shared::caster::CasterCredential;

pub(super) fn waiting() -> bool {
    #[cfg(target_arch = "wasm32")]
    if let Some(w) = web_sys::window() {
        return js_sys::Reflect::get(&w, &"__sotdCasterWaiting".into()).ok().and_then(|v| v.as_bool()) == Some(true);
    }
    false
}

pub(super) fn credential(_config: &ClientConfig) -> Option<CasterCredential> {
    #[cfg(target_arch = "wasm32")]
    {
        let w = web_sys::window()?;
        let here = url::Url::parse(&w.location().href().ok()?).ok()?;
        let dest = url::Url::parse(&_config.server_url).ok()?;
        if !_config.broadcast || here.scheme() != "https" || dest.scheme() != "wss"
            || here.host() != dest.host() || here.port_or_known_default() != dest.port_or_known_default()
            || !dest.username().is_empty() || dest.password().is_some() || dest.query().is_some() || dest.fragment().is_some()
            || !(dest.path() == "/ws" || (_config.private_match && dest.path().starts_with("/ws/play/")))
        {
            return None;
        }
        let value = js_sys::Reflect::get(&w, &"__sotdCasterValue".into()).ok()?.as_string()?;
        CasterCredential::parse(&value)
    }
    #[cfg(not(target_arch = "wasm32"))]
    None
}
