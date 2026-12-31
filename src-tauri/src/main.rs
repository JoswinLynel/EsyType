#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]
//! EsyType: hold a shortcut, speak, release; the words are transcribed locally and typed where you were.
/// Timestamped event log, compiled into test builds only. Defined before the modules so they can use it.
macro_rules! trace {
    ($($a:tt)*) => {
        #[cfg(feature = "e2e")]
        eprintln!("[{:?}] {}", std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().as_millis() % 100_000, format!($($a)*));
    };
}

mod app_icon;
mod audio;
mod capture;
mod sound;
mod keyhook;
mod meeting_detect;
mod meet_segment;
mod meet_echo;
mod meet_text;
mod clean;
mod dictionary;
mod vocabulary;
mod snippets;
mod undo;
mod hardware;
mod backup;
mod history;
mod insert;
mod caret;
mod notes;
mod models;
mod settings;
mod stt;
mod update;
mod support;

use serde_json::json;
use settings::Settings;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};
use tauri::{AppHandle, Emitter, Manager, WebviewUrl, WebviewWindowBuilder};
use tauri_plugin_global_shortcut::{GlobalShortcutExt, Shortcut, ShortcutState};

/// Presses shorter than this are treated as accidental taps and discarded.
const MIN_HOLD: Duration = Duration::from_millis(400);

#[derive(Clone, Copy, PartialEq)]
enum Mode {
    Hold,
    Toggle,
}

struct Dictation {
    recording: audio::Recording,
    mode: Mode,
    started: Instant,
    target: isize,
    /// Executable name of the target program, only when the user allows it.
    exe: Option<String>,
    /// Executable name used to choose the writing style; read at the start, never stored.
    program: Option<String>,
}

struct Shared {
    settings: Mutex<Settings>,
    keys: Mutex<(Shortcut, Shortcut)>,
    engine: stt::Engine,
    loaded: Mutex<Option<String>>,
    dictation: Mutex<Option<Dictation>>,
    busy: AtomicBool,
    /// The recording being transcribed, until its text is back: kept on disk if EsyType quits meanwhile (0.14).
    in_flight: Mutex<Option<Arc<Vec<f32>>>>,
    downloading: Mutex<Option<String>>,
    cancel_download: Arc<AtomicBool>,
    last: Mutex<serde_json::Value>,
    /// Window and time of the last insertion, to space consecutive dictations apart.
    last_insert: Mutex<Option<(isize, Instant)>>,
    /// None when the database could not be opened; dictation works without it.
    history: Mutex<Option<history::History>>,
    history_error: Mutex<Option<String>>,
    /// The dictionary, compiled for matching; dictation never reads the database for it.
    dict: Mutex<dictionary::Matcher>,
    /// Snippets, compiled for matching, likewise.
    snippets: Mutex<snippets::Matcher>,
    /// The tray's "Clean mode" tick, kept in step with the window's setting.
    tray_clean: Mutex<Option<tauri::menu::CheckMenuItem<tauri::Wry>>>,
    /// Set while EsyType waits for the page to save before quitting.
    flush: Mutex<Option<std::sync::mpsc::Sender<()>>>,
    /// What Undo needs about the last dictation; in memory only.
    last_undo: Mutex<Option<undo::Last>>,
    /// Undo and Paste last shortcuts (None when not set or not available).
    extra_keys: Mutex<(Option<Shortcut>, Option<Shortcut>)>,
    /// settings.json could not be read in full at start-up; shown until dismissed.
    settings_problem: Mutex<Option<settings::Problem>>,
    /// Bumped on every pause or resume of the shortcuts, so a stale 20-second restore does nothing.
    pause_gen: AtomicU64,
    mic_testing: AtomicBool,
    /// The tray shows the recording dot.
    tray_recording: AtomicBool,
    /// Bumped each time the pill shows a new state, so a hide timer from an earlier state does nothing.
    pill_gen: AtomicU64,
    /// EsyMeet (plan 8.2): the meeting detector and what the prompt shows.
    meet: Mutex<MeetPrompt>,
    tray_meet: Mutex<Option<tauri::menu::MenuItem<tauri::Wry>>>,
    /// EsyMeet (plan 8.3): the meeting session, if one is open (recording or paused).
    session: Mutex<Option<Session>>,
    /// A session is open: the tray keeps its recording icon through dictations in between.
    meeting_live: AtomicBool,
    /// A newer EsyType on GitHub (update::check), and the tray menu, which gains a Download line for it.
    update: Mutex<Option<String>>,
    tray_menu: Mutex<Option<tauri::menu::Menu<tauri::Wry>>>,
}

/// The "Meeting detected" prompt: the rules, the app it is showing for (None: hidden), a counter so an old fade timer
/// does nothing, and whether the tray currently offers "Start meeting transcription".
#[derive(Default)]
struct MeetPrompt {
    detector: meeting_detect::Detector,
    /// When to ask "Meeting finished?" during a session, and whether that question is showing.
    finish: meeting_detect::FinishWatch,
    asking: bool,
    showing: Option<&'static str>,
    gen: u64,
    tray_on: bool,
}

fn escape() -> Shortcut {
    "Escape".parse().unwrap()
}

/// The bundled Silero voice activity model: next to the executable in builds, in src-tauri during development.
fn vad_model() -> Option<std::path::PathBuf> {
    let exe = std::env::current_exe().ok()?;
    let dir = exe.parent()?;
    [dir.join("resources/ggml-silero-v6.2.0.bin"), dir.join("../../resources/ggml-silero-v6.2.0.bin")].into_iter().find(|p| p.exists())
}

fn logical() -> usize {
    std::thread::available_parallelism().map(|n| n.get()).unwrap_or(1)
}

fn physical() -> Option<usize> {
    sysinfo::System::physical_core_count().ok()
}

// ---------- recording pill ----------

/// Pill states during which the tray icon shows the red recording dot.
fn tray_recording(state: &str) -> bool {
    matches!(state, "listening" | "recording" | "processing" | "inserting")
}

fn set_tray(app: &AppHandle, state: &str) {
    #[cfg(feature = "e2e")]
    if std::env::var_os("ESYTYPE_TEST_NO_TRAY").is_some() {
        return; // timing comparisons: the dictation path without the tray change
    }
    let rec = tray_recording(state) || app.state::<Shared>().meeting_live.load(Ordering::SeqCst);
    if app.state::<Shared>().tray_recording.swap(rec, Ordering::SeqCst) == rec {
        return;
    }
    // Queued on the main thread: the dictation thread never waits for the tray.
    let a = app.clone();
    let _ = app.run_on_main_thread(move || {
        if let Some(t) = a.tray_by_id("main") {
            let icon = if rec { Some(tauri::include_image!("icons/tray-recording.png")) } else { a.default_window_icon().cloned() };
            let _ = t.set_icon(icon);
            let _ = t.set_tooltip(Some(if rec { "EsyType · Recording" } else { TRAY_TIP }));
        }
        trace!("tray: {}", if rec { "recording" } else { "rest" });
    });
}

const TRAY_TIP: &str = "EsyType: hold your shortcut to dictate";

fn pill(app: &AppHandle, state: &str, message: &str) {
    set_tray(app, state);
    if state == "error" || state == "unsure" {
        support::note(message); // EsyType's own message, never the dictated text
    }
    let gen = if state != "hidden" { app.state::<Shared>().pill_gen.fetch_add(1, Ordering::SeqCst) + 1 } else { app.state::<Shared>().pill_gen.load(Ordering::SeqCst) };
    if let Some(w) = app.get_webview_window("pill") {
        let _ = w.emit("pill", json!({ "state": state, "message": message }));
        if state != "hidden" {
            // Shown without activating, so the caret stays in the user's document.
            show_quietly(&w, true);
        } else {
            // The page fades the pill out and lays out the next "listening" pill while it is invisible, so the next
            // show is already the right size and its first frame is not the old pill (owner, 7 Dec: the pill stuttered).
            let app = app.clone();
            std::thread::spawn(move || {
                std::thread::sleep(PILL_FADE);
                if app.state::<Shared>().pill_gen.load(Ordering::SeqCst) == gen {
                    show_quietly(&w, false);
                }
            });
        }
    }
}
const PILL_FADE: Duration = Duration::from_millis(220);

/// Hides the pill after `ms`, unless it has shown anything since (a later dictation keeps its own pill and timer).
fn hide_pill_after(app: &AppHandle, ms: u64) {
    let app = app.clone();
    let gen = app.state::<Shared>().pill_gen.load(Ordering::SeqCst);
    std::thread::spawn(move || {
        std::thread::sleep(Duration::from_millis(ms));
        let s = app.state::<Shared>();
        if s.pill_gen.load(Ordering::SeqCst) == gen && s.dictation.lock().unwrap().is_none() && !s.busy.load(Ordering::SeqCst) {
            pill(&app, "hidden", "");
        }
    });
}

/// Light or dark for the main window. WebView2 takes its colour scheme from the window, so the page's
/// `prefers-color-scheme` follows, and so does the title bar. "system" follows Windows' app mode, also when it changes.
fn apply_theme(app: &AppHandle, theme: &str) {
    if let Some(w) = app.get_webview_window("main") {
        let _ = w.set_theme(match theme { "dark" => Some(tauri::Theme::Dark), "light" => Some(tauri::Theme::Light), _ => None });
    }
}

/// Windows' "Transparency effects" switch (Settings > Personalisation > Colours), which also goes off in battery saver.
/// The window uses frosted glass only while it is on.
/// Small things the window remembers between launches (last page, last Settings section, folded banners), kept in
/// EsyType's data folder rather than the webview's storage, so each profile has its own.
fn ui_state_path() -> std::path::PathBuf {
    settings::data_dir().join("ui-state.json")
}
static UI_STATE: Mutex<()> = Mutex::new(());

#[tauri::command]
fn ui_state() -> serde_json::Value {
    let _g = UI_STATE.lock();
    std::fs::read_to_string(ui_state_path()).ok().and_then(|s| serde_json::from_str(&s).ok()).filter(|v: &serde_json::Value| v.is_object()).unwrap_or_else(|| json!({}))
}

#[tauri::command]
fn ui_remember(key: String, value: String) -> Result<(), String> {
    if key.len() > 64 || value.len() > 256 {
        return Err("Too long.".into());
    }
    let mut v = ui_state();
    let _g = UI_STATE.lock();
    v[key] = json!(value);
    let p = ui_state_path();
    let tmp = p.with_extension("json.tmp");
    std::fs::write(&tmp, v.to_string()).and_then(|_| std::fs::rename(&tmp, &p)).map_err(|e| e.to_string())
}

/// Whether Windows' microphone privacy switches let desktop apps use the microphone (Settings, Privacy, Microphone).
/// A missing value means Windows has not been asked to block it.
#[tauri::command]
fn microphone_allowed() -> bool {
    use windows::core::{HSTRING, PCWSTR};
    use windows::Win32::System::Registry::{RegGetValueW, HKEY_CURRENT_USER, RRF_RT_REG_SZ};
    let read = |key: &str| -> Option<String> {
        let mut buf = [0u16; 32];
        let mut n = std::mem::size_of_val(&buf) as u32;
        let k = HSTRING::from(key);
        let r = unsafe { RegGetValueW(HKEY_CURRENT_USER, PCWSTR(k.as_ptr()), windows::core::w!("Value"), RRF_RT_REG_SZ, None, Some(buf.as_mut_ptr() as *mut _), Some(&mut n)) };
        r.is_ok().then(|| String::from_utf16_lossy(&buf[..(n as usize / 2).saturating_sub(1)]))
    };
    #[cfg(feature = "e2e")]
    if std::env::var_os("ESYTYPE_TEST_MIC_DENIED").is_some() {
        return false; // as if Windows' privacy settings blocked the microphone (never changed by a test)
    }
    let base = r"Software\Microsoft\Windows\CurrentVersion\CapabilityAccessManager\ConsentStore\microphone";
    [read(base), read(&format!(r"{base}\NonPackaged"))].iter().all(|v| v.as_deref() != Some("Deny"))
}

/// EsyAI's website, from About. Only this one address can be opened.
#[tauri::command]
fn open_website() -> Result<(), String> {
    std::process::Command::new("explorer.exe").arg("https://esyai.co.uk").spawn().map(|_| ()).map_err(|e| e.to_string())
}

// ---------- update check (owner, 6 Dec 2026) ----------

/// Where the version file is read from; test builds can point at a local file server.
fn update_url() -> String {
    #[cfg(feature = "e2e")]
    if let Ok(u) = std::env::var("ESYTYPE_TEST_UPDATE_URL") {
        return u;
    }
    update::LATEST_URL.into()
}

/// Asks GitHub and records the answer: the Home banner and the tray's Download line follow it.
fn run_update_check(app: &AppHandle) -> Result<Option<String>, String> {
    let found = update::check(&update_url(), env!("CARGO_PKG_VERSION"))?;
    let shared = app.state::<Shared>();
    let before = std::mem::replace(&mut *shared.update.lock().unwrap(), found.clone());
    if found != before {
        let menu = shared.tray_menu.lock().unwrap().clone(); // not held while the menu changes (see watch_meetings)
        if let Some(menu) = menu {
            if before.is_some() {
                let _ = menu.remove_at(0);
            }
            if let Some(v) = &found {
                if let Ok(item) = tauri::menu::MenuItem::with_id(app, "update", format!("Download EsyType {v}"), true, None::<&str>) {
                    let _ = menu.insert(&item, 0);
                }
            }
        }
        let _ = app.emit("update", ());
    }
    Ok(found)
}

/// About a minute after start, then once a day (wall-clock time, so a PC that slept all night still checks).
fn watch_updates(app: &AppHandle) {
    let app = app.clone();
    std::thread::spawn(move || {
        #[allow(unused_mut)]
        let mut first = Duration::from_secs(60);
        #[cfg(feature = "e2e")]
        if std::env::var_os("ESYTYPE_TEST_UPDATE_URL").is_some() {
            first = Duration::from_secs(3);
        }
        std::thread::sleep(first);
        let mut last: Option<std::time::SystemTime> = None;
        loop {
            let due = last.map_or(true, |t| t.elapsed().map_or(true, |e| e >= Duration::from_secs(24 * 3600)));
            if due && app.state::<Shared>().settings.lock().unwrap().update_check {
                if let Err(_e) = run_update_check(&app) {
                    trace!("update check: {_e}"); // trace! is empty outside test builds
                }
                last = Some(std::time::SystemTime::now());
            }
            std::thread::sleep(Duration::from_secs(600));
        }
    });
}

#[tauri::command]
fn update_state(app: AppHandle) -> Option<String> {
    app.state::<Shared>().update.lock().unwrap().clone()
}

/// Settings' "Check now": the newer version, or None when this one is the latest.
#[tauri::command]
async fn update_check(app: AppHandle) -> Result<Option<String>, String> {
    tauri::async_runtime::spawn_blocking(move || run_update_check(&app)).await.map_err(|e| e.to_string())?
}

/// Opens the new installer's download or the changelog in the browser. Only these two addresses can be opened.
#[tauri::command]
fn update_open(app: AppHandle, what: String) -> Result<(), String> {
    let url = match what.as_str() {
        "changes" => update::CHANGES_URL.to_string(),
        "download" => update::download_url(&app.state::<Shared>().update.lock().unwrap().clone().ok_or("No update is available.")?),
        _ => return Err("Unknown link.".into()),
    };
    std::process::Command::new("explorer.exe").arg(url).spawn().map(|_| ()).map_err(|e| e.to_string())
}

// ---------- help and contact (owner, 7 Dec 2026) ----------

/// Settings > Help & contact: the problem report (shown before it is copied or sent).
#[tauri::command]
fn problem_report(app: AppHandle) -> String {
    let s = app.state::<Shared>();
    let settings = s.settings.lock().unwrap().clone();
    let loaded = s.loaded.lock().unwrap().clone();
    let threads = settings::effective_threads(settings.threads, logical(), physical());
    support::report(&settings, &hardware::detect(), loaded.as_deref(), threads)
}

/// Sends the contact form to EsyAI through its website, with the problem report if `attach`.
#[tauri::command]
async fn contact_send(app: AppHandle, name: String, email: String, topic: String, message: String, attach: bool) -> Result<(), String> {
    tauri::async_runtime::spawn_blocking(move || {
        let report = attach.then(|| problem_report(app.clone()));
        let msg = support::message(&name, &email, &topic, &message, report.as_deref())?;
        #[allow(unused_mut)]
        let mut url = support::CONTACT_URL.to_string();
        #[cfg(feature = "e2e")]
        if let Ok(u) = std::env::var("ESYTYPE_TEST_CONTACT_URL") {
            url = u; // test builds: a local server, never the website
        }
        support::send(&url, &msg)
    })
    .await
    .map_err(|e| e.to_string())?
}

#[tauri::command]
fn open_mic_privacy() -> Result<(), String> {
    std::process::Command::new("explorer.exe").arg("ms-settings:privacy-microphone").spawn().map(|_| ()).map_err(|e| e.to_string())
}

/// The pill's and the meeting prompt's glass opacity, 0..1 (Settings > General > Appearance).
#[tauri::command]
fn glass_opacity(app: AppHandle) -> f64 {
    app.state::<Shared>().settings.lock().unwrap().glass()
}

#[tauri::command]
fn transparency_effects() -> bool {
    // Test builds only: lets the theme test see the solid fallback without touching the Windows setting.
    #[cfg(feature = "e2e")]
    if let Ok(v) = std::env::var("ESYTYPE_TEST_TRANSPARENCY") {
        return v != "0";
    }
    use windows::core::w;
    use windows::Win32::System::Registry::{RegGetValueW, HKEY_CURRENT_USER, RRF_RT_REG_DWORD};
    let mut v: u32 = 1;
    let mut n = std::mem::size_of::<u32>() as u32;
    let r = unsafe {
        RegGetValueW(HKEY_CURRENT_USER, w!(r"Software\Microsoft\Windows\CurrentVersion\Themes\Personalize"), w!("EnableTransparency"),
            RRF_RT_REG_DWORD, None, Some(&mut v as *mut u32 as *mut _), Some(&mut n))
    };
    r.is_err() || v != 0 // no value recorded: Windows' default, which is on
}

fn create_pill(app: &AppHandle) -> tauri::Result<()> {
    // The window is exactly the pill's size; the page reports its size as the pill changes (pill_shape).
    let (w, h) = (300.0, 44.0);
    let win = WebviewWindowBuilder::new(app, "pill", WebviewUrl::App("pill.html".into()))
        .title("EsyType recording")
        .inner_size(w, h)
        .resizable(false)
        .decorations(false)
        .transparent(true)
        .shadow(false)
        .always_on_top(true)
        .skip_taskbar(true)
        .focusable(false)
        .focused(false) // never take focus, not even when Windows starts EsyType at login
        .visible(false)
        .build()?;
    never_activate(&win);
    // No Acrylic: Windows draws it only in a rectangle, and the owner prefers the capsule with a light frost (25 Nov).
    place_pill(&win, w, h);
    Ok(())
}

/// For the pill and the meeting prompt: clicking (or pressing through accessibility tools) one of their buttons must
/// not activate them, so the caret and keys stay in the user's app (Undo's keys belong to the window dictated into).
/// They are capsules on transparent windows, so Windows must not round (or outline) the window's corners itself.
fn never_activate(win: &tauri::WebviewWindow) {
    if let Ok(h) = win.hwnd() {
        use windows::Win32::Graphics::Dwm::{DwmSetWindowAttribute, DWMWA_WINDOW_CORNER_PREFERENCE, DWMWCP_DONOTROUND};
        use windows::Win32::UI::WindowsAndMessaging::{GetWindowLongPtrW, SetWindowLongPtrW, GWL_EXSTYLE, WS_EX_NOACTIVATE};
        let hwnd = windows::Win32::Foundation::HWND(h.0 as _);
        unsafe {
            let ex = GetWindowLongPtrW(hwnd, GWL_EXSTYLE);
            SetWindowLongPtrW(hwnd, GWL_EXSTYLE, ex | WS_EX_NOACTIVATE.0 as isize);
            let round = DWMWCP_DONOTROUND;
            let _ = DwmSetWindowAttribute(hwnd, DWMWA_WINDOW_CORNER_PREFERENCE, &round as *const _ as *const core::ffi::c_void, std::mem::size_of_val(&round) as u32);
        }
    }
}

/// Shows or hides a window without activating it. Tauri does not know about a window shown this way, so its own hide()
/// would do nothing: both go through Windows directly. Shown, it is also raised to the top of the always-on-top windows
/// (still without activating): otherwise another always-on-top window raised since, such as a meeting app's small call
/// window, would cover it (seen with a test window, 25 Nov).
fn show_quietly(win: &tauri::WebviewWindow, show: bool) {
    if let Ok(h) = win.hwnd() {
        use windows::Win32::UI::WindowsAndMessaging::{SetWindowPos, ShowWindow, HWND_TOPMOST, SWP_NOACTIVATE, SWP_NOMOVE, SWP_NOSIZE, SWP_SHOWWINDOW, SW_HIDE};
        let hwnd = windows::Win32::Foundation::HWND(h.0 as _);
        unsafe {
            if show {
                let _ = SetWindowPos(hwnd, Some(HWND_TOPMOST), 0, 0, 0, 0, SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE | SWP_SHOWWINDOW);
            } else {
                let _ = ShowWindow(hwnd, SW_HIDE);
            }
        }
    }
}

