//! Vice-Spotify launcher: one small window before the game. Spotify login (your own Client ID, OAuth PKCE), the
//! playlists d-pad left + Y goes through, the mod's options, then "Play" starts the game.
//!
//! A native window (tao) whose inside is drawn by Windows' own WebView2 from ui.html (built into the .exe); the page
//! talks to this file through IPC messages. It lives next to vice_spotify.asi (the mods folder) and writes the files
//! the mod reads there: vice_spotify_token.json (the login) and vice_spotify.json (settings; the mod adds its volume
//! and last playlist).
#![windows_subsystem = "windows"]

#[path = "../../asi/src/spotify_api.rs"]
#[allow(dead_code)] // the mod's half (playback) is not used here
mod spotify_api;
use spotify_api as api;

use serde_json::{json, Value};
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};
use tao::event::{Event, WindowEvent};
use tao::event_loop::{ControlFlow, EventLoopBuilder, EventLoopProxy};
use tao::window::WindowBuilder;
use wry::WebViewBuilder;

const SETTINGS_FILE: &str = "vice_spotify.json";
const MOD_FILE: &str = "vice_spotify.asi";
const PAGE: &str = include_str!("ui.html");

/// The options the mod reads (key, default, English, Polish).
const OPTIONS: [(&str, bool, &str, &str); 5] = [
    ("spotify_autostart", true, "Start Spotify (hidden) with the game", "Uruchamiaj Spotify (w tle) razem z grą"),
    ("spotify_close_on_exit", true, "Close Spotify when the game ends", "Zamykaj Spotify po wyjściu z gry"),
    ("controller_skip", true, "Controller buttons (d-pad left + B / X / Y / RT / LT)", "Przyciski pada (d-pad w lewo + B / X / Y / RT / LT)"),
    ("album_art", false, "Album cover as the station's icon", "Okładka albumu jako ikona stacji"),
    ("pause_on_start", true, "Pause a Spotify already playing when the game loads", "Pauzuj Spotify, które gra już przy starcie gry"),
];

enum Msg {
    Ipc(String),
    Picked(Option<String>),
    Login(Result<String, String>),
    Playlists(Result<Vec<(String, String)>, String>),
}

fn here() -> PathBuf {
    std::env::current_exe().ok().and_then(|p| p.parent().map(Path::to_path_buf)).unwrap_or_else(|| PathBuf::from("."))
}

fn no_window(c: &mut std::process::Command) -> &mut std::process::Command {
    use std::os::windows::process::CommandExt;
    c.creation_flags(0x0800_0000)
}

fn open(target: &str) {
    use std::os::windows::process::CommandExt;
    let _ = no_window(std::process::Command::new("cmd").raw_arg(format!("/c start \"\" \"{target}\""))).spawn();
}

/// The clipboard's text (Unicode), if any.
fn clipboard_text() -> Option<String> {
    use windows_sys::Win32::System::DataExchange::{CloseClipboard, GetClipboardData, OpenClipboard};
    use windows_sys::Win32::System::Memory::{GlobalLock, GlobalUnlock};
    const CF_UNICODETEXT: u32 = 13;
    unsafe {
        if OpenClipboard(std::ptr::null_mut()) == 0 { return None; }
        let h = GetClipboardData(CF_UNICODETEXT);
        let mut out = None;
        if !h.is_null() {
            let p = GlobalLock(h) as *const u16;
            if !p.is_null() {
                let mut n = 0;
                while *p.add(n) != 0 && n < 1 << 20 { n += 1; }
                out = Some(String::from_utf16_lossy(std::slice::from_raw_parts(p, n)));
                GlobalUnlock(h);
            }
        }
        CloseClipboard();
        out
    }
}

/// A Spotify Client ID in pasted text: the first run of exactly 32 hex digits (whatever was copied around it).
fn find_client_id(text: &str) -> Option<String> {
    text.split(|c: char| !c.is_ascii_hexdigit())
        .find(|w| w.len() == 32)
        .map(|w| w.to_ascii_lowercase())
}

fn copy(text: &str) {
    use std::io::Write;
    if let Ok(mut c) = no_window(&mut std::process::Command::new("clip")).stdin(std::process::Stdio::piped()).spawn() {
        if let Some(mut i) = c.stdin.take() { let _ = i.write_all(text.as_bytes()); }
        let _ = c.wait();
    }
}

