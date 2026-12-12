//! Vice-Spotify: the Spotify Web API, shared by the mod (vice_spotify.asi) and the launcher (Vice-Spotify.exe, which
//! includes this file with `#[path]`). Self-contained: no `crate::` paths.
//!
//! Login: OAuth 2 with PKCE and the user's own Client ID (an app made at developer.spotify.com, redirect URI
//! `REDIRECT`). The launcher does the login; the mod only refreshes the token. Both keep it in `TOKEN_FILE` next to
//! the mod. Nothing but accounts.spotify.com and api.spotify.com is contacted.
use serde_json::{json, Value};
use std::io::Read;
use std::path::{Path, PathBuf};
use std::time::Duration;

pub const SCOPES: &str = "playlist-read-private playlist-read-collaborative user-library-read user-read-playback-state user-modify-playback-state";
pub const REDIRECT: &str = "http://127.0.0.1:8787/callback";
pub const TOKEN_FILE: &str = "vice_spotify_token.json";
/// The playlist list's stand-in for Liked Songs (no context the Web API can start: its latest 50 go as a track list).
pub const LIKED: &str = "vi:liked";

// ---- the token file ----

#[derive(Clone, Default, Debug)]
pub struct Saved { pub client_id: String, pub refresh: String, pub user: String }

pub fn load(dir: &Path) -> Saved {
    let v: Value = std::fs::read_to_string(dir.join(TOKEN_FILE)).ok().and_then(|t| serde_json::from_str(&t).ok()).unwrap_or(Value::Null);
    let g = |k: &str| v.get(k).and_then(|x| x.as_str()).unwrap_or("").to_string();
    Saved { client_id: g("client_id"), refresh: g("refresh_token"), user: g("user") }
}

pub fn store(dir: &Path, s: &Saved) -> std::io::Result<()> {
    let v = json!({"client_id": s.client_id, "refresh_token": s.refresh, "user": s.user});
    let p: PathBuf = dir.join(TOKEN_FILE);
    let tmp = p.with_extension("json.tmp");
    std::fs::write(&tmp, v.to_string())?;
    std::fs::rename(&tmp, p)
}

pub fn valid_client_id(id: &str) -> bool { id.len() == 32 && id.chars().all(|c| c.is_ascii_hexdigit()) }

// ---- the old file names (GTA VI Spotify Radio / gta-radio-plus) ----

/// Move the data files of an older version to the Vice-Spotify names (only where the new one is not there yet) and
/// delete the phone panel's files. Returns what was done, for the log.
pub fn migrate(dir: &Path) -> Vec<String> {
    let mut done = Vec::new();
    for (old, new) in [("vi_radio_spotify_token.json", TOKEN_FILE), ("vi_radio_spotify_volume.txt", "vice_spotify_volume.txt"),
                       ("vi_radio_loudness.txt", "vice_spotify_loudness.txt"), ("vi_radio.toml", "vice_spotify.toml")] {
        let (o, n) = (dir.join(old), dir.join(new));
        if o.exists() && !n.exists() && std::fs::rename(&o, &n).is_ok() { done.push(format!("{old} -> {new}")); }
    }
    // the panel's settings: volume, last playlist and the controller's list carry over (its PIN does not)
    let (o, n) = (dir.join("vi_radio_plus.json"), dir.join("vice_spotify.json"));
    if o.exists() && !n.exists() {
        let v: Value = std::fs::read_to_string(&o).ok().and_then(|t| serde_json::from_str(&t).ok()).unwrap_or(Value::Null);
        let mut out = serde_json::Map::new();
        for k in ["volume", "last_context", "pad_list"] { if let Some(x) = v.get(k) { out.insert(k.into(), x.clone()); } }
        if std::fs::write(&n, serde_json::to_string_pretty(&Value::Object(out)).unwrap_or_default()).is_ok() {
            let _ = std::fs::remove_file(&o);
            done.push("vi_radio_plus.json -> vice_spotify.json".into());
        }
    }
    for old in ["vi_radio_panel.txt", "vi_radio_state.json", "vi_radio_spotify_started.txt"] {
        if std::fs::remove_file(dir.join(old)).is_ok() { done.push(format!("{old} deleted")); }
    }
    done
}

// ---- HTTP ----

fn agent() -> ureq::Agent {
    let tls = ureq::tls::TlsConfig::builder().provider(ureq::tls::TlsProvider::NativeTls).build();
    ureq::Agent::config_builder().timeout_global(Some(Duration::from_secs(15))).http_status_as_error(false).tls_config(tls).build().into()
}

