//! gta-radio-plus: the Spotify Web API login for the phone panel (OAuth 2 with PKCE, your own Client ID).
//!
//! The panel's playlists and "play this on the PC" need the Web API. librespot's tokens (Spotify's shared desktop
//! client id) get "429 API rate limit exceeded" there (2026-12-12), so the panel uses an app of your own: create one at
//! developer.spotify.com (free), with the redirect URI http://127.0.0.1:<panel port>/callback, and paste its Client ID
//! into the panel. Then open http://127.0.0.1:<port>/login once in a browser on this PC: Spotify asks you to allow it,
//! and the refresh token is kept in vi_radio_spotify_token.json next to the DLL (only on this PC). PKCE: no client
//! secret exists anywhere. Nothing but accounts.spotify.com and api.spotify.com is contacted.
use crate::log;
use serde_json::{json, Value};
use std::io::Read;
use std::sync::Mutex;
use std::time::{Duration, Instant};

pub const SCOPES: &str = "playlist-read-private playlist-read-collaborative user-library-read user-read-playback-state user-modify-playback-state";

struct Auth { client_id: String, refresh: String, access: String, until: Option<Instant>, user: String,
              pending: Option<(String, String)> /* (state, verifier) of a login in progress */ }
static AUTH: Mutex<Auth> = Mutex::new(Auth { client_id: String::new(), refresh: String::new(), access: String::new(), until: None, user: String::new(), pending: None });

fn token_path() -> std::path::PathBuf { crate::our_dir().join("vi_radio_spotify_token.json") }

/// For the panel.
#[derive(Clone, Default)]
pub struct Status { pub client_id: bool, pub logged_in: bool, pub user: String }
pub fn status() -> Status {
    AUTH.lock().map(|a| Status { client_id: !a.client_id.is_empty(), logged_in: !a.refresh.is_empty(), user: a.user.clone() }).unwrap_or_default()
}

pub fn redirect_uri() -> String { format!("http://127.0.0.1:{}/callback", crate::plus::with_settings(|s| s.panel_port).unwrap_or(8787)) }

/// Start-up: the Client ID and refresh token saved earlier.
pub fn start() {
    let v: Value = std::fs::read_to_string(token_path()).ok().and_then(|t| serde_json::from_str(&t).ok()).unwrap_or(Value::Null);
    let g = |k: &str| v.get(k).and_then(|x| x.as_str()).unwrap_or("").to_string();
    if let Ok(mut a) = AUTH.lock() { a.client_id = g("client_id"); a.refresh = g("refresh_token"); a.user = g("user"); }
    let st = status();
    log(&format!("spotify: {}", if !st.client_id { "no Client ID yet (set it in the panel)" } else if st.logged_in { "Web API login saved" } else { "Client ID set, not logged in (open /login on this PC)" }));
}

fn save(a: &Auth) {
    let v = json!({"client_id": a.client_id, "refresh_token": a.refresh, "user": a.user});
    let p = token_path();
    let tmp = p.with_extension("json.tmp");
    if std::fs::write(&tmp, v.to_string()).is_ok() { let _ = std::fs::rename(&tmp, p); }
}

pub fn set_client_id(id: &str) -> Result<(), String> {
    let id = id.trim();
    if id.len() != 32 || !id.chars().all(|c| c.is_ascii_hexdigit()) { return Err(crate::panel::tr("A Client ID is 32 characters (digits and letters a-f)", "Client ID to 32 znaki (cyfry i litery a-f)")); }
    let mut a = AUTH.lock().map_err(|_| "lock")?;
    if a.client_id != id { a.client_id = id.to_string(); a.refresh.clear(); a.access.clear(); a.until = None; a.user.clear(); }
    save(&a);
    log("spotify: Client ID saved");
    Ok(())
}

pub fn logout() {
    if let Ok(mut a) = AUTH.lock() { a.refresh.clear(); a.access.clear(); a.until = None; a.user.clear(); save(&a); }
    log("spotify: Web API login deleted");
}

// ---- PKCE ----

fn random_bytes(n: usize) -> Vec<u8> {
    use std::hash::{BuildHasher, Hasher};
    let mut out = Vec::with_capacity(n + 8);
    let mut i = 0u64;
    while out.len() < n {
        let mut h = std::collections::hash_map::RandomState::new().build_hasher(); // OS-seeded keys
        h.write_u64(i);
        h.write_u128(std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_nanos()).unwrap_or(0));
        out.extend_from_slice(&h.finish().to_le_bytes());
        i += 1;
    }
    out.truncate(n);
    out
}

fn b64url(data: &[u8]) -> String {
    const T: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789-_";
    let mut s = String::new();
    for c in data.chunks(3) {
        let n = (c[0] as u32) << 16 | (*c.get(1).unwrap_or(&0) as u32) << 8 | *c.get(2).unwrap_or(&0) as u32;
        for k in 0..c.len() + 1 { s.push(T[(n >> (18 - 6 * k) & 63) as usize] as char); }
    }
    s
}

fn enc(s: &str) -> String {
    s.bytes().map(|b| if b.is_ascii_alphanumeric() || b"-_.~".contains(&b) { (b as char).to_string() } else { format!("%{b:02X}") }).collect()
}

