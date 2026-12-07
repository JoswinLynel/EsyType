//! EsyMeet 9.1: cuts one side of a meeting (16 kHz mono, on the session's timeline) into pieces to transcribe.
//!
//! A piece ends at a natural pause (`PAUSE` of quiet after at least `MIN_SPEECH` of speech), so words are rarely
//! split. Only when someone talks without pausing is a piece cut at `MAX_PIECE`, and the next one starts `OVERLAP`
//! earlier; `stitch` then removes the words repeated in that overlap. Quiet is judged against the side's own noise
//! floor, so a quiet microphone and loud speakers both work. Whisper's voice detector later drops pieces that hold
//! no speech at all.

pub const RATE: usize = 16_000;
const FRAME: usize = RATE * 30 / 1000; // 30 ms
const PAUSE: usize = RATE * 700 / 1000;
const MIN_SPEECH: usize = RATE;
const MAX_PIECE: usize = RATE * 15;
const OVERLAP: usize = RATE;
const PRE_ROLL: usize = RATE * 300 / 1000;
/// A long talk is cut in its last SEARCH, at the quietest QUIET_WIN (looked for every STEP).
const SEARCH: usize = RATE * 5;
const QUIET_WIN: usize = RATE * 150 / 1000;
const STEP: usize = RATE * 10 / 1000;

/// How a piece ends: at a pause (talk over), in a gap between words, or in the middle of talk (next piece overlaps).
#[derive(PartialEq, Clone, Copy)]
enum Cut {
    Pause,
    Gap,
    Talking,
}

/// A piece to transcribe: its first sample's position on the timeline, and the samples.
#[derive(Debug, PartialEq)]
pub struct Piece {
    pub start: u64,
    pub pcm: Vec<f32>,
    /// It continues the previous piece (cut while talking): its first words may repeat the previous piece's last.
    pub continues: bool,
    /// It starts at a short gap in a long talk: it is the middle of a sentence, not the start of one.
    pub after_gap: bool,
    /// It ends at a short gap in a long talk: the sentence goes on in the next piece.
    pub before_gap: bool,
}

pub struct Segmenter {
    /// Samples from `start`, not yet in a piece.
    buf: Vec<f32>,
    start: u64,
    in_speech: bool,
    speech: usize,
    quiet: usize,
    floor: f32,
    continues: bool,
    after_gap: bool,
    frame: Vec<f32>,
}

impl Default for Segmenter {
    fn default() -> Self {
        Segmenter { buf: Vec::new(), start: 0, in_speech: false, speech: 0, quiet: 0, floor: 0.001, continues: false, after_gap: false, frame: Vec::new() }
    }
}

impl Segmenter {
    /// Adds samples that start at timeline position `at`; returns finished pieces.
    pub fn push(&mut self, at: u64, samples: &[f32]) -> Vec<Piece> {
        if self.buf.is_empty() && !self.in_speech {
            self.start = at.saturating_sub(self.frame.len() as u64);
        }
        let mut out = Vec::new();
        for &v in samples {
            self.frame.push(v);
            if self.frame.len() == FRAME {
                let frame = std::mem::take(&mut self.frame);
                self.on_frame(&frame, &mut out);
            }
        }
        out
    }

    /// The timeline position before which this segmenter needs no more audio (what it holds starts here).
    pub fn position(&self) -> u64 {
        self.start
    }

    /// The end of the session: whatever speech is left.
    pub fn finish(&mut self) -> Option<Piece> {
        let tail = std::mem::take(&mut self.frame);
        self.buf.extend_from_slice(&tail);
        (self.in_speech && self.speech > 0).then(|| self.take(self.buf.len(), Cut::Pause))
    }

    fn on_frame(&mut self, f: &[f32], out: &mut Vec<Piece>) {
        let rms = (f.iter().map(|v| v * v).sum::<f32>() / f.len() as f32).sqrt();
        // The noise floor drops to a quieter frame at once, and rises only on frames that are not speech, so a long
        // monologue never becomes the "floor" (a test caught a 20 s talk ending early that way).
        let loud = rms > (self.floor * 3.0).max(0.004);
        self.floor = if rms < self.floor { rms.max(0.0002) } else if !loud { self.floor + (rms - self.floor) * 0.02 } else { self.floor };
        self.buf.extend_from_slice(f);
        if !self.in_speech {
            if loud {
                self.in_speech = true;
                self.speech = FRAME;
                self.quiet = 0;
            } else if self.buf.len() > PRE_ROLL {
                // keep only a short pre-roll before speech starts
                let drop = self.buf.len() - PRE_ROLL;
                self.buf.drain(..drop);
                self.start += drop as u64;
            }
            return;
        }
        if loud {
            self.speech += FRAME;
            self.quiet = 0;
        } else {
            self.quiet += FRAME;
        }
        if self.quiet >= PAUSE {
            if self.speech >= MIN_SPEECH {
                let keep = self.buf.len() - self.quiet + PRE_ROLL.min(self.quiet); // end 300 ms into the pause
                out.push(self.take(keep, Cut::Pause));
            } else {
                // a cough or a click: not a piece; keep only the pre-roll
                let drop = self.buf.len().saturating_sub(PRE_ROLL);
                self.buf.drain(..drop);
                self.start += drop as u64;
                self.in_speech = false;
                self.speech = 0;
                self.quiet = 0;
                self.continues = false;
            }
        } else if self.buf.len() >= MAX_PIECE {
            // Cut at the quietest moment of the last few seconds rather than at exactly 15 s: a word cut in half made
            // Whisper invent words there. A real gap between words needs no overlap.
            let (at, gap) = self.quiet_cut();
            out.push(self.take(at, if gap { Cut::Gap } else { Cut::Talking }));
        }
    }

