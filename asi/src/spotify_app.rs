//! Vice-Spotify: the Spotify desktop app without touching it.
//!
//! - At game start (`spotify_autostart`, on by default) the Spotify app is started if it isn't running, and its window
//!   is hidden: it plays in the background. The panel starts it too, when a playlist is picked and it isn't running.
//! - When the game ends (any way: quit, Alt+F4, crash) a guard process (`rundll32 <this dll>,vi_spotify_guard <pid>`)
//!   pauses Spotify and closes it (`spotify_close_on_exit = false`: only pauses it).
use crate::log;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::{Duration, Instant};
use windows_sys::Win32::Foundation::{CloseHandle, BOOL, HWND, LPARAM, INVALID_HANDLE_VALUE};
use windows_sys::Win32::System::Diagnostics::ToolHelp::{CreateToolhelp32Snapshot, Process32FirstW, Process32NextW, PROCESSENTRY32W, TH32CS_SNAPPROCESS};

/// `key = true/false` from vi_radio.toml (missing: `default`).
fn toml_flag(key: &str, default: bool) -> bool {
    let t = std::fs::read_to_string(crate::our_dir().join("vi_radio.toml")).unwrap_or_default();
    let mut v = default;
    for l in t.lines() {
        let l: String = l.split('#').next().unwrap_or("").chars().filter(|c| !c.is_whitespace()).collect::<String>().to_ascii_lowercase();
        if let Some(x) = l.strip_prefix(&format!("{key}=")) {
            if x == "true" { v = true } else if x == "false" { v = false }
        }
    }
    v
}

/// The pids of the running Spotify.exe processes.
pub fn spotify_pids() -> Vec<u32> {
    let mut out = Vec::new();
    unsafe {
        let snap = CreateToolhelp32Snapshot(TH32CS_SNAPPROCESS, 0);
        if snap == INVALID_HANDLE_VALUE || snap.is_null() { return out; }
        let mut e: PROCESSENTRY32W = std::mem::zeroed();
        e.dwSize = std::mem::size_of::<PROCESSENTRY32W>() as u32;
        let mut ok = Process32FirstW(snap, &mut e) != 0;
        while ok {
            let n = e.szExeFile.iter().position(|&c| c == 0).unwrap_or(e.szExeFile.len());
            if String::from_utf16_lossy(&e.szExeFile[..n]).eq_ignore_ascii_case("spotify.exe") { out.push(e.th32ProcessID); }
            ok = Process32NextW(snap, &mut e) != 0;
        }
        CloseHandle(snap);
    }
    out
}

pub fn running() -> bool { !spotify_pids().is_empty() }

static LAUNCHING: AtomicBool = AtomicBool::new(false);

/// Start the Spotify app hidden, if it isn't running. True if it runs (or was just started).
pub fn ensure_running(why: &str) -> bool {
    if running() { return true; }
    if LAUNCHING.swap(true, Ordering::SeqCst) { return true; } // another thread is starting it
    use std::os::windows::process::CommandExt;
    const CREATE_NO_WINDOW: u32 = 0x0800_0000;
    const CREATE_BREAKAWAY_FROM_JOB: u32 = 0x0100_0000;
    let env = |k: &str| std::env::var(k).map(std::path::PathBuf::from).ok();
    // the classic installer, then the Microsoft Store app's alias, then the spotify: link
    let exes: Vec<std::path::PathBuf> = [env("APPDATA").map(|p| p.join("Spotify").join("Spotify.exe")),
                                         env("LOCALAPPDATA").map(|p| p.join("Microsoft").join("WindowsApps").join("Spotify.exe"))]
        .into_iter().flatten().filter(|p| std::fs::symlink_metadata(p).is_ok()).collect();
    let spawn = |exe: &std::path::Path| {
        std::process::Command::new(exe).arg("--minimized").creation_flags(CREATE_BREAKAWAY_FROM_JOB)
            .spawn().or_else(|_| std::process::Command::new(exe).arg("--minimized").spawn())
    };
    let mut how = String::new();
    for exe in &exes {
        if spawn(exe).is_ok() { how = exe.display().to_string(); break; }
    }
    if how.is_empty() {
        let r = std::process::Command::new("cmd").raw_arg("/c start \"\" spotify:").creation_flags(CREATE_NO_WINDOW).spawn();
        if r.is_ok() { how = "spotify: link".into(); }
    }
    if how.is_empty() {
        log(&format!("spotify app: could not start it ({why}); is the Spotify desktop app installed?"));
        LAUNCHING.store(false, Ordering::SeqCst);
        return false;
    }
    log(&format!("spotify app: started hidden ({why}) via {how}"));
    let _ = std::thread::Builder::new().name("vi_radio spotify hide".into()).spawn(|| { hide_windows(Duration::from_secs(40)); LAUNCHING.store(false, Ordering::SeqCst); });
    true
}