/// The Spotify consent page to send the browser to (a new login: state + verifier kept until the callback).
pub fn login_url() -> Result<String, String> {
    use sha2::{Digest, Sha256};
    let mut a = AUTH.lock().map_err(|_| "lock")?;
    if a.client_id.is_empty() { return Err(crate::panel::tr("Paste your Client ID in the panel first", "Najpierw wklej Client ID w panelu")); }
    let verifier = b64url(&random_bytes(48));
    let state = b64url(&random_bytes(12));
    let challenge = b64url(&Sha256::digest(verifier.as_bytes()));
    let url = format!("https://accounts.spotify.com/authorize?client_id={}&response_type=code&redirect_uri={}&code_challenge_method=S256&code_challenge={}&state={}&scope={}",
        enc(&a.client_id), enc(&redirect_uri()), challenge, state, enc(SCOPES));
    a.pending = Some((state, verifier));
    Ok(url)
}

fn agent() -> ureq::Agent {
    ureq::Agent::config_builder().timeout_global(Some(Duration::from_secs(15))).http_status_as_error(false)
        .tls_config(crate::panel::native_tls()).build().into()
}

fn token_request(form: &str) -> Result<Value, String> {
    let r = agent().post("https://accounts.spotify.com/api/token").header("Content-Type", "application/x-www-form-urlencoded")
        .send(form).map_err(|e| e.to_string())?;
    let code = r.status().as_u16();
    let mut s = String::new();
    let _ = r.into_body().into_reader().take(64 << 10).read_to_string(&mut s);
    let v: Value = serde_json::from_str(&s).unwrap_or(Value::Null);
    if code >= 400 {
        let d = v.get("error_description").or(v.get("error")).and_then(|x| x.as_str()).unwrap_or(&s).to_string();
        return Err(format!("Spotify {code}: {d}"));
    }
    Ok(v)
}

/// The callback: `code` for tokens. Returns the user's display name.
pub fn finish_login(code: &str, state: &str) -> Result<String, String> {
    let (cid, verifier) = {
        let mut a = AUTH.lock().map_err(|_| "lock")?;
        let Some((st, ver)) = a.pending.take() else { return Err(crate::panel::tr("No login in progress (open /login again)", "Brak rozpoczetego logowania (otworz /login jeszcze raz)")) };
        if st != state { return Err(crate::panel::tr("State mismatch (open /login again)", "Niezgodny parametr state (otworz /login jeszcze raz)")); }
        (a.client_id.clone(), ver)
    };
    let v = token_request(&format!("grant_type=authorization_code&code={}&redirect_uri={}&client_id={}&code_verifier={}",
                                   enc(code), enc(&redirect_uri()), enc(&cid), enc(&verifier)))?;
    let access = v.get("access_token").and_then(|x| x.as_str()).ok_or("no access_token")?.to_string();
    let refresh = v.get("refresh_token").and_then(|x| x.as_str()).ok_or("no refresh_token")?.to_string();
    let secs = v.get("expires_in").and_then(|x| x.as_u64()).unwrap_or(3600);
    let user = crate::panel::web_get(&access, "https://api.spotify.com/v1/me").ok()
        .and_then(|me| me.get("display_name").and_then(|x| x.as_str()).map(str::to_string)).unwrap_or_default();
    let mut a = AUTH.lock().map_err(|_| "lock")?;
    a.access = access; a.refresh = refresh; a.until = Some(Instant::now() + Duration::from_secs(secs.saturating_sub(60))); a.user = user.clone();
    save(&a);
    log("spotify: Web API login done");
    Ok(user)
}

/// A valid access token (refreshed when due); None = not logged in or the refresh failed.
pub fn web_token() -> Option<String> {
    let (cid, refresh) = {
        let a = AUTH.lock().ok()?;
        if !a.access.is_empty() && a.until.map(|t| Instant::now() < t).unwrap_or(false) { return Some(a.access.clone()); }
        if a.refresh.is_empty() || a.client_id.is_empty() { return None; }
        (a.client_id.clone(), a.refresh.clone())
    };
    match token_request(&format!("grant_type=refresh_token&refresh_token={}&client_id={}", enc(&refresh), enc(&cid))) {
        Ok(v) => {
            let access = v.get("access_token").and_then(|x| x.as_str())?.to_string();
            let secs = v.get("expires_in").and_then(|x| x.as_u64()).unwrap_or(3600);
            let mut a = AUTH.lock().ok()?;
            a.access = access.clone();
            a.until = Some(Instant::now() + Duration::from_secs(secs.saturating_sub(60)));
            if let Some(r) = v.get("refresh_token").and_then(|x| x.as_str()) { if r != a.refresh { a.refresh = r.to_string(); save(&a); } }
            Some(access)
        }
        Err(e) => {
            log(&format!("spotify: token refresh failed: {e}"));
            if e.contains("invalid_grant") || e.contains("revoked") { logout(); }
            None
        }
    }
}

#[cfg(test)]
mod tests {
    #[test]
    fn base64url() {
        assert_eq!(super::b64url(b""), "");
        assert_eq!(super::b64url(b"f"), "Zg");
        assert_eq!(super::b64url(b"fo"), "Zm8");
        assert_eq!(super::b64url(b"foo"), "Zm9v");
        assert_eq!(super::b64url(&[0xfb, 0xff]), "-_8");
        // RFC 7636 appendix B
        use sha2::{Digest, Sha256};
        assert_eq!(super::b64url(&Sha256::digest(b"dBjftJeZ4CVP-mB92K27uhbUJU1p1r_wW1gFWFOEjXk")), "E9Melhoa2OwvFrEMTJguCHaoeK1t8URWbuGJSstw-cM");
        assert_eq!(super::random_bytes(48).len(), 48);
        assert_ne!(super::random_bytes(16), super::random_bytes(16));
    }
}
