//! EsyMeet transcripts as text (phase 10): what Copy, Copy for AI and Export produce. One function, so copying and
//! exporting always agree.

use crate::history::{iso_utc, Meeting, MeetingLine};
use serde_json::json;

/// The two sides' names as the user set them (Settings > Meetings), for "you" and "others".
pub struct Names<'a> {
    pub you: &'a str,
    pub others: &'a str,
}

impl Names<'_> {
    fn of(&self, source: &str) -> &str {
        if source == "you" { self.you } else { self.others }
    }
}

/// minutes:seconds into the meeting (h:mm:ss past an hour), as on the page.
pub fn clock(ms: i64) -> String {
    let t = ms.max(0) / 1000;
    let (h, m, s) = (t / 3600, t % 3600 / 60, t % 60);
    if h > 0 { format!("{h}:{m:02}:{s:02}") } else { format!("{m}:{s:02}") }
}

fn length(ms: i64) -> String {
    let m = (ms as f64 / 60_000.0).round() as i64;
    if ms < 60_000 { format!("{} s", (ms / 1000).max(1)) } else if m < 60 { format!("{m} min") } else { format!("{} h {} min", m / 60, m % 60) }
}

/// The transcript in `format`: "txt", "md" (Markdown), "json", or "ai" (plain text with a short note for an AI
/// assistant on who is who). `when`: the start, in the user's local time, as people read it.
pub fn render(m: &Meeting, lines: &[MeetingLine], names: &Names, when: &str, format: &str) -> String {
    let head = format!("{when} · {}", length(m.duration_ms));
    match format {
        "json" => {
            let lines: Vec<_> = lines.iter().map(|l| json!({ "speaker": l.source, "name": names.of(&l.source), "start_ms": l.start_ms, "end_ms": l.end_ms, "text": l.text })).collect();
            let body = json!({
                "esymeet_transcript": 1, "title": m.title, "app": m.app, "started_at": iso_utc(m.started_at),
                "ended_at": m.ended_at.map(iso_utc), "duration_ms": m.duration_ms, "status": m.status,
                "names": { "you": names.you, "others": names.others }, "lines": lines,
            });
            serde_json::to_string_pretty(&body).unwrap()
        }
        "md" => {
            let mut s = format!("# {}\n\n*{head}*\n\n", m.title);
            for l in lines {
                s += &format!("**{}** ({}): {}\n\n", names.of(&l.source), clock(l.start_ms), l.text);
            }
            s
        }
        _ => {
            let mut s = if format == "ai" {
                format!(
                    "Meeting transcript: {}, {head}. \"{}\" is me (my microphone); \"{}\" is everyone else on the call, not told apart. \
                     Times are minutes:seconds from the start. It was transcribed automatically, so it may contain mistakes.\n\n",
                    m.title, names.you, names.others
                )
            } else {
                format!("{}\n{head}\n\n", m.title)
            };
            for l in lines {
                s += &format!("[{}] {}: {}\n", clock(l.start_ms), names.of(&l.source), l.text);
            }
            s
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_format_has_every_line_with_its_name_and_time() {
        let m = Meeting { id: 1, title: "Zoom meeting".into(), app: Some("Zoom".into()), started_at: 0, ended_at: Some(754_000), duration_ms: 754_000, status: "done".into() };
        let line = |source: &str, start_ms, text: &str| MeetingLine { source: source.into(), start_ms, end_ms: start_ms + 3_000, text: text.into() };
        let lines = [line("you", 5_000, "Hello everyone."), line("others", 3_725_000, "Thanks, see you.")];
        let names = Names { you: "Sam", others: "Team" };
        let txt = render(&m, &lines, &names, "Tue 1 Dec 14:05", "txt");
        assert_eq!(txt, "Zoom meeting\nTue 1 Dec 14:05 · 13 min\n\n[0:05] Sam: Hello everyone.\n[1:02:05] Team: Thanks, see you.\n");
        let md = render(&m, &lines, &names, "Tue 1 Dec 14:05", "md");
        assert!(md.starts_with("# Zoom meeting\n\n*Tue 1 Dec 14:05 · 13 min*\n\n**Sam** (0:05): Hello everyone.\n\n"), "{md}");
        let ai = render(&m, &lines, &names, "Tue 1 Dec 14:05", "ai");
        assert!(ai.contains("\"Sam\" is me") && ai.contains("\"Team\" is everyone else") && ai.ends_with("[1:02:05] Team: Thanks, see you.\n"), "{ai}");
        // JSON round-trip: every line back with its speaker, times and text
        let v: serde_json::Value = serde_json::from_str(&render(&m, &lines, &names, "", "json")).unwrap();
        let back: Vec<_> = v["lines"].as_array().unwrap().iter()
            .map(|l| MeetingLine { source: l["speaker"].as_str().unwrap().into(), start_ms: l["start_ms"].as_i64().unwrap(), end_ms: l["end_ms"].as_i64().unwrap(), text: l["text"].as_str().unwrap().into() })
            .collect();
        assert_eq!(back, lines);
        assert_eq!((v["names"]["you"].as_str(), v["lines"][1]["name"].as_str(), v["started_at"].as_str()), (Some("Sam"), Some("Team"), Some("1970-01-01T00:00:00Z")));
    }
}