    /// Where to cut a piece that reached MAX_PIECE: the middle of its quietest QUIET_WIN in the last SEARCH, and
    /// whether that is a gap between words (as quiet as a pause) rather than the softest part of a word.
    fn quiet_cut(&self) -> (usize, bool) {
        let mut best = (MAX_PIECE, f32::MAX);
        let mut i = MAX_PIECE - SEARCH;
        while i + QUIET_WIN <= MAX_PIECE {
            let e = self.buf[i..i + QUIET_WIN].iter().map(|v| v * v).sum::<f32>() / QUIET_WIN as f32;
            if e < best.1 {
                best = (i + QUIET_WIN / 2, e);
            }
            i += STEP;
        }
        (best.0, best.1.sqrt() <= (self.floor * 3.0).max(0.004))
    }

    /// Ends a piece after `len` samples, and says how the next one starts.
    fn take(&mut self, len: usize, cut: Cut) -> Piece {
        let len = len.min(self.buf.len());
        let pcm: Vec<f32> = self.buf[..len].to_vec();
        let piece = Piece { start: self.start, pcm, continues: self.continues, after_gap: self.after_gap, before_gap: cut == Cut::Gap };
        self.after_gap = cut == Cut::Gap;
        if cut == Cut::Talking {
            let from = len - OVERLAP;
            self.buf.drain(..from);
            self.start += from as u64;
            self.speech = OVERLAP;
            self.continues = true;
        } else if cut == Cut::Gap {
            // still talking: the rest is the next piece's start, nothing repeated
            self.buf.drain(..len);
            self.start += len as u64;
            self.speech = self.buf.len().max(MIN_SPEECH); // part of a long talk: never dropped as a click
            self.continues = false;
        } else {
            self.buf.drain(..len);
            self.start += len as u64;
            self.in_speech = false;
            self.speech = 0;
            self.quiet = 0;
            self.continues = false;
            if self.buf.len() > PRE_ROLL {
                let drop = self.buf.len() - PRE_ROLL;
                self.buf.drain(..drop);
                self.start += drop as u64;
            }
        }
        piece
    }
}

/// Joins a piece's text to the previous piece's when it `continues` it: drops its first words that repeat the end of
/// `prev` (up to 8 words, compared without case or punctuation).
pub fn stitch(prev: &str, next: &str) -> String {
    let key = |w: &str| w.chars().filter(|c| c.is_alphanumeric()).collect::<String>().to_lowercase();
    let p: Vec<String> = prev.split_whitespace().map(key).collect();
    let words: Vec<&str> = next.split_whitespace().collect();
    let n: Vec<String> = words.iter().map(|w| key(w)).collect();
    let best = (1..=8.min(p.len()).min(n.len())).rev().find(|&k| p[p.len() - k..] == n[..k]).unwrap_or(0);
    words[best..].join(" ")
}

/// The text of a piece that ends at a gap in a long talk (`Piece::before_gap`): Whisper ends it with a full stop as if
/// the sentence ended there; it goes on in the next piece, so the full stop becomes a comma.
pub fn before_gap(text: &str) -> String {
    match text.trim_end().strip_suffix('.') {
        Some(t) if !t.ends_with('.') => format!("{t},"), // never an ellipsis
        _ => text.to_string(),
    }
}

