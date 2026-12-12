//! gta-radio-plus: the phone panel (Spotify only). A small web server in the game (port 8787 unless `panel_port` in vi_radio.toml;
//! the home network only, or this PC only with `panel_lan = false`). Every request but the page itself needs the
//! 4-digit PIN from vi_radio_panel.txt (also in vi_radio.log); wrong PINs are slowed down.
//!
//! From the panel: play / pause / skip and the station's volume; your playlists, liked songs and search, started on
//! the Spotify app of this PC (shuffle on/off), which the station plays.
use crate::plus::{self, Ctl};
use crate::{connect, log};
use serde_json::{json, Value};
use std::io::Read;
use std::sync::atomic::{AtomicU32, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};
use tiny_http::{Header, Method, Request, Response, Server};

const PAGE: &str = include_str!("panel.html");
static ADDRESS: Mutex<String> = Mutex::new(String::new());
static PIN: Mutex<String> = Mutex::new(String::new());
static BAD: AtomicU32 = AtomicU32::new(0);
static BAD_SINCE: Mutex<Option<Instant>> = Mutex::new(None);

thread_local! {
    /// The language of the request this panel thread is answering: Polish or English.
    static LANG_PL: std::cell::Cell<bool> = const { std::cell::Cell::new(false) };
}

/// The language the panel was last used in (for texts made without a request: the controller's playlists).
static LAST_PL: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);

/// This thread answers in the panel's last language (plus.rs, the controller's next playlist).
pub fn use_panel_language() { let pl = LAST_PL.load(Ordering::Relaxed); LANG_PL.with(|l| l.set(pl)); }

/// Text in the request's language (the panel sends X-Lang; a browser opening /login sends Accept-Language).
pub fn tr(en: &str, pl: &str) -> String { if LANG_PL.with(|l| l.get()) { pl.to_string() } else { en.to_string() } }

fn wants_polish(rq: &Request) -> bool {
    let h = |name: &'static str| rq.headers().iter().find(|h| h.field.equiv(name)).map(|h| h.value.as_str().trim().to_ascii_lowercase());
    match h("X-Lang") {
        Some(l) if !l.is_empty() => l.starts_with("pl"),
        _ => h("Accept-Language").map(|l| l.starts_with("pl")).unwrap_or(false),
    }
}

/// "http://192.168.1.20:8787" (what the wheel and the log show).
pub fn address() -> String { ADDRESS.lock().map(|a| a.clone()).unwrap_or_default() }

/// This PC's address in the home network (the route a UDP socket would take; nothing is sent).
fn lan_ip() -> Option<String> {
    let s = std::net::UdpSocket::bind("0.0.0.0:0").ok()?;
    s.connect("192.168.0.1:9").ok().or_else(|| s.connect("10.0.0.1:9").ok())?;
    let ip = s.local_addr().ok()?.ip();
    if ip.is_unspecified() || ip.is_loopback() { None } else { Some(ip.to_string()) }
}

pub fn start(port: u16, lan: bool, pin: &str) {
    if let Ok(mut p) = PIN.lock() { *p = pin.to_string(); }
    let bind = if lan { format!("0.0.0.0:{port}") } else { format!("127.0.0.1:{port}") };
    let server = match Server::http(&bind) {
        Ok(s) => Arc::new(s),
        Err(e) => { log(&format!("panel: cannot listen on {bind}: {e} (another program on that port? set panel_port in vi_radio.toml)")); return; }
    };
    let host = if lan { lan_ip().unwrap_or_else(|| "127.0.0.1".into()) } else { "127.0.0.1".into() };
    let addr = format!("http://{host}:{port}");
    if let Ok(mut a) = ADDRESS.lock() { *a = addr.clone(); }
    log(&format!("panel: {addr}  PIN {pin}{}", if lan { "  (open it on a phone in the same Wi-Fi)" } else { "  (this PC only)" }));
    let _ = std::fs::write(crate::our_dir().join("vi_radio_panel.txt"),
        format!("Vice-Spotify phone panel / panel na telefon\r\n\r\nAddress / Adres: {addr}\r\nPIN:             {pin}\r\n\r\n\
                 Open the address on a phone in the same Wi-Fi.\r\nOtworz adres w telefonie podlaczonym do tej samej sieci Wi-Fi.\r\n\r\n\
                 First run: Windows may ask to allow larp.exe through the firewall - allow it on private networks.\r\n\
                 Pierwsze uruchomienie: Windows moze zapytac o zgode zapory dla larp.exe - zezwol na sieci prywatne.\r\n"));
    for i in 0..4 {
        let s = server.clone();
        let _ = std::thread::Builder::new().name(format!("vi_radio panel {i}")).spawn(move || {
            loop {
                match s.recv() {
                    Ok(rq) => { let _ = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| serve(rq))); }
                    Err(e) => { log(&format!("panel: {e}")); std::thread::sleep(Duration::from_secs(1)); }
                }
            }
        });
    }
}