/// The game's start file: larp.exe next to the mods folder (or one up).
fn default_game(dir: &Path) -> String {
    let up = dir.parent().map(Path::to_path_buf).unwrap_or_default();
    for c in [up.join("larp.exe"), up.parent().map(|p| p.join("larp.exe")).unwrap_or_default()] {
        if c.is_file() { return c.display().to_string(); }
    }
    String::new()
}

struct App {
    dir: PathBuf,
    proxy: EventLoopProxy<Msg>,
    pl: bool,
    saved: api::Saved,
    settings: Value,
    lists: Vec<(String, String)>,
    pad: Vec<(String, String)>,
    shuffle: bool,
    volume: u32,
    options: Vec<bool>,
    game: String,
    logging_in: bool,
    loading: bool,
    status: (String, bool),
    hwnd: isize,
    /// The Client ID found on the clipboard ("Paste"), handed to the page once.
    paste: Option<String>,
}

impl App {
    fn new(proxy: EventLoopProxy<Msg>) -> Self {
        let dir = here();
        let moved = api::migrate(&dir);
        let settings: Value = std::fs::read_to_string(dir.join(SETTINGS_FILE)).ok().and_then(|t| serde_json::from_str(&t).ok()).unwrap_or_else(|| json!({}));
        let pl = settings.get("language").and_then(|l| l.as_str()).map(|l| l == "pl").unwrap_or(false); // English unless Polish was picked
        let opts = settings.get("options").cloned().unwrap_or(Value::Null);
        let pad = settings.get("pad_list").and_then(|x| x.as_array()).into_iter().flatten()
            .filter_map(|p| Some((p.get("uri")?.as_str()?.to_string(), p.get("name").and_then(|n| n.as_str()).unwrap_or("").to_string()))).collect();
        let game = settings.get("game_command").and_then(|x| x.as_str()).filter(|s| !s.is_empty()).map(str::to_string).unwrap_or_else(|| default_game(&dir));
        App {
            saved: api::load(&dir),
            proxy,
            pl,
            lists: Vec::new(),
            pad,
            shuffle: settings.get("shuffle").and_then(|x| x.as_bool()).unwrap_or(false),
            volume: settings.get("volume").and_then(|x| x.as_u64()).unwrap_or(100).min(150) as u32,
            options: OPTIONS.iter().map(|(k, d, _, _)| opts.get(*k).and_then(|x| x.as_bool()).unwrap_or(*d)).collect(),
            game,
            settings,
            logging_in: false,
            loading: false,
            status: (if moved.is_empty() { String::new() } else { format!("{}: {}", if pl { "Przeniesiono stare pliki" } else { "Old files moved" }, moved.join(", ")) }, false),
            hwnd: 0,
            paste: None,
            dir,
        }
    }

    fn t<'a>(&self, en: &'a str, pl: &'a str) -> &'a str { if self.pl { pl } else { en } }
    fn logged_in(&self) -> bool { !self.saved.client_id.is_empty() && !self.saved.refresh.is_empty() }

    /// Everything the page shows.
    fn state(&mut self) -> Value {
        let paste = self.paste.take();
        json!({
            "paste": paste,
            "pl": self.pl,
            "mod_found": self.dir.join(MOD_FILE).is_file(),
            "logged_in": self.logged_in(),
            "user": self.saved.user,
            "client_id": self.saved.client_id,
            "redirect": api::REDIRECT,
            "logging_in": self.logging_in,
            "loading": self.loading,
            "lists": self.lists.iter().map(|(u, n)| json!({"uri": u, "name": n})).collect::<Vec<_>>(),
            "pad": self.pad.iter().map(|(u, _)| u).collect::<Vec<_>>(),
            "shuffle": self.shuffle,
            "volume": self.volume,
            "options": OPTIONS.iter().zip(&self.options).map(|((k, _, en, pl), on)| json!({"key": k, "on": on, "label": if self.pl { pl } else { en }})).collect::<Vec<_>>(),
            "game": self.game,
            "status": self.status.0,
            "error": self.status.1,
        })
    }

