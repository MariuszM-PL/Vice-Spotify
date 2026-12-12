//! gta-radio-plus: the phone panel's model. The station plays the Spotify app of this PC (the original mod: link.rs
//! captures it, inject.rs plays it through the game); the panel adds your playlists (started on that app through the
//! Spotify Web API, panel.rs), play / pause / skip, and the station's volume.
//!
//! Settings (panel PIN, volume, last playlist) live in vi_radio_plus.json next to the DLL; `panel_port` and
//! `panel_lan` in vi_radio.toml.
use crate::{connect, log};
use serde_json::{json, Value};
use std::sync::atomic::{AtomicBool, AtomicU8, Ordering};
use std::sync::Mutex;

// ---- now playing (from link.rs's media session reads) ----

#[derive(Clone, Default)]
pub struct Song { pub title: String, pub artist: String, pub album: String, pub playing: bool }
static NOW: Mutex<Song> = Mutex::new(Song { title: String::new(), artist: String::new(), album: String::new(), playing: false });

pub fn set_song(title: &str, artist: &str, album: &str, playing: bool) {
    if let Ok(mut s) = NOW.lock() {
        if s.title != title { s.title = title.into(); }
        if s.artist != artist { s.artist = artist.into(); }
        if s.album != album { s.album = album.into(); }
        s.playing = playing;
    }
}
pub fn song() -> Song { NOW.lock().map(|s| s.clone()).unwrap_or_default() }

// ---- settings ----

pub struct Settings {
    pub volume: u32,              // 0..=150 (%)
    pub pin: String,
    pub panel_port: u16,
    pub panel_lan: bool,
    pub last_context: Option<(String, String, bool)>, // (uri, name, shuffle)
    /// The playlists d-pad left + Y goes through, in order (uri, name); empty = Liked Songs and all your playlists.
    pub pad_list: Vec<(String, String)>,
}
pub static SET: Mutex<Option<Settings>> = Mutex::new(None);

fn settings_path() -> std::path::PathBuf { crate::our_dir().join("vi_radio_plus.json") }

fn new_pin() -> String {
    let t = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_nanos()).unwrap_or(0) as u64;
    let mut x = t ^ (std::process::id() as u64) << 32 ^ 0x2545_f491_4f6c_dd1d;
    x ^= x << 13; x ^= x >> 7; x ^= x << 17;
    format!("{:04}", x % 10000)
}

fn load() -> Settings {
    let v: Value = std::fs::read_to_string(settings_path()).ok().and_then(|t| serde_json::from_str(&t).ok()).unwrap_or(Value::Null);
    let pin = v.get("pin").and_then(|x| x.as_str()).filter(|p| p.len() >= 4 && p.chars().all(|c| c.is_ascii_digit())).map(str::to_string).unwrap_or_else(new_pin);
    let toml = std::fs::read_to_string(crate::our_dir().join("vi_radio.toml")).unwrap_or_default();
    let tv = |k: &str| toml.lines().rev().find_map(|l| {
        let l: String = l.split('#').next().unwrap_or("").chars().filter(|c| !c.is_whitespace()).collect();
        l.to_ascii_lowercase().strip_prefix(&format!("{k}=")).map(str::to_string)
    });
    Settings {
        volume: v.get("volume").and_then(|x| x.as_u64()).unwrap_or(100).min(150) as u32,
        pin,
        panel_port: tv("panel_port").and_then(|x| x.parse().ok()).unwrap_or(8787),
        panel_lan: tv("panel_lan").map(|x| x != "false").unwrap_or(true),
        last_context: v.get("last_context").and_then(|x| Some((x.get("uri")?.as_str()?.to_string(), x.get("name")?.as_str().unwrap_or("").to_string(),
                                                                 x.get("shuffle").and_then(|b| b.as_bool()).unwrap_or(false)))),
        pad_list: v.get("pad_list").and_then(|x| x.as_array()).into_iter().flatten()
            .filter_map(|p| Some((p.get("uri")?.as_str()?.to_string(), p.get("name").and_then(|n| n.as_str()).unwrap_or("").to_string()))).collect(),
    }
}