fn reply(rq: Request, code: u16, v: Value) {
    let body = v.to_string();
    let r = Response::from_string(body).with_status_code(code)
        .with_header(Header::from_bytes(&b"Content-Type"[..], &b"application/json; charset=utf-8"[..]).unwrap())
        .with_header(Header::from_bytes(&b"Cache-Control"[..], &b"no-store"[..]).unwrap());
    let _ = rq.respond(r);
}

/// The login page's address on this PC.
fn login_addr() -> String { connect::redirect_uri().replace("/callback", "/login") }

fn html(rq: Request, code: u16, msg: &str) {
    let esc = msg.replace('&', "&amp;").replace('<', "&lt;").replace('>', "&gt;");
    let lang = if tr("en", "pl") == "pl" { "pl" } else { "en" };
    let page = format!("<!DOCTYPE html><html lang=\"{lang}\"><meta charset=\"utf-8\"><meta name=\"viewport\" content=\"width=device-width,initial-scale=1\">\
        <title>Vice-Spotify</title><body style=\"margin:0;min-height:100vh;display:grid;place-items:center;background:linear-gradient(160deg,#1b0933,#3a0f4f 55%,#ff3e8a 140%);\
        color:#fff;font:16px system-ui,sans-serif\"><div style=\"max-width:420px;padding:24px;border-radius:18px;background:rgba(15,8,30,.8);border:1px solid #ff3ea5\">\
        <h2 style=\"margin:0 0 8px;color:#1ed760\">Vice-Spotify</h2><p>{esc}</p></div></body></html>");
    let _ = rq.respond(Response::from_string(page).with_status_code(code)
        .with_header(Header::from_bytes(&b"Content-Type"[..], &b"text/html; charset=utf-8"[..]).unwrap()));
}

fn authorized(rq: &Request) -> bool {
    let want = PIN.lock().map(|p| p.clone()).unwrap_or_default();
    let got = rq.headers().iter().find(|h| h.field.equiv("X-Pin")).map(|h| h.value.as_str().to_string()).unwrap_or_default();
    if !want.is_empty() && got == want { return true; }
    // wrong PIN: after 5 in a minute every further try waits 3 s
    let mut since = BAD_SINCE.lock().unwrap_or_else(|e| e.into_inner());
    if since.map(|t| t.elapsed() > Duration::from_secs(60)).unwrap_or(true) { *since = Some(Instant::now()); BAD.store(0, Ordering::SeqCst); }
    drop(since);
    if BAD.fetch_add(1, Ordering::SeqCst) >= 5 { std::thread::sleep(Duration::from_secs(3)); }
    false
}

fn query(url: &str, key: &str) -> String {
    let q = url.split_once('?').map(|x| x.1).unwrap_or("");
    q.split('&').find_map(|kv| { let (k, v) = kv.split_once('=')?; if k == key { Some(url_decode(v)) } else { None } }).unwrap_or_default()
}

fn url_decode(s: &str) -> String {
    let b = s.as_bytes();
    let mut out = Vec::with_capacity(b.len());
    let mut i = 0;
    while i < b.len() {
        match b[i] {
            b'+' => { out.push(b' '); i += 1; }
            b'%' if i + 2 < b.len() => {
                match u8::from_str_radix(std::str::from_utf8(&b[i + 1..i + 3]).unwrap_or("zz"), 16) { Ok(v) => { out.push(v); i += 3; } Err(_) => { out.push(b'%'); i += 1; } }
            }
            c => { out.push(c); i += 1; }
        }
    }
    String::from_utf8_lossy(&out).into_owned()
}

