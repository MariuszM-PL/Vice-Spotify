//! Vice-Spotify: the mod's Spotify Web API token. The launcher (Vice-Spotify.exe) logs in and saves the Client ID and
//! refresh token in vice_spotify_token.json (spotify_api.rs); here they are read at start and turned into access
//! tokens when the controller's next playlist needs one.
use crate::log;
use crate::spotify_api as api;
use std::sync::Mutex;
use std::time::{Duration, Instant};

struct Auth { saved: api::Saved, access: String, until: Option<Instant> }
static AUTH: Mutex<Option<Auth>> = Mutex::new(None);

pub fn start() {
    let saved = api::load(&crate::our_dir());
    log(&format!("spotify: {}", if saved.client_id.is_empty() { "no Client ID yet (open Vice-Spotify.exe to set it up)" }
                               else if saved.refresh.is_empty() { "not logged in (log in with Vice-Spotify.exe)" }
                               else { "Web API login found" }));
    if let Ok(mut a) = AUTH.lock() { *a = Some(Auth { saved, access: String::new(), until: None }); }
}

/// A valid access token (refreshed when due); None = not logged in or the refresh failed.
pub fn web_token() -> Option<String> {
    let (cid, refresh) = {
        let g = AUTH.lock().ok()?;
        let a = g.as_ref()?;
        if !a.access.is_empty() && a.until.is_some_and(|t| Instant::now() < t) { return Some(a.access.clone()); }
        if a.saved.refresh.is_empty() || a.saved.client_id.is_empty() { return None; }
        (a.saved.client_id.clone(), a.saved.refresh.clone())
    };
    match api::refresh(&cid, &refresh) {
        Ok((access, secs, rotated)) => {
            let mut g = AUTH.lock().ok()?;
            let a = g.as_mut()?;
            a.access = access.clone();
            a.until = Some(Instant::now() + Duration::from_secs(secs.saturating_sub(60)));
            if let Some(r) = rotated.filter(|r| *r != a.saved.refresh) {
                a.saved.refresh = r;
                if let Err(e) = api::store(&crate::our_dir(), &a.saved) { log(&format!("spotify: could not save the new token: {e}")); }
            }
            Some(access)
        }
        Err(e) => { log(&format!("spotify: token refresh failed: {e} (log in again with Vice-Spotify.exe)")); None }
    }
}