// ---------- EsyMeet: meeting detection and the prompt (plan 8.2) ----------

fn create_prompt(app: &AppHandle) -> tauri::Result<()> {
    // Like the pill: exactly the capsule's size (prompt_shape), never activated, at the top centre of the main screen.
    let (w, h) = (480.0, 56.0);
    let win = WebviewWindowBuilder::new(app, "prompt", WebviewUrl::App("prompt.html".into()))
        .title("EsyMeet")
        .inner_size(w, h)
        .resizable(false)
        .decorations(false)
        .transparent(true)
        .shadow(false)
        .always_on_top(true)
        .skip_taskbar(true)
        .focusable(false)
        .focused(false)
        .visible(false)
        .build()?;
    never_activate(&win);
    place_prompt(&win, w, h);
    Ok(())
}

fn place_prompt(win: &tauri::WebviewWindow, w: f64, h: f64) {
    let _ = win.set_size(tauri::LogicalSize::new(w, h));
    if let Ok(Some(m)) = win.primary_monitor() {
        let sf = m.scale_factor();
        let area = m.work_area();
        let x = area.position.x + ((area.size.width as f64 - w * sf) / 2.0) as i32;
        let y = area.position.y + (16.0 * sf) as i32;
        let _ = win.set_position(tauri::PhysicalPosition::new(x, y));
    }
}

/// The prompt page reports its capsule's size (CSS pixels); the window follows.
#[tauri::command]
fn prompt_shape(app: AppHandle, w: f64, h: f64) {
    if let Some(win) = app.get_webview_window("prompt") {
        if w >= 40.0 && h >= 20.0 && w <= 1200.0 && h <= 120.0 {
            place_prompt(&win, w.ceil(), h.ceil());
        }
    }
}

/// Shows the prompt for an app, or hides it (None).
fn show_prompt(app: &AppHandle, name: Option<&str>) {
    if let Some(w) = app.get_webview_window("prompt") {
        let _ = w.emit("prompt", json!({ "app": name }));
        show_quietly(&w, name.is_some());
    }
}

/// How long an unanswered prompt stays (owner, 25 Nov: 30 s; the tray offers Start for the rest of the call).
const PROMPT_FADE: Duration = Duration::from_secs(30);

/// How often the watcher looks. Each look asks every microphone for its audio sessions, a few milliseconds: at 1 s the
/// watcher cost 0.7% of one core (measured 25 Nov).
const MEET_CHECK: Duration = Duration::from_secs(2);

/// Asks Windows which programs are capturing, every MEET_CHECK, and applies the rules (meeting_detect). Never records
/// anything.
fn watch_meetings(app: &AppHandle) {
    let app = app.clone();
    // Test builds only: the meeting suite's own program counts as a meeting app.
    #[cfg(feature = "e2e")]
    let test_exe = std::env::var("ESYTYPE_TEST_MEET_EXE").ok();
    #[cfg(not(feature = "e2e"))]
    let test_exe: Option<String> = None;
    let (mut last_save, mut saving) = (Instant::now(), None);
    std::thread::spawn(move || loop {
        let id = app.state::<Shared>().session.lock().unwrap().as_ref().map(|s| s.id);
        let in_session = id.is_some();
        if id != saving {
            (saving, last_save) = (id, Instant::now()); // a new session: its first save MEET_SAVE after its start
        }
        if in_session && last_save.elapsed() >= MEET_SAVE {
            last_save = Instant::now();
            let progress = app.state::<Shared>().session.lock().unwrap().as_ref().filter(|s| s.capture.is_some()).map(|s| (s.id, s.elapsed().as_millis() as i64));
            if let Some((id, ms)) = progress {
                let _ = with_history(&app, |h| h.meeting_progress(id, "recording", ms));
            }
        }
        let settings = app.state::<Shared>().settings.lock().unwrap().clone();
        let (enabled, off) = (settings.meet_detect && !in_session, settings.meet_off.clone()); // no prompt while a meeting is being transcribed
        // "Meeting finished?" (owner, 5 Dec): only while recording. The session is read before the prompt lock is taken.
        let recording = app.state::<Shared>().session.lock().unwrap().as_ref().filter(|s| s.capture.is_some()).map(|s| (s.app.clone(), *s.heard.lock().unwrap()));
        if let Some((from_app, heard)) = recording {
            let app_active = from_app.as_ref().map(|n| meeting_detect::read_active(test_exe.as_deref()).iter().any(|a| a.name == n.as_str()));
            let rules = finish_rules(&settings);
            let shared = app.state::<Shared>();
            let mut m = shared.meet.lock().unwrap();
            if !m.asking {
                if let Some(_reason) = m.finish.step(Instant::now(), app_active, heard, &rules) {
                    trace!("meeting finished? {_reason:?}");
                    m.asking = true;
                    m.gen += 1;
                    let gen = m.gen;
                    drop(m);
                    show_finish(&app, from_app.as_deref(), settings.meet_finish_secs.clamp(5, 600), gen);
                }
            }
        }
        // Nothing is read while detection is off; an open prompt still goes.
        let active = if enabled { meeting_detect::read_active(test_exe.as_deref()) } else { Vec::new() };
        let shared = app.state::<Shared>();
        let mut m = shared.meet.lock().unwrap();
        for e in m.detector.step(&active, Instant::now(), enabled, &off) {
            match e {
                meeting_detect::Event::Prompt { key, name } => {
                    trace!("meeting detected");
                    m.showing = Some(key);
                    m.gen += 1;
                    show_prompt(&app, Some(name));
                    let (a, gen) = (app.clone(), m.gen);
                    std::thread::spawn(move || {
                        std::thread::sleep(PROMPT_FADE);
                        let shared = a.state::<Shared>();
                        let mut m = shared.meet.lock().unwrap();
                        if m.gen == gen && m.showing.is_some() {
                            m.detector.faded();
                            m.showing = None;
                            m.gen += 1;
                            show_prompt(&a, None);
                        }
                    });
                }
                meeting_detect::Event::Ended { .. } => {
                    m.showing = None;
                    m.gen += 1;
                    show_prompt(&app, None);
                }
            }
        }
        let on = in_session || m.detector.in_meeting(enabled, &off).is_some();
        let changed = on != m.tray_on;
        m.tray_on = on;
        drop(m);
        // The tray item is changed on the main thread, and this waits for it: never while holding a lock the main thread
        // may want (a Start or Stop pressed at that moment deadlocked both, and the second session never saved).
        if changed {
            let item = shared.tray_meet.lock().unwrap().clone();
            if let Some(item) = item {
                let _ = item.set_enabled(on);
            }
        }
        std::thread::sleep(MEET_CHECK);
    });
}

/// "Meeting finished?" rules from Settings > Meetings (test builds can shorten the waits).
fn finish_rules(s: &Settings) -> meeting_detect::FinishRules {
    #[allow(unused_mut)]
    let mut r = meeting_detect::FinishRules { ask: s.meet_finish_ask, quiet: Duration::from_secs(s.meet_quiet_mins.clamp(1, 60) as u64 * 60), grace: Duration::from_secs(15) };
    #[cfg(feature = "e2e")]
    {
        let secs = |k: &str| std::env::var(k).ok().and_then(|v| v.parse::<u64>().ok()).map(Duration::from_secs);
        r.quiet = secs("ESYTYPE_TEST_MEET_QUIET_SECS").unwrap_or(r.quiet);
        r.grace = secs("ESYTYPE_TEST_MEET_END_GRACE_SECS").unwrap_or(r.grace);
    }
    r
}

/// Shows "Meeting finished?" with Stop transcription filling over `secs`. Unless answered (gen changes), the
/// transcription stops when it is full, then "Transcription stopped · saved" shows for a moment. The countdown runs
/// here, not in the prompt's page, so it stops the transcription even if that page is slow.
fn show_finish(app: &AppHandle, from_app: Option<&str>, secs: u32, gen: u64) {
    if let Some(w) = app.get_webview_window("prompt") {
        let _ = w.emit("prompt", json!({ "kind": "finish", "app": from_app.unwrap_or(""), "seconds": secs }));
        show_quietly(&w, true);
    }
    let a = app.clone();
    std::thread::spawn(move || {
        std::thread::sleep(Duration::from_secs(secs as u64));
        {
            let shared = a.state::<Shared>();
            let mut m = shared.meet.lock().unwrap();
            if m.gen != gen || !m.asking {
                return; // answered, or stopped another way
            }
            m.asking = false;
            m.gen += 1;
        }
        trace!("meeting finished: stopped after the countdown");
        let _ = meet_stop(a.clone());
        let gen = a.state::<Shared>().meet.lock().unwrap().gen;
        if let Some(w) = a.get_webview_window("prompt") {
            let _ = w.emit("prompt", json!({ "kind": "stopped" }));
            show_quietly(&w, true);
        }
        std::thread::sleep(Duration::from_secs(3));
        if a.state::<Shared>().meet.lock().unwrap().gen == gen {
            show_prompt(&a, None);
        }
    });
}

/// "Meeting finished?" answered: Stop transcription (stop: true) or Not finished.
#[tauri::command]
fn meet_finish(app: AppHandle, stop: bool) -> Result<(), String> {
    {
        let shared = app.state::<Shared>();
        let mut m = shared.meet.lock().unwrap();
        if !m.asking {
            return Ok(());
        }
        m.asking = false;
        m.gen += 1;
        if !stop {
            m.finish.not_finished(Instant::now());
        }
    }
    show_prompt(&app, None);
    if stop { meet_stop(app) } else { Ok(()) }
}

/// The prompt's buttons: Start transcription (start: true) or Not now.
#[tauri::command]
fn meet_answer(app: AppHandle, start: bool) {
    {
        let shared = app.state::<Shared>();
        let mut m = shared.meet.lock().unwrap();
        m.detector.answer();
        m.showing = None;
        m.gen += 1;
    }
    show_prompt(&app, None);
    if start {
        let name = {
            let shared = app.state::<Shared>();
            let m = shared.meet.lock().unwrap();
            m.detector.in_meeting(true, &[]).map(str::to_string)
        };
        if let Err(e) = meet_start(&app, name.as_deref()) {
            eprintln!("meeting: {e}");
        }
        show_main(&app);
        let _ = app.emit_to("main", "open-tab", "meet");
    }
}

/// The tray's meeting item: Start meeting transcription, or Stop while a session is open.
fn meet_tray(app: &AppHandle) {
    if app.state::<Shared>().session.lock().unwrap().is_some() {
        let _ = meet_stop(app.clone());
    } else {
        meet_answer(app.clone(), true);
    }
}

// ---------- EsyMeet: the recording session (plan 8.3) ----------

/// Seconds per temporary audio piece (8.1 report). A piece's file is deleted as soon as everything in it is
/// transcribed and saved (9.2), and the rest at Stop. No meeting audio is kept.
const MEET_PIECE_SECS: u32 = 30;
const MEET_PIECE: u64 = MEET_PIECE_SECS as u64 * meet_segment::RATE as u64;
const SIDES: [&str; 2] = ["you", "others"]; // capture::Source order: microphone, PC sound

/// An open meeting session. `capture` is None while paused; each resume records a new part (its own folder).
struct Session {
    id: i64,
    app: Option<String>,
    capture: Option<capture::Capture>,
    part: u32,
    /// Time recorded by the parts already stopped.
    recorded: Duration,
    /// Microphone pieces skipped as echo of the PC sound (9.3).
    echo: Arc<std::sync::atomic::AtomicUsize>,
    /// When speech was last cut into a piece on either side (the "Meeting finished?" silence check).
    heard: Arc<Mutex<Instant>>,
}

impl Session {
    fn elapsed(&self) -> Duration {
        self.recorded + self.capture.as_ref().map_or(Duration::ZERO, |c| c.start.elapsed())
    }
}

/// Where sessions keep their temporary audio pieces (deleted once transcribed, at Stop, and after a crash once the
/// leftovers are transcribed).
fn meeting_audio_dir() -> std::path::PathBuf {
    settings::data_dir().join("meeting-audio")
}

/// Deletes a part's audio files as soon as nothing in them is still needed: everything before the segmenter's position
/// that is not in a piece waiting to be transcribed (9.2).
struct Pruner {
    dir: std::path::PathBuf,
    /// Per side: the timeline position the segmenter no longer needs audio before.
    consumed: [std::sync::atomic::AtomicU64; 2],
    /// Per side: start positions of pieces sent and not yet saved.
    pending: Mutex<[std::collections::BTreeMap<u64, usize>; 2]>,
    /// Per side: the next file not yet deleted.
    next: Mutex<[u64; 2]>,
}

impl Pruner {
    fn prune(&self, i: usize) {
        let safe = self.pending.lock().unwrap()[i].keys().next().copied().unwrap_or(u64::MAX).min(self.consumed[i].load(Ordering::SeqCst));
        let mut next = self.next.lock().unwrap();
        while (next[i] + 1) * MEET_PIECE <= safe {
            let _ = std::fs::remove_file(self.dir.join(format!("{}-{:05}.f32", if i == 0 { "mic" } else { "system" }, next[i])));
            next[i] += 1;
        }
    }
    fn add(&self, i: usize, start: u64) {
        *self.pending.lock().unwrap()[i].entry(start).or_default() += 1;
    }
    fn done(&self, i: usize, start: u64) {
        let mut p = self.pending.lock().unwrap();
        if let Some(n) = p[i].get_mut(&start) {
            *n -= 1;
            if *n == 0 {
                p[i].remove(&start);
            }
        }
        drop(p);
        self.prune(i);
    }
}

/// Queues a meeting piece and saves its text as a transcript line when it is done (9.2). A piece cut mid-talk repeats
/// the end of the one before: those words are dropped against the side's last saved line before it. A piece that
/// cannot be transcribed or saved keeps its audio in the meeting's `failed` folder for a retry (0.14), and a piece
/// whose line is already saved (a retry) is not saved twice. `then` runs afterwards: true when the piece is done.
fn queue_piece(app: &AppHandle, meeting: i64, side: usize, offset_ms: u64, p: meet_segment::Piece, then: impl FnOnce(bool) + Send + 'static) {
    let start_ms = offset_ms + p.start * 1000 / meet_segment::RATE as u64;
    let end_ms = start_ms + p.pcm.len() as u64 * 1000 / meet_segment::RATE as u64;
    let (flags, a) = ([p.continues, p.after_gap, p.before_gap], app.clone());
    app.state::<Shared>().engine.meeting(p.pcm, &meeting_language(app), Box::new(move |r, pcm| {
        #[cfg(feature = "e2e")]
        let r = {
            static N: std::sync::atomic::AtomicUsize = std::sync::atomic::AtomicUsize::new(0);
            if r.as_ref().is_ok_and(|t| !t.is_empty()) && test_fail("ESYTYPE_TEST_FAIL_PIECES", &N) { Err("test failure".to_string()) } else { r }
        };
        let [continues, after_gap, before_gap] = flags;
        let done = match r {
            Ok(text) if !text.is_empty() => with_history(&a, |h| {
                let lines = h.meeting_lines(meeting)?;
                if lines.iter().any(|l| l.source == SIDES[side] && l.start_ms == start_ms as i64) {
                    return Ok(()); // saved before: a retried piece whose kept audio could not be deleted
                }
                let prev = lines.into_iter().rev().find(|l| l.source == SIDES[side] && l.start_ms < start_ms as i64).map(|l| l.text);
                let text = match (continues, prev) {
                    (true, Some(p)) => meet_segment::stitch(&p, &text),
                    (false, Some(p)) if after_gap => meet_segment::after_gap(&p, &text),
                    _ => text,
                };
                let text = if before_gap { meet_segment::before_gap(&text) } else { text };
                if text.is_empty() { Ok(()) } else { h.meeting_line(meeting, SIDES[side], start_ms as i64, end_ms as i64, &text) }
            })
            .map_err(|e| format!("its line could not be saved: {e}")),
            Ok(_) => Ok(()),
            Err(e) => Err(format!("it could not be transcribed: {e}")),
        };
        if let Err(e) = &done {
            let kept = keep_failed(meeting, side, start_ms, flags, &pcm).map_or_else(|k| format!("its audio could not be kept either: {k}"), |_| "its audio is kept for a retry".into());
            support::note(&format!("A meeting piece was not transcribed: {e}; {kept}."));
        }
        then(done.is_ok());
        let _ = a.emit("meet-state", ());
    }));
}

/// Test builds only: ESYTYPE_TEST_CRASH_AT=<stage> ends the process at that stage of the first dictation, as a crash
/// would: nothing after it runs. With ESYTYPE_TEST_CRASH_PANIC set it panics there instead (the stages inside the
/// dictation's crash guard only: transcribe, insert). Stages: transcribe, insert, history, cleanup.
fn test_crash(_stage: &str) {
    #[cfg(feature = "e2e")]
    if std::env::var("ESYTYPE_TEST_CRASH_AT").is_ok_and(|v| v == _stage) {
        static ONCE: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);
        if !ONCE.swap(true, Ordering::SeqCst) {
            if std::env::var_os("ESYTYPE_TEST_CRASH_PANIC").is_some() {
                panic!("test crash in a dictation at {_stage} (ESYTYPE_TEST_CRASH_AT)");
            }
            std::process::exit(3);
        }
    }
}

/// Test builds only: true for the first N calls, N from the environment variable `var` (a piece or dictation that fails).
#[cfg(feature = "e2e")]
fn test_fail(var: &str, n: &std::sync::atomic::AtomicUsize) -> bool {
    let max = std::env::var(var).ok().and_then(|v| v.parse::<usize>().ok()).unwrap_or(0);
    max > 0 && n.fetch_add(1, Ordering::SeqCst) < max
}

/// A meeting's pieces that could not be transcribed or saved (0.14), kept until a retry saves their line or the
/// meeting is deleted. Named `<side>-<start ms>-<flags>.f32` (16 kHz mono f32; flags c, a, b: the Piece's continues,
/// after_gap, before_gap, or "-").
fn failed_dir(id: i64) -> std::path::PathBuf {
    meeting_audio_dir().join(id.to_string()).join("failed")
}

fn keep_failed(id: i64, side: usize, start_ms: u64, flags: [bool; 3], pcm: &[f32]) -> Result<(), String> {
    let dir = failed_dir(id);
    std::fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
    let f: String = flags.iter().zip(['c', 'a', 'b']).map(|(on, c)| if *on { c } else { '-' }).collect();
    let path = dir.join(format!("{}-{start_ms:010}-{f}.f32", SIDES[side]));
    let tmp = path.with_extension("part");
    std::fs::write(&tmp, pcm.iter().flat_map(|v| v.to_le_bytes()).collect::<Vec<u8>>()).and_then(|_| std::fs::rename(&tmp, &path)).map_err(|e| {
        let _ = std::fs::remove_file(&tmp);
        e.to_string()
    })
}

/// A failed piece on disk: its file, side (index into SIDES), start (ms into the meeting), length (ms) and flags.
struct Failed {
    path: std::path::PathBuf,
    side: usize,
    start_ms: u64,
    len_ms: u64,
    flags: [bool; 3],
}

fn failed_pieces(id: i64) -> Vec<Failed> {
    let mut out: Vec<Failed> = std::fs::read_dir(failed_dir(id)).into_iter().flatten().flatten().filter_map(|e| {
        let name = e.file_name().to_str()?.strip_suffix(".f32")?.to_string();
        let mut it = name.split('-');
        let side_name = it.next()?;
        let side = SIDES.iter().position(|s| *s == side_name)?;
        let start_ms = it.next()?.parse().ok()?;
        let f: Vec<char> = it.collect::<Vec<_>>().join("-").chars().collect();
        let flags = [f.first() == Some(&'c'), f.get(1) == Some(&'a'), f.get(2) == Some(&'b')];
        let len_ms = e.metadata().ok()?.len() / 4 * 1000 / meet_segment::RATE as u64;
        Some(Failed { path: e.path(), side, start_ms, len_ms, flags })
    }).collect();
    out.sort_by_key(|f| (f.start_ms, f.side));
    out
}

/// Queues a meeting's failed pieces again (Retry, and at start-up). Each one's file goes once its line is saved; one
/// that fails again stays. Returns how many were queued.
fn retry_failed(app: &AppHandle, id: i64) -> usize {
    let pieces = failed_pieces(id);
    for f in &pieces {
        let Ok(b) = std::fs::read(&f.path) else { continue };
        let pcm = b.chunks_exact(4).map(|c| f32::from_le_bytes([c[0], c[1], c[2], c[3]])).collect();
        let [continues, after_gap, before_gap] = f.flags;
        let p = meet_segment::Piece { start: 0, pcm, continues, after_gap, before_gap };
        let path = f.path.clone();
        queue_piece(app, id, f.side, f.start_ms, p, move |ok| {
            if ok {
                let _ = std::fs::remove_file(&path);
                let _ = std::fs::remove_dir(failed_dir(id)); // only when empty, likewise the meeting's folder
                let _ = std::fs::remove_dir(meeting_audio_dir().join(id.to_string()));
            }
        });
    }
    pieces.len()
}

/// Deletes a meeting folder's recorded parts, and the folder when nothing else is in it: failed pieces stay.
fn remove_parts(dir: &std::path::Path) {
    for e in std::fs::read_dir(dir).into_iter().flatten().flatten() {
        if e.file_name().to_string_lossy().starts_with("part-") {
            let _ = std::fs::remove_dir_all(e.path());
        }
    }
    let _ = std::fs::remove_dir(dir);
}

