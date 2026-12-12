//! Vice-Spotify: settings and the controller's playlists / volume.
//!
//! Settings live in vice_spotify.json next to the mod. The launcher (Vice-Spotify.exe) writes the options, the
//! controller's playlist list (`pad_list`) and the language; the mod writes the station's volume and the playlist
//! started last (`last_context`), keeping every other key as it is.
use crate::{connect, log};
use crate::spotify_api as api;
use serde_json::{json, Value};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Mutex;
use std::time::{Duration, Instant};

pub const SETTINGS_FILE: &str = "vice_spotify.json";

pub struct Settings {
    pub volume: u32,                                  // 0..=150 (%)
    pub last_context: Option<(String, String, bool)>, // (uri, name, shuffle)
    /// The playlists d-pad left + Y goes through, in order (uri, name); empty = Liked Songs and all your playlists.
    pub pad_list: Vec<(String, String)>,
    pub shuffle: bool,
    pub polish: bool,
}
static SET: Mutex<Option<Settings>> = Mutex::new(None);

fn settings_path() -> std::path::PathBuf { crate::our_dir().join(SETTINGS_FILE) }

fn read_json() -> Value {
    std::fs::read_to_string(settings_path()).ok().and_then(|t| serde_json::from_str(&t).ok()).unwrap_or_else(|| json!({}))
}

fn load() -> Settings {
    let v = read_json();
    Settings {
        volume: v.get("volume").and_then(|x| x.as_u64()).unwrap_or(100).min(150) as u32,
        last_context: v.get("last_context").and_then(|x| Some((x.get("uri")?.as_str()?.to_string(), x.get("name")?.as_str().unwrap_or("").to_string(),
                                                                 x.get("shuffle").and_then(|b| b.as_bool()).unwrap_or(false)))),
        pad_list: v.get("pad_list").and_then(|x| x.as_array()).into_iter().flatten()
            .filter_map(|p| Some((p.get("uri")?.as_str()?.to_string(), p.get("name").and_then(|n| n.as_str()).unwrap_or("").to_string()))).collect(),
        shuffle: v.get("shuffle").and_then(|x| x.as_bool()).unwrap_or(false),
        polish: v.get("language").and_then(|x| x.as_str()).map(|l| l == "pl").unwrap_or(false),
    }
}

/// The options as `key = value` lines (what link.rs and spotify_app.rs read): an optional vice_spotify.toml first,
/// then vice_spotify.json's "options" (the launcher's switches; the last line with a key wins).
pub fn config_text() -> String {
    let mut t = std::fs::read_to_string(crate::our_dir().join("vice_spotify.toml")).unwrap_or_default();
    if let Some(o) = read_json().get("options").and_then(|o| o.as_object()) {
        for (k, v) in o {
            let v = match v { Value::Bool(b) => b.to_string(), Value::Number(n) => n.to_string(), _ => continue };
            t.push_str(&format!("\n{k} = {v}"));
        }
    }
    t
}

/// Save the mod's own keys (volume, last_context) into vice_spotify.json, the launcher's left as they are.
pub fn save() {
    let (volume, last) = match SET.lock() { Ok(g) => match g.as_ref() { Some(s) => (s.volume, s.last_context.clone()), None => return }, Err(_) => return };
    let mut v = read_json();
    let Some(o) = v.as_object_mut() else { return };
    o.insert("volume".into(), json!(volume));
    o.insert("last_context".into(), last.map(|(u, n, sh)| json!({"uri": u, "name": n, "shuffle": sh})).unwrap_or(Value::Null));
    let tmp = settings_path().with_extension("json.tmp");
    if std::fs::write(&tmp, serde_json::to_string_pretty(&v).unwrap_or_default()).is_ok() { let _ = std::fs::rename(&tmp, settings_path()); }
}

pub fn with_settings<T>(f: impl FnOnce(&mut Settings) -> T) -> Option<T> {
    let mut g = SET.lock().ok()?;
    g.as_mut().map(f)
}

/// The station's volume (0..=150 %): inject.rs's output gain.
pub fn set_volume(v: u32) {
    let v = v.min(150);
    crate::inject::set_gain(v as f32 / 100.0);
    with_settings(|s| s.volume = v);
}

// ---- start-up ----

static STARTED: AtomicBool = AtomicBool::new(false);

/// As soon as the game image is found (lib.rs; from the main menu on): settings, the Spotify login, the Spotify app.
pub fn start() {
    if STARTED.swap(true, Ordering::SeqCst) { return; }
    let set = load();
    crate::inject::set_gain(set.volume as f32 / 100.0);
    log(&format!("settings: volume {}%, {} playlist(s) for the controller{}", set.volume, set.pad_list.len(),
                 if set.pad_list.is_empty() { " (none picked: all of them)" } else { "" }));
    if let Ok(mut g) = SET.lock() { *g = Some(set); }
    connect::start();
    crate::spotify_app::start();
}

// ---- the controller: next playlist (d-pad left + Y), volume (RT / LT) ----