struct Find { pids: Vec<u32>, found: Vec<HWND> }

unsafe extern "system" fn each_window(h: HWND, lp: LPARAM) -> BOOL {
    use windows_sys::Win32::UI::WindowsAndMessaging::{GetWindowTextLengthW, GetWindowThreadProcessId, IsWindowVisible, GetWindow, GW_OWNER};
    let f = &mut *(lp as *mut Find);
    let mut pid = 0u32;
    GetWindowThreadProcessId(h, &mut pid);
    if f.pids.contains(&pid) && IsWindowVisible(h) != 0 && GetWindowTextLengthW(h) > 0 && GetWindow(h, GW_OWNER).is_null() { f.found.push(h); }
    1
}

/// Hide Spotify's main window as soon as it shows (it may show more than once while it logs in): for `within`, or until
/// it has stayed hidden for 5 s after the first hide.
fn hide_windows(within: Duration) {
    use windows_sys::Win32::UI::WindowsAndMessaging::{EnumWindows, ShowWindow, SW_HIDE};
    let t0 = Instant::now();
    let mut last_hide: Option<Instant> = None;
    while t0.elapsed() < within {
        let mut f = Find { pids: spotify_pids(), found: Vec::new() };
        if !f.pids.is_empty() { unsafe { EnumWindows(Some(each_window), &mut f as *mut Find as LPARAM); } }
        if !f.found.is_empty() {
            for h in &f.found { unsafe { ShowWindow(*h, SW_HIDE); } }
            if last_hide.is_none() { log(&format!("spotify app: window hidden after {:.1} s", t0.elapsed().as_secs_f32())); }
            last_hide = Some(Instant::now());
        } else if last_hide.is_some_and(|t| t.elapsed() > Duration::from_secs(5)) { break; }
        std::thread::sleep(Duration::from_millis(150));
    }
}

static GUARD: AtomicBool = AtomicBool::new(false);

/// Game start (plus.rs): start Spotify if wanted, and the guard that stops it when the game ends.
pub fn start() {
    if toml_flag("spotify_autostart", true) { ensure_running("game start"); }
    else { log("spotify app: spotify_autostart = false: not started with the game"); }
    spawn_guard();
}

fn spawn_guard() {
    if GUARD.swap(true, Ordering::SeqCst) { return; }
    use std::os::windows::process::CommandExt;
    const CREATE_NO_WINDOW: u32 = 0x0800_0000;
    const CREATE_BREAKAWAY_FROM_JOB: u32 = 0x0100_0000;
    let rundll = std::path::PathBuf::from(std::env::var("SystemRoot").unwrap_or_else(|_| r"C:\Windows".into())).join("System32").join("rundll32.exe");
    let args = format!("\"{}\",vi_spotify_guard {}", crate::our_path().display(), std::process::id());
    let spawn = |flags: u32| std::process::Command::new(&rundll).raw_arg(&args).creation_flags(flags)
        .stdin(std::process::Stdio::null()).stdout(std::process::Stdio::null()).stderr(std::process::Stdio::null()).spawn();
    match spawn(CREATE_NO_WINDOW | CREATE_BREAKAWAY_FROM_JOB).or_else(|_| spawn(CREATE_NO_WINDOW)) {
        Ok(c) => log(&format!("spotify app: exit guard started (pid {}): Spotify is paused{} when the game ends", c.id(),
                              if toml_flag("spotify_close_on_exit", true) { " and closed" } else { "" })),
        Err(e) => { log(&format!("spotify app: exit guard could not start: {e}")); GUARD.store(false, Ordering::SeqCst); }
    }
}