/// The text of a piece that starts at a gap in a long talk (`Piece::after_gap`): Whisper capitalises its first word as
/// if a sentence started there. Lower-cases it when it is a common joining word and `prev` (the side's last line) did
/// not end a sentence.
// shortcut: only common words are lower-cased, so a name after a cut keeps its capital; extend the list if others show up
pub fn after_gap(prev: &str, next: &str) -> String {
    const WORDS: &[&str] = &["and", "but", "so", "or", "because", "then", "the", "a", "an", "which", "that", "who", "we", "it",
        "they", "you", "he", "she", "to", "of", "in", "on", "at", "with", "for", "if", "when", "while", "as", "is", "are", "was"];
    let first = next.split_whitespace().next().unwrap_or("");
    let word: String = first.chars().take_while(|c| c.is_alphabetic()).collect();
    let ended = prev.trim_end().ends_with(['.', '?', '!']);
    if ended || word.len() < 1 || !word.starts_with(char::is_uppercase) || !WORDS.contains(&word.to_lowercase().as_str()) {
        return next.to_string();
    }
    let mut c = next.chars();
    c.next().map(|f| f.to_lowercase().chain(c).collect()).unwrap_or_default()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn tone(secs: f32, amp: f32) -> Vec<f32> {
        (0..(secs * RATE as f32) as usize).map(|i| amp * (i as f32 * 0.07).sin()).collect()
    }

    #[test]
    fn cuts_at_pauses_and_caps_long_talk() {
        let mut s = Segmenter::default();
        let mut audio = vec![0.0; RATE]; // 1 s quiet
        audio.extend(tone(3.0, 0.2)); // 3 s of "speech"
        audio.extend(vec![0.0; RATE]); // a 1 s pause
        audio.extend(tone(0.2, 0.2)); // a click: too short to be a piece
        audio.extend(vec![0.0; RATE]);
        audio.extend(tone(20.0, 0.2)); // 20 s without a pause
        audio.extend(vec![0.0; RATE]);
        let mut pieces = Vec::new();
        for (i, c) in audio.chunks(160).enumerate() {
            pieces.extend(s.push((i * 160) as u64, c));
        }
        pieces.extend(s.finish());
        let secs: Vec<f32> = pieces.iter().map(|p| p.pcm.len() as f32 / RATE as f32).collect();
        let starts: Vec<f32> = pieces.iter().map(|p| p.start as f32 / RATE as f32).collect();
        assert_eq!(pieces.len(), 3, "{secs:?} at {starts:?}");
        assert!((starts[0] - 0.7).abs() < 0.1 && (secs[0] - 3.6).abs() < 0.15, "first piece: 0.3 s before the speech to 0.3 s after: {secs:?} at {starts:?}");
        // a steady tone has no quiet moment: cut in the last 5 s, and the next piece overlaps by 1 s
        assert!(secs[1] >= 10.0 && secs[1] <= 15.0 && !pieces[1].continues, "long talk cut by 15 s: {secs:?}");
        assert!(pieces[2].continues && (starts[2] - (starts[1] + secs[1] - 1.0)).abs() < 0.01, "the next piece overlaps by 1 s: {starts:?}");
        // every sample of the long talk is in a piece
        assert!(starts[2] + secs[2] >= 26.2 - 0.05, "{starts:?} {secs:?}"); // the talk ends at 26.2 s
    }

    #[test]
    fn long_talk_cut_between_words() {
        // 20 s of talk with a 0.2 s gap between words at 13 s (shorter than a pause): cut in the gap, no overlap
        let mut s = Segmenter::default();
        let mut audio = tone(13.0, 0.2);
        audio.extend(vec![0.0; RATE / 5]);
        audio.extend(tone(7.0, 0.2));
        audio.extend(vec![0.0; RATE]);
        let mut pieces = Vec::new();
        for (i, c) in audio.chunks(160).enumerate() {
            pieces.extend(s.push((i * 160) as u64, c));
        }
        pieces.extend(s.finish());
        let ends: Vec<f32> = pieces.iter().map(|p| (p.start as usize + p.pcm.len()) as f32 / RATE as f32).collect();
        assert_eq!(pieces.len(), 2, "{ends:?}");
        assert!((ends[0] - 13.1).abs() < 0.03, "cut in the middle of the gap: {ends:?}");
        assert!(!pieces[1].continues && pieces[1].start as usize == pieces[0].pcm.len(), "no overlap, nothing lost");
        assert!(pieces[1].after_gap && !pieces[0].after_gap && pieces[0].before_gap && !pieces[1].before_gap, "the pieces either side of the gap are marked mid-sentence");
        assert!(ends[1] >= 20.2 - 0.05, "the rest of the talk is kept: {ends:?}");
    }

    #[test]
    fn quiet_room_and_noise_floor() {
        let mut s = Segmenter::default();
        let noise: Vec<f32> = (0..RATE * 5).map(|i| 0.003 * ((i * 7919 % 1000) as f32 / 500.0 - 1.0)).collect();
        assert!(s.push(0, &noise).is_empty() && s.finish().is_none(), "steady room noise is not speech");
    }

    #[test]
    fn stitching_drops_repeated_words() {
        assert_eq!(stitch("we moved the launch to Thursday", "Thursday afternoon, after lunch."), "afternoon, after lunch.");
        assert_eq!(stitch("the figures are ready and the launch", "and the launch meeting moves"), "meeting moves");
        assert_eq!(stitch("nothing in common", "Completely different."), "Completely different.");
        assert_eq!(stitch("", "Hello."), "Hello.");
    }

    #[test]
    fn after_gap_text() {
        assert_eq!(after_gap("the rent in the city,", "And from the small flat"), "and from the small flat");
        assert_eq!(after_gap("we moved in March", "The landlord said yes"), "the landlord said yes");
        assert_eq!(after_gap("That was the end.", "And then we left"), "And then we left"); // a sentence did end
        assert_eq!(after_gap("we spoke to", "London office staff"), "London office staff"); // a name keeps its capital
        assert_eq!(after_gap("and then", "I said no"), "I said no");
        assert_eq!(after_gap("", ""), "");
        assert_eq!(before_gap("from the trade fair in Birmingham."), "from the trade fair in Birmingham,");
        assert_eq!(before_gap("is that right?"), "is that right?");
        assert_eq!(before_gap("and then..."), "and then...");
    }
}