fn url_encode(s: &str) -> String {
    s.bytes().map(|b| if b.is_ascii_alphanumeric() || b"-_.~".contains(&b) { (b as char).to_string() } else { format!("%{b:02X}") }).collect()
}

fn serve(mut rq: Request) {
    let url = rq.url().to_string();
    let path = url.split('?').next().unwrap_or("").to_string();
    let method = rq.method().clone();
    let pl = wants_polish(&rq);
    LANG_PL.with(|l| l.set(pl));
    if path.starts_with("/api/") { LAST_PL.store(pl, Ordering::Relaxed); }
    if method == Method::Get && (path == "/" || path == "/index.html") {
        let r = Response::from_string(PAGE)
            .with_header(Header::from_bytes(&b"Content-Type"[..], &b"text/html; charset=utf-8"[..]).unwrap())
            .with_header(Header::from_bytes(&b"Cache-Control"[..], &b"no-store"[..]).unwrap());
        let _ = rq.respond(r);
        return;
    }
    if method == Method::Get && (path == "/login" || path == "/callback") {
        // only from a browser on this PC: Spotify sends the browser back to 127.0.0.1
        let local = rq.remote_addr().map(|a| a.ip().is_loopback()).unwrap_or(false);
        if !local { html(rq, 403, &format!("{} {}", tr("Open the Spotify login in a browser on the PC running the game:", "Logowanie Spotify otworz w przegladarce na komputerze z gra:"), login_addr())); return; }
        if path == "/login" {
            match connect::login_url() {
                Ok(u) => { let _ = rq.respond(Response::empty(302).with_header(Header::from_bytes(&b"Location"[..], u.as_bytes()).unwrap())); }
                Err(e) => html(rq, 400, &e),
            }
        } else {
            let err = query(&url, "error");
            let r = if !err.is_empty() { Err(format!("Spotify: {err}")) } else { connect::finish_login(&query(&url, "code"), &query(&url, "state")) };
            match r {
                Ok(user) => {
                    let who = if user.is_empty() { String::new() } else { format!(" {} {user}", tr("as", "jako")) };
                    html(rq, 200, &format!("{}{who}. {}", tr("Connected to Spotify", "Polaczono ze Spotify"),
                                           tr("You can close this tab and go back to the panel on your phone.", "Mozesz zamknac te karte i wrocic do panelu w telefonie.")))
                }
                Err(e) => html(rq, 400, &format!("{} {e}", tr("Login failed:", "Logowanie nie udalo sie:"))),
            }
        }
        return;
    }
    if !path.starts_with("/api/") { let _ = rq.respond(Response::from_string("not found").with_status_code(404)); return; }
    if !authorized(&rq) { reply(rq, 401, json!({"error": "PIN"})); return; }
    let body: Value = if method == Method::Post {
        let mut s = String::new();
        let _ = rq.as_reader().take(64 * 1024).read_to_string(&mut s);
        serde_json::from_str(&s).unwrap_or(Value::Null)
    } else { Value::Null };
    let bs = |k: &str| body.get(k).and_then(|x| x.as_str()).unwrap_or("").to_string();
    let bb = |k: &str| body.get(k).and_then(|x| x.as_bool()).unwrap_or(false);
    let (code, v) = match (method, path.as_str()) {
        (Method::Get, "/api/state") => (200, state()),
        (Method::Post, "/api/ctl") => {
            let c = match bs("c").as_str() { "play" => Some(Ctl::Play), "pause" => Some(Ctl::Pause), "toggle" => Some(Ctl::Toggle), "next" => Some(Ctl::Next), "prev" => Some(Ctl::Prev), _ => None };
            match c { Some(c) => { plus::control(c); (200, json!({"ok": true})) } None => (400, json!({"error": "c"})) }
        }
        (Method::Post, "/api/volume") => {
            plus::set_volume(body.get("v").and_then(|x| x.as_u64()).unwrap_or(100) as u32);
            plus::save();
            (200, json!({"ok": true}))
        }
        (Method::Get, "/api/spotify/playlists") => spotify_playlists(),
        (Method::Get, "/api/spotify/search") => spotify_search(&query(&url, "q")),
        (Method::Post, "/api/spotify/play") => {
            let uri = bs("uri");
            if !(uri.starts_with("spotify:") || uri == "vi:liked") { (400, json!({"error": "uri"})) }
            else { spotify_play(&uri, &bs("name"), bb("shuffle")) }
        }
        (Method::Post, "/api/pad") => {
            let uri = bs("uri");
            if !(uri.starts_with("spotify:") || uri == "vi:liked") { (400, json!({"error": "uri"})) }
            else { plus::set_pad(&uri, &bs("name"), bb("on")); (200, json!({"ok": true})) }
        }
        (Method::Post, "/api/spotify/logout") => { connect::logout(); (200, json!({"ok": true})) }
        (Method::Post, "/api/spotify/client") => match connect::set_client_id(&bs("id")) {
            Ok(()) => (200, json!({"ok": true})),
            Err(e) => (400, json!({"error": e})),
        },
        _ => (404, json!({"error": "not found"})),
    };
    reply(rq, code, v);
}