/// Records a part of a session (a Start or a Resume), cutting each side into pieces at pauses (meet_segment) and
/// queueing them for transcription behind any dictation. `offset`: time recorded before this part. Microphone pieces
/// that are echo of the PC sound are skipped and counted in `echo` (9.3).
fn record_part(app: &AppHandle, id: i64, part: u32, offset: Duration, echo: Arc<std::sync::atomic::AtomicUsize>, heard: Arc<Mutex<Instant>>) -> Result<capture::Capture, String> {
    let mic = app.state::<Shared>().settings.lock().unwrap().mic.clone();
    let dir = meeting_audio_dir().join(id.to_string()).join(format!("part-{part}"));
    let (tap, rx) = std::sync::mpsc::channel();
    let c = capture::start(&dir, mic, Some(MEET_PIECE_SECS), Some(tap))?;
    let offset_ms = offset.as_millis() as u64;
    let _ = std::fs::write(dir.join("offset_ms"), offset_ms.to_string()); // for recovery after a crash
    let pruner = Arc::new(Pruner { dir, consumed: Default::default(), pending: Default::default(), next: Default::default() });
    let app = app.clone();
    std::thread::spawn(move || {
        let mut seg = [meet_segment::Segmenter::default(), meet_segment::Segmenter::default()];
        let mut pc = meet_echo::Envelope::default();
        // Microphone pieces wait until the PC sound around them has arrived (it can lag), or 3 s more microphone sound
        // has (no PC sound at all), then the echo check.
        let mut held = std::collections::VecDeque::<meet_segment::Piece>::new();
        let mut mic_at = 0u64;
        let queue = |i: usize, p: meet_segment::Piece| {
            let (start, pr) = (p.start, pruner.clone());
            queue_piece(&app, id, i, offset_ms, p, move |_| pr.done(i, start)); // a failed piece keeps its own copy
        };
        let check = |p: meet_segment::Piece, pc: &meet_echo::Envelope| {
            let score = meet_echo::score(p.start, &p.pcm, pc);
            trace!("microphone piece at {:.1} s: echo score {score:.2}", (offset_ms + p.start * 1000 / meet_segment::RATE as u64) as f64 / 1000.0);
            if score >= meet_echo::THRESHOLD {
                echo.fetch_add(1, Ordering::SeqCst);
                pruner.done(0, p.start);
            } else {
                queue(0, p);
            }
        };
        for (src, at, v) in rx {
            let i = src as usize;
            if i == 1 {
                pc.push(at, &v);
            } else {
                mic_at = at + v.len() as u64;
            }
            for p in seg[i].push(at, &v) {
                *heard.lock().unwrap() = Instant::now();
                pruner.add(i, p.start);
                if i == 0 { held.push_back(p) } else { queue(1, p) }
            }
            while held.front().is_some_and(|p| {
                let end = p.start + p.pcm.len() as u64;
                pc.covered() >= end + meet_echo::REACH || mic_at >= end + 3 * meet_segment::RATE as u64
            }) {
                check(held.pop_front().unwrap(), &pc);
            }
            pruner.consumed[i].store(seg[i].position(), Ordering::SeqCst);
            pruner.prune(i);
        }
        // the part ended (Pause or Stop): what is left of each side
        for (i, s) in seg.iter_mut().enumerate() {
            if let Some(p) = s.finish() {
                pruner.add(i, p.start);
                if i == 0 { held.push_back(p) } else { queue(1, p) }
            }
        }
        for p in held {
            check(p, &pc);
        }
    });
    Ok(c)
}

/// A part's audio files of one side ("mic" or "system") that are still on disk, in order: (file number, samples).
fn leftover_pieces(part: &std::path::Path, side: &str) -> Vec<(u64, Vec<f32>)> {
    let mut files: Vec<_> = std::fs::read_dir(part).into_iter().flatten().flatten().map(|e| e.path())
        .filter(|p| p.file_name().and_then(|n| n.to_str()).is_some_and(|n| n.starts_with(&format!("{side}-")) && n.ends_with(".f32")))
        .collect();
    files.sort();
    files.iter().map(|f| {
        let n = f.file_stem().and_then(|s| s.to_str()).and_then(|s| s.rsplit('-').next()).and_then(|s| s.parse().ok()).unwrap_or(0);
        (n, std::fs::read(f).unwrap_or_default().chunks_exact(4).map(|b| f32::from_le_bytes([b[0], b[1], b[2], b[3]])).collect())
    }).collect()
}

/// After a crash (9.2): transcribes the audio left in interrupted sessions' folders, skipping what each side already
/// has saved or kept as failed, then deletes the parts. Then retries the failed pieces kept (0.14). Waits for the speech
/// model. Nothing is lost and nothing is doubled. The folder of a meeting no longer in the database is deleted.
fn finish_leftovers(app: &AppHandle) {
    let app = app.clone();
    std::thread::spawn(move || {
        let folders: Vec<_> = std::fs::read_dir(meeting_audio_dir()).into_iter().flatten().flatten().filter_map(|e| Some((e.file_name().to_str()?.parse::<i64>().ok()?, e.path()))).collect();
        if folders.is_empty() {
            return;
        }
        for _ in 0..600 {
            if app.state::<Shared>().loaded.lock().unwrap().is_some() {
                break;
            }
            std::thread::sleep(Duration::from_millis(500));
        }
        for (id, dir) in folders {
            match with_history(&app, |h| h.meeting_exists(id)) {
                Ok(true) => {}
                Ok(false) => {
                    let _ = std::fs::remove_dir_all(&dir); // deleted, or expired: its audio goes too
                    continue;
                }
                Err(_) => continue, // the database is unavailable: the audio waits for a later start
            }
            let left = Arc::new(std::sync::atomic::AtomicUsize::new(1)); // 1 until every piece is queued
            let tidy = {
                let (left, dir) = (left.clone(), dir.clone());
                move |_| {
                    if left.fetch_sub(1, Ordering::SeqCst) == 1 {
                        remove_parts(&dir);
                        trace!("meeting leftovers transcribed");
                    }
                }
            };
            let failed = failed_pieces(id);
            // parts in time order, each with where it starts in the meeting and where the next one does
            let mut parts: Vec<(u64, std::path::PathBuf)> = std::fs::read_dir(&dir).into_iter().flatten().flatten().map(|e| e.path())
                .filter(|p| p.is_dir() && p.file_name().is_some_and(|n| n.to_string_lossy().starts_with("part-")))
                .map(|p| (std::fs::read_to_string(p.join("offset_ms")).ok().and_then(|t| t.trim().parse().ok()).unwrap_or(0), p))
                .collect();
            parts.sort();
            for (k, (offset_ms, part)) in parts.iter().enumerate() {
                let (offset_ms, until) = (*offset_ms, parts.get(k + 1).map_or(i64::MAX, |p| p.0 as i64));
                // the PC sound left in this part, for the echo check (deleted files count as silence: kept)
                let mut pc = meet_echo::Envelope::default();
                for (n, pcm) in leftover_pieces(part, "system") {
                    pc.push(n * MEET_PIECE, &pcm);
                }
                for (i, file) in ["mic", "system"].iter().enumerate() {
                    let done_ms = with_history(&app, |h| h.meeting_done_until(id, SIDES[i], offset_ms as i64, until)).unwrap_or(0).max(0) as u64;
                    // a piece kept as failed is retried from its own copy, not transcribed again from the part
                    let kept_ms = failed.iter().filter(|f| f.side == i && f.start_ms >= offset_ms && (f.start_ms as i64) < until).map(|f| f.start_ms + f.len_ms).max().unwrap_or(0);
                    let done_ms = done_ms.max(kept_ms);
                    let skip = done_ms.saturating_sub(offset_ms) * meet_segment::RATE as u64 / 1000; // already transcribed
                    let mut seg = meet_segment::Segmenter::default();
                    let mut out = Vec::new();
                    for (n, pcm) in leftover_pieces(part, file) {
                        let at = n * MEET_PIECE;
                        let from = skip.saturating_sub(at).min(pcm.len() as u64) as usize;
                        out.extend(seg.push(at + from as u64, &pcm[from..]));
                    }
                    out.extend(seg.finish());
                    for p in out.into_iter().filter(|p| i == 1 || meet_echo::score(p.start, &p.pcm, &pc) < meet_echo::THRESHOLD) {
                        left.fetch_add(1, Ordering::SeqCst);
                        let t = tidy.clone();
                        queue_piece(&app, id, i, offset_ms, p, t);
                    }
                }
            }
            tidy(true);
            if retry_failed(&app, id) > 0 {
                trace!("failed meeting pieces retried");
            }
        }
    });
}

/// The language meetings are transcribed in: the Speech setting with a multilingual model, otherwise English.
fn meeting_language(app: &AppHandle) -> String {
    let s = app.state::<Shared>();
    let multilingual = s.loaded.lock().unwrap().as_deref().and_then(models::find).is_some_and(|m| m.languages != "English");
    if multilingual { s.settings.lock().unwrap().language.clone() } else { "en".to_string() }
}

/// Starts a meeting session: a row in the meetings table, and the capture of your microphone and the PC's sound. If a
/// session is already open, nothing changes.
fn meet_start(app: &AppHandle, app_name: Option<&str>) -> Result<(), String> {
    let shared = app.state::<Shared>();
    let mut session = shared.session.lock().unwrap();
    if session.is_some() {
        return Ok(());
    }
    let title = match app_name {
        Some(n) => format!("{n} meeting"),
        None => "Meeting".to_string(),
    };
    let id = with_history(app, |h| h.meeting_start(&title, app_name))?;
    let echo = Arc::new(std::sync::atomic::AtomicUsize::new(0));
    let heard = Arc::new(Mutex::new(Instant::now()));
    let capture = match record_part(app, id, 0, Duration::ZERO, echo.clone(), heard.clone()) {
        Ok(c) => c,
        Err(e) => {
            support::note(&format!("A meeting transcription could not start: {e}"));
            let _ = with_history(app, |h| h.meeting_finish(id, 0));
            return Err(e);
        }
    };
    trace!("meeting started");
    *session = Some(Session { id, app: app_name.map(str::to_string), capture: Some(capture), part: 0, recorded: Duration::ZERO, echo, heard });
    drop(session);
    shared.meet.lock().unwrap().finish.start(Instant::now(), app_name.is_some());
    shared.meeting_live.store(true, Ordering::SeqCst);
    set_tray(app, "hidden");
    meet_tray_text(app, true);
    let _ = app.emit("meet-state", ());
    Ok(())
}

fn meet_tray_text(app: &AppHandle, open: bool) {
    let item = app.state::<Shared>().tray_meet.lock().unwrap().clone(); // not held while the item changes (see watch_meetings)
    if let Some(item) = item.as_ref() {
        let _ = item.set_text(if open { "Stop meeting transcription" } else { "Start meeting transcription" });
        if open {
            let _ = item.set_enabled(true);
        }
    }
}

/// The EsyMeet page's Start (no meeting app needed).
#[tauri::command]
fn meet_session_start(app: AppHandle) -> Result<(), String> {
    meet_start(&app, None)
}

/// Pause: the capture stops (nothing is heard or recorded) until Resume.
#[tauri::command]
fn meet_pause(app: AppHandle) -> Result<(), String> {
    let shared = app.state::<Shared>();
    let mut guard = shared.session.lock().unwrap();
    let s = guard.as_mut().ok_or("No meeting is being transcribed.")?;
    if let Some(c) = s.capture.take() {
        s.recorded += c.start.elapsed();
        c.stop();
    }
    let (id, ms) = (s.id, s.recorded.as_millis() as i64);
    drop(guard);
    with_history(&app, |h| h.meeting_progress(id, "paused", ms))?;
    let _ = app.emit("meet-state", ());
    Ok(())
}

#[tauri::command]
fn meet_resume(app: AppHandle) -> Result<(), String> {
    let shared = app.state::<Shared>();
    let mut guard = shared.session.lock().unwrap();
    let s = guard.as_mut().ok_or("No meeting is being transcribed.")?;
    if s.capture.is_none() {
        s.part += 1;
        *s.heard.lock().unwrap() = Instant::now();
        s.capture = Some(record_part(&app, s.id, s.part, s.recorded, s.echo.clone(), s.heard.clone())?);
    }
    let (id, ms) = (s.id, s.recorded.as_millis() as i64);
    drop(guard);
    shared.meet.lock().unwrap().finish.resume(Instant::now()); // the pause is not silence
    with_history(&app, |h| h.meeting_progress(id, "recording", ms))?;
    let _ = app.emit("meet-state", ());
    Ok(())
}

/// Stop: the capture ends, the session is saved with its length, and its temporary audio is deleted (pieces that
/// failed are kept for a retry).
#[tauri::command]
fn meet_stop(app: AppHandle) -> Result<(), String> {
    let shared = app.state::<Shared>();
    let Some(s) = shared.session.lock().unwrap().take() else { return Ok(()) };
    let ms = s.elapsed().as_millis() as i64;
    if let Some(c) = s.capture {
        c.stop();
    }
    let result = with_history(&app, |h| h.meeting_finish(s.id, ms));
    remove_parts(&meeting_audio_dir().join(s.id.to_string())); // failed pieces stay for a retry
    trace!("meeting stopped");
    let asking = std::mem::take(&mut shared.meet.lock().unwrap().asking);
    if asking {
        show_prompt(&app, None); // stopped from the page or the tray while "Meeting finished?" was showing
    }
    shared.meeting_live.store(false, Ordering::SeqCst);
    set_tray(&app, "hidden");
    meet_tray_text(&app, false);
    let _ = app.emit("meet-state", ());
    result
}

/// The EsyMeet page's waves: each side's level now (0..1 RMS; 0 when not recording), read about 20 times a second.
#[tauri::command]
fn meet_levels(app: AppHandle) -> [f32; 2] {
    let shared = app.state::<Shared>();
    let guard = shared.session.lock().unwrap();
    guard.as_ref().and_then(|s| s.capture.as_ref()).map_or([0.0; 2], |c| {
        let st = c.stats();
        [st[0].level, st[1].level]
    })
}

/// The EsyMeet page's live view: status, time recorded, and per source its device, level and whether it is live.
#[tauri::command]
fn meet_state(app: AppHandle) -> serde_json::Value {
    let shared = app.state::<Shared>();
    let guard = shared.session.lock().unwrap();
    let Some(s) = guard.as_ref() else { return json!({ "status": "idle" }) };
    let st = s.capture.as_ref().map(|c| c.stats());
    let src = |i: usize| match &st {
        Some(st) => json!({ "device": st[i].device, "level": st[i].level, "live": st[i].live, "note": st[i].events.last().cloned() }),
        None => json!({ "device": null, "level": 0.0, "live": false, "note": null }),
    };
    let lines = with_history(&app, |h| h.meeting_lines(s.id)).unwrap_or_default(); // saved as they finish (9.2)
    json!({
        "status": if s.capture.is_some() { "recording" } else { "paused" },
        "id": s.id, "app": s.app, "elapsed_ms": s.elapsed().as_millis() as u64,
        "you": src(0), "others": src(1),
        "lines": lines, "behind": shared.engine.meeting_backlog(), "echo": s.echo.load(Ordering::SeqCst), "failed": failed_pieces(s.id).len(),
    })
}

/// The EsyMeet page: per meeting, the pieces not transcribed yet (0.14), as (side, start ms, length ms).
#[tauri::command]
fn meet_failed() -> std::collections::HashMap<i64, Vec<(&'static str, u64, u64)>> {
    std::fs::read_dir(meeting_audio_dir()).into_iter().flatten().flatten()
        .filter_map(|e| e.file_name().to_str()?.parse::<i64>().ok())
        .map(|id| (id, failed_pieces(id).iter().map(|f| (SIDES[f.side], f.start_ms, f.len_ms)).collect::<Vec<_>>()))
        .filter(|(_, v)| !v.is_empty())
        .collect()
}

/// The EsyMeet page's Retry: transcribes a meeting's failed pieces again, behind any dictation. Returns how many.
#[tauri::command]
fn meet_retry(app: AppHandle, id: i64) -> Result<usize, String> {
    if app.state::<Shared>().loaded.lock().unwrap().is_none() {
        return Err("No speech model is ready yet.".into());
    }
    Ok(retry_failed(&app, id))
}

/// The EsyMeet page: a past meeting's transcript.
#[tauri::command]
fn meet_lines(app: AppHandle, id: i64) -> Result<Vec<history::MeetingLine>, String> {
    with_history(&app, |h| h.meeting_lines(id))
}

/// The EsyMeet page's meeting history (phase 10): the latest meetings, or those whose title or transcript contains
/// `query`. Expired meetings go first, as in History.
#[tauri::command]
fn meet_list(app: AppHandle, query: Option<String>) -> Result<Vec<history::MeetingHit>, String> {
    let days = app.state::<Shared>().settings.lock().unwrap().meet_retention_days;
    with_history(&app, |h| {
        h.meetings_purge(days)?;
        h.meetings_search(query.as_deref().unwrap_or(""), 200)
    })
}

/// A meeting's transcript as text: "txt", "md", "json" or "ai" (meet_text::render), with the sides named as set.
fn meet_render(app: &AppHandle, id: i64, format: &str) -> Result<(history::Meeting, String), String> {
    let (m, lines) = with_history(app, |h| Ok((h.meeting(id)?, h.meeting_lines(id)?)))?;
    let st = app.state::<Shared>().settings.lock().unwrap().clone();
    let names = meet_text::Names { you: Some(st.meet_you.trim()).filter(|s| !s.is_empty()).unwrap_or("You"), others: Some(st.meet_others.trim()).filter(|s| !s.is_empty()).unwrap_or("Others") };
    let text = meet_text::render(&m, &lines, &names, &snippets::Clock::at(m.started_at).when(), format);
    Ok((m, text))
}

/// Copy or Copy for AI ("ai") on a meeting: its transcript on the clipboard.
#[tauri::command]
fn meet_copy(app: AppHandle, id: i64, format: String) -> Result<(), String> {
    insert::set_clipboard(&meet_render(&app, id, &format)?.1, false)
}