static ANNOUNCE: Mutex<Option<(String, String, Instant, Duration)>> = Mutex::new(None);
static SWITCHING: AtomicBool = AtomicBool::new(false);

fn announce(title: &str, artist: &str, d: Duration) {
    if let Ok(mut a) = ANNOUNCE.lock() { *a = Some((title.to_string(), artist.to_string(), Instant::now(), d)); }
}

/// The wheel's song text while a playlist just picked / the volume is shown (title, artist).
pub fn announcement() -> Option<(String, String)> {
    let a = ANNOUNCE.lock().ok()?;
    a.as_ref().filter(|x| x.2.elapsed() < x.3).map(|x| (x.0.clone(), x.1.clone()))
}

/// The station's volume up / down from the controller (in steps of 10 %, 0..=150), shown on the wheel for 2 s.
pub fn nudge_volume(by: i32) {
    let v = with_settings(|s| s.volume).unwrap_or(100) as i32;
    let n = ((v + by).clamp(0, 150) / 10 * 10) as u32;
    set_volume(n);
    save();
    let name = with_settings(|s| s.last_context.as_ref().map(|c| c.1.clone())).flatten().unwrap_or_else(|| "Spotify".into());
    let pl = with_settings(|s| s.polish).unwrap_or(false);
    announce(&format!("{} {n}%", if pl { "Głośność" } else { "Volume" }), &name, Duration::from_secs(2));
    log(&format!("pad: volume {v}% -> {n}%"));
}

/// Start `uri` on this PC's Spotify app (started hidden first if it isn't running, then waited for as a device).
fn play_on_pc(token: &str, uri: &str, shuffle: bool) -> Result<String, String> {
    let (id, dev) = match api::pc_device(token) {
        Ok(d) => d,
        Err(e) if crate::spotify_app::running() => return Err(e),
        Err(_) => {
            if !crate::spotify_app::ensure_running("the controller's next playlist") { return Err("the Spotify app could not be started".into()); }
            let t0 = Instant::now();
            loop {
                std::thread::sleep(Duration::from_secs(2));
                match api::pc_device(token) { Ok(d) => break d, Err(e) if t0.elapsed() > Duration::from_secs(30) => return Err(e), Err(_) => {} }
            }
        }
    };
    api::play(token, &id, uri, shuffle)?;
    Ok(dev)
}

/// The playlist after the one playing (or the first), started on the PC's Spotify; its name goes on the wheel.
/// Runs on its own thread (Web API calls take a moment); presses while one is starting are dropped.
pub fn next_playlist() {
    if SWITCHING.swap(true, Ordering::SeqCst) { log("pad: next playlist: still starting the previous one"); return; }
    let _ = std::thread::Builder::new().name("vice_spotify playlist".into()).spawn(|| {
        let (mine, last, shuffle, pl) = with_settings(|s| (s.pad_list.clone(), s.last_context.as_ref().map(|c| c.0.clone()), s.shuffle, s.polish))
            .unwrap_or_default();
        let liked = if pl { "Polubione utwory" } else { "Liked Songs" };
        let none = if pl { "Brak playlist - zaloguj się w Vice-Spotify.exe" } else { "No playlists - log in with Vice-Spotify.exe" };
        let Some(token) = connect::web_token() else {
            log("pad: next playlist: not logged in to Spotify (Vice-Spotify.exe)");
            announce("Spotify", none, Duration::from_secs(4));
            SWITCHING.store(false, Ordering::SeqCst);
            return;
        };
        let list: Vec<(String, String)> = if !mine.is_empty() {
            mine.into_iter().map(|(u, n)| if u == api::LIKED { (u, liked.to_string()) } else { (u, n) }).collect()
        } else {
            api::playlists(&token, liked).unwrap_or_else(|e| { log(&format!("pad: next playlist: no list ({e})")); Vec::new() })
        };
        if list.is_empty() {
            announce("Spotify", none, Duration::from_secs(4));
        } else {
            let i = last.and_then(|c| list.iter().position(|(u, _)| *u == c)).map(|i| (i + 1) % list.len()).unwrap_or(0);
            let (uri, name) = &list[i];
            announce(name, &format!("Playlist{} {}/{}", if pl { "a" } else { "" }, i + 1, list.len()), Duration::from_secs(4));
            log(&format!("pad: next playlist -> {name} ({}/{})", i + 1, list.len()));
            match play_on_pc(&token, uri, shuffle) {
                Ok(dev) => {
                    log(&format!("pad: playing \"{name}\" ({uri}) on the Spotify app \"{dev}\" (shuffle {shuffle})"));
                    with_settings(|s| s.last_context = Some((uri.clone(), name.clone(), shuffle)));
                    save();
                }
                Err(e) => {
                    log(&format!("pad: next playlist failed: {e}"));
                    announce(name, if pl { "Spotify: nie udało się włączyć" } else { "Spotify: could not start it" }, Duration::from_secs(4));
                }
            }
        }
        SWITCHING.store(false, Ordering::SeqCst);
    });
}