    fn save(&mut self) {
        let o = self.settings.as_object_mut().expect("settings object");
        o.insert("language".into(), json!(if self.pl { "pl" } else { "en" }));
        o.insert("shuffle".into(), json!(self.shuffle));
        o.insert("volume".into(), json!(self.volume));
        o.insert("game_command".into(), json!(self.game));
        o.insert("pad_list".into(), json!(self.pad.iter().map(|(u, n)| json!({"uri": u, "name": n})).collect::<Vec<_>>()));
        let mut opts = serde_json::Map::new();
        for ((k, _, _, _), v) in OPTIONS.iter().zip(&self.options) { opts.insert((*k).into(), json!(v)); }
        o.insert("options".into(), Value::Object(opts));
        let p = self.dir.join(SETTINGS_FILE);
        let tmp = p.with_extension("json.tmp");
        if let Err(e) = std::fs::write(&tmp, serde_json::to_string_pretty(&self.settings).unwrap_or_default()).and_then(|_| std::fs::rename(&tmp, &p)) {
            self.status = (format!("{} {e}", self.t("Could not save the settings:", "Nie udało się zapisać ustawień:")), true);
        }
    }

    fn load_playlists(&mut self) {
        if self.loading || !self.logged_in() { return; }
        self.loading = true;
        let (saved, proxy, liked) = (self.saved.clone(), self.proxy.clone(), self.t("Liked Songs", "Polubione utwory").to_string());
        std::thread::spawn(move || {
            let r = api::refresh(&saved.client_id, &saved.refresh).and_then(|(token, _, _)| api::playlists(&token, &liked));
            let _ = proxy.send_event(Msg::Playlists(r));
        });
    }

    /// Log in: a local listener for Spotify's answer on 127.0.0.1:8787, then the consent page in the browser.
    fn login(&mut self, cid: &str) {
        let cid = cid.trim().to_string();
        if !api::valid_client_id(&cid) {
            self.status = (self.t("A Client ID is 32 characters (digits and letters a-f).", "Client ID to 32 znaki (cyfry i litery a-f).").into(), true);
            return;
        }
        let listener = match std::net::TcpListener::bind("127.0.0.1:8787") {
            Ok(l) => l,
            Err(_) => {
                self.status = (self.t("Port 8787 is busy: close the game (or the older mod) and try again.", "Port 8787 jest zajęty: zamknij grę (albo starszy mod) i spróbuj ponownie.").into(), true);
                return;
            }
        };
        if cid != self.saved.client_id { self.saved = api::Saved { client_id: cid.clone(), ..Default::default() }; }
        let _ = api::store(&self.dir, &self.saved);
        let (url, state, verifier) = api::authorize(&cid);
        self.logging_in = true;
        self.status = (self.t("Log in and accept in the browser…", "Zaloguj się i zaakceptuj w przeglądarce…").into(), false);
        let (proxy, dir, pl) = (self.proxy.clone(), self.dir.clone(), self.pl);
        std::thread::spawn(move || {
            let r = wait_callback(listener, &state, pl).and_then(|code| {
                let (access, refresh) = api::exchange(&cid, &code, &verifier)?;
                let user = api::display_name(&access);
                api::store(&dir, &api::Saved { client_id: cid, refresh, user: user.clone() }).map_err(|e| e.to_string())?;
                Ok(user)
            });
            let _ = proxy.send_event(Msg::Login(r));
        });
        open(&url);
    }

    /// Start the game; true = started (the launcher closes).
    fn play(&mut self) -> bool {
        self.save();
        let g = PathBuf::from(self.game.trim());
        if !g.is_file() {
            self.status = (self.t("Set the game's start file first (larp.exe or your .cmd).", "Najpierw ustaw plik startowy gry (larp.exe albo swój .cmd).").into(), true);
            return false;
        }
        // As a double click in Explorer: the game's own console window and a clean start. Through a hidden cmd the
        // game ran without a console and larp laid its memory out differently (the wheel icon stayed blank then).
        use windows_sys::Win32::UI::Shell::ShellExecuteW;
        use windows_sys::Win32::UI::WindowsAndMessaging::SW_SHOWNORMAL;
        let cwd = g.parent().map(Path::to_path_buf).unwrap_or_else(|| self.dir.clone());
        let w = |s: &str| s.encode_utf16().chain(Some(0)).collect::<Vec<u16>>();
        let (verb, file, dir) = (w("open"), w(&g.to_string_lossy()), w(&cwd.to_string_lossy()));
        let r = unsafe { ShellExecuteW(std::ptr::null_mut(), verb.as_ptr(), file.as_ptr(), std::ptr::null(), dir.as_ptr(), SW_SHOWNORMAL) } as isize;
        if r > 32 { true } else {
            self.status = (format!("{} (ShellExecute {r})", self.t("Could not start the game", "Nie udało się uruchomić gry")), true);
            false
        }
    }