/// Export a meeting's transcript to Downloads as TXT, Markdown or JSON. Returns the file's path.
#[tauri::command]
fn meet_export(app: AppHandle, id: i64, format: String) -> Result<String, String> {
    let ext = match format.as_str() { "md" | "json" => format.as_str(), _ => "txt" };
    let (m, text) = meet_render(&app, id, ext)?;
    let c = snippets::Clock::at(m.started_at);
    let safe: String = m.title.chars().map(|c| if r#"<>:"/\|?*"#.contains(c) || c.is_control() { '-' } else { c }).collect();
    save_export(&format!("{safe} {:04}-{:02}-{:02} {:02}{:02}", c.year, c.month, c.day, c.hour, c.minute), ext, &text)
}

/// Deletes a meeting and its transcript. The meeting being recorded can't be deleted: Stop it first.
#[tauri::command]
fn meet_delete(app: AppHandle, id: i64) -> Result<(), String> {
    if app.state::<Shared>().session.lock().unwrap().as_ref().is_some_and(|s| s.id == id) {
        return Err("Stop this meeting before deleting it.".into());
    }
    with_history(&app, |h| h.meeting_delete(id))?;
    let _ = std::fs::remove_dir_all(meeting_audio_dir().join(id.to_string()));
    let _ = app.emit("meet-state", ());
    Ok(())
}

/// At start-up, as soon as the database is open: sessions cut off by a crash or a forced close are marked interrupted
/// (with the time last saved, at most MEET_SAVE old). Their leftover audio is transcribed later (finish_leftovers).
fn recover_meetings(h: &history::History) {
    if let Ok(ids) = h.meetings_interrupted() {
        if !ids.is_empty() {
            trace!("meetings interrupted: {}", ids.len());
        }
    }
}

/// How often a running session's time is saved, so a session cut off by a crash keeps about its real length.
const MEET_SAVE: Duration = Duration::from_secs(10);

/// Settings > Meetings: the meeting apps EsyType knows, as (key, name).
#[tauri::command]
fn meet_apps() -> Vec<(String, String)> {
    meeting_detect::APPS.iter().map(|a| (a.0.to_string(), a.1.to_string())).collect()
}

/// Sizes the pill window to the pill (CSS pixels) and keeps it at the bottom centre of the main screen's work area.
fn place_pill(win: &tauri::WebviewWindow, w: f64, h: f64) {
    if let (Ok(Some(m)), Ok(hwnd)) = (win.primary_monitor(), win.hwnd()) {
        let sf = m.scale_factor();
        let area = m.work_area();
        let (pw, ph) = ((w * sf).round() as i32, (h * sf).round() as i32);
        let x = area.position.x + (area.size.width as i32 - pw) / 2;
        let y = area.position.y + area.size.height as i32 - ((h + 24.0) * sf) as i32;
        // Size and place in one step: two steps showed the pill a frame at the old place as it changed shape (7 Dec).
        use windows::Win32::UI::WindowsAndMessaging::{SetWindowPos, SWP_NOACTIVATE, SWP_NOZORDER};
        unsafe {
            let _ = SetWindowPos(windows::Win32::Foundation::HWND(hwnd.0 as _), None, x, y, pw, ph, SWP_NOZORDER | SWP_NOACTIVATE);
        }
    } else {
        let _ = win.set_size(tauri::LogicalSize::new(w, h));
    }
}

/// Settings, Recording: plays the start or stop sound at a volume (0-100), when the slider is let go.
#[tauri::command]
fn preview_sound(start: bool, volume: u32) {
    sound::play(start, volume.min(100) as f32 / 100.0);
}

/// Test builds only (does nothing otherwise): shows the pill in a given state, for screenshots of its glass.
#[tauri::command]
fn test_pill(app: AppHandle, state: String, message: String) {
    #[cfg(feature = "e2e")]
    {
        pill(&app, &state, &message);
        if state == "recording" {
            for i in 0..32 {
                let _ = app.emit_to("pill", "level", 0.35 + 0.6 * ((i as f32) * 0.7).sin().abs());
            }
        }
    }
    #[cfg(not(feature = "e2e"))]
    let _ = (app, state, message);
}

/// The pill page reports its size whenever it changes.
#[tauri::command]
fn pill_shape(app: AppHandle, w: f64, h: f64) {
    if let Some(win) = app.get_webview_window("pill") {
        if w >= 40.0 && h >= 20.0 && w <= 1200.0 && h <= 120.0 {
            place_pill(&win, w.ceil(), h.ceil());
        }
    }
}

// ---------- dictation pipeline ----------

/// `pressed` is when the shortcut went down: hold length counts from there, not from when recording got going.
fn start(app: &AppHandle, mode: Mode, pressed: Instant) {
    trace!("start");
    let s = app.state::<Shared>();
    if s.busy.load(Ordering::SeqCst) || s.dictation.lock().unwrap().is_some() {
        return;
    }
    if s.loaded.lock().unwrap().is_none() {
        pill(app, "error", "No speech model is ready yet. Open EsyType to choose one.");
        hide_pill_after(app, 3500);
        return;
    }
    if !microphone_allowed() {
        pill(app, "error", "Windows is blocking the microphone. Allow it in Settings > Privacy & security > Microphone.");
        hide_pill_after(app, 6000);
        return;
    }
    let target = insert::foreground();
    let hands_free = if matches!(mode, Mode::Toggle) { "hands-free" } else { "" };
    pill(app, "listening", hands_free); // the same shape as the recording pill, so it does not jump when sound starts
    let mic = s.settings.lock().unwrap().mic.clone();
    let (a1, a2, a3) = (app.clone(), app.clone(), app.clone());
    {
        let st = s.settings.lock().unwrap();
        if st.sound_start {
            sound::play(true, st.sound_volume as f32 / 100.0);
        }
    }
    // The microphone failing (unplugged) ends the dictation: what it recorded is transcribed.
    let lost = move || { std::thread::spawn(move || stop(&a3)); };
    match audio::start(mic, move |l| { let _ = a1.emit_to("pill", "level", l); }, move || pill(&a2, "recording", hands_free), lost) {
        Ok(recording) => {
            if recording.fell_back {
                trace!("microphone fallback");
                let _ = app.emit_to("pill", "note", "Chosen microphone not found: using the Windows default");
            }
            let program = insert::process_name(target);
            let exe = if s.settings.lock().unwrap().history_record_app { program.clone() } else { None };
            *s.dictation.lock().unwrap() = Some(Dictation { recording, mode, started: pressed, target, exe, program });
            let _ = app.global_shortcut().register(escape());
            // The maximum length: the same dictation, still recording, is stopped and transcribed.
            let limit = Duration::from_secs(s.settings.lock().unwrap().max_record_minutes.clamp(1, 60) as u64 * 60);
            #[cfg(feature = "e2e")]
            let limit = std::env::var("ESYTYPE_TEST_MAX_SECONDS").ok().and_then(|v| v.parse().ok()).map(Duration::from_secs).unwrap_or(limit);
            let a = app.clone();
            std::thread::spawn(move || {
                std::thread::sleep(limit);
                let same = a.state::<Shared>().dictation.lock().unwrap().as_ref().is_some_and(|d| d.started == pressed);
                if same {
                    trace!("maximum length reached");
                    stop(&a);
                }
            });
        }
        Err(e) => {
            pill(app, "error", &e);
            hide_pill_after(app, 4000);
        }
    }
}

fn take(app: &AppHandle) -> Option<Dictation> {
    let d = app.state::<Shared>().dictation.lock().unwrap().take();
    if d.is_some() {
        let _ = app.global_shortcut().unregister(escape());
    }
    d
}

fn cancel(app: &AppHandle) {
    trace!("cancel");
    if let Some(d) = take(app) {
        std::thread::spawn(move || drop(d.recording.finish()));
        pill(app, "hidden", "");
    }
}

fn stop(app: &AppHandle) {
    trace!("stop");
    let Some(d) = take(app) else { return };
    let s = app.state::<Shared>();
    {
        let st = s.settings.lock().unwrap();
        if st.sound_stop {
            sound::play(false, st.sound_volume as f32 / 100.0);
        }
    }
    s.busy.store(true, Ordering::SeqCst);
    pill(app, "processing", "");
    let app = app.clone();
    std::thread::spawn(move || {
        let lost = d.recording.lost.clone();
        let pcm = d.recording.finish();
        let lost = lost.lock().ok().and_then(|l| l.clone());
        dictate(&app, pcm, Job { target: d.target, started: d.started, exe: d.exe, program: d.program }, lost.is_some(), None);
    });
}

/// What a dictation's text is for. `target` 0: a kept recording tried again, whose text is copied, not typed.
struct Job {
    target: isize,
    started: Instant,
    exe: Option<String>,
    program: Option<String>,
}

/// The second half of a dictation, and Try again (`retry`: the kept recording's file): transcribes the recording, tidies
/// the text, types it and saves it. A recording that could not be transcribed (the engine failing, stuck or crashing
/// included) is kept on disk for Try again (0.14). `busy` is cleared whatever happens. `lost`: the microphone failed.
fn dictate(app: &AppHandle, pcm: Result<Vec<f32>, String>, d: Job, lost: bool, retry: Option<std::path::PathBuf>) {
        let s = app.state::<Shared>();
        let mut save = None;
        let mut style_used: Option<String> = None;
        let pcm = pcm.map(Arc::new);
        if let Ok(p) = &pcm {
            *s.in_flight.lock().unwrap() = Some(p.clone());
        }
        // The recording stays on disk until its words are safe, so a crash at any stage leaves it for Try again at the
        // next start (recover_dictations). None if it could not be written: then it is only kept in memory, as before.
        let active = pcm.as_ref().ok().and_then(|p| begin_dictation(p, retry.as_deref()));
        #[allow(clippy::type_complexity)]
        let result = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| (|| -> Result<Option<(String, insert::Outcome, f64, f64, Option<String>, Option<String>)>, String> {
            let pcm = pcm.as_ref().map_err(|e| e.clone())?;
            let audio_s = pcm.len() as f64 / 16000.0;
            let t = Instant::now();
            let hint = if s.settings.lock().unwrap().dictionary_hint { s.dict.lock().unwrap().hint().to_string() } else { String::new() };
            // Other languages and Translate only with a model that knows them (Small); Tiny and Base are English-only.
            let (lang, translate) = {
                let st = s.settings.lock().unwrap();
                let multilingual = s.loaded.lock().unwrap().as_deref().and_then(models::find).is_some_and(|m| m.languages != "English");
                if multilingual { (st.language.clone(), st.translate) } else { ("en".to_string(), false) }
            };
            #[cfg(feature = "e2e")]
            {
                static FAIL: std::sync::atomic::AtomicUsize = std::sync::atomic::AtomicUsize::new(0);
                static PANIC: std::sync::atomic::AtomicUsize = std::sync::atomic::AtomicUsize::new(0);
                if let Some(secs) = std::env::var("ESYTYPE_TEST_SLOW_DICTATION_SECS").ok().and_then(|v| v.parse().ok()) {
                    std::thread::sleep(Duration::from_secs(secs)); // an engine that takes its time (Quit while transcribing)
                }
                if test_fail("ESYTYPE_TEST_PANIC_DICTATION", &PANIC) {
                    let _held = s.dict.lock().unwrap(); // a crash while a lock is held poisons it
                    panic!("test crash in a dictation (ESYTYPE_TEST_PANIC_DICTATION)");
                }
                if test_fail("ESYTYPE_TEST_FAIL_DICTATION", &FAIL) {
                    return Err("Transcription failed: test failure".into());
                }
            }
            test_crash("transcribe");
            let (raw, heard) = s.engine.transcribe(pcm.to_vec(), &hint, &lang, translate)?;
            *s.in_flight.lock().unwrap() = None; // transcribed
            test_crash("insert");
            let english = translate || heard == "en";
            let secs = t.elapsed().as_secs_f64();
            if raw.is_empty() {
                return Ok(None);
            }
            // Clean mode tidies the text; the engine's original is kept for History and the pill's Original button.
            // Snippets match what was heard, then the Dictionary (in both modes); snippet text and dictionary terms
            // are protected from Clean's rules and put back at the end.
            // Clean and Style are English rules: other languages go in as heard.
            let clean = if english { s.settings.lock().unwrap().clean() } else { None };
            let (snip_text, bodies, snip_used) = s.snippets.lock().unwrap().apply(&raw, &snippets::Clock::now());
            let (dict_text, written, used) = s.dict.lock().unwrap().apply(&snip_text, clean.is_some());
            // The writing style for this program (Clean mode only); Standard changes nothing beyond Clean.
            let text = match &clean {
                Some(o) => {
                    let st = s.settings.lock().unwrap().clone();
                    let name = st.style_name(d.program.as_deref());
                    let styled = clean::apply_styled(&dict_text, o, st.style(&name).as_ref());
                    style_used = Some(name);
                    dictionary::restore(&styled, &written)
                }
                None => dict_text,
            };
            let text = snippets::restore(&text, &bodies);
            // A snippet's {cursor}: the marker is removed and the caret moved back to it after a confirmed paste.
            let (text, cursor_back) = match text.find("{cursor}") {
                Some(i) => {
                    let after = text[i + 8..].replace("{cursor}", "");
                    (format!("{}{after}", &text[..i]), undo::cursor_steps(&after))
                }
                None => (text, None),
            };
            if text.is_empty() {
                return Err("Nothing left to type: Clean mode removed it all (for example after \"scratch that\").".into());
            }
            let mode = if clean.is_some() { "clean" } else { "verbatim" };
            pill(&app, "inserting", "");
            trace!("insert {} chars", text.len());
            // A leading space when the character before the cursor needs one (text typed by hand included). If the
            // app does not let EsyType read it, only when directly continuing EsyType's own dictation in that window:
            // within the input watch's minute, with no key press or click in between (one would mean the cursor may
            // have moved or a space been typed: then no space, never a doubled one). The shortcut press that started
            // this dictation is itself recorded, hence the margin.
            let follows = matches!(*s.last_insert.lock().unwrap(), Some((w, t)) if w == d.target && t.elapsed() < undo::MAX_AGE)
                && undo::watching()
                && undo::first_user_input().is_none_or(|t| t + Duration::from_millis(300) >= d.started);
            let before = if d.target == 0 { None } else { caret::before_cursor(d.target) };
            trace!("before the cursor: {}", match before { None => "cannot read", Some(None) => "start", Some(Some(c)) if c.is_whitespace() => "space or line break", Some(Some(_)) => "a character" });
            let spaced = if caret::needs_space(before, follows, &text) { format!(" {text}") } else { text };
            if d.target != 0 {
                focus_own_page(&app, d.target);
            }
            // An insertion error is reported like an unconfirmed paste: the text is kept and offered for copying.
            #[cfg(feature = "e2e")]
            let inserted = {
                static FAIL_INSERT: std::sync::atomic::AtomicUsize = std::sync::atomic::AtomicUsize::new(0);
                test_fail("ESYTYPE_TEST_FAIL_INSERT", &FAIL_INSERT).then(|| Err("test: the app did not take the text".to_string()))
            };
            #[cfg(not(feature = "e2e"))]
            let inserted = None;
            let inserted = if let Some(r) = inserted {
                r
            } else if d.target == 0 { insert::set_clipboard(&spaced, false).map(|_| insert::Outcome::Copied) } else { insert::insert(&spaced, d.target) };
            let (outcome, why) = match inserted {
                Ok(o) => (o, None),
                Err(e) => (insert::Outcome::Failed, Some(e)),
            };
            let text = spaced.trim().to_string();
            // Saved to history whatever the outcome, so the words are not lost.
            let original = (text != raw).then(|| raw.clone());
            if matches!(outcome, insert::Outcome::Pasted | insert::Outcome::Typed) {
                *s.last_insert.lock().unwrap() = Some((d.target, Instant::now()));
                if outcome == insert::Outcome::Pasted && insert::foreground() == d.target {
                    if let Some(n) = cursor_back.filter(|n| *n > 0) {
                        let _ = insert::press_left(n);
                    }
                }
                *s.last_undo.lock().unwrap() = Some(undo::Last {
                    target: d.target,
                    ended: Instant::now(),
                    undoable: true,
                    typed: outcome == insert::Outcome::Typed,
                    program: d.program.clone(),
                    console: insert::is_console(d.target),
                    raw: raw.clone(),
                    text: text.clone(),
                    leading_space: spaced.starts_with(' '),
                    history_id: None,
                });
                undo::watch();
            } else {
                *s.last_undo.lock().unwrap() = None;
            }
            save = Some((raw, text.clone(), format!("{outcome:?}").to_lowercase(), mode, secs, audio_s, used, snip_used));
            trace!("inserted {:?}", outcome);
            Ok(Some((text, outcome, secs, audio_s, why, original)))
        })()));
        let crashed = result.is_err();
        let result = result.unwrap_or_else(|_| {
            // A panic (already in problems.log): locks it held are poisoned; clearing them keeps dictation working.
            s.settings.clear_poison();
            s.dict.clear_poison();
            s.snippets.clear_poison();
            s.loaded.clear_poison();
            s.last_insert.clear_poison();
            s.last_undo.clear_poison();
            s.history.clear_poison();
            s.last.clear_poison();
            Err("Something went wrong while finishing the dictation.".into())
        });
        s.in_flight.clear_poison();
        let unfinished = s.in_flight.lock().unwrap().take(); // not transcribed
        s.busy.store(false, Ordering::SeqCst);
        // Kept for Try again: a recording not transcribed, or one whose dictation crashed after that (its text reached
        // nobody). One with text waits for its History save, below; one with nothing to type (no speech) goes now.
        let keep_now = unfinished.is_some() || crashed;
        let audio = pcm.as_ref().ok().map(|p| p.as_slice());
        let kept = keep_now.then(|| keep_recording(active.as_deref(), retry.as_deref(), audio)).filter(|_| retry.is_none());
        if !keep_now && !matches!(result, Ok(Some(_))) {
            forget_usage(app, end_recording(active.as_deref(), retry.as_deref()));
        }
        if kept.is_some() || retry.is_some() {
            let _ = app.emit("dictation-kept", ());
        }
        let mic_note = if lost { "The microphone was disconnected. " } else { "" };
        match result {
            Ok(Some((text, outcome, secs, audio_s, why, original))) => {
                let cleaned = original.is_some();
                let v = json!({ "text": text, "outcome": outcome, "seconds": secs, "audio_seconds": audio_s, "original": original });
                *s.last.lock().unwrap() = v.clone();
                let _ = app.emit("transcript", v);
                if outcome == insert::Outcome::Copied && retry.is_some() {
                    pill(&app, "error", "Transcribed. The text is copied: press Ctrl+V where you want it.");
                    hide_pill_after(&app, 5000);
                } else if outcome == insert::Outcome::Copied {
                    pill(&app, "error", &format!("{mic_note}You switched windows, so nothing was typed. The text is copied: press Ctrl+V."));
                    hide_pill_after(&app, 5000);
                } else if outcome == insert::Outcome::Failed {
                    // The user's clipboard is untouched; copying is their choice (the pill's Copy button).
                    trace!("not confirmed: {why:?}");
                    pill(&app, "unsure", why.as_deref().unwrap_or("The app didn't take the text."));
                    hide_pill_after(&app, 10_000);
                } else if lost {
                    pill(&app, "error", "The microphone was disconnected. What it recorded before is typed.");
                    hide_pill_after(&app, 5000);
                } else {
                    let offer = undo_offered(&app);
                    trace!("undo offered on the pill: {offer}");
                    let _ = app.emit_to("pill", "actions", json!({ "undo": offer }));
                    if cleaned {
                        pill(&app, "cleaned", &style_label(style_used.as_deref())); // offers the original for a few seconds
                        hide_pill_after(&app, 6000);
                    } else {
                        pill(&app, "done", &style_label(style_used.as_deref()));
                        hide_pill_after(&app, if offer { 5000 } else { 700 });
                    }
                }
            }
            Ok(None) => {
                pill(&app, "error", if lost { "The microphone was disconnected before any speech was heard. Reconnect it and dictate again." } else { "No speech heard." });
                hide_pill_after(&app, if lost { 5000 } else { 2000 });
            }
            Err(e) => {
                let e = format!("{mic_note}{}.", e.trim_end_matches('.'));
                let msg = match kept {
                    Some(Ok(())) => format!("{e} Your recording is kept: open EsyType to try again."),
                    Some(Err(k)) => format!("{e} The recording could not be kept: {k}"),
                    None if keep_now && retry.is_some() => format!("{e} The recording is still kept: try again later."),
                    None => e,
                };
                pill(&app, "error", &msg);
                hide_pill_after(&app, 6000);
            }
        }
        // Last, after the user has their text and EsyType is ready again: a slow or locked database waits here.
        if let Some((raw, text, name, mode, secs, audio_s, used, snip_used)) = save {
            test_crash("history");
            let id = record(&app, dictation_id(active.as_deref().or(retry.as_deref())).as_deref(), &raw, &text, &name, mode, style_used.as_deref(), secs, audio_s, d.exe.as_deref(), &used, &snip_used);
            if let Some(l) = s.last_undo.lock().unwrap().as_mut().filter(|l| l.text == text) {
                l.history_id = id;
            }
            test_crash("cleanup");
            // Done once its words are safe: in History, or with History off, typed or copied. A failed paste is
            // safe too once in History (the pill offers it, and Try again would only save it twice).
            let history_on = s.settings.lock().unwrap().history_enabled;
            if id.is_some() || (!history_on && name != "failed") {
                forget_usage(app, end_recording(active.as_deref(), retry.as_deref()));
            } else {
                let why = if history_on { "could not be saved to History" } else { "was not typed (History is off)" };
                match keep_recording(active.as_deref(), retry.as_deref(), pcm.as_ref().ok().map(|p| p.as_slice())) {
                    Ok(()) => support::note(&format!("A dictation's text {why}: its recording is kept for Try again.")),
                    Err(e) => support::note(&format!("A dictation's text {why}, and its recording could not be kept: {e}")),
                }
                let _ = app.emit("dictation-kept", ());
            }
        }
}

/// Dictations not finished (0.14: not transcribed, or cut off before their text was saved): their audio, 16 kHz mono f32, one file each, named by when they were
/// kept. Each stays until Try again is done with it or the user discards it. The dictation in progress is there too, as
/// `<ms>.active`, until its words are safe; one left by a crash goes back to Try again at the next start.
fn kept_dir() -> std::path::PathBuf {
    settings::data_dir().join("dictation-retry")
}

fn keep_dictation(pcm: &[f32]) -> Result<(), String> {
    write_dictation(pcm, "f32").map(|_| ())
}

/// Writes a recording as `<ms>.<ext>`, whole or not at all: to `<ms>.part`, flushed to the disk, then renamed. The name
/// is the time, moved on by a millisecond while any file has it, so it is unique (it is also the dictation's id).
fn write_dictation(pcm: &[f32], ext: &str) -> Result<std::path::PathBuf, String> {
    use std::io::Write;
    let dir = kept_dir();
    std::fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
    let mut ms = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_millis());
    while ["f32", "active", "part"].iter().any(|x| dir.join(format!("{ms:015}.{x}")).exists()) {
        ms += 1;
    }
    let path = dir.join(format!("{ms:015}.{ext}"));
    let tmp = path.with_extension("part");
    let bytes: Vec<u8> = pcm.iter().flat_map(|v| v.to_le_bytes()).collect();
    std::fs::File::create_new(&tmp)
        .and_then(|mut f| f.write_all(&bytes).and_then(|_| f.sync_all()))
        .and_then(|_| std::fs::rename(&tmp, &path))
        .map(|_| path)
        .map_err(|e| {
            let _ = std::fs::remove_file(&tmp);
            e.to_string()
        })
}

/// Kept dictations, oldest first.
fn kept_dictations() -> Vec<std::path::PathBuf> {
    dictation_files("f32")
}

fn dictation_files(ext: &str) -> Vec<std::path::PathBuf> {
    let mut v: Vec<_> = std::fs::read_dir(kept_dir()).into_iter().flatten().flatten().map(|e| e.path()).filter(|p| p.extension().is_some_and(|x| x == ext)).collect();
    v.sort();
    v
}