fn read_body(r: ureq::http::Response<ureq::Body>, max: u64) -> (u16, String) {
    let code = r.status().as_u16();
    let mut s = String::new();
    let _ = r.into_body().into_reader().take(max).read_to_string(&mut s);
    (code, s)
}

fn api_error(code: u16, s: &str) -> String {
    if code == 429 { return "Spotify: too many requests, try again in a moment".into(); }
    let msg = serde_json::from_str::<Value>(s).ok()
        .and_then(|v| v.get("error").and_then(|e| e.get("message").or(Some(e))).and_then(|m| m.as_str()).map(str::to_string))
        .unwrap_or_else(|| s.chars().take(160).collect());
    format!("Spotify {code}: {msg}")
}

pub fn get(token: &str, url: &str) -> Result<Value, String> {
    let r = agent().get(url).header("Authorization", &format!("Bearer {token}")).call().map_err(|e| e.to_string())?;
    let (code, s) = read_body(r, 8 << 20);
    if code >= 400 { return Err(api_error(code, &s)); }
    serde_json::from_str(&s).map_err(|e| e.to_string())
}

fn put(token: &str, url: &str, body: &str) -> Result<(), String> {
    let r = agent().put(url).header("Authorization", &format!("Bearer {token}")).header("Content-Type", "application/json")
        .send(body).map_err(|e| e.to_string())?;
    let (code, s) = read_body(r, 64 << 10);
    if code < 300 { Ok(()) } else { Err(api_error(code, &s)) }
}

fn token_request(form: &str) -> Result<Value, String> {
    let r = agent().post("https://accounts.spotify.com/api/token").header("Content-Type", "application/x-www-form-urlencoded")
        .send(form).map_err(|e| e.to_string())?;
    let (code, s) = read_body(r, 64 << 10);
    let v: Value = serde_json::from_str(&s).unwrap_or(Value::Null);
    if code >= 400 {
        let d = v.get("error_description").or(v.get("error")).and_then(|x| x.as_str()).unwrap_or(&s).to_string();
        return Err(format!("Spotify {code}: {d}"));
    }
    Ok(v)
}

pub fn enc(s: &str) -> String {
    s.bytes().map(|b| if b.is_ascii_alphanumeric() || b"-_.~".contains(&b) { (b as char).to_string() } else { format!("%{b:02X}") }).collect()
}

// ---- PKCE login (the launcher) ----

