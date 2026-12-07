//! Help & contact (owner, 7 Dec 2026): a short local log of EsyType's own problems, the problem report built from it,
//! and the contact form's message to EsyAI.
//!
//! The log holds only EsyType's messages (such as "No speech heard." or a model that failed to load), never what
//! anyone said or typed. The report adds the version, Windows, the processor, memory and the main settings; no paths,
//! device names, dictations, meetings or notes. Nothing is sent unless the user presses Send in the contact form.

use std::io::Write;
use std::sync::Mutex;

/// The EsyAI website's contact endpoint (the one its own Contact page posts to); it delivers to info@esyai.co.uk.
pub const CONTACT_URL: &str = "https://esyai.co.uk/api/contact";
const KEEP: usize = 50;
static LOG: Mutex<()> = Mutex::new(());

fn log_path() -> std::path::PathBuf {
    crate::settings::data_dir().join("problems.log")
}

/// Adds a line to the problem log (local time, one line, at most 300 characters); keeps the last KEEP lines. Error
/// texts can name a folder or an audio device (a meeting that could not start names it): both are taken out, because
/// the log goes into the problem report.
pub fn note(msg: &str) {
    let msg = msg.to_string();
    std::thread::spawn(move || {
        // listing the devices takes a moment: never on the caller's thread (the pill calls this)
        use cpal::traits::HostTrait;
        let devices: Vec<String> = cpal::default_host().devices().map(|ds| ds.map(|d| crate::audio::device_name(&d)).collect()).unwrap_or_default();
        write(&private(&msg, &devices));
    });
}

/// A crash: as `note`, without asking Windows for the audio devices from inside a panic.
pub fn note_crash(msg: &str) {
    write(&private(msg, &[]));
}

/// `msg` without the user's folders (as "<folder>") or these device names (as "<device>").
fn private(msg: &str, devices: &[String]) -> String {
    let mut known: Vec<(String, &str)> = devices.iter().filter(|d| d.len() >= 3).map(|d| (d.clone(), "<device>")).collect();
    let folders = [Some(crate::settings::data_dir()), Some(crate::models::dir()), std::env::var_os("LOCALAPPDATA").map(Into::into),
        std::env::var_os("USERPROFILE").map(Into::into), std::env::current_exe().ok().and_then(|e| e.parent().map(Into::into))];
    for f in folders.into_iter().flatten() {
        let f: std::path::PathBuf = f;
        let f = f.to_string_lossy().trim_end_matches(['\\', '/']).to_string();
        if f.len() >= 3 {
            known.push((f.replace('\\', "/"), "<folder>"));
            known.push((f, "<folder>"));
        }
    }
    known.sort_by_key(|k| std::cmp::Reverse(k.0.len())); // the deepest folder first
    let mut m = msg.to_string();
    for (k, with) in &known {
        m = replace_ignoring_case(&m, k, with);
    }
    m
}

fn replace_ignoring_case(s: &str, what: &str, with: &str) -> String {
    let (low, w) = (s.to_lowercase(), what.to_lowercase());
    if low.len() != s.len() {
        return s.replace(what, with); // lower-casing changed the length: only the exact form
    }
    let (mut out, mut at) = (String::new(), 0);
    while let Some(i) = low[at..].find(&w).map(|i| i + at) {
        out.push_str(&s[at..i]);
        out.push_str(with);
        at = i + w.len();
    }
    out + &s[at..]
}

fn write(msg: &str) {
    let _g = LOG.lock();
    let line: String = msg.chars().map(|c| if c.is_control() { ' ' } else { c }).take(300).collect();
    let path = log_path();
    let mut lines: Vec<String> = std::fs::read_to_string(&path).unwrap_or_default().lines().map(str::to_string).collect();
    lines.push(format!("{}  {line}", chrono_now()));
    let from = lines.len().saturating_sub(KEEP);
    if let Ok(mut f) = std::fs::File::create(&path) {
        let _ = f.write_all((lines[from..].join("\n") + "\n").as_bytes());
    }
}

/// "2026-12-07 10:22" in local time, without a date crate.
fn chrono_now() -> String {
    use windows::Win32::System::SystemInformation::GetLocalTime;
    let t = unsafe { GetLocalTime() };
    format!("{:04}-{:02}-{:02} {:02}:{:02}", t.wYear, t.wMonth, t.wDay, t.wHour, t.wMinute)
}

/// The recent problems, oldest first.
pub fn recent() -> Vec<String> {
    let _g = LOG.lock();
    std::fs::read_to_string(log_path()).unwrap_or_default().lines().map(str::to_string).collect()
}