/// The recording of the dictation starting now, on disk as `<ms>.active` and dated now (a kept one tried again is
/// renamed). None if that failed: it is then kept in memory only, as before 0.14.
fn begin_dictation(pcm: &[f32], retry: Option<&std::path::Path>) -> Option<std::path::PathBuf> {
    let r = match retry {
        Some(f) => {
            let a = f.with_extension("active");
            std::fs::rename(f, &a).map(|_| a).map_err(|e| e.to_string())
        }
        None => write_dictation(pcm, "active"),
    };
    match r {
        Ok(a) => {
            // the date is when this attempt began: recover_dictations looks for its History record after it
            let _ = std::fs::File::options().write(true).open(&a).and_then(|f| f.set_modified(std::time::SystemTime::now()));
            Some(a)
        }
        Err(e) => {
            eprintln!("dictation recording not written to disk: {e}");
            None
        }
    }
}

/// Back to Try again: the recording on disk is renamed to a kept one; one only in memory is written.
fn keep_recording(active: Option<&std::path::Path>, retry: Option<&std::path::Path>, pcm: Option<&[f32]>) -> Result<(), String> {
    match (active, retry, pcm) {
        (Some(a), _, _) => std::fs::rename(a, a.with_extension("f32")).map_err(|e| e.to_string()),
        (None, Some(_), _) | (None, None, None) => Ok(()), // a retry not renamed is still kept; no audio, nothing to keep
        (None, None, Some(p)) => keep_dictation(p),
    }
}

/// The dictation is done with: its recording goes. Returns its id once it is gone.
fn end_recording(active: Option<&std::path::Path>, retry: Option<&std::path::Path>) -> Option<String> {
    let f = active.or(retry)?;
    let _ = std::fs::remove_file(f);
    (!f.exists()).then(|| dictation_id(Some(f))).flatten()
}

/// A recording that is gone can no longer be counted again: its note in the usage totals goes too.
fn forget_usage(app: &AppHandle, id: Option<String>) {
    if let Some(id) = id {
        let _ = with_history(app, |h| h.usage_forget(&id));
    }
}

/// A dictation's id: its recording's file name without the extension, the same through Try again and restarts.
fn dictation_id(f: Option<&std::path::Path>) -> Option<String> {
    f?.file_stem()?.to_str().map(str::to_string)
}

/// At start (0.14): recordings of dictations cut off by a crash, a forced close or power loss go back to Try again,
/// unless History has that dictation (same length, saved after it began): then only its clean-up was missed.
fn recover_dictations(app: &AppHandle) {
    let mut back = 0;
    for a in dictation_files("active") {
        let meta = std::fs::metadata(&a).ok();
        let audio_ms = (meta.as_ref().map_or(0, |m| m.len()) / 4) as f64 / 16000.0 * 1000.0; // as record() stores it
        let since = meta.and_then(|m| m.modified().ok()).and_then(|t| t.duration_since(std::time::UNIX_EPOCH).ok()).map_or(0, |d| d.as_millis() as i64);
        if with_history(app, |h| h.dictation_saved_since(audio_ms as i64, since)) == Ok(true) {
            let _ = std::fs::remove_file(&a);
        } else if std::fs::rename(&a, a.with_extension("f32")).is_ok() {
            back += 1;
        }
    }
    for p in dictation_files("part") {
        let _ = std::fs::remove_file(p); // a write cut off half way
    }
    // usage notes only for recordings still kept (one done with just before a crash leaves its note behind)
    let keep: Vec<String> = kept_dictations().iter().filter_map(|p| dictation_id(Some(p))).collect();
    let _ = with_history(app, |h| h.usage_keep_only(&keep));
    if back > 0 {
        support::note(&format!("EsyType stopped during a dictation: {back} recording(s) kept for Try again."));
    }
}

/// The Dictation page's notice: the kept dictations, oldest first, as their length in seconds and when they were kept.
#[tauri::command]
fn dictation_kept() -> Vec<serde_json::Value> {
    kept_dictations().iter().map(|p| {
        let secs = std::fs::metadata(p).map_or(0, |m| m.len()) as f64 / 4.0 / 16000.0;
        let at: u64 = p.file_stem().and_then(|s| s.to_str()).and_then(|s| s.parse().ok()).unwrap_or(0);
        json!({ "seconds": secs, "at": at })
    }).collect()
}

/// Try again (or Discard, `discard`) on the oldest kept dictation. Its text is copied and saved to History, not typed:
/// the window it was for may be gone.
#[tauri::command]
fn dictation_retry(app: AppHandle, discard: bool) -> Result<(), String> {
    let Some(path) = kept_dictations().into_iter().next() else { return Ok(()) };
    if discard {
        std::fs::remove_file(&path).map_err(|e| e.to_string())?;
        forget_usage(&app, dictation_id(Some(&path)));
        let _ = app.emit("dictation-kept", ());
        return Ok(());
    }
    let s = app.state::<Shared>();
    if s.loaded.lock().unwrap().is_none() {
        return Err("No speech model is ready yet.".into());
    }
    if s.dictation.lock().unwrap().is_some() || s.busy.swap(true, Ordering::SeqCst) {
        return Err("Finish the current dictation first.".into());
    }
    let pcm = std::fs::read(&path).map(|b| b.chunks_exact(4).map(|c| f32::from_le_bytes([c[0], c[1], c[2], c[3]])).collect()).map_err(|e| e.to_string());
    pill(&app, "processing", "");
    std::thread::spawn(move || dictate(&app, pcm, Job { target: 0, started: Instant::now(), exe: None, program: None }, false, Some(path)));
    Ok(())
}

/// "Casual" for the pill; nothing for Standard or Verbatim.
fn style_label(name: Option<&str>) -> String {
    match name {
        Some(n) if n != "standard" => n[..1].to_uppercase() + &n[1..],
        _ => String::new(),
    }
}

/// Writes a finished dictation to history when history is on. A database problem is logged and shown in the
/// window, never passed back to the dictation.
#[allow(clippy::too_many_arguments)]
fn record(app: &AppHandle, dictation: Option<&str>, raw: &str, final_text: &str, outcome: &str, mode: &str, style: Option<&str>, secs: f64, audio_s: f64, exe: Option<&str>, used: &[i64], snip_used: &[i64]) -> Option<i64> {
    let s = app.state::<Shared>();
    let st = s.settings.lock().unwrap().clone();
    // Usage totals (numbers only) are kept even with History off (owner's decision, 22 Nov).
    if let Some(h) = s.history.lock().ok().as_ref().and_then(|g| g.as_ref()) {
        let kind = if st.history_record_app { history::app_kind(exe) } else { "Other" }; // the "note the program" switch applies here too
        if let Err(e) = h.add_usage(dictation, final_text.split_whitespace().count() as i64, (audio_s * 1000.0) as i64, (secs * 1000.0) as i64, kind) {
            eprintln!("usage: {e}");
        }
    }
    if !st.history_enabled {
        let _ = app.emit("usage", ());
        return None; // history off: no transcription text is written anywhere
    }
    let model = s.loaded.lock().unwrap().clone().unwrap_or_default();
    #[cfg(feature = "e2e")]
    let test_failure = {
        static FAIL_HISTORY: std::sync::atomic::AtomicUsize = std::sync::atomic::AtomicUsize::new(0);
        test_fail("ESYTYPE_TEST_FAIL_HISTORY", &FAIL_HISTORY) // a History save that fails (a locked or broken database)
    };
    #[cfg(not(feature = "e2e"))]
    let test_failure = false;
    let r = if test_failure {
        Err("test failure".to_string())
    } else {
        let Ok(guard) = s.history.lock() else { return None };
        let h = guard.as_ref()?;
        h.add_styled(st.history_keep_raw.then_some(raw), final_text, mode, style, &model, (audio_s * 1000.0) as i64, (secs * 1000.0) as i64, outcome, exe).map(|id| {
            // Saved: what follows can fail without unsaving it (else its recording is kept and Try again saves it twice).
            let after = (|| -> Result<(), String> {
                h.purge(st.history_retention_days)?;
                // Dictionary and snippet use counts are kept only while History is on, like everything else about dictations.
                if !used.is_empty() {
                    h.dict_used(used)?;
                }
                if !snip_used.is_empty() {
                    h.snip_used(snip_used)?;
                }
                Ok(())
            })();
            (id, after.err())
        })
    };
    match r {
        Ok((id, later)) => {
            if let Some(e) = &later {
                eprintln!("history: {e}");
            }
            *s.history_error.lock().unwrap() = later;
            if !used.is_empty() {
                reload_dictionary(app); // use counts set the hint's order
            }
            let _ = app.emit("history", ());
            Some(id)
        }
        Err(e) => {
            eprintln!("history: {e}");
            *s.history_error.lock().unwrap() = Some(e);
            None
        }
    }
}

// ---------- undo, restore original, paste last ----------

/// Whether the pill should show Undo for the last dictation (the full check runs when it is pressed).
fn undo_offered(app: &AppHandle) -> bool {
    let s = app.state::<Shared>();
    let st = s.settings.lock().unwrap().clone();
    let last = s.last_undo.lock().unwrap().clone();
    st.undo_on_pill && undo::check(last.as_ref(), Instant::now(), last.as_ref().map_or(0, |l| l.target), None, &st.undo_never).is_ok()
}

fn refuse(app: &AppHandle, why: &str) {
    trace!("undo refused: {why}");
    let _ = app.emit_to("pill", "actions", json!({ "undo": false }));
    pill(app, "error", &format!("Can't undo: {why}"));
    hide_pill_after(app, 4500);
}

/// The guards, after handing focus back to the dictated-into window if EsyType's own pill or window took it (a
/// button pressed through accessibility tools can activate the pill).
fn undo_allowed(app: &AppHandle) -> Result<undo::Last, String> {
    let s = app.state::<Shared>();
    let never = s.settings.lock().unwrap().undo_never.clone();
    let last = s.last_undo.lock().unwrap().clone();
    if let Some(l) = &last {
        use windows::Win32::Foundation::HWND;
        use windows::Win32::UI::WindowsAndMessaging::{GetWindowThreadProcessId, SetForegroundWindow};
        std::thread::sleep(Duration::from_millis(100)); // let a button press finish activating, if it does
        for _ in 0..5 {
            let fg = insert::foreground();
            let mut pid = 0u32;
            unsafe { GetWindowThreadProcessId(HWND(fg as _), Some(&mut pid)) };
            if fg == l.target || pid != std::process::id() {
                break; // the target, or another program the user chose: never taken back from them
            }
            // Windows lets a program change the foreground window only right after a key press: one Alt tap, sent
            // only while EsyType's own pill is in front, and marked as EsyType's own input.
            insert::tap_alt();
            unsafe {
                let _ = SetForegroundWindow(HWND(l.target as _));
            }
            std::thread::sleep(Duration::from_millis(120));
        }
    }
    #[cfg(feature = "e2e")]
    {
        let fg = insert::foreground();
        trace!("undo request: foreground {fg} ({:?}), target {:?}", insert::process_name(fg), last.as_ref().map(|l| l.target));
    }
    if !undo::watching() {
        return Err("EsyType cannot tell whether you typed since, so it will not guess. Use Ctrl+Z yourself.".into());
    }
    undo::check(last.as_ref(), Instant::now(), insert::foreground(), undo::first_user_input(), &never)?;
    let last = last.expect("checked");
    focus_own_page(app, last.target);
    Ok(last)
}

/// Sends the app's own Undo once, after the guards in undo::check.
fn do_undo(app: &AppHandle) {
    let s = app.state::<Shared>();
    let l = match undo_allowed(app) {
        Ok(l) => l,
        Err(why) => return refuse(app, &why),
    };
    if let Err(e) = insert::send_undo() {
        return refuse(app, &e);
    }
    trace!("undo sent");
    *s.last_undo.lock().unwrap() = None;
    *s.last_insert.lock().unwrap() = None; // the text is gone: the next dictation needs no leading space
    if let Some(id) = l.history_id {
        let _ = with_history(app, |h| h.mark_undone(id));
        let _ = app.emit("history", ());
    }
    let _ = app.emit_to("pill", "actions", json!({ "undo": false }));
    pill(app, "undone", if l.typed { "Undone. Typed text may need Ctrl+Z again." } else { "Undone" });
    hide_pill_after(app, 2500);
}

/// Replaces Clean's text with what the engine heard: Undo, then paste the original.
fn do_restore_original(app: &AppHandle) {
    let s = app.state::<Shared>();
    let l = match undo_allowed(app) {
        Ok(l) => l,
        Err(why) => return refuse(app, &why),
    };
    if l.raw == l.text {
        return refuse(app, "the text is already what was heard.");
    }
    if let Err(e) = insert::send_undo() {
        return refuse(app, &e);
    }
    trace!("restore original: undo sent");
    let original = if l.leading_space { format!(" {}", l.raw) } else { l.raw.clone() };
    match insert::insert(&original, l.target) {
        Ok(o @ (insert::Outcome::Pasted | insert::Outcome::Typed)) => {
            if let Some(id) = l.history_id {
                let _ = with_history(app, |h| h.edit(id, &l.raw));
                let _ = app.emit("history", ());
            }
            *s.last_undo.lock().unwrap() = Some(undo::Last { ended: Instant::now(), typed: o == insert::Outcome::Typed, text: l.raw.clone(), ..l });
            undo::watch();
            let _ = app.emit_to("pill", "actions", json!({ "undo": false }));
            pill(app, "undone", "Original restored");
            hide_pill_after(app, 2500);
        }
        _ => {
            *s.last_undo.lock().unwrap() = None;
            pill(app, "unsure", "The original could not be typed. It is in History.");
            hide_pill_after(app, 8000);
        }
    }
}

/// Pastes the most recent dictation again where the cursor is now (recovery after "Not typed").
fn paste_last(app: &AppHandle) {
    let s = app.state::<Shared>();
    let text = s.last.lock().unwrap()["text"].as_str().unwrap_or_default().to_string();
    if text.is_empty() {
        pill(app, "error", "Nothing to paste yet.");
        return hide_pill_after(app, 2500);
    }
    let target = insert::foreground();
    pill(app, "inserting", "");
    focus_own_page(app, target);
    match insert::insert(&text, target) {
        Ok(o @ (insert::Outcome::Pasted | insert::Outcome::Typed)) => {
            *s.last_undo.lock().unwrap() = Some(undo::Last {
                target,
                ended: Instant::now(),
                undoable: true,
                typed: o == insert::Outcome::Typed,
                program: insert::process_name(target),
                console: insert::is_console(target),
                raw: text.clone(),
                text,
                leading_space: false,
                history_id: None,
            });
            undo::watch();
            let offer = undo_offered(app);
            let _ = app.emit_to("pill", "actions", json!({ "undo": offer }));
            pill(app, "done", "pasted again");
            hide_pill_after(app, if offer { 5000 } else { 1500 });
        }
        Ok(insert::Outcome::Copied) => {
            pill(app, "error", "The window changed. The text is copied: press Ctrl+V.");
            hide_pill_after(app, 5000);
        }
        r => {
            pill(app, "unsure", r.err().as_deref().unwrap_or("The app didn't take the text."));
            hide_pill_after(app, 10_000);
        }
    }
}

#[tauri::command]
fn pill_undo(app: AppHandle) {
    std::thread::spawn(move || do_undo(&app));
}

#[tauri::command]
fn pill_use_original(app: AppHandle) {
    std::thread::spawn(move || do_restore_original(&app));
}

/// Virtual-key codes for a shortcut's keys (modifiers, and the main key where known).
fn shortcut_vks(sc: &Shortcut) -> Vec<i32> {
    use tauri_plugin_global_shortcut::{Code, Modifiers};
    let mut v = vec![];
    for (m, vk) in [(Modifiers::CONTROL, 0x11), (Modifiers::SHIFT, 0x10), (Modifiers::ALT, 0x12), (Modifiers::SUPER, 0x5B)] {
        if sc.mods.contains(m) {
            v.push(vk);
        }
    }
    let name = format!("{:?}", sc.key);
    let main = match sc.key {
        Code::Space => Some(0x20),
        _ if name.len() == 4 && name.starts_with("Key") => name.chars().last().map(|c| c as i32), // KeyA -> 'A'
        _ if name.len() == 6 && name.starts_with("Digit") => name.chars().last().map(|c| c as i32),
        _ if name.starts_with('F') => name[1..].parse::<i32>().ok().filter(|n| (1..=24).contains(n)).map(|n| 0x6F + n),
        _ => None,
    };
    v.extend(main);
    v
}

/// Hold-to-talk release, watched by EsyType itself: the shortcut library misses the release while EsyType's own
/// window is in front (its check waits for a "never pressed" answer that Windows does not give then). Stops when any
/// of the shortcut's keys is let go; the library's own release event may arrive too, and stopping twice is harmless.
fn watch_hold_release(app: &AppHandle, sc: Shortcut) {
    use windows::Win32::UI::Input::KeyboardAndMouse::GetAsyncKeyState;
    let vks = shortcut_vks(&sc);
    if vks.is_empty() {
        return;
    }
    let app = app.clone();
    std::thread::spawn(move || loop {
        std::thread::sleep(Duration::from_millis(30));
        let s = app.state::<Shared>();
        let held = match s.dictation.lock().unwrap().as_ref() {
            Some(d) if d.mode == Mode::Hold => d.started.elapsed(),
            _ => return, // already stopped or cancelled
        };
        let all_down = vks.iter().all(|vk| unsafe { GetAsyncKeyState(*vk) } as u16 & 0x8000 != 0);
        if !all_down {
            trace!("hold released (watched): {:?}", vks.iter().map(|vk| (*vk, unsafe { GetAsyncKeyState(*vk) } as u16)).collect::<Vec<_>>());
            if held < MIN_HOLD { cancel(&app) } else { stop(&app) }
            return;
        }
    });
}

/// Whether a shortcut event is a real press or release. Holding a shortcut repeats its key, and Windows reports some of
/// those repeats as more presses despite MOD_NOREPEAT: they made a held hands-free shortcut stop the dictation it had
/// just started ("No speech heard"). Only the first press counts until the release; extra releases are dropped too.
fn first_event(held: &mut Vec<u32>, id: u32, pressed: bool) -> bool {
    match held.iter().position(|&h| h == id) {
        Some(_) if pressed => false,
        None if pressed => {
            held.push(id);
            true
        }
        Some(i) => {
            held.swap_remove(i);
            true
        }
        None => false,
    }
}

fn on_shortcut(app: &AppHandle, sc: &Shortcut, state: ShortcutState) {
    let now = Instant::now();
    trace!("shortcut {:?} {:?}", sc, state);
    static HELD: Mutex<Vec<u32>> = Mutex::new(Vec::new());
    if !first_event(&mut HELD.lock().unwrap_or_else(|e| e.into_inner()), sc.id(), state == ShortcutState::Pressed) {
        return;
    }
    let s = app.state::<Shared>();
    let (ptt, toggle) = *s.keys.lock().unwrap();
    let (undo_key, paste_key) = *s.extra_keys.lock().unwrap();
    let current = s.dictation.lock().unwrap().as_ref().map(|d| (d.mode, d.started.elapsed()));
    if Some(*sc) == undo_key {
        if state == ShortcutState::Pressed && current.is_none() {
            let app = app.clone();
            std::thread::spawn(move || do_undo(&app));
        }
    } else if Some(*sc) == paste_key {
        if state == ShortcutState::Pressed && current.is_none() {
            let app = app.clone();
            std::thread::spawn(move || paste_last(&app));
        }
    } else if *sc == escape() {
        if state == ShortcutState::Pressed {
            cancel(app);
        }
    } else if *sc == ptt {
        match (state, current) {
            (ShortcutState::Pressed, None) => {
                start(app, Mode::Hold, now);
                watch_hold_release(app, ptt);
            }
            (ShortcutState::Released, Some((Mode::Hold, held))) if held < MIN_HOLD => cancel(app),
            (ShortcutState::Released, Some((Mode::Hold, _))) => stop(app),
            _ => {}
        }
    } else if *sc == toggle && state == ShortcutState::Pressed {
        match current {
            None => start(app, Mode::Toggle, now),
            // Holding push to talk and adding Shift (or Space landing a moment before Shift) goes hands-free.
            Some((Mode::Hold, _)) => {
                if let Some(d) = s.dictation.lock().unwrap().as_mut() {
                    d.mode = Mode::Toggle; // the push-to-talk release watcher stops watching
                }
                pill(app, "recording", "hands-free");
            }
            Some(_) => stop(app),
        }
    }
}

/// Push to talk on one key: hold to dictate; two quick taps for hands-free, one tap to stop (keyhook.rs).
fn apply_ptt_key(app: &AppHandle, key: &str) {
    let app = app.clone();
    keyhook::set_key(keyhook::vk(key), move || {
        let (tx, rx) = std::sync::mpsc::channel::<bool>();
        std::thread::spawn(move || {
            let mut down_at = Instant::now();
            let mut last_tap: Option<Instant> = None;
            for pressed in rx {
                let now = Instant::now();
                if pressed {
                    down_at = now;
                }
                let held = now.duration_since(down_at);
                let s = app.state::<Shared>();
                let running = s.dictation.lock().unwrap().as_ref().map(|d| d.mode == Mode::Toggle);
                let double_tap = s.settings.lock().unwrap().double_tap;
                let since_tap = last_tap.map(|t| now.duration_since(t).as_millis() as u64);
                match keyhook::decide(pressed, running, held.as_millis() as u64, since_tap, double_tap, MIN_HOLD.as_millis() as u64) {
                    keyhook::Act::StartHold => start(&app, Mode::Hold, now),
                    keyhook::Act::StartHandsFree => start(&app, Mode::Toggle, now),
                    keyhook::Act::Stop => stop(&app),
                    keyhook::Act::Cancel => cancel(&app),
                    keyhook::Act::Nothing => {}
                }
                if !pressed {
                    last_tap = (held < MIN_HOLD && running == Some(false)).then_some(now);
                }
            }
        });
        tx
    });
}