pub fn random_bytes(n: usize) -> Vec<u8> {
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

pub fn b64url(data: &[u8]) -> String {
    const T: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789-_";
    let mut s = String::new();
    for c in data.chunks(3) {
        let n = (c[0] as u32) << 16 | (*c.get(1).unwrap_or(&0) as u32) << 8 | *c.get(2).unwrap_or(&0) as u32;
        for k in 0..c.len() + 1 { s.push(T[(n >> (18 - 6 * k) & 63) as usize] as char); }
    }
    s
}

/// A new login: (Spotify's consent page, state, verifier).
pub fn authorize(client_id: &str) -> (String, String, String) {
    use sha2::{Digest, Sha256};
    let verifier = b64url(&random_bytes(48));
    let state = b64url(&random_bytes(12));
    let challenge = b64url(&Sha256::digest(verifier.as_bytes()));
    let url = format!("https://accounts.spotify.com/authorize?client_id={}&response_type=code&redirect_uri={}&code_challenge_method=S256&code_challenge={}&state={}&scope={}",
        enc(client_id), enc(REDIRECT), challenge, state, enc(SCOPES));
    (url, state, verifier)
}

/// The callback's code for tokens: (access token, refresh token).
pub fn exchange(client_id: &str, code: &str, verifier: &str) -> Result<(String, String), String> {
    let v = token_request(&format!("grant_type=authorization_code&code={}&redirect_uri={}&client_id={}&code_verifier={}",
                                   enc(code), enc(REDIRECT), enc(client_id), enc(verifier)))?;
    let access = v.get("access_token").and_then(|x| x.as_str()).ok_or("no access_token")?.to_string();
    let refresh = v.get("refresh_token").and_then(|x| x.as_str()).ok_or("no refresh_token")?.to_string();
    Ok((access, refresh))
}

/// A new access token: (access token, seconds valid, a new refresh token if Spotify rotated it).
pub fn refresh(client_id: &str, refresh: &str) -> Result<(String, u64, Option<String>), String> {
    let v = token_request(&format!("grant_type=refresh_token&refresh_token={}&client_id={}", enc(refresh), enc(client_id)))?;
    let access = v.get("access_token").and_then(|x| x.as_str()).ok_or("no access_token")?.to_string();
    let secs = v.get("expires_in").and_then(|x| x.as_u64()).unwrap_or(3600);
    Ok((access, secs, v.get("refresh_token").and_then(|x| x.as_str()).map(str::to_string)))
}

pub fn display_name(token: &str) -> String {
    get(token, "https://api.spotify.com/v1/me").ok().and_then(|me| me.get("display_name").and_then(|x| x.as_str()).map(str::to_string)).unwrap_or_default()
}

// ---- playlists and playback ----

/// Liked Songs (named `liked_name`) and the user's playlists: (uri, name).
pub fn playlists(token: &str, liked_name: &str) -> Result<Vec<(String, String)>, String> {
    let mut out = vec![(LIKED.to_string(), liked_name.to_string())];
    let mut next = Some("https://api.spotify.com/v1/me/playlists?limit=50".to_string());
    let mut pages = 0;
    while let Some(u) = next.take() {
        pages += 1;
        let v = get(token, &u)?;
        for p in v.get("items").and_then(|i| i.as_array()).into_iter().flatten() {
            let (Some(uri), name) = (p.get("uri").and_then(|x| x.as_str()), p.get("name").and_then(|x| x.as_str()).unwrap_or("")) else { continue };
            out.push((uri.to_string(), name.to_string()));
        }
        next = v.get("next").and_then(|n| n.as_str()).map(str::to_string).filter(|_| pages < 6);
    }
    Ok(out)
}

/// The Spotify app of this PC among the account's devices: a Computer named like this PC, else the active Computer,
/// else any Computer. (id, name).
pub fn pc_device(token: &str) -> Result<(String, String), String> {
    let v = get(token, "https://api.spotify.com/v1/me/player/devices")?;
    let host = std::env::var("COMPUTERNAME").unwrap_or_default();
    let devs: Vec<&Value> = v.get("devices").and_then(|d| d.as_array()).map(|a| a.iter().collect()).unwrap_or_default();
    let field = |d: &Value, k: &str| d.get(k).and_then(|x| x.as_str()).unwrap_or("").to_string();
    let comp: Vec<&&Value> = devs.iter().filter(|d| field(d, "type").eq_ignore_ascii_case("computer") && !field(d, "id").is_empty()).collect();
    let pick = comp.iter().find(|d| !host.is_empty() && field(d, "name").eq_ignore_ascii_case(&host))
        .or_else(|| comp.iter().find(|d| d.get("is_active").and_then(|x| x.as_bool()).unwrap_or(false)))
        .or_else(|| comp.first());
    match pick {
        Some(d) => Ok((field(d, "id"), field(d, "name"))),
        None => Err(format!("no Spotify app on this PC among the account's devices ({})",
                            devs.iter().map(|d| format!("{} ({})", field(d, "name"), field(d, "type"))).collect::<Vec<_>>().join(", "))),
    }
}

/// Start `uri` (a playlist / album / artist, or `LIKED`) on device `id`, shuffled or not.
pub fn play(token: &str, id: &str, uri: &str, shuffle: bool) -> Result<(), String> {
    let body = if uri == LIKED {
        let v = get(token, "https://api.spotify.com/v1/me/tracks?limit=50")?;
        let uris: Vec<String> = v.get("items").and_then(|i| i.as_array()).into_iter().flatten()
            .filter_map(|it| it.get("track").and_then(|t| t.get("uri")).and_then(|u| u.as_str()).map(str::to_string)).collect();
        if uris.is_empty() { return Err("no liked songs".into()); }
        json!({"uris": uris}).to_string()
    } else { json!({"context_uri": uri}).to_string() };
    put(token, &format!("https://api.spotify.com/v1/me/player/play?device_id={}", enc(id)), &body)?;
    let _ = put(token, &format!("https://api.spotify.com/v1/me/player/shuffle?state={shuffle}&device_id={}", enc(id)), "");
    Ok(())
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
        assert!(super::valid_client_id("0123456789abcdef0123456789abcdef") && !super::valid_client_id("xyz"));
    }
}