    /// A message from the page. Returns true when the launcher should close.
    fn ipc(&mut self, text: &str) -> bool {
        let v: Value = serde_json::from_str(text).unwrap_or(Value::Null);
        let s = |k: &str| v.get(k).and_then(|x| x.as_str()).unwrap_or("").to_string();
        let cmd = s("cmd");
        if cmd != "init" { self.status = (String::new(), false); }
        match cmd.as_str() {
            "init" => self.load_playlists(),
            "lang" => { self.pl = !self.pl; self.save(); if self.logged_in() { self.lists.clear(); self.load_playlists(); } }
            "settings" => {
                if let Some(x) = v.get("shuffle").and_then(|x| x.as_bool()) { self.shuffle = x; }
                if let Some(x) = v.get("volume").and_then(|x| x.as_u64()) { self.volume = x.min(150) as u32; }
                if let Some(x) = v.get("game").and_then(|x| x.as_str()) { self.game = x.to_string(); }
                if let Some(o) = v.get("options").and_then(|x| x.as_object()) {
                    for (i, (k, _, _, _)) in OPTIONS.iter().enumerate() { if let Some(b) = o.get(*k).and_then(|x| x.as_bool()) { self.options[i] = b; } }
                }
                self.save();
                self.status = (self.t("Saved", "Zapisano").into(), false);
            }
            "pad" => {
                let uri = s("uri");
                if self.pad.iter().any(|(u, _)| *u == uri) { self.pad.retain(|(u, _)| *u != uri); }
                else if let Some(p) = self.lists.iter().find(|(u, _)| *u == uri) { self.pad.push(p.clone()); }
                self.save();
            }
            "pad_clear" => { self.pad.clear(); self.save(); }
            "refresh" => { self.lists.clear(); self.load_playlists(); }
            "login" => {
                let raw = s("client_id");
                let c = find_client_id(&raw).unwrap_or_else(|| raw.trim().to_string());
                self.login(&c);
            }
            "logout" => {
                self.saved.refresh.clear();
                self.saved.user.clear();
                let _ = api::store(&self.dir, &self.saved);
                self.lists.clear();
            }
            "copy" => { copy(&s("text")); self.status = (self.t("Copied", "Skopiowano").into(), false); }
            "paste" => match clipboard_text().as_deref().and_then(find_client_id) {
                Some(id) => {
                    self.paste = Some(id);
                    self.status = (self.t("Client ID pasted", "Wklejono Client ID").into(), false);
                }
                None => self.status = (self.t(
                    "No Client ID on the clipboard: copy it from your app's Settings on developer.spotify.com first.",
                    "W schowku nie ma Client ID: najpierw skopiuj go z Settings swojej aplikacji na developer.spotify.com.").into(), true),
            },
            "open" => { let u = s("url"); if u.starts_with("https://") { open(&u); } }
            "browse" => {
                let (proxy, hwnd, pl) = (self.proxy.clone(), self.hwnd, self.pl);
                let start = PathBuf::from(self.game.trim()).parent().map(Path::to_path_buf).filter(|p| p.is_dir()).unwrap_or_else(|| self.dir.clone());
                std::thread::spawn(move || { let _ = proxy.send_event(Msg::Picked(pick_file(hwnd, &start, pl))); });
            }
            "play" => return self.play(),
            _ => {}
        }
        false
    }

    fn event(&mut self, m: Msg) -> bool {
        match m {
            Msg::Ipc(t) => return self.ipc(&t),
            Msg::Picked(p) => if let Some(p) = p {
                self.game = p;
                self.save();
                self.status = (self.t("Saved", "Zapisano").into(), false);
            },
            Msg::Login(r) => {
                self.logging_in = false;
                self.saved = api::load(&self.dir);
                match r {
                    Ok(user) => {
                        self.status = (format!("{}{}", self.t("Connected to Spotify", "Połączono ze Spotify"), if user.is_empty() { String::new() } else { format!(" ({user})") }), false);
                        self.load_playlists();
                    }
                    Err(e) => self.status = (format!("{} {e}", self.t("Login failed:", "Logowanie nie udało się:")), true),
                }
            }
            Msg::Playlists(r) => {
                self.loading = false;
                match r {
                    Ok(l) => {
                        // names from Spotify now (renamed playlists); a picked one gone from the account drops out
                        self.pad = self.pad.iter().filter_map(|(u, _)| l.iter().find(|(lu, _)| lu == u).cloned()).collect();
                        self.lists = l;
                    }
                    Err(e) => self.status = (format!("{} {e}", self.t("Playlists:", "Playlisty:")), true),
                }
            }
        }
        false
    }
}

