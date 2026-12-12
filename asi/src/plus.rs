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
    }
}

pub fn save() {
    let Ok(g) = SET.lock() else { return };
    let Some(s) = g.as_ref() else { return };
    let v = json!({
        "volume": s.volume,
        "pin": s.pin,
        "last_context": s.last_context.as_ref().map(|(u, n, sh)| json!({"uri": u, "name": n, "shuffle": sh})),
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
