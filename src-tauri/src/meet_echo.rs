//! EsyMeet echo check (plan 9.3). Without headphones the microphone also hears the speakers, so the other people's
//! words would come back as "You". A microphone piece whose loudness follows the PC sound's, a little later, is echo
//! and is not transcribed. Loudness is compared in 20 ms steps (not the waveform: a room's reverb scrambles that), at
//! every delay up to 0.5 s.

use crate::meet_segment::RATE;

/// Samples per loudness step (20 ms).
pub const HOP: usize = RATE as usize / 50;
/// Longest delay looked at, in steps (0.5 s): the room, plus the PC sound arriving later or earlier than the microphone.
const MAX_LAG: usize = 25;
/// How much PC sound past a piece's end the check needs (the longest delay).
pub const REACH: u64 = (MAX_LAG * HOP) as u64;
/// How closely the loudness must follow (correlation, -1..1) to count as echo. Measured in the 9.3 test record.
pub const THRESHOLD: f32 = 0.7;
/// Below this average loudness the PC was silent: nothing to echo.
const SILENT: f32 = 0.003;

/// The PC sound's loudness from the start of a recorded part, one value per HOP samples.
#[derive(Default)]
pub struct Envelope {
    steps: Vec<f32>,
    sum: f64,
    n: usize,
}

impl Envelope {
    /// Adds samples that start at timeline position `at` (a gap before them counts as silence).
    pub fn push(&mut self, at: u64, v: &[f32]) {
        let mut have = (self.steps.len() * HOP + self.n) as u64;
        while have < at {
            self.add(0.0);
            have += 1;
        }
        for &x in v {
            self.add(x);
        }
    }

    fn add(&mut self, x: f32) {
        self.sum += (x * x) as f64;
        self.n += 1;
        if self.n == HOP {
            self.steps.push((self.sum / HOP as f64).sqrt() as f32);
            self.sum = 0.0;
            self.n = 0;
        }
    }

    /// Timeline position up to which the loudness is known.
    pub fn covered(&self) -> u64 {
        (self.steps.len() * HOP) as u64
    }
}

/// Loudness steps of a piece of audio.
fn steps(pcm: &[f32]) -> Vec<f32> {
    pcm.chunks_exact(HOP).map(|c| (c.iter().map(|x| x * x).sum::<f32>() / HOP as f32).sqrt()).collect()
}

fn correlation(a: &[f32], b: &[f32]) -> f32 {
    let n = a.len() as f32;
    let (ma, mb) = (a.iter().sum::<f32>() / n, b.iter().sum::<f32>() / n);
    let (mut ab, mut aa, mut bb) = (0.0, 0.0, 0.0);
    for (x, y) in a.iter().zip(b) {
        ab += (x - ma) * (y - mb);
        aa += (x - ma) * (x - ma);
        bb += (y - mb) * (y - mb);
    }
    if aa <= 0.0 || bb <= 0.0 { 0.0 } else { ab / (aa * bb).sqrt() }
}

/// How closely a microphone piece starting at timeline position `start` follows the PC sound: the best correlation
/// over delays of 0 to 0.5 s either way, or 0 when the PC was silent.
pub fn score(start: u64, pcm: &[f32], pc: &Envelope) -> f32 {
    let mic = steps(pcm);
    let first = (start / HOP as u64) as usize;
    if mic.len() < 10 || first + mic.len() > pc.steps.len() {
        return 0.0;
    }
    let window = &pc.steps[first.saturating_sub(MAX_LAG)..(first + mic.len() + MAX_LAG).min(pc.steps.len())];
    if window.iter().sum::<f32>() / (window.len() as f32) < SILENT {
        return 0.0;
    }
    let mut best = 0.0f32;
    for lag in -(MAX_LAG as isize)..=MAX_LAG as isize {
        let from = first as isize - lag; // the PC sound `lag` steps before the microphone
        if from < 0 || from as usize + mic.len() > pc.steps.len() {
            continue;
        }
        best = best.max(correlation(&mic, &pc.steps[from as usize..from as usize + mic.len()]));
    }
    best
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Speech-like test audio: noise shaped by syllables (about 4 a second) of random loudness, from `seed`.
    fn talk(secs: f32, seed: u64) -> Vec<f32> {
        let mut r = seed;
        let mut rnd = move || {
            r ^= r << 13;
            r ^= r >> 7;
            r ^= r << 17;
            (r % 10_000) as f32 / 10_000.0
        };
        let n = (secs * RATE as f32) as usize;
        let mut out = vec![0.0; n];
        let mut at = 0;
        while at < n {
            let (len, gap, loud) = ((0.08 + rnd() * 0.2) * RATE as f32, (0.02 + rnd() * 0.15) * RATE as f32, 0.05 + rnd() * 0.2);
            for k in 0..len as usize {
                if at + k < n {
                    let shape = (std::f32::consts::PI * k as f32 / len).sin();
                    out[at + k] = (rnd() - 0.5) * 2.0 * loud * shape;
                }
            }
            at += (len + gap) as usize;
        }
        out
    }

    /// What a microphone hears of the speakers: later, quieter, with reverb and room noise.
    fn echo_of(pc: &[f32], delay_ms: usize, gain: f32) -> Vec<f32> {
        let d = delay_ms * 16;
        let mut out = vec![0.0; pc.len()];
        for (i, o) in out.iter_mut().enumerate() {
            for (extra, g) in [(0, 1.0), (23 * 16, 0.5), (41 * 16, 0.35), (67 * 16, 0.2), (110 * 16, 0.1)] {
                if i >= d + extra {
                    *o += pc[i - d - extra] * g * gain;
                }
            }
            *o += ((i * 7919 % 1000) as f32 / 1000.0 - 0.5) * 0.004;
        }
        out
    }

    fn envelope(pc: &[f32]) -> Envelope {
        let mut e = Envelope::default();
        e.push(0, pc);
        e
    }

    #[test]
    fn echo_is_found_and_your_own_voice_is_not() {
        let pc = talk(20.0, 1);
        let e = envelope(&pc);
        let piece = |v: &[f32]| score(4 * RATE as u64, &v[4 * RATE as usize..12 * RATE as usize], &e);
        for delay in [20, 150, 350] {
            let s = piece(&echo_of(&pc, delay, 0.3));
            assert!(s >= THRESHOLD, "echo {delay} ms late: {s}");
        }
        let own = piece(&talk(20.0, 2));
        assert!(own < THRESHOLD, "your own voice while the others talk: {own}");
        // you and the others at once (you louder, as a microphone hears it): not echo
        let both: Vec<f32> = talk(20.0, 3).iter().zip(echo_of(&pc, 150, 0.3)).map(|(a, b)| a * 1.5 + b).collect();
        let s = piece(&both);
        assert!(s < THRESHOLD, "talking over the others: {s}");
        // the PC silent: never echo
        let quiet = envelope(&vec![0.0; pc.len()]);
        assert_eq!(score(4 * RATE as u64, &talk(8.0, 4), &quiet), 0.0);
    }

    #[test]
    fn envelope_counts_gaps_as_silence() {
        let mut e = Envelope::default();
        e.push(HOP as u64 * 2, &vec![0.5; HOP]);
        assert_eq!(e.steps, vec![0.0, 0.0, 0.5]);
        assert_eq!(e.covered(), HOP as u64 * 3);
    }
}