fn state() -> Value {
    let g = plus::song();
    let st = connect::status();
    let (last_ctx, vol, pad) = plus::with_settings(|x| (x.last_context.clone(), x.volume, x.pad_list.clone())).unwrap_or_default();
    json!({
        "station_on": crate::inject::feeding(),
        "song": {"title": g.title, "artist": g.artist, "album": g.album, "playing": g.playing},
        "volume": vol,
        "pad": pad.iter().map(|(u, n)| json!({"uri": u, "name": n})).collect::<Vec<_>>(),
        "spotify": {"client_id": st.client_id, "logged_in": st.logged_in, "user": st.user, "redirect": connect::redirect_uri(),
                    "last": last_ctx.map(|(u, n, sh)| json!({"uri": u, "name": n, "shuffle": sh}))},
    })
}

/// ureq's TLS through Windows (SChannel): its default provider (rustls) is not built in, and asking for it panics.
pub fn native_tls() -> ureq::tls::TlsConfig {
    ureq::tls::TlsConfig::builder().provider(ureq::tls::TlsProvider::NativeTls).build()
}

// ---- Spotify Web API (with the Connect session's token) ----

pub fn web_get(token: &str, url: &str) -> Result<Value, String> {
    let agent: ureq::Agent = ureq::Agent::config_builder().timeout_global(Some(Duration::from_secs(15))).http_status_as_error(false)
        .tls_config(native_tls()).build().into();
    let resp = agent.get(url).header("Authorization", &format!("Bearer {token}")).call().map_err(|e| e.to_string())?;
    let code = resp.status().as_u16();
    let mut s = String::new();
    resp.into_body().into_reader().take(8 << 20).read_to_string(&mut s).map_err(|e| e.to_string())?;
    if code == 429 { return Err(tr("Spotify: too many requests, try again in a moment", "Spotify: za duzo zapytan, sprobuj za chwile")); }
    if code >= 400 { return Err(format!("Spotify {code}: {}", s.chars().take(200).collect::<String>())); }
    serde_json::from_str(&s).map_err(|e| e.to_string())
}

/// PUT to the Web API (204/200 = done).
fn web_put(token: &str, url: &str, body: &str) -> Result<(), String> {
    let agent: ureq::Agent = ureq::Agent::config_builder().timeout_global(Some(Duration::from_secs(15))).http_status_as_error(false)
        .tls_config(native_tls()).build().into();
    let resp = agent.put(url).header("Authorization", &format!("Bearer {token}")).header("Content-Type", "application/json")
        .send(body).map_err(|e| e.to_string())?;
    let code = resp.status().as_u16();
    if code < 300 { return Ok(()); }
    let mut s = String::new();
    let _ = resp.into_body().into_reader().take(64 << 10).read_to_string(&mut s);
    let msg = serde_json::from_str::<Value>(&s).ok().and_then(|v| v.get("error").and_then(|e| e.get("message")).and_then(|m| m.as_str()).map(str::to_string))
        .unwrap_or_else(|| s.chars().take(160).collect());
    Err(format!("Spotify {code}: {msg}"))
}