// ---------- model loading ----------

fn load_model(app: &AppHandle, id: String) {
    let app = app.clone();
    std::thread::spawn(move || {
        let s = app.state::<Shared>();
        let Some(m) = models::find(&id) else { return };
        if !models::installed(m) {
            return;
        }
        *s.loaded.lock().unwrap() = None;
        let _ = app.emit("status", json!({ "engine": "loading", "model": id }));
        let threads = settings::effective_threads(s.settings.lock().unwrap().threads, logical(), physical());
        match s.engine.load(models::path(m), threads) {
            Ok(()) => {
                *s.loaded.lock().unwrap() = Some(id.clone());
                trace!("model ready");
                let _ = app.emit("status", json!({ "engine": "ready", "model": id }));
            }
            Err(e) => {
                support::note(&format!("The {id} speech model failed to load: {e}"));
                let _ = app.emit("status", json!({ "engine": "error", "model": id, "error": e }));
            }
        }
    });
}

// ---------- commands for the main window and pill ----------

#[tauri::command]
fn get_status(app: AppHandle) -> serde_json::Value {
    let s = app.state::<Shared>();
    let hw = hardware::detect();
    let list: Vec<_> = models::MODELS
        .iter()
        .map(|m| {
            let installed = models::installed(m);
            json!({ "model": m, "installed": installed, "fit": hardware::fit(m, &hw, installed) })
        })
        .collect();
    let settings = s.settings.lock().unwrap().clone();
    let (data_bytes, models_bytes) = data_sizes();
    let (ptt, toggle) = *s.keys.lock().unwrap();
    let shortcuts_ok = app.global_shortcut().is_registered(ptt) && app.global_shortcut().is_registered(toggle);
    // One lock, released before anything else is read (locking twice in one expression deadlocks).
    let hint_words = {
        let d = s.dict.lock().unwrap();
        if d.hint().is_empty() { 0 } else { d.hint().matches(", ").count() + 1 }
    };
    json!({
        "settings": settings,
        "models": list,
        "recommended": hardware::recommend(&hw),
        "hardware": hw,
        "mics": audio::list_inputs(),
        "loaded": *s.loaded.lock().unwrap(),
        "threads_auto": settings::effective_threads(0, logical(), physical()),
        "threads_effective": settings::effective_threads(settings.threads, logical(), physical()),
        "downloading": *s.downloading.lock().unwrap(),
        "shortcuts_ok": shortcuts_ok,
        "last": *s.last.lock().unwrap(),
        "models_dir": models::dir(),
        "models_dir_default": models::default_dir(),
        "history_available": s.history.lock().map(|h| h.is_some()).unwrap_or(false),
        "history_error": *s.history_error.lock().unwrap(),
        "dictionary_hint_words": hint_words,
        "settings_problem": *s.settings_problem.lock().unwrap(),
        "data_dir": settings::data_dir(),
        "version": env!("CARGO_PKG_VERSION"),
        "data_bytes": data_bytes,
        "models_bytes": models_bytes,
        // Time of the newest restore safety copy (Undo restore), Unix ms.
        "undo_restore": backup::safety_copies(&backup::safety_dir()).first()
            .and_then(|p| p.metadata().ok()?.modified().ok()?.duration_since(std::time::UNIX_EPOCH).ok())
            .map(|d| d.as_millis() as u64),
        "download_source": models::source(),
    })
}

#[tauri::command]
fn save_settings(app: AppHandle, new: Settings) -> Result<(), String> {
    if new.sound_start || new.sound_stop {
        sound::warm(); // switched on: ready for the next dictation
    }
    let s = app.state::<Shared>();
    if models::find(&new.model).is_none() {
        return Err("Unknown model.".into());
    }
    let old = s.settings.lock().unwrap().clone();
    let mut new = new;
    let known = |n: &str| settings::STYLES.contains(&n);
    if !known(&new.style_default) || new.style_rules.iter().any(|r| !known(&r.style) || r.app.trim().is_empty()) {
        return Err("Unknown writing style or empty program name.".into());
    }
    new.models_dir = old.models_dir.clone(); // changed only by set_models_dir, which moves the files
    for (text, before) in [(&new.ptt, &old.ptt), (&new.toggle, &old.toggle), (&new.undo_shortcut, &old.undo_shortcut), (&new.paste_last_shortcut, &old.paste_last_shortcut)] {
        if text != before && !text.trim().is_empty() {
            if let Some(why) = settings::shortcut_problem(text) {
                return Err(format!("{text}: {why}"));
            }
        }
    }
    let ptt: Shortcut = new.ptt.parse().map_err(|_| format!("\"{}\" is not a valid shortcut.", new.ptt))?;
    let toggle: Shortcut = new.toggle.parse().map_err(|_| format!("\"{}\" is not a valid shortcut.", new.toggle))?;
    if ptt == toggle {
        return Err("The two shortcuts must be different.".into());
    }
    if (ptt, toggle) != *s.keys.lock().unwrap() {
        register_keys(&app, ptt, toggle)?;
    }
    if new.undo_shortcut != old.undo_shortcut || new.paste_last_shortcut != old.paste_last_shortcut {
        let parsed: Vec<Option<Shortcut>> = [&new.undo_shortcut, &new.paste_last_shortcut]
            .iter()
            .map(|k| if k.trim().is_empty() { Ok(None) } else { k.parse::<Shortcut>().map(Some).map_err(|_| format!("\"{k}\" is not a valid shortcut.")) })
            .collect::<Result<_, _>>()?;
        let all: Vec<Shortcut> = parsed.iter().flatten().copied().chain([ptt, toggle]).collect();
        if (1..all.len()).any(|i| all[..i].contains(&all[i])) {
            return Err("Each shortcut must be different.".into());
        }
        register_extra_keys(&app, &new.undo_shortcut, &new.paste_last_shortcut)?;
    }
    if new.start_with_windows != old.start_with_windows {
        apply_autostart(&app, new.start_with_windows)?;
    }
    if let Some(h) = s.history.lock().unwrap().as_ref() {
        if old.history_keep_raw && !new.history_keep_raw {
            h.forget_raw()?; // turning it off also removes the originals already kept
            backup::remove_safety(&backup::safety_dir()); // including those in restore safety copies
        }
        if new.history_retention_days != old.history_retention_days {
            h.purge(new.history_retention_days)?;
        }
        if new.meet_retention_days != old.meet_retention_days {
            h.meetings_purge(new.meet_retention_days)?;
        }
    }
    settings::save(&new)?;
    *s.settings.lock().unwrap() = new.clone();
    if let Some(item) = s.tray_clean.lock().unwrap().as_ref() {
        let _ = item.set_checked(new.clean().is_some());
    }
    if new.builtin_vocabulary != old.builtin_vocabulary {
        reload_dictionary(&app);
    }
    if new.theme != old.theme {
        apply_theme(&app, &new.theme);
    }
    if new.glass_opacity != old.glass_opacity {
        let _ = app.emit("glass", new.glass()); // the pill and the meeting prompt follow at once
    }
    if new.ptt_key != old.ptt_key {
        apply_ptt_key(&app, &new.ptt_key);
    }
    if new.threads != old.threads {
        s.engine.set_threads(settings::effective_threads(new.threads, logical(), physical()));
    }
    if new.model != old.model || s.loaded.lock().unwrap().is_none() {
        load_model(&app, new.model);
    }
    Ok(())
}

/// Why a shortcut cannot be used (None if it can), for the capture box; saving checks again.
#[tauri::command]
fn check_shortcut(text: String) -> Option<String> {
    settings::shortcut_problem(&text).or_else(|| text.parse::<Shortcut>().err().map(|_| format!("{text} is not a shortcut EsyType can use.")))
}

/// Takes EsyType's shortcuts away from Windows while the window captures new keys (otherwise Windows hands the
/// current ones to EsyType and the window never sees them). Always restored: by the window, or after 20 seconds.
#[tauri::command]
fn pause_shortcuts(app: AppHandle, on: bool) {
    let s = app.state::<Shared>();
    let generation = s.pause_gen.fetch_add(1, Ordering::SeqCst) + 1;
    set_shortcuts_paused(&app, on);
    if on {
        let app = app.clone();
        std::thread::spawn(move || {
            std::thread::sleep(Duration::from_secs(20));
            if app.state::<Shared>().pause_gen.load(Ordering::SeqCst) == generation {
                set_shortcuts_paused(&app, false);
                let _ = app.emit_to("main", "shortcuts-resumed", ());
            }
        });
    }
}

fn set_shortcuts_paused(app: &AppHandle, paused: bool) {
    let s = app.state::<Shared>();
    let (ptt, toggle) = *s.keys.lock().unwrap();
    let (undo_key, paste_key) = *s.extra_keys.lock().unwrap();
    let gs = app.global_shortcut();
    for k in [Some(ptt), Some(toggle), undo_key, paste_key].into_iter().flatten() {
        if paused {
            let _ = gs.unregister(k);
        } else if !gs.is_registered(k) {
            if let Err(e) = gs.register(k) {
                eprintln!("shortcut {k:?} could not be registered again: {e}");
            }
        }
    }
}

/// Records 3 seconds from `mic` (None = Windows default), sending levels to the window as "mic-level", and says
/// whether speech was heard. Nothing is kept or transcribed.
#[tauri::command]
async fn mic_test(app: AppHandle, mic: Option<String>) -> Result<serde_json::Value, String> {
    let s = app.state::<Shared>();
    if s.dictation.lock().unwrap().is_some() || s.busy.load(Ordering::SeqCst) {
        return Err("Finish the dictation first.".into());
    }
    if s.mic_testing.swap(true, Ordering::SeqCst) {
        return Err("A microphone test is already running.".into());
    }
    let a = app.clone();
    let r = tauri::async_runtime::spawn_blocking(move || {
        let loudest = Arc::new(Mutex::new(0f32));
        let l = loudest.clone();
        let rec = audio::start(mic, move |v| {
            let mut m = l.lock().unwrap();
            *m = m.max(v);
            let _ = a.emit_to("main", "mic-level", v);
        }, || {}, || {})?;
        let fell_back = rec.fell_back;
        std::thread::sleep(Duration::from_secs(3));
        drop(rec.finish()?); // discarded: the test only needs the levels
        let loudest = *loudest.lock().unwrap();
        Ok::<_, String>(json!({ "verdict": audio::verdict(loudest), "loudest": loudest, "fell_back": fell_back }))
    })
    .await
    .map_err(|e| e.to_string())
    .and_then(|r| r);
    app.state::<Shared>().mic_testing.store(false, Ordering::SeqCst);
    r
}

/// Finishing setup hides the window: EsyType waits in the tray.
#[tauri::command]
fn hide_window(app: AppHandle) {
    if let Some(w) = app.get_webview_window("main") {
        let _ = w.hide();
    }
}

/// Registers the Undo and Paste last shortcuts in place of the previous ones ("" means none).
fn register_extra_keys(app: &AppHandle, undo_key: &str, paste_key: &str) -> Result<(), String> {
    let s = app.state::<Shared>();
    let gs = app.global_shortcut();
    let (old_u, old_p) = *s.extra_keys.lock().unwrap();
    for k in [old_u, old_p].into_iter().flatten() {
        let _ = gs.unregister(k);
    }
    let mut keys = (None, None);
    let mut problems = vec![];
    for (slot, text) in [(0, undo_key), (1, paste_key)] {
        if text.trim().is_empty() {
            continue;
        }
        match text.parse::<Shortcut>() {
            Ok(k) if gs.register(k).is_ok() => {
                if slot == 0 { keys.0 = Some(k) } else { keys.1 = Some(k) }
            }
            _ => problems.push(format!("\"{text}\" could not be registered; another app may be using it.")),
        }
    }
    *s.extra_keys.lock().unwrap() = keys;
    if problems.is_empty() { Ok(()) } else { Err(problems.join(" ")) }
}

/// Replaces the registered shortcuts; on failure the previous ones are put back.
fn register_keys(app: &AppHandle, ptt: Shortcut, toggle: Shortcut) -> Result<(), String> {
    let s = app.state::<Shared>();
    let gs = app.global_shortcut();
    let (old_ptt, old_toggle) = *s.keys.lock().unwrap();
    // Only the shortcuts that change are re-registered, so one held by another program does not stop the other
    // from being changed.
    let pairs: Vec<(Shortcut, Shortcut)> = [(old_ptt, ptt), (old_toggle, toggle)].into_iter().filter(|(o, n)| o != n).collect();
    for (o, _) in &pairs {
        let _ = gs.unregister(*o);
    }
    let mut added = vec![];
    for (_, n) in &pairs {
        if let Err(e) = gs.register(*n) {
            for a in &added {
                let _ = gs.unregister(*a);
            }
            for (o, _) in &pairs {
                let _ = gs.register(*o);
            }
            return Err(format!("That shortcut could not be registered; another app may be using it. ({e})"));
        }
        added.push(*n);
    }
    *s.keys.lock().unwrap() = (ptt, toggle);
    Ok(())
}

#[tauri::command]
fn download_model(app: AppHandle, id: String) -> Result<(), String> {
    let s = app.state::<Shared>();
    let m = *models::find(&id).ok_or("Unknown model.")?;
    {
        let mut d = s.downloading.lock().unwrap();
        if d.is_some() {
            return Err("A download is already in progress.".into());
        }
        *d = Some(id.clone());
    }
    s.cancel_download.store(false, Ordering::SeqCst);
    let cancel = s.cancel_download.clone();
    let app = app.clone();
    std::thread::spawn(move || {
        let mut last_pct = u64::MAX;
        let r = models::download(&m, &cancel, |done, total| {
            let pct = done * 100 / total.max(1);
            if pct != last_pct {
                last_pct = pct;
                let _ = app.emit("download", json!({ "id": m.id, "done": done, "total": total }));
            }
        });
        let s = app.state::<Shared>();
        *s.downloading.lock().unwrap() = None;
        match r {
            Ok(()) => {
                let _ = app.emit("download", json!({ "id": m.id, "finished": true }));
                // The downloaded model becomes the active one: the user chose it.
                let mut new = s.settings.lock().unwrap().clone();
                new.model = m.id.into();
                let _ = settings::save(&new);
                *s.settings.lock().unwrap() = new;
                load_model(&app, m.id.into());
            }
            Err(e) => {
                let _ = app.emit("download", json!({ "id": m.id, "error": e }));
            }
        }
    });
    Ok(())
}

/// Moves installed models to `path` (verified copy, then delete) and makes it the download folder.
#[tauri::command]
fn set_models_dir(app: AppHandle, path: String) -> Result<String, String> {
    let s = app.state::<Shared>();
    if s.downloading.lock().unwrap().is_some() || s.dictation.lock().unwrap().is_some() || s.busy.load(Ordering::SeqCst) {
        return Err("Wait for the current download or dictation to finish.".into());
    }
    let to = std::path::PathBuf::from(path.trim());
    let moved = models::move_to(&to)?;
    let mut new = s.settings.lock().unwrap().clone();
    new.models_dir = if to == models::default_dir() { None } else { Some(to.to_string_lossy().into_owned()) };
    settings::save(&new)?;
    models::set_dir(new.models_dir.as_ref().map(Into::into));
    *s.settings.lock().unwrap() = new;
    Ok(if moved.is_empty() { "Folder changed. No models needed moving.".into() } else { format!("Moved {} and verified the copies.", moved.join(", ")) })
}

fn apply_autostart(app: &AppHandle, on: bool) -> Result<(), String> {
    use tauri_plugin_autostart::ManagerExt;
    // Test builds register under the same startup name as the installed EsyType, so changing it here would
    // switch off (or redirect) the user's real start-with-Windows entry.
    if cfg!(feature = "e2e") {
        return Ok(());
    }
    let a = app.autolaunch();
    if on { a.enable() } else { a.disable() }.map_err(|e| format!("Could not change the Windows startup setting: {e}"))
}

/// Before sending keys to EsyType's own window (Scratchpad): when the focus was moved through accessibility tools, Windows
/// can leave the keyboard on a helper window of the WebView, where key presses are lost. This gives it back to the page.
fn focus_own_page(app: &AppHandle, target: isize) {
    let Some(w) = app.get_webview_window("main") else { return };
    if insert::foreground() == target && w.hwnd().is_ok_and(|h| h.0 as isize == target) {
        let page: &tauri::Webview = w.as_ref();
        let _ = page.set_focus();
        std::thread::sleep(Duration::from_millis(50)); // the focus moves in WebView2's own process
    }
}

fn show_main(app: &AppHandle) {
    if let Some(w) = app.get_webview_window("main") {
        let _ = w.unminimize();
        let _ = w.show();
        let _ = w.set_focus();
    }
}

fn create_tray(app: &AppHandle) -> tauri::Result<()> {
    use tauri::menu::{CheckMenuItem, Menu, MenuItem};
    use tauri::tray::{MouseButton, MouseButtonState, TrayIconBuilder, TrayIconEvent};
    let open = MenuItem::with_id(app, "open", "Open EsyType", true, None::<&str>)?;
    let pad = MenuItem::with_id(app, "scratchpad", "Open Scratchpad", true, None::<&str>)?;
    let prefs = MenuItem::with_id(app, "settings", "Settings…", true, None::<&str>)?;
    let meet = MenuItem::with_id(app, "meet-start", "Start meeting transcription", false, None::<&str>)?;
    *app.state::<Shared>().tray_meet.lock().unwrap() = Some(meet.clone());
    let on = app.state::<Shared>().settings.lock().unwrap().clean().is_some();
    let clean = CheckMenuItem::with_id(app, "clean", "Clean mode", true, on, None::<&str>)?;
    let quit = MenuItem::with_id(app, "quit", "Quit EsyType", true, None::<&str>)?;
    *app.state::<Shared>().tray_clean.lock().unwrap() = Some(clean.clone());
    let menu = Menu::with_items(app, &[&open, &pad, &meet, &prefs, &clean, &quit])?;
    *app.state::<Shared>().tray_menu.lock().unwrap() = Some(menu.clone());
    TrayIconBuilder::with_id("main")
        .icon(app.default_window_icon().cloned().expect("app icon"))
        .tooltip(TRAY_TIP)
        .menu(&menu)
        .show_menu_on_left_click(false)
        .on_menu_event(|app, e| match e.id().as_ref() {
            "open" => show_main(app),
            "scratchpad" => {
                show_main(app);
                let _ = app.emit_to("main", "open-tab", "scratchpad");
            }
            "settings" => {
                show_main(app);
                let _ = app.emit_to("main", "open-tab", "settings");
            }
            "meet-start" => meet_tray(app),
            "update" => {
                let _ = update_open(app.clone(), "download".into());
            }
            "clean" => {
                let s = app.state::<Shared>();
                let mut new = s.settings.lock().unwrap().clone();
                new.text_mode = if new.text_mode == "verbatim" { "clean".into() } else { "verbatim".into() };
                let _ = save_settings(app.clone(), new);
                let _ = app.emit("settings", ());
            }
            "quit" => quit_app(app),
            _ => {}
        })
        .on_tray_icon_event(|tray, e| {
            if let TrayIconEvent::Click { button: MouseButton::Left, button_state: MouseButtonState::Up, .. } = e {
                show_main(tray.app_handle());
            }
        })
        .build(app)?;
    Ok(())
}

/// Runs `f` on the history database, or explains why history is unavailable.
fn with_history<T>(app: &AppHandle, f: impl FnOnce(&history::History) -> Result<T, String>) -> Result<T, String> {
    let s = app.state::<Shared>();
    let guard = s.history.lock().map_err(|_| "History is unavailable.".to_string())?;
    match guard.as_ref() {
        Some(h) => f(h),
        None => Err(s.history_error.lock().unwrap().clone().unwrap_or_else(|| "History is unavailable.".into())),
    }
}

#[tauri::command]
fn usage_summary(app: AppHandle) -> Result<history::Usage, String> {
    with_history(&app, |h| h.usage())
}

#[tauri::command]
fn insights_data(app: AppHandle) -> Result<serde_json::Value, String> {
    with_history(&app, |h| {
        let mut v = h.insights()?;
        v["usage"] = json!(h.usage()?);
        Ok(v)
    })
}

#[tauri::command]
fn history_list(app: AppHandle, query: String, offset: i64, show: Option<String>) -> Result<serde_json::Value, String> {
    let days = app.state::<Shared>().settings.lock().unwrap().history_retention_days;
    // Expired entries go before anything is shown, even if EsyType has been idle since they expired.
    with_history(&app, |h| {
        h.purge(days)?;
        let (items, total) = h.list_shown(&query, show.as_deref().unwrap_or(""), 50, offset.max(0))?;
        Ok(json!({ "items": items, "total": total, "stats": h.stats()? }))
    })
}

#[tauri::command]
fn history_edit(app: AppHandle, id: i64, text: String) -> Result<(), String> {
    with_history(&app, |h| h.edit(id, &text))
}

#[tauri::command]
fn history_delete(app: AppHandle, id: i64) -> Result<(), String> {
    with_history(&app, |h| h.delete(id))
}