/// The one request Spotify's redirect sends the browser with: `code` (state checked), answered with a short page.
fn wait_callback(listener: std::net::TcpListener, state: &str, pl: bool) -> Result<String, String> {
    use std::io::{BufRead, BufReader, Write};
    let _ = listener.set_nonblocking(true);
    let t0 = Instant::now();
    loop {
        if t0.elapsed() > Duration::from_secs(300) { return Err(if pl { "nie było odpowiedzi przez 5 minut" } else { "no answer within 5 minutes" }.into()); }
        let (mut s, _) = match listener.accept() {
            Ok(x) => x,
            Err(_) => { std::thread::sleep(Duration::from_millis(100)); continue; }
        };
        let _ = s.set_nonblocking(false);
        let _ = s.set_read_timeout(Some(Duration::from_secs(5)));
        let mut line = String::new();
        let _ = BufReader::new(&s).read_line(&mut line);
        let path = line.split_whitespace().nth(1).unwrap_or("");
        if !path.starts_with("/callback") {
            let _ = s.write_all(b"HTTP/1.1 404 Not Found\r\nContent-Length: 0\r\nConnection: close\r\n\r\n");
            continue;
        }
        let q = |k: &str| path.split_once('?').map(|x| x.1).unwrap_or("").split('&')
            .find_map(|kv| kv.split_once('=').filter(|(a, _)| *a == k).map(|(_, v)| v.to_string())).unwrap_or_default();
        let (code, err, st) = (q("code"), q("error"), q("state"));
        let ok = err.is_empty() && !code.is_empty() && st == state;
        let msg = match (ok, pl) {
            (true, true) => "Połączono ze Spotify. Możesz zamknąć tę kartę i wrócić do Vice-Spotify.",
            (true, false) => "Connected to Spotify. You can close this tab and go back to Vice-Spotify.",
            (false, true) => "Logowanie nie udało się. Wróć do Vice-Spotify i spróbuj ponownie.",
            (false, false) => "Login failed. Go back to Vice-Spotify and try again.",
        };
        let page = format!("<!DOCTYPE html><html><meta charset=\"utf-8\"><title>Vice-Spotify</title><body style=\"margin:0;min-height:100vh;display:grid;\
            place-items:center;background:linear-gradient(160deg,#16082a,#3a0f4f 60%,#ff3e8a 150%);color:#fff;font:17px 'Segoe UI',system-ui,sans-serif\">\
            <div style=\"max-width:420px;padding:26px;border-radius:18px;background:rgba(15,8,30,.8);border:1px solid #ff3ea5\">\
            <h2 style=\"margin:0 0 8px;color:#1ed760\">Vice-Spotify</h2><p>{msg}</p></div></body></html>");
        let _ = write!(s, "HTTP/1.1 200 OK\r\nContent-Type: text/html; charset=utf-8\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{page}", page.len());
        if !err.is_empty() { return Err(format!("Spotify: {err}")); }
        if st != state { return Err("state mismatch".into()); }
        if !code.is_empty() { return Ok(code); }
    }
}