/// Pause Spotify through Windows' media controls.
fn pause() -> windows::core::Result<bool> {
    use windows::Media::Control::GlobalSystemMediaTransportControlsSessionManager as Manager;
    let mgr = Manager::RequestAsync()?.join()?;
    let sessions = mgr.GetSessions()?;
    let mut paused = false;
    for i in 0..sessions.Size()? {
        let s = sessions.GetAt(i)?;
        if s.SourceAppUserModelId().map(|id| id.to_string().to_lowercase().contains("spotify")).unwrap_or(false) {
            s.TryPauseAsync()?.join()?;
            paused = true;
        }
    }
    Ok(paused)
}

/// Close Spotify: ask its windows to close, then end what is left.
fn close() -> usize {
    use windows_sys::Win32::System::Threading::{OpenProcess, TerminateProcess, PROCESS_TERMINATE};
    let pids = spotify_pids();
    let mut n = 0;
    for pid in &pids {
        unsafe {
            let h = OpenProcess(PROCESS_TERMINATE, 0, *pid);
            if !h.is_null() { if TerminateProcess(h, 0) != 0 { n += 1; } CloseHandle(h); }
        }
    }
    n
}

/// rundll32 entry (runs in the guard process, not in the game): wait for the game to end, then pause and close Spotify.
#[no_mangle]
pub unsafe extern "system" fn vi_spotify_guard(_hwnd: usize, _hinst: usize, cmd: *const u8, _show: i32) {
    use windows_sys::Win32::Foundation::{GetLastError, ERROR_ALREADY_EXISTS};
    use windows_sys::Win32::System::Threading::{CreateMutexW, OpenProcess, WaitForSingleObject, INFINITE, PROCESS_SYNCHRONIZE};
    if cmd.is_null() { return; }
    let line = std::ffi::CStr::from_ptr(cmd as *const std::ffi::c_char).to_string_lossy().into_owned();
    let Ok(pid) = line.trim().parse::<u32>() else { return };
    let name: Vec<u16> = format!("Local\\vi_radio_spotify_guard_{pid}").encode_utf16().chain(Some(0)).collect();
    let m = CreateMutexW(std::ptr::null(), 0, name.as_ptr());
    if m.is_null() || GetLastError() == ERROR_ALREADY_EXISTS { return; }
    let h = OpenProcess(PROCESS_SYNCHRONIZE, 0, pid);
    if !h.is_null() { WaitForSingleObject(h, INFINITE); CloseHandle(h); }
    let _ = windows::Win32::System::Com::CoInitializeEx(None, windows::Win32::System::Com::COINIT_MULTITHREADED);
    let paused = pause().unwrap_or(false);
    let mut msg = format!("spotify app: game {pid} ended; Spotify {}", if paused { "paused" } else { "not playing / not found" });
    if toml_flag("spotify_close_on_exit", true) && running() {
        // the volume guard (inject.rs) puts Spotify's own volume back first, and needs Spotify running for that
        let t0 = Instant::now();
        while crate::inject::vol_file().exists() && t0.elapsed() < Duration::from_secs(10) { std::thread::sleep(Duration::from_millis(200)); }
        std::thread::sleep(Duration::from_millis(500));
        msg += &format!(", closed ({} process(es))", close());
    }
    log(&msg);
    CloseHandle(m);
}

#[cfg(test)]
mod tests {
    #[test]
    fn listing_works() { let _ = super::spotify_pids(); }
}