/// Rebuilds the in-memory dictionary after a change; dictation only ever reads this copy.
fn reload_dictionary(app: &AppHandle) {
    if let Ok(list) = with_history(app, |h| h.dict_enabled()) {
        let builtins = app.state::<Shared>().settings.lock().unwrap().builtin_vocabulary;
        *app.state::<Shared>().dict.lock().unwrap() = dictionary_matcher(list, builtins);
    }
}

/// The user's Dictionary, then (when on) the built-in product names: on the same words the user's entry wins.
fn dictionary_matcher(mut list: Vec<dictionary::Entry>, builtins: bool) -> dictionary::Matcher {
    if builtins {
        list.extend(vocabulary::entries());
    }
    dictionary::Matcher::new(&list)
}

/// The built-in product names, each with the forms it corrects (read-only, for the Dictionary page).
#[tauri::command]
fn vocabulary_names() -> Vec<(&'static str, Vec<&'static str>)> {
    vocabulary::names()
}

#[tauri::command]
fn dict_list(app: AppHandle) -> Result<Vec<serde_json::Value>, String> {
    with_history(&app, |h| with_meta(h.dict_list()?, h.meta("dictionary")?, |e| e.id))
}

/// Each entry with its category, note and on/off (Mac design: Dictionary and Snippets).
fn with_meta<T: serde::Serialize>(list: Vec<T>, meta: std::collections::HashMap<i64, serde_json::Value>, id: impl Fn(&T) -> i64) -> Result<Vec<serde_json::Value>, String> {
    Ok(list
        .into_iter()
        .map(|e| {
            let mut v = json!(e);
            if let (Some(o), Some(m)) = (v.as_object_mut(), meta.get(&id(&e)).and_then(|m| m.as_object())) {
                o.extend(m.clone());
            }
            v
        })
        .collect())
}

#[tauri::command]
fn dict_meta(app: AppHandle, id: i64, category: String, description: String, enabled: bool) -> Result<(), String> {
    with_history(&app, |h| h.set_meta("dictionary", id, &category, &description, enabled))?;
    reload_dictionary(&app);
    Ok(())
}

#[tauri::command]
fn snip_meta(app: AppHandle, id: i64, category: String, enabled: bool) -> Result<(), String> {
    with_history(&app, |h| h.set_meta("snippets", id, &category, "", enabled))?;
    reload_snippets(&app);
    Ok(())
}

#[tauri::command]
fn dict_add(app: AppHandle, kind: String, term: String, replacement: Option<String>) -> Result<(), String> {
    with_history(&app, |h| h.dict_add(&kind, &term, replacement.as_deref()))?;
    reload_dictionary(&app);
    Ok(())
}

#[tauri::command]
fn dict_update(app: AppHandle, id: i64, kind: String, term: String, replacement: Option<String>) -> Result<(), String> {
    with_history(&app, |h| h.dict_update(id, &kind, &term, replacement.as_deref()))?;
    reload_dictionary(&app);
    Ok(())
}

#[tauri::command]
fn dict_delete(app: AppHandle, id: i64) -> Result<(), String> {
    with_history(&app, |h| h.dict_delete(id))?;
    reload_dictionary(&app);
    Ok(())
}

#[tauri::command]
fn dict_clear(app: AppHandle) -> Result<(), String> {
    with_history(&app, |h| h.dict_clear())?;
    reload_dictionary(&app);
    Ok(())
}

/// Imports CSV or JSON text (read by the window's file picker): adds new entries, skips duplicates.
#[tauri::command]
fn dict_import(app: AppHandle, text: String, dry: Option<bool>) -> Result<serde_json::Value, String> {
    let entries = dictionary::parse_import(&text)?;
    // dry: what the import would do, for the preview; nothing changes
    let (added, duplicates, problems) = with_history(&app, |h| h.trial(!dry.unwrap_or(false), |h| h.dict_import(&entries)))?;
    reload_dictionary(&app);
    Ok(json!({ "added": added, "duplicates": duplicates, "problems": problems }))
}

/// Writes the dictionary to the Downloads folder as CSV or JSON and returns the file's path.
#[tauri::command]
fn dict_export(app: AppHandle, format: String) -> Result<String, String> {
    let list = with_history(&app, |h| h.dict_list())?;
    let (body, ext) = if format == "json" { (dictionary::to_json(&list), "json") } else { (dictionary::to_csv(&list), "csv") };
    save_export("EsyType dictionary", ext, &body)
}

#[tauri::command]
fn snip_export(app: AppHandle, format: String) -> Result<String, String> {
    let list = with_history(&app, |h| h.snip_list())?;
    let (body, ext) = if format == "json" { (snippets::to_json(&list), "json") } else { (snippets::to_csv(&list), "csv") };
    save_export("EsyType snippets", ext, &body)
}

/// Saves an export in the Downloads folder without overwriting an earlier one; returns its path.
fn save_export(name: &str, ext: &str, body: &str) -> Result<String, String> {
    let path = export_path(name, ext)?;
    std::fs::write(&path, body).map_err(|e| format!("Could not write {}: {e}", path.display()))?;
    Ok(path.to_string_lossy().into_owned())
}

/// A new file name in the Downloads folder (never an existing one).
fn export_path(name: &str, ext: &str) -> Result<std::path::PathBuf, String> {
    #[allow(unused_mut)]
    let mut dir = std::env::var_os("USERPROFILE").map(|p| std::path::PathBuf::from(p).join("Downloads"));
    #[cfg(feature = "e2e")]
    if let Some(d) = std::env::var_os("ESYTYPE_EXPORT_DIR") {
        dir = Some(d.into()); // tests never write into the owner's Downloads folder
    }
    let dir = dir.filter(|d| d.is_dir()).ok_or("The Downloads folder was not found.")?;
    let mut path = dir.join(format!("{name}.{ext}"));
    let mut n = 2;
    while path.exists() {
        path = dir.join(format!("{name} ({n}).{ext}"));
        n += 1;
    }
    Ok(path)
}

fn reload_snippets(app: &AppHandle) {
    if let Ok(list) = with_history(app, |h| h.snip_enabled()) {
        *app.state::<Shared>().snippets.lock().unwrap() = snippets::Matcher::new(&list);
    }
}

#[tauri::command]
fn snip_list(app: AppHandle) -> Result<Vec<serde_json::Value>, String> {
    with_history(&app, |h| with_meta(h.snip_list()?, h.meta("snippets")?, |s| s.id))
}

#[tauri::command]
fn snip_add(app: AppHandle, trigger: String, body: String, mode: String) -> Result<(), String> {
    with_history(&app, |h| h.snip_add(&trigger, &body, &mode))?;
    reload_snippets(&app);
    Ok(())
}

#[tauri::command]
fn snip_update(app: AppHandle, id: i64, trigger: String, body: String, mode: String) -> Result<(), String> {
    with_history(&app, |h| h.snip_update(id, &trigger, &body, &mode))?;
    reload_snippets(&app);
    Ok(())
}

#[tauri::command]
fn snip_delete(app: AppHandle, id: i64) -> Result<(), String> {
    with_history(&app, |h| h.snip_delete(id))?;
    reload_snippets(&app);
    Ok(())
}

#[tauri::command]
fn snip_clear(app: AppHandle) -> Result<(), String> {
    with_history(&app, |h| h.snip_clear())?;
    reload_snippets(&app);
    Ok(())
}

#[tauri::command]
fn snip_import(app: AppHandle, text: String, dry: Option<bool>) -> Result<serde_json::Value, String> {
    let list = snippets::parse_import(&text)?;
    let (added, duplicates, problems) = with_history(&app, |h| h.trial(!dry.unwrap_or(false), |h| h.snip_import(&list)))?;
    reload_snippets(&app);
    Ok(json!({ "added": added, "duplicates": duplicates, "problems": problems }))
}

/// The snippet text with {date}, {time} and {day} filled in now, for the page's preview.
#[tauri::command]
fn snip_preview(body: String) -> String {
    snippets::fill(&body, &snippets::Clock::now())
}

/// A sentence as each style would finish it, for the Style page's examples and try-it box.
#[tauri::command]
fn style_preview(app: AppHandle, text: String) -> serde_json::Value {
    let st = app.state::<Shared>().settings.lock().unwrap().clone();
    let o = st.clean().unwrap_or_default();
    let out: serde_json::Map<String, serde_json::Value> =
        settings::STYLES.iter().map(|n| (n.to_string(), json!(clean::apply_styled(&text, &o, st.style(n).as_ref())))).collect();
    serde_json::Value::Object(out)
}

/// Programs dictated into recently (from History, when it records program names), for adding style rules.
#[tauri::command]
fn recent_apps(app: AppHandle) -> Vec<String> {
    with_history(&app, |h| h.recent_apps()).unwrap_or_default()
}

#[tauri::command]
fn notes_list(app: AppHandle, query: String) -> Result<Vec<notes::Summary>, String> {
    with_history(&app, |h| h.notes(&query))
}

#[tauri::command]
fn note_get(app: AppHandle, id: i64) -> Result<String, String> {
    with_history(&app, |h| h.note(id))
}

#[tauri::command]
fn note_create(app: AppHandle, body: String) -> Result<i64, String> {
    with_history(&app, |h| h.note_create(&body))
}

#[tauri::command]
fn note_save(app: AppHandle, id: i64, body: String) -> Result<(), String> {
    with_history(&app, |h| h.note_save(id, &body))
}

#[tauri::command]
fn note_delete(app: AppHandle, id: i64) -> Result<(), String> {
    with_history(&app, |h| h.note_delete(id))
}

#[tauri::command]
fn notes_clear(app: AppHandle) -> Result<(), String> {
    with_history(&app, |h| h.note_clear())
}

/// Saves a note to Downloads as .txt or .md, named after its first line.
#[tauri::command]
fn note_export(app: AppHandle, id: i64, format: String) -> Result<String, String> {
    let body = with_history(&app, |h| h.note(id))?;
    let safe: String = notes::title(&body).chars().filter(|c| !"\\/:*?\"<>|…".contains(*c)).take(40).collect();
    save_export(&format!("EsyType note - {}", safe.trim()), if format == "md" { "md" } else { "txt" }, &body)
}

/// The page tells EsyType it has saved everything (asked before quitting).
#[tauri::command]
fn flushed(app: AppHandle) {
    if let Some(tx) = app.state::<Shared>().flush.lock().unwrap().take() {
        let _ = tx.send(());
    }
}

/// Asks the page to save open work, waits briefly, then quits.
fn quit_app(app: &AppHandle) {
    let (tx, rx) = std::sync::mpsc::channel();
    *app.state::<Shared>().flush.lock().unwrap() = Some(tx);
    let _ = app.emit_to("main", "flush", ());
    let app = app.clone();
    std::thread::spawn(move || {
        let _ = rx.recv_timeout(Duration::from_millis(1500));
        // A dictation being transcribed gets a moment to finish; if it can't, its recording is kept for the next start.
        let s = app.state::<Shared>();
        let t = Instant::now();
        while s.busy.load(Ordering::SeqCst) && t.elapsed() < Duration::from_secs(10) {
            std::thread::sleep(Duration::from_millis(100));
        }
        if let Some(pcm) = s.in_flight.lock().unwrap_or_else(|e| e.into_inner()).take() {
            // Normally already on disk (.active), back to Try again at the next start; written here only if that failed.
            match if dictation_files("active").is_empty() { keep_dictation(&pcm) } else { Ok(()) } {
                Ok(()) => support::note("EsyType was closed while transcribing a dictation: its recording is kept for Try again."),
                Err(e) => support::note(&format!("EsyType was closed while transcribing a dictation; its recording could not be kept: {e}")),
            }
        }
        insert::wait_until_restored(Duration::from_secs(4)); // a paste that just finished puts the user's clipboard back
        app.exit(0);
    });
}

/// Opens File Explorer with an exported file selected.
#[tauri::command]
fn dismiss_settings_problem(app: AppHandle) {
    *app.state::<Shared>().settings_problem.lock().unwrap() = None;
}

/// Opens one of EsyType's own folders in Explorer.
#[tauri::command]
fn open_folder(which: String) -> Result<(), String> {
    let dir = match which.as_str() {
        "data" => settings::data_dir(),
        "models" => models::dir(),
        _ => return Err("Unknown folder.".into()),
    };
    std::process::Command::new("explorer.exe").arg(dir).spawn().map(|_| ()).map_err(|e| e.to_string())
}

#[tauri::command]
fn show_in_folder(path: String) -> Result<(), String> {
    if !std::path::Path::new(&path).is_file() {
        return Err("The file is no longer there.".into());
    }
    std::process::Command::new("explorer.exe").arg(format!("/select,{path}")).spawn().map(|_| ()).map_err(|e| e.to_string())
}

/// The icons of these programs, for the Dictation page. Off the main thread: it may look through the running programs.
#[tauri::command(async)]
fn app_icons(apps: Vec<String>) -> std::collections::HashMap<String, Vec<u8>> {
    app_icon::find(&apps)
}

#[tauri::command]
fn history_clear(app: AppHandle) -> Result<(), String> {
    with_history(&app, |h| h.clear_all())?;
    app_icon::clear(); // they show which programs were used
    backup::remove_safety(&backup::safety_dir()); // restore safety copies hold History text too
    Ok(())
}

// ---------- settings and data management (Phase 5, Milestone 3) ----------

fn date_stamp(minutes: bool) -> String {
    let c = snippets::Clock::now();
    if minutes { format!("{:04}-{:02}-{:02} {:02}{:02}", c.year, c.month, c.day, c.hour, c.minute) } else { format!("{:04}-{:02}-{:02}", c.year, c.month, c.day) }
}

#[tauri::command]
fn history_export(app: AppHandle, query: String, format: String) -> Result<serde_json::Value, String> {
    let json = format == "json";
    let (body, count) = with_history(&app, |h| h.export(&query, json))?;
    let path = save_export(&format!("EsyType history {}", date_stamp(false)), if json { "json" } else { "csv" }, &body)?;
    Ok(json!({ "path": path, "count": count }))
}

#[tauri::command]
fn settings_export(app: AppHandle) -> Result<String, String> {
    let settings = app.state::<Shared>().settings.lock().unwrap().clone();
    let body = json!({ "esytype_settings": 1, "app_version": env!("CARGO_PKG_VERSION"), "exported": history::iso_utc(history::now_ms()), "settings": settings });
    save_export(&format!("EsyType settings {}", date_stamp(false)), "json", &serde_json::to_string_pretty(&body).unwrap())
}

fn installed_model(id: &str) -> bool {
    models::find(id).is_some_and(models::installed)
}

/// What importing a settings file would change, without changing anything.
#[tauri::command]
fn settings_import_preview(app: AppHandle, text: String) -> Result<serde_json::Value, String> {
    let incoming = settings::parse_export(&text)?;
    let current = app.state::<Shared>().settings.lock().unwrap().clone();
    let (_, changes, skipped) = settings::import(&incoming, &current, installed_model);
    Ok(json!({ "changes": changes, "skipped": skipped }))
}

/// Applies a settings file; returns a note when shortcuts had to be kept as they were.
#[tauri::command]
fn settings_import_apply(app: AppHandle, text: String) -> Result<Option<String>, String> {
    let incoming = settings::parse_export(&text)?;
    let current = app.state::<Shared>().settings.lock().unwrap().clone();
    let (new, _, _) = settings::import(&incoming, &current, installed_model);
    apply_settings(&app, new)
}

/// Saves settings through the usual checks. If a shortcut cannot be registered, everything else is still applied
/// with the shortcuts kept as they were, and the reason is returned as a note.
fn apply_settings(app: &AppHandle, new: Settings) -> Result<Option<String>, String> {
    let old = app.state::<Shared>().settings.lock().unwrap().clone();
    let keys = |s: &Settings| (s.ptt.clone(), s.toggle.clone(), s.undo_shortcut.clone(), s.paste_last_shortcut.clone());
    match save_settings(app.clone(), new.clone()) {
        Ok(()) => Ok(None),
        Err(e) if keys(&new) != keys(&old) => {
            let mut kept = new;
            (kept.ptt, kept.toggle, kept.undo_shortcut, kept.paste_last_shortcut) = keys(&old);
            save_settings(app.clone(), kept)?;
            Ok(Some(format!("Your shortcuts were kept as they were: {e}")))
        }
        Err(e) => Err(e),
    }
}

fn refuse_while_busy(app: &AppHandle) -> Result<(), String> {
    let s = app.state::<Shared>();
    if s.dictation.lock().unwrap().is_some() || s.busy.load(Ordering::SeqCst) || s.downloading.lock().unwrap().is_some() {
        return Err("Wait for the current dictation or download to finish.".into());
    }
    Ok(())
}

#[tauri::command]
fn backup_now(app: AppHandle) -> Result<serde_json::Value, String> {
    let settings = serde_json::to_string(&*app.state::<Shared>().settings.lock().unwrap()).unwrap();
    let path = export_path(&format!("EsyType backup {}", date_stamp(true)), backup::EXT)?;
    let counts = with_history(&app, |h| backup::make(h, &settings, &path))?;
    Ok(json!({ "path": path, "counts": counts }))
}

fn pending_restore() -> std::path::PathBuf {
    settings::data_dir().join(format!("restore-pending.{}", backup::EXT))
}

/// Checks a chosen backup file (sent as raw bytes) and says what it holds; nothing is changed.
#[tauri::command]
fn backup_check(request: tauri::ipc::Request<'_>) -> Result<backup::Info, String> {
    let tauri::ipc::InvokeBody::Raw(bytes) = request.body() else { return Err("No file was received.".into()) };
    let p = pending_restore();
    std::fs::create_dir_all(settings::data_dir()).map_err(|e| e.to_string())?;
    std::fs::write(&p, bytes).map_err(|e| format!("Could not read the backup: {e}"))?;
    backup::read(&p).inspect_err(|_| {
        let _ = std::fs::remove_file(&p);
    })
}

/// Forgets a checked backup the user decided not to restore (it holds their History text).
#[tauri::command]
fn backup_forget() {
    let _ = std::fs::remove_file(pending_restore());
}

#[tauri::command]
fn restore_backup(app: AppHandle) -> Result<Option<String>, String> {
    let p = pending_restore();
    let r = restore_from(&app, &p, true);
    let _ = std::fs::remove_file(&p);
    r
}

/// Puts back the data from before the last restore (the newest safety copy), then removes that copy.
#[tauri::command]
fn undo_restore(app: AppHandle) -> Result<Option<String>, String> {
    let copy = backup::safety_copies(&backup::safety_dir()).into_iter().next().ok_or("There is no restore to undo.")?;
    let r = restore_from(&app, &copy, false)?;
    let _ = std::fs::remove_file(&copy);
    Ok(r)
}

/// Replaces History, Dictionary, Snippets, notes and settings with those in `file`, after checking it. With
/// `safety`, the current data is backed up first; any failure after that puts the current data back.
fn restore_from(app: &AppHandle, file: &std::path::Path, safety: bool) -> Result<Option<String>, String> {
    refuse_while_busy(app)?;
    let info = backup::read(file)?;
    let s = app.state::<Shared>();
    let db = history::db_path();
    let current_json = serde_json::to_string(&*s.settings.lock().unwrap()).unwrap();
    {
        let mut guard = s.history.lock().unwrap();
        let rescue = if safety {
            let dir = backup::safety_dir();
            std::fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
            let copy = backup::safety_path(&dir);
            match guard.as_ref() {
                Some(h) => {
                    backup::make(h, &current_json, &copy).map_err(|e| format!("The safety copy could not be made, so nothing was restored: {e}"))?;
                    backup::prune_safety(&dir);
                    Some(copy)
                }
                None => None, // the database could not be opened: nothing usable to keep
            }
        } else {
            None
        };
        *guard = None; // closes the database
        #[cfg(feature = "e2e")]
        let forced = std::env::var("ESYTYPE_TEST_RESTORE_FAIL").is_ok(); // test builds: prove a failure puts data back
        #[cfg(not(feature = "e2e"))]
        let forced = false;
        let reopened = backup::replace(file, &db).and_then(|_| if forced { Err("test failure".to_string()) } else { history::History::open(&db) });
        match reopened {
            Ok(h) => {
                *guard = Some(h);
                *s.history_error.lock().unwrap() = None;
            }
            Err(e) => {
                let back = rescue.as_ref().map(|c| backup::replace(c, &db));
                *guard = history::History::open(&db).ok();
                return Err(match back {
                    Some(Ok(())) => format!("The restore failed, and your data was put back as it was: {e}"),
                    _ => format!("The restore failed: {e}"),
                });
            }
        }
    }
    reload_dictionary(app);
    reload_snippets(app);
    let incoming = serde_json::from_str::<serde_json::Value>(&info.settings_json).ok().and_then(|v| v.as_object().cloned()).unwrap_or_default();
    let current = s.settings.lock().unwrap().clone();
    let (new, _, _) = settings::import(&incoming, &current, installed_model);
    let note = apply_settings(app, new)?;
    let _ = app.emit("history", ());
    Ok(note)
}