/// The problem report: what EsyAI needs to help, and nothing personal.
pub fn report(s: &crate::settings::Settings, hw: &crate::hardware::Hardware, loaded: Option<&str>, threads: i32) -> String {
    let windows = sysinfo::System::long_os_version().unwrap_or_else(|_| "Windows".into());
    let build = sysinfo::System::kernel_version().unwrap_or_default();
    let on = |b: bool| if b { "on" } else { "off" };
    let mut r = format!(
        "EsyType problem report\n\
         EsyType {}\n\
         {windows} (build {build})\n\
         Processor: {} · {} threads{} · AVX2 {}\n\
         Memory: {} GB, {} GB free\n\
         Speech model: {} ({}) · {threads} threads · language {}{}\n\
         Text: {} · Dictionary hint {} · Built-in names {}\n\
         Shortcuts: hold {} · start/stop {}{}\n\
         Microphone: {}\n\
         History {} · Meetings: offer to start {} · ask when finished {} · Update check {}\n\
         Theme {} · Start with Windows {}\n\n\
         Recent problems:\n",
        env!("CARGO_PKG_VERSION"),
        hw.cpu, hw.logical, hw.physical.map(|p| format!(", {p} cores")).unwrap_or_default(), if hw.avx2 { "yes" } else { "no" },
        (hw.total_ram_mb + 512) / 1024, (hw.available_ram_mb + 512) / 1024,
        s.model, loaded.map_or("not loaded", |l| if l == s.model { "loaded" } else { "another is loaded" }), s.language, if s.translate { " · translate" } else { "" },
        s.text_mode, on(s.dictionary_hint), on(s.builtin_vocabulary),
        s.ptt, s.toggle, if s.ptt_key.is_empty() { String::new() } else { format!(" · one key {}", s.ptt_key) },
        if s.mic.is_some() { "chosen in Settings" } else { "Windows default" }, // never the device's name
        on(s.history_enabled), on(s.meet_detect), on(s.meet_finish_ask), on(s.update_check),
        s.theme, on(s.start_with_windows),
    );
    let lines = recent();
    if lines.is_empty() {
        r.push_str("none\n");
    }
    for l in lines.iter().rev().take(20).rev() {
        r.push_str(l);
        r.push('\n');
    }
    r
}

/// The topics of the contact form, as (key, what the email's subject line says).
pub const TOPICS: [(&str, &str); 3] = [("problem", "Report a problem"), ("question", "Question"), ("idea", "Suggestion")];

/// Checks the form and builds the website's message: the same fields as its own Contact page.
pub fn message(name: &str, email: &str, topic: &str, text: &str, report: Option<&str>) -> Result<serde_json::Value, String> {
    let (name, email, text) = (name.trim(), email.trim(), text.trim());
    if name.is_empty() || name.chars().count() > 100 {
        return Err("Please enter your name.".into());
    }
    let at = email.find('@');
    if email.len() > 200 || email.contains(char::is_whitespace) || !at.is_some_and(|i| i > 0 && email[i + 1..].contains('.') && !email.ends_with('.')) {
        return Err("Please enter an email address EsyAI can reply to.".into());
    }
    if text.is_empty() {
        return Err("Please write a message.".into());
    }
    if text.chars().count() > 5000 {
        return Err("The message is too long (at most 5,000 characters).".into());
    }
    let subject = TOPICS.iter().find(|t| t.0 == topic).ok_or("Unknown topic.")?.1;
    let (first, last) = name.split_once(' ').map_or((name, "-"), |(f, l)| (f, l.trim()));
    let mut body = format!("[EsyType {} · {subject}]\n\n{text}", env!("CARGO_PKG_VERSION"));
    if let Some(r) = report {
        body.push_str("\n\n----------\n");
        body.push_str(r);
    }
    Ok(serde_json::json!({ "firstName": first, "lastName": last, "email": email, "service": "other", "message": body }))
}

/// Sends the message to the website; the error is what the form shows.
pub fn send(url: &str, msg: &serde_json::Value) -> Result<(), String> {
    let client = reqwest::blocking::Client::builder().timeout(std::time::Duration::from_secs(20)).build().map_err(|e| e.to_string())?;
    let r = client.post(url).header("Content-Type", "application/json").body(msg.to_string()).send().map_err(|_| "Couldn't send: no connection. Your message is still here; try again later.".to_string())?;
    if r.status().is_success() {
        return Ok(());
    }
    let code = r.status().as_u16();
    let why = r.text().ok().and_then(|t| serde_json::from_str::<serde_json::Value>(&t).ok()).and_then(|v| v["message"].as_str().map(|s| s.chars().take(200).collect::<String>()));
    Err(match why {
        Some(w) => format!("Couldn't send: {w}"),
        None => format!("Couldn't send (the website answered {code}). Your message is still here; try again later."),
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn problem_log_is_private() {
        let home = std::env::var("USERPROFILE").unwrap();
        let m = private(&format!("Microphone (USB Headset): open stream: failed at {home}\\Music\\x.bin and {}/y", home.to_uppercase().replace('\\', "/")), &["Microphone (USB Headset)".into(), "ab".into()]);
        assert_eq!(m, "<device>: open stream: failed at <folder>\\Music\\x.bin and <folder>/y");
        assert_eq!(private("No speech heard.", &[]), "No speech heard.");
    }

    #[test]
    fn contact_message() {
        let m = message(" Ada Lovelace ", "ada@example.com", "problem", " It stopped. ", Some("EsyType problem report\n")).unwrap();
        assert_eq!((m["firstName"].as_str(), m["lastName"].as_str(), m["service"].as_str()), (Some("Ada"), Some("Lovelace"), Some("other")));
        let body = m["message"].as_str().unwrap();
        assert!(body.starts_with("[EsyType ") && body.contains("Report a problem]\n\nIt stopped.") && body.ends_with("EsyType problem report\n"), "{body}");
        assert_eq!(message("Ada", "ada@example.com", "idea", "Hi", None).unwrap()["lastName"], "-");
        for (n, e, t, x) in [("", "a@b.co", "idea", "x"), ("Ada", "ada", "idea", "x"), ("Ada", "@b.co", "idea", "x"), ("Ada", "a@b", "idea", "x"),
            ("Ada", "a b@c.co", "idea", "x"), ("Ada", "a@b.co", "idea", "  "), ("Ada", "a@b.co", "other", "x")] {
            assert!(message(n, e, t, x, None).is_err(), "{n:?} {e:?} {t:?} {x:?}");
        }
        assert!(message("Ada", "a@b.co", "idea", &"x".repeat(5001), None).is_err());
    }
}