pub fn save() {
    let Ok(g) = SET.lock() else { return };
    let Some(s) = g.as_ref() else { return };
    let v = json!({
        "volume": s.volume,
        "pin": s.pin,
        "last_context": s.last_context.as_ref().map(|(u, n, sh)| json!({"uri": u, "name": n, "shuffle": sh})),
        "pad_list": s.pad_list.iter().map(|(u, n)| json!({"uri": u, "name": n})).collect::<Vec<_>>(),
    });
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

/// As soon as the game image is found (lib.rs; from the main menu on): settings, the Spotify login, the panel.
pub fn start() {
    if STARTED.swap(true, Ordering::SeqCst) { return; }
    let set = load();
    crate::inject::set_gain(set.volume as f32 / 100.0);
    let (port, lan, pin) = (set.panel_port, set.panel_lan, set.pin.clone());
    if let Ok(mut g) = SET.lock() { *g = Some(set); }
    save(); // the PIN of a first start
    connect::start();
    crate::panel::start(port, lan, &pin);
    crate::spotify_app::start();
}

// ---- play / pause / skip from the panel: link.rs takes it on its next tick ----

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Ctl { Play, Pause, Toggle, Next, Prev }

static DESKTOP_CMD: AtomicU8 = AtomicU8::new(0);
pub fn take_desktop_cmd() -> Option<Ctl> {
    match DESKTOP_CMD.swap(0, Ordering::SeqCst) { 1 => Some(Ctl::Play), 2 => Some(Ctl::Pause), 3 => Some(Ctl::Toggle), 4 => Some(Ctl::Next), 5 => Some(Ctl::Prev), _ => None }
}

pub fn control(c: Ctl) {
    log(&format!("plus: {c:?} from the panel"));
    DESKTOP_CMD.store(match c { Ctl::Play => 1, Ctl::Pause => 2, Ctl::Toggle => 3, Ctl::Next => 4, Ctl::Prev => 5 }, Ordering::SeqCst);
}

/// A playlist / album / artist was started on the Spotify app of this PC (panel.rs).
pub fn play_context(uri: &str, name: &str, shuffle: bool) {
    with_settings(|s| s.last_context = Some((uri.to_string(), name.to_string(), shuffle)));
    save();
}

// ---- Vice-Spotify: the next playlist from the controller (d-pad left + Y) ----

static ANNOUNCE: Mutex<Option<(String, String, std::time::Instant, std::time::Duration)>> = Mutex::new(None);
static SWITCHING: AtomicBool = AtomicBool::new(false);
const ANNOUNCE_FOR: std::time::Duration = std::time::Duration::from_secs(4);

fn announce(title: &str, artist: &str) { announce_for(title, artist, ANNOUNCE_FOR) }

fn announce_for(title: &str, artist: &str, d: std::time::Duration) {
    if let Ok(mut a) = ANNOUNCE.lock() { *a = Some((title.to_string(), artist.to_string(), std::time::Instant::now(), d)); }
}

/// The station's volume up / down from the controller (in steps of 10 %, 0..=150), shown on the wheel for 2 s.
pub fn nudge_volume(by: i32) {
    let v = with_settings(|s| s.volume).unwrap_or(100) as i32;
    let n = ((v + by).clamp(0, 150) / 10 * 10) as u32;
    set_volume(n);
    save();
    let name = with_settings(|s| s.last_context.as_ref().map(|c| c.1.clone())).flatten().unwrap_or_else(|| "Spotify".into());
    announce_for(&format!("Volume {n}%"), &name, std::time::Duration::from_secs(2));
    log(&format!("pad: volume {v}% -> {n}%"));
}

/// The wheel's song text while a playlist just picked is shown (title, artist), for a few seconds.
pub fn announcement() -> Option<(String, String)> {
    let a = ANNOUNCE.lock().ok()?;
    a.as_ref().filter(|x| x.2.elapsed() < x.3).map(|x| (x.0.clone(), x.1.clone()))
}

/// Add or remove a playlist from the controller's list (the panel's star).
pub fn set_pad(uri: &str, name: &str, on: bool) {
    with_settings(|s| {
        s.pad_list.retain(|(u, _)| u != uri);
        if on { s.pad_list.push((uri.to_string(), name.to_string())); }
    });
    save();
}

/// The playlist after the one playing (or the first), started on the PC's Spotify; its name goes on the wheel.
/// Runs on its own thread (Web API calls take a moment); presses while one is starting are dropped.
pub fn next_playlist() {
    if SWITCHING.swap(true, Ordering::SeqCst) { log("pad: next playlist: still starting the previous one"); return; }
    let _ = std::thread::Builder::new().name("vi_radio playlist".into()).spawn(|| {
        crate::panel::use_panel_language(); // "Liked Songs" / "Polubione utwory" as in the panel
        let mine = with_settings(|s| s.pad_list.clone()).unwrap_or_default();
        let list: Vec<(String, String)> = if !mine.is_empty() { mine } else {
            let (code, v) = crate::panel::playlists_for_pad();
            if code != 200 { log(&format!("pad: next playlist: no list ({})", v.get("error").and_then(|e| e.as_str()).unwrap_or("?"))); }
            v.get("items").and_then(|i| i.as_array()).into_iter().flatten()
                .filter_map(|p| Some((p.get("uri")?.as_str()?.to_string(), p.get("name").and_then(|n| n.as_str()).unwrap_or("").to_string())))
                .filter(|(u, _)| !u.is_empty()).collect()
        };
        if list.is_empty() {
            announce("Spotify", "No playlists - log in on the panel");
        } else {
            let (cur, shuffle) = with_settings(|s| s.last_context.as_ref().map(|c| (c.0.clone(), c.2))).flatten().unzip();
            let i = cur.and_then(|c| list.iter().position(|(u, _)| *u == c)).map(|i| (i + 1) % list.len()).unwrap_or(0);
            let (uri, name) = &list[i];
            announce(name, &format!("Playlist {}/{}", i + 1, list.len()));
            log(&format!("pad: next playlist -> {name} ({}/{})", i + 1, list.len()));
            let (code, v) = crate::panel::play_for_pad(uri, name, shuffle.unwrap_or(false));
            if code != 200 {
                let e = v.get("error").and_then(|e| e.as_str()).unwrap_or("?").to_string();
                log(&format!("pad: next playlist failed: {e}"));
                announce(name, "Spotify: could not start it");
            }
        }
        SWITCHING.store(false, Ordering::SeqCst);
    });
}