/// The Spotify app of this PC among the account's devices: a Computer named like this PC, else the active Computer,
/// else any Computer.
fn pc_device(token: &str) -> Result<(String, String), String> {
    let v = web_get(token, "https://api.spotify.com/v1/me/player/devices")?;
    let host = std::env::var("COMPUTERNAME").unwrap_or_default();
    let devs: Vec<&Value> = v.get("devices").and_then(|d| d.as_array()).map(|a| a.iter().collect()).unwrap_or_default();
    let field = |d: &Value, k: &str| d.get(k).and_then(|x| x.as_str()).unwrap_or("").to_string();
    let comp: Vec<&&Value> = devs.iter().filter(|d| field(d, "type").eq_ignore_ascii_case("computer") && field(d, "id") != "").collect();
    let pick = comp.iter().find(|d| !host.is_empty() && field(d, "name").eq_ignore_ascii_case(&host))
        .or_else(|| comp.iter().find(|d| d.get("is_active").and_then(|x| x.as_bool()).unwrap_or(false)))
        .or_else(|| comp.first());
    let names: Vec<String> = devs.iter().map(|d| format!("{} ({})", field(d, "name"), field(d, "type"))).collect();
    match pick {
        Some(d) => Ok((field(d, "id"), field(d, "name"))),
        None => Err(format!("{} ({}: {})",
                            tr("No Spotify app on this PC - start it and play anything once", "Nie widze aplikacji Spotify na tym PC - uruchom ja i pusc cokolwiek"),
                            tr("devices on the account", "urzadzenia konta"),
                            if names.is_empty() { tr("none", "brak") } else { names.join(", ") })),
    }
}

/// Start a playlist / album / artist on the Spotify app of this PC; the station then plays that app.
/// For the controller's next playlist (plus.rs).
pub fn play_for_pad(uri: &str, name: &str, shuffle: bool) -> (u16, Value) { spotify_play(uri, name, shuffle) }
pub fn playlists_for_pad() -> (u16, Value) { spotify_playlists() }

fn spotify_play(uri: &str, name: &str, shuffle: bool) -> (u16, Value) {
    let token = match need_token() { Ok(t) => t, Err(e) => return e };
    // Spotify not running: start it (hidden) and wait for it to show up as a device
    let found = match pc_device(&token) {
        Ok(d) => Ok(d),
        Err(_) if !crate::spotify_app::running() && crate::spotify_app::ensure_running("a playlist picked in the panel") => {
            let t0 = Instant::now();
            loop {
                std::thread::sleep(Duration::from_secs(2));
                match pc_device(&token) { Ok(d) => break Ok(d), Err(e2) if t0.elapsed() > Duration::from_secs(30) => break Err(e2), Err(_) => {} }
            }
        }
        Err(e) => Err(e),
    };
    let (id, dev) = match found { Ok(d) => d, Err(e) => return (409, json!({"error": e})) };
    // liked songs are no context the Web API can start: the latest 50 go as a track list
    let body = if uri == "vi:liked" {
        let v = match web_get(&token, "https://api.spotify.com/v1/me/tracks?limit=50") { Ok(v) => v, Err(e) => return (502, json!({"error": e})) };
        let uris: Vec<String> = v.get("items").and_then(|i| i.as_array()).into_iter().flatten()
            .filter_map(|it| it.get("track").and_then(|t| t.get("uri")).and_then(|u| u.as_str()).map(str::to_string)).collect();
        if uris.is_empty() { return (404, json!({"error": tr("No liked songs", "Brak polubionych utworow")})); }
        json!({"uris": uris}).to_string()
    } else { json!({"context_uri": uri}).to_string() };
    if let Err(e) = web_put(&token, &format!("https://api.spotify.com/v1/me/player/play?device_id={}", url_encode(&id)), &body) {
        log(&format!("panel: play {uri} on {dev}: {e}"));
        return (502, json!({"error": e}));
    }
    if let Err(e) = web_put(&token, &format!("https://api.spotify.com/v1/me/player/shuffle?state={shuffle}&device_id={}", url_encode(&id)), "") {
        log(&format!("panel: shuffle on {dev}: {e}"));
    }
    log(&format!("panel: playing \"{name}\" ({uri}) on the Spotify app \"{dev}\" (shuffle {shuffle})"));
    plus::play_context(uri, name, shuffle);
    (200, json!({"ok": true, "device": dev}))
}