/// The Windows "Open" dialog for the game's start file (.exe/.cmd/.bat), owned by the launcher window.
fn pick_file(owner: isize, start: &Path, pl: bool) -> Option<String> {
    use windows_sys::Win32::System::Com::{CoInitializeEx, COINIT_APARTMENTTHREADED};
    use windows_sys::Win32::UI::Controls::Dialogs::*;
    let w = |s: &str| s.encode_utf16().collect::<Vec<u16>>();
    let filter = w(if pl { "Gra (*.exe;*.cmd;*.bat)\0*.exe;*.cmd;*.bat\0Wszystkie pliki\0*.*\0\0" }
                   else { "Game (*.exe;*.cmd;*.bat)\0*.exe;*.cmd;*.bat\0All files\0*.*\0\0" });
    let title = w(if pl { "Wskaż plik startowy gry\0" } else { "Pick the game's start file\0" });
    let mut dir = w(&start.to_string_lossy()); dir.push(0);
    let mut buf = vec![0u16; 4096];
    let mut ofn: OPENFILENAMEW = unsafe { std::mem::zeroed() };
    ofn.lStructSize = std::mem::size_of::<OPENFILENAMEW>() as u32;
    ofn.hwndOwner = owner as _;
    ofn.lpstrFilter = filter.as_ptr();
    ofn.lpstrFile = buf.as_mut_ptr();
    ofn.nMaxFile = buf.len() as u32;
    ofn.lpstrInitialDir = dir.as_ptr();
    ofn.lpstrTitle = title.as_ptr();
    ofn.Flags = OFN_FILEMUSTEXIST | OFN_PATHMUSTEXIST | OFN_NOCHANGEDIR | OFN_EXPLORER;
    unsafe { CoInitializeEx(std::ptr::null(), COINIT_APARTMENTTHREADED as _); }
    if unsafe { GetOpenFileNameW(&mut ofn) } == 0 { return None; }
    let n = buf.iter().position(|&c| c == 0).unwrap_or(buf.len());
    Some(String::from_utf16_lossy(&buf[..n]))
}

fn main() {
    let event_loop = EventLoopBuilder::<Msg>::with_user_event().build();
    let proxy = event_loop.create_proxy();
    let mut app = App::new(proxy.clone());
    // Big enough for the two columns with nothing to scroll (about 1180 x 940), but never past 92% of the screen's
    // work area; centred on it.
    let (mut w, mut h) = (1180.0_f64, 940.0_f64);
    let mut at = None;
    if let Some(m) = event_loop.primary_monitor() {
        let s = m.size().to_logical::<f64>(m.scale_factor());
        w = w.min(s.width * 0.92);
        h = h.min(s.height * 0.88); // the taskbar
        let p = m.position().to_logical::<f64>(m.scale_factor());
        at = Some(tao::dpi::LogicalPosition::new(p.x + (s.width - w) / 2.0, p.y + (s.height - h) / 2.0 * 0.8));
    }
    let mut builder = WindowBuilder::new();
    if let Some(at) = at { builder = builder.with_position(at); }
    let window = builder
        .with_title("Vice-Spotify")
        .with_inner_size(tao::dpi::LogicalSize::new(w, h))
        .with_min_inner_size(tao::dpi::LogicalSize::new(400.0, 560.0))
        .with_background_color((0x16, 0x08, 0x28, 0xff))
        .build(&event_loop)
        .expect("window");
    {
        use tao::platform::windows::WindowExtWindows;
        app.hwnd = window.hwnd() as isize;
    }
    let ipc_proxy = proxy.clone();
    let webview = WebViewBuilder::new()
        .with_html(PAGE)
        .with_background_color((0x16, 0x08, 0x28, 0xff))
        .with_devtools(cfg!(debug_assertions))
        .with_ipc_handler(move |req| { let _ = ipc_proxy.send_event(Msg::Ipc(req.body().clone())); })
        .build(&window)
        .expect("WebView2 (built into Windows 10/11)");
    event_loop.run(move |event, _, control_flow| {
        *control_flow = ControlFlow::Wait;
        match event {
            Event::WindowEvent { event: WindowEvent::CloseRequested, .. } => *control_flow = ControlFlow::Exit,
            Event::UserEvent(m) => {
                if app.event(m) { *control_flow = ControlFlow::Exit; return; }
                let _ = webview.evaluate_script(&format!("window.render({})", app.state()));
            }
            _ => {}
        }
    });
}

#[cfg(test)]
mod tests {
    use super::find_client_id;

    #[test]
    fn client_id_from_pasted_text() {
        let id = "0123456789abcdef0123456789ABCDEF";
        assert_eq!(find_client_id(id).as_deref(), Some("0123456789abcdef0123456789abcdef"));
        assert_eq!(find_client_id(&format!("  Client ID\n{id}\n")).as_deref(), Some("0123456789abcdef0123456789abcdef"));
        assert_eq!(find_client_id("0123456789abcdef0123456789abcdef0"), None, "33 digits is no Client ID");
        assert_eq!(find_client_id("xyz"), None);
    }
}