/// Delete all EsyType data: History, Dictionary, Snippets, notes, settings (to defaults), kept damaged-settings
/// copies and restore safety copies; the speech models too when `models`. Only EsyType's own files are touched.
#[tauri::command]
fn delete_all_data(app: AppHandle, models: bool) -> Result<Option<String>, String> {
    refuse_while_busy(&app)?;
    let s = app.state::<Shared>();
    {
        let mut guard = s.history.lock().unwrap();
        match guard.as_ref() {
            Some(h) => h.clear_everything()?,
            None => {
                let db = history::db_path();
                for f in [db.clone(), db.with_extension("db-wal"), db.with_extension("db-shm")] {
                    let _ = std::fs::remove_file(f);
                }
                if let Ok(h) = history::History::open(&db) {
                    *guard = Some(h);
                    *s.history_error.lock().unwrap() = None;
                }
            }
        }
    }
    app_icon::clear();
    for p in ["f32", "active", "part"].iter().flat_map(|x| dictation_files(x)) {
        let _ = std::fs::remove_file(p);
    }
    let _ = std::fs::remove_dir(kept_dir());
    // meeting audio kept for a retry (0.14), except an open session's
    let open = s.session.lock().unwrap().as_ref().map(|x| x.id.to_string());
    for e in std::fs::read_dir(meeting_audio_dir()).into_iter().flatten().flatten() {
        if e.file_name().to_str().is_some_and(|n| n.parse::<i64>().is_ok() && Some(n) != open.as_deref()) {
            let _ = std::fs::remove_dir_all(e.path());
        }
    }
    backup::remove_safety(&backup::safety_dir());
    let _ = std::fs::remove_file(pending_restore());
    for e in std::fs::read_dir(settings::data_dir()).into_iter().flatten().flatten() {
        if e.file_name().to_string_lossy().starts_with("settings.damaged-") {
            let _ = std::fs::remove_file(e.path());
        }
    }
    let mut new = Settings::default();
    if models {
        for m in &models::MODELS {
            let p = models::path(m);
            let _ = std::fs::remove_file(p.with_file_name(format!("{}.partial", m.file)));
            if p.exists() {
                std::fs::remove_file(&p).map_err(|e| format!("Could not delete {}: {e}", p.display()))?;
            }
        }
        *s.loaded.lock().unwrap() = None;
        s.settings.lock().unwrap().models_dir = None; // save_settings keeps the folder it finds
        models::set_dir(None);
        new.setup_done = Some(false); // the first-run wizard opens
    } else {
        new.setup_done = Some(true);
    }
    reload_dictionary(&app);
    reload_snippets(&app);
    *s.settings_problem.lock().unwrap() = None;
    let note = apply_settings(&app, new)?;
    let _ = app.emit("history", ());
    Ok(note)
}

/// Bytes used by EsyType's own files in its data folder (not the models), and by the downloaded models.
fn data_sizes() -> (u64, u64) {
    let size = |dir: &std::path::Path| std::fs::read_dir(dir).into_iter().flatten().flatten().filter_map(|e| e.metadata().ok()).filter(|m| m.is_file()).map(|m| m.len()).sum::<u64>();
    let data = size(&settings::data_dir()) + size(&backup::safety_dir());
    let models = models::MODELS.iter().filter(|m| models::installed(m)).map(|m| m.bytes).sum();
    (data, models)
}

#[tauri::command]
fn copy_text(text: String) -> Result<(), String> {
    insert::set_clipboard(&text, false)
}

#[tauri::command]
fn cancel_download(app: AppHandle) {
    app.state::<Shared>().cancel_download.store(true, Ordering::SeqCst);
}

/// Deletes a downloaded model that is not in use (Settings > Models). It can be downloaded again.
#[tauri::command]
fn delete_model(app: AppHandle, id: String) -> Result<(), String> {
    let s = app.state::<Shared>();
    let m = models::find(&id).ok_or("Unknown model.")?;
    if s.settings.lock().unwrap().model == id || s.loaded.lock().unwrap().as_deref() == Some(m.id) {
        return Err(format!("{} is in use. Switch to another model first.", m.name));
    }
    if s.downloading.lock().unwrap().as_deref() == Some(m.id) {
        return Err(format!("{} is downloading.", m.name));
    }
    let p = models::path(m);
    let _ = std::fs::remove_file(p.with_file_name(format!("{}.partial", m.file)));
    std::fs::remove_file(&p).map_err(|e| format!("Could not delete {}: {e}", m.name))
}

#[tauri::command]
fn pill_cancel(app: AppHandle) {
    let s = app.state::<Shared>();
    if s.dictation.lock().unwrap().is_none() && !s.busy.load(Ordering::SeqCst) {
        pill(&app, "hidden", ""); // closes a warning
    } else {
        cancel(&app);
    }
}

/// The pill's Copy button after an unconfirmed insertion: puts the last dictation on the clipboard.
#[tauri::command]
fn pill_copy(app: AppHandle) -> Result<(), String> {
    let s = app.state::<Shared>();
    let text = s.last.lock().unwrap()["text"].as_str().unwrap_or_default().to_string();
    insert::set_clipboard(&text, false)?;
    pill(&app, "copied", "");
    hide_pill_after(&app, 2500);
    Ok(())
}

/// The pill's Original button after Clean mode changed a dictation: copies the engine's original text.
#[tauri::command]
fn pill_original(app: AppHandle) -> Result<(), String> {
    let s = app.state::<Shared>();
    let text = s.last.lock().unwrap()["original"].as_str().unwrap_or_default().to_string();
    if text.is_empty() {
        return Ok(());
    }
    insert::set_clipboard(&text, false)?;
    pill(&app, "copied", "");
    hide_pill_after(&app, 2500);
    Ok(())
}

#[tauri::command]
fn pill_stop(app: AppHandle) {
    stop(&app);
}

/// Windows 11 slows down a background program that has been idle a while (power throttling), and EsyType is always in
/// the background: a shortcut then took seconds to open the microphone. Opting out keeps the start instant; EsyType
/// mostly sleeps between dictations, so this costs next to no battery.
fn no_power_throttling() {
    use windows::Win32::System::Threading::*;
    let off = PROCESS_POWER_THROTTLING_STATE {
        Version: PROCESS_POWER_THROTTLING_CURRENT_VERSION,
        ControlMask: PROCESS_POWER_THROTTLING_EXECUTION_SPEED | PROCESS_POWER_THROTTLING_IGNORE_TIMER_RESOLUTION,
        StateMask: 0, // controlled and off
    };
    let _ok = unsafe {
        SetProcessInformation(GetCurrentProcess(), ProcessPowerThrottling, &off as *const _ as *const core::ffi::c_void, std::mem::size_of_val(&off) as u32)
    };
    trace!("power throttling off: {}", _ok.is_ok());
}

fn main() {
    no_power_throttling();
    // A crash leaves a line in the problem log (the default message still goes to the console).
    let default_hook = std::panic::take_hook();
    std::panic::set_hook(Box::new(move |info| {
        support::note_crash(&format!("EsyType stopped unexpectedly: {info}"));
        default_hook(info);
    }));
    let (mut settings, settings_problem) = settings::load();
    if settings.sound_start || settings.sound_stop {
        sound::warm();
    }
    models::set_dir(settings.models_dir.as_ref().map(Into::into));
    // Decided in memory only (the file is written at the next save, as before): starting never rewrites settings.json.
    // A settings file that exists but cannot be read also means someone has used EsyType: they get the recovery banner,
    // not the wizard.
    settings::settle_setup(&mut settings, models::MODELS.iter().any(models::installed) || settings_problem.is_some());
    // A PC that is not set up opens the window even from the startup entry: a new user would otherwise see nothing.
    let start_hidden = std::env::args().any(|a| a == "--minimized") && settings.setup_done != Some(false);
    // A database that cannot be opened turns history off for this run; dictation is unaffected.
    let (history, history_error) = match history::History::open(&history::db_path()) {
        Ok(h) => {
            let _ = h.purge(settings.history_retention_days);
            recover_meetings(&h); // before any window can ask for the meeting list
            let _ = h.meetings_purge(settings.meet_retention_days);
            (Some(h), None)
        }
        Err(e) => {
            eprintln!("history: {e}");
            (None, Some(e))
        }
    };
    let autostart = settings.start_with_windows;
    let parse = |s: &str, fallback: &str| s.parse::<Shortcut>().unwrap_or_else(|_| fallback.parse().unwrap());
    let keys = (parse(&settings.ptt, "Ctrl+Space"), parse(&settings.toggle, "Ctrl+Shift+Space"));
    let model = settings.model.clone();
    let (undo_key, paste_key) = (settings.undo_shortcut.clone(), settings.paste_last_shortcut.clone());
    let builtin_vocabulary = settings.builtin_vocabulary;
    #[allow(unused_mut)]
    let mut context = tauri::generate_context!();
    // Test builds get their own identity, so the single-instance check never hands off to an installed EsyType.
    #[cfg(feature = "e2e")]
    context.config_mut().identifier.push_str(".e2e");
    tauri::Builder::default()
        // Must be first: a second launch focuses the running EsyType instead of starting another one.
        .plugin(tauri_plugin_single_instance::init(|app, _args, _cwd| show_main(app)))
        .plugin(tauri_plugin_autostart::init(tauri_plugin_autostart::MacosLauncher::LaunchAgent, Some(vec!["--minimized"])))
        .plugin(tauri_plugin_global_shortcut::Builder::new().with_handler(|app, sc, ev| on_shortcut(app, sc, ev.state)).build())
        .manage(Shared {
            settings: Mutex::new(settings),
            keys: Mutex::new(keys),
            engine: stt::Engine::spawn(vad_model()),
            loaded: Mutex::new(None),
            dictation: Mutex::new(None),
            busy: AtomicBool::new(false),
            in_flight: Mutex::new(None),
            downloading: Mutex::new(None),
            cancel_download: Arc::new(AtomicBool::new(false)),
            last: Mutex::new(serde_json::Value::Null),
            last_insert: Mutex::new(None),
            dict: Mutex::new(dictionary_matcher(history.as_ref().and_then(|h| h.dict_enabled().ok()).unwrap_or_default(), builtin_vocabulary)),
            snippets: Mutex::new(snippets::Matcher::new(&history.as_ref().and_then(|h| h.snip_enabled().ok()).unwrap_or_default())),
            history: Mutex::new(history),
            history_error: Mutex::new(history_error),
            tray_clean: Mutex::new(None),
            flush: Mutex::new(None),
            last_undo: Mutex::new(None),
            extra_keys: Mutex::new((None, None)),
            settings_problem: Mutex::new(settings_problem),
            pause_gen: AtomicU64::new(0),
            mic_testing: AtomicBool::new(false),
            tray_recording: AtomicBool::new(false),
            pill_gen: AtomicU64::new(0),
            meet: Mutex::new(MeetPrompt::default()),
            tray_meet: Mutex::new(None),
            session: Mutex::new(None),
            meeting_live: AtomicBool::new(false),
            update: Mutex::new(None),
            tray_menu: Mutex::new(None),
        })
        .setup(move |app| {
            recover_dictations(app.handle()); // first: before a new dictation can put its own recording there
            let theme =app.state::<Shared>().settings.lock().unwrap().theme.clone();
            apply_theme(app.handle(), &theme);
            let key = app.state::<Shared>().settings.lock().unwrap().ptt_key.clone();
            apply_ptt_key(app.handle(), &key);
            create_pill(app.handle())?;
            create_prompt(app.handle())?;
            create_tray(app.handle())?;
            watch_meetings(app.handle());
            finish_leftovers(app.handle());
            watch_updates(app.handle());
            // Test builds only: a crash a few seconds after start, to check it is written to the problem log.
            #[cfg(feature = "e2e")]
            if std::env::var_os("ESYTYPE_TEST_PANIC").is_some() {
                std::thread::spawn(|| {
                    std::thread::sleep(Duration::from_secs(3));
                    panic!("test crash (ESYTYPE_TEST_PANIC)");
                });
            }
            // Test builds only: a meeting session from the start (with ESYTYPE_TEST_MEET_SYSTEM_FILE: a known talk), for
            // timing dictation while a meeting is transcribed.
            #[cfg(feature = "e2e")]
            if std::env::var_os("ESYTYPE_TEST_MEET_AUTOSTART").is_some() {
                let a = app.handle().clone();
                std::thread::spawn(move || {
                    std::thread::sleep(Duration::from_secs(2));
                    if let Err(e) = meet_start(&a, None) {
                        eprintln!("meeting autostart: {e}");
                    }
                });
            }
            // Test builds only: one dictation without the keyboard (ESYTYPE_TEST_DICTATE=<seconds>, started 4 s after
            // start-up) and Quit from the tray menu (ESYTYPE_TEST_QUIT_AFTER_SECS), for the recovery tests: those make the
            // dictation fail, so nothing is typed into whatever window is in front.
            #[cfg(feature = "e2e")]
            {
                if let Some(secs) = std::env::var("ESYTYPE_TEST_DICTATE").ok().and_then(|v| v.parse::<u64>().ok()) {
                    let a = app.handle().clone();
                    std::thread::spawn(move || {
                        std::thread::sleep(Duration::from_secs(4));
                        start(&a, Mode::Toggle, Instant::now());
                        std::thread::sleep(Duration::from_secs(secs));
                        stop(&a); // does nothing if the recording already ended (a lost microphone)
                    });
                }
                if let Some(secs) = std::env::var("ESYTYPE_TEST_QUIT_AFTER_SECS").ok().and_then(|v| v.parse::<u64>().ok()) {
                    let a = app.handle().clone();
                    std::thread::spawn(move || {
                        std::thread::sleep(Duration::from_secs(secs));
                        quit_app(&a);
                    });
                }
            }
            // Test builds only: page zoom, to check layouts at large text sizes without changing Windows' display setting.
            #[cfg(feature = "e2e")]
            if let (Some(w), Some(z)) = (app.get_webview_window("main"), std::env::var("ESYTYPE_TEST_ZOOM").ok().and_then(|z| z.parse::<f64>().ok())) {
                let _ = w.set_zoom(z);
            }
            if let Err(e) = apply_autostart(app.handle(), autostart) {
                eprintln!("{e}");
            }
            if !start_hidden {
                show_main(app.handle());
            }
            let gs = app.global_shortcut();
            for k in [keys.0, keys.1] {
                if let Err(e) = gs.register(k) {
                    eprintln!("shortcut {k:?} could not be registered: {e}");
                }
            }
            if let Err(e) = register_extra_keys(app.handle(), &undo_key, &paste_key) {
                eprintln!("{e}");
            }
            load_model(app.handle(), model.clone());
            Ok(())
        })
        .on_window_event(|w, e| {
            // Closing the window keeps EsyType running in the tray, so shortcuts keep working.
            if let tauri::WindowEvent::CloseRequested { api, .. } = e {
                if w.label() == "main" {
                    api.prevent_close();
                    let _ = w.hide();
                }
            }
        })
        .invoke_handler(tauri::generate_handler![get_status, save_settings, set_models_dir, download_model, cancel_download, delete_model, history_list, history_edit, history_delete, history_clear, app_icons, vocabulary_names, transparency_effects, microphone_allowed, open_mic_privacy, usage_summary, insights_data, ui_state, ui_remember, dict_meta, snip_meta, open_website, pill_shape, test_pill, preview_sound, prompt_shape, meet_answer, meet_apps, meet_session_start, meet_pause, meet_resume, meet_stop, glass_opacity, meet_levels, meet_finish, update_state, update_check, update_open, problem_report, contact_send, meet_state, meet_list, meet_lines, meet_failed, meet_retry, dictation_kept, dictation_retry, meet_copy, meet_export, meet_delete,
            dict_list, dict_add, dict_update, dict_delete, dict_clear, dict_import, dict_export, snip_list, snip_add, snip_update, snip_delete, snip_clear, snip_import, snip_export, snip_preview, style_preview, recent_apps, notes_list, note_get, note_create, note_save, note_delete, notes_clear, note_export, flushed, show_in_folder, dismiss_settings_problem, open_folder, check_shortcut, pause_shortcuts, mic_test, hide_window, history_export, settings_export, settings_import_preview, settings_import_apply, backup_now, backup_check, backup_forget, restore_backup, undo_restore, delete_all_data, copy_text, pill_cancel, pill_copy, pill_original, pill_undo, pill_use_original, pill_stop])
        .run(context)
        .expect("EsyType failed to start");
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn held_shortcut_counts_once() {
        let mut held = Vec::new();
        assert!(first_event(&mut held, 7, true), "the press");
        assert!(!first_event(&mut held, 7, true), "key repeat while held");
        assert!(first_event(&mut held, 9, true), "another shortcut is separate");
        assert!(first_event(&mut held, 7, false), "the release");
        assert!(!first_event(&mut held, 7, false), "a second release");
        assert!(first_event(&mut held, 7, true), "pressed again: counts");
    }

    #[test]
    fn tray_dot_while_dictating() {
        for s in ["listening", "recording", "processing", "inserting"] {
            assert!(tray_recording(s), "{s}");
        }
        for s in ["hidden", "done", "cleaned", "copied", "error", "unsure", "undone"] {
            assert!(!tray_recording(s), "{s}");
        }
    }

    #[test]
    fn shortcut_keys_for_the_hold_watch() {
        let vks = |s: &str| shortcut_vks(&s.parse::<Shortcut>().unwrap());
        assert_eq!(vks("Ctrl+Space"), vec![0x11, 0x20]);
        assert_eq!(vks("Ctrl+F8"), vec![0x11, 0x77]);
        assert_eq!(vks("Alt+Shift+Z"), vec![0x10, 0x12, 0x5A]);
        assert_eq!(vks("Ctrl+Alt+D"), vec![0x11, 0x12, 0x44]);
        assert_eq!(vks("Ctrl+Shift+5"), vec![0x11, 0x10, 0x35]);
        assert_eq!(vks("F9"), vec![0x78]);
    }

    /// Kept meeting pieces and dictations (0.14) round-trip through their files, and Stop's clean-up keeps them. Writes
    /// to the data folder, so it runs only when LOCALAPPDATA points into the temp folder (as in the audit runs).
    #[test]
    fn kept_audio_files() {
        if !settings::data_dir().starts_with(std::env::temp_dir()) {
            eprintln!("kept_audio_files skipped: set LOCALAPPDATA to a folder in %TEMP% to run it");
            return;
        }
        let id = 987_654_321;
        let dir = meeting_audio_dir().join(id.to_string());
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(dir.join("part-0")).unwrap();
        std::fs::write(dir.join("part-0").join("mic-00000.f32"), [0u8; 8]).unwrap();
        keep_failed(id, 1, 754_250, [true, false, true], &vec![0.25; 1600]).unwrap();
        keep_failed(id, 0, 30_000, [false, true, false], &vec![0.5; 3200]).unwrap();
        let f = failed_pieces(id);
        assert_eq!(f.iter().map(|f| (f.side, f.start_ms, f.len_ms, f.flags)).collect::<Vec<_>>(), [(0, 30_000, 200, [false, true, false]), (1, 754_250, 100, [true, false, true])]);
        let back: Vec<f32> = std::fs::read(&f[1].path).unwrap().chunks_exact(4).map(|c| f32::from_le_bytes([c[0], c[1], c[2], c[3]])).collect();
        assert_eq!(back, vec![0.25; 1600]);
        remove_parts(&dir);
        assert!(!dir.join("part-0").exists() && failed_pieces(id).len() == 2, "Stop deletes the parts, never the failed pieces");
        std::fs::remove_dir_all(&dir).unwrap();

        let before = kept_dictations().len();
        keep_dictation(&[0.1, -0.2]).unwrap();
        let k = kept_dictations();
        assert_eq!(k.len(), before + 1);
        assert_eq!(std::fs::read(k.last().unwrap()).unwrap().len(), 8);
        assert!(dictation_kept().last().is_some_and(|v| v["seconds"].as_f64() == Some(2.0 / 16000.0)));
        std::fs::remove_file(k.last().unwrap()).unwrap();

        // 0.14 crash recovery: a dictation in progress is on disk as .active, not offered for Try again while it runs
        let a = begin_dictation(&[0.5; 4], None).unwrap();
        assert_eq!(a.extension().unwrap(), "active");
        assert_eq!(kept_dictations().len(), before, "in progress: not in the Try again notice");
        keep_recording(Some(&a), None, Some(&[0.5; 4])).unwrap();
        let k = kept_dictations();
        assert_eq!(k.len(), before + 1, "failed: back to Try again, once (not written a second time)");
        assert!(!a.exists());
        // Try again renames it while it runs; done, it goes
        std::thread::sleep(Duration::from_millis(20));
        let r = begin_dictation(&[], Some(k.last().unwrap())).unwrap();
        assert!(r.exists() && !k.last().unwrap().exists() && kept_dictations().len() == before);
        assert!(std::fs::metadata(&r).unwrap().modified().unwrap() > std::time::SystemTime::now() - Duration::from_secs(5), "dated when the attempt began");
        assert_eq!(std::fs::read(&r).unwrap().len(), 16, "the kept recording, untouched");
        end_recording(Some(&r), k.last().map(|p| p.as_path()));
        assert!(!r.exists() && kept_dictations().len() == before && dictation_files("active").is_empty());
        // not written to disk (folder unusable): kept from memory, as before 0.14; a retry not renamed stays as it is
        keep_recording(None, None, Some(&[0.25; 2])).unwrap();
        let k = kept_dictations();
        assert_eq!(k.len(), before + 1);
        keep_recording(None, k.last().map(|p| p.as_path()), Some(&[0.25; 2])).unwrap();
        assert_eq!(kept_dictations().len(), before + 1, "no second copy");
        std::fs::remove_file(k.last().unwrap()).unwrap();
    }
}