fn img(v: &Value) -> String {
    v.get("images").and_then(|i| i.as_array()).and_then(|a| a.iter().filter_map(|x| x.get("url").and_then(|u| u.as_str())).last()).unwrap_or("").to_string()
}

fn need_token() -> Result<String, (u16, Value)> {
    let st = connect::status();
    if !st.client_id { return Err((409, json!({"error": tr("Set your Client ID first (steps above)", "Najpierw ustaw Client ID (instrukcja wyzej)"), "setup": "client"}))); }
    if !st.logged_in { return Err((409, json!({"error": format!("{} {}", tr("Log in to Spotify on the PC running the game: open", "Zaloguj Spotify na komputerze z gra: otworz tam"), login_addr()), "setup": "login"}))); }
    connect::web_token().ok_or((502, json!({"error": tr("No Spotify token (log in again on the PC)", "Brak tokenu Spotify (zaloguj sie jeszcze raz na komputerze)"), "setup": "login"})))
}

fn spotify_playlists() -> (u16, Value) {
    let token = match need_token() { Ok(t) => t, Err(e) => return e };
    let mut out = vec![json!({"name": tr("Liked Songs", "Polubione utwory"), "uri": "vi:liked", "image": "", "count": Value::Null, "owner": tr("latest 50", "ostatnie 50")})];
    let mut next = Some("https://api.spotify.com/v1/me/playlists?limit=50".to_string());
    let mut pages = 0;
    while let Some(u) = next.take() {
        pages += 1;
        let v = match web_get(&token, &u) { Ok(v) => v, Err(e) => return (502, json!({"error": e, "items": out})) };
        for p in v.get("items").and_then(|i| i.as_array()).into_iter().flatten() {
            if p.is_null() { continue; }
            let count = p.get("tracks").or_else(|| p.get("items")).and_then(|t| t.get("total")).cloned().unwrap_or(Value::Null);
            out.push(json!({"name": p.get("name").and_then(|x| x.as_str()).unwrap_or(""), "uri": p.get("uri").and_then(|x| x.as_str()).unwrap_or(""),
                            "image": img(p), "count": count, "owner": p.get("owner").and_then(|o| o.get("display_name")).and_then(|x| x.as_str()).unwrap_or("")}));
        }
        next = v.get("next").and_then(|n| n.as_str()).map(str::to_string).filter(|_| pages < 6);
    }
    (200, json!({"items": out}))
}

fn spotify_search(q: &str) -> (u16, Value) {
    if q.trim().is_empty() { return (200, json!({"items": []})); }
    let token = match need_token() { Ok(t) => t, Err(e) => return e };
    let u = format!("https://api.spotify.com/v1/search?type=playlist,album,artist&limit=10&q={}", url_encode(q.trim()));
    let v = match web_get(&token, &u) { Ok(v) => v, Err(e) => return (502, json!({"error": e})) };
    let mut out = Vec::new();
    for (k, kind) in [("artists", tr("Artist", "Wykonawca")), ("playlists", tr("Playlist", "Playlista")), ("albums", "Album".to_string())] {
        for p in v.get(k).and_then(|x| x.get("items")).and_then(|i| i.as_array()).into_iter().flatten() {
            if p.is_null() { continue; }
            let sub = match k {
                "albums" => p.get("artists").and_then(|a| a.as_array()).map(|a| a.iter().filter_map(|x| x.get("name").and_then(|n| n.as_str())).collect::<Vec<_>>().join(", ")).unwrap_or_default(),
                "playlists" => p.get("owner").and_then(|o| o.get("display_name")).and_then(|x| x.as_str()).unwrap_or("").to_string(),
                _ => String::new(),
            };
            out.push(json!({"kind": kind, "name": p.get("name").and_then(|x| x.as_str()).unwrap_or(""), "uri": p.get("uri").and_then(|x| x.as_str()).unwrap_or(""),
                            "image": img(p), "sub": sub}));
        }
    }
    (200, json!({"items": out}))
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn decode() {
        assert_eq!(url_decode("a+b%20c%C5%BC"), "a b cż");
        assert_eq!(url_decode("100%"), "100%");
        assert_eq!(query("/x?q=Radio+Zet&cc=PL", "q"), "Radio Zet");
        assert_eq!(query("/x?q=Radio+Zet&cc=PL", "cc"), "PL");
    }
}
