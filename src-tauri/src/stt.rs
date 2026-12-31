//! Speech recognition on a dedicated worker thread, so the UI never waits on whisper.cpp.
//!
//! Two engines: whisper.cpp for Tiny, Base and Small, and TinyASR for Fast (its model file ends in .tzf.gz). Only one
//! model is loaded at a time; everything else (the queue, the speech check, the timeout) is shared.
//!
//! EsyMeet (plan 9.1): meeting pieces wait in their own queue behind dictation. The worker always takes a waiting
//! dictation first, and a meeting piece being transcribed when a dictation arrives is stopped (whisper.cpp's abort
//! hook) and done again afterwards, so a meeting never makes a dictation wait for more than a moment.
use std::collections::VecDeque;
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::sync::mpsc;
use std::sync::Arc;
use whisper_rs::{FullParams, SamplingStrategy, WhisperContext, WhisperContextParameters, WhisperState, WhisperVadContext, WhisperVadContextParams, WhisperVadParams};

enum Job {
    Load { path: PathBuf, threads: i32, done: mpsc::Sender<Result<(), String>> },
    Threads(i32),
    Transcribe { pcm: Vec<f32>, prompt: String, lang: String, translate: bool, done: mpsc::Sender<Result<(String, String), String>> },
    /// A meeting piece; `done` gets its text ("" for no speech) and the piece's audio back, kept if it failed.
    Meeting { pcm: Vec<f32>, lang: String, done: MeetingDone },
}

pub type MeetingDone = Box<dyn FnOnce(Result<String, String>, Vec<f32>) + Send>;

/// Threads for meeting pieces (study 8.0: a 10 s piece in about 1.3 s on 2 threads), leaving the rest of the PC free.
const MEETING_THREADS: i32 = 2;
/// Room after the speech in a shortened encoder window (study 8.0: 256 frames removed the repeated sentences).
const MEETING_MARGIN: i32 = 256;

/// The model in memory.
enum Loaded {
    #[allow(dead_code)] // the context is never read but must outlive its state
    Whisper(WhisperContext, WhisperState, i32),
    Fast(tinyasr::Models),
}

#[derive(Clone)]
pub struct Engine {
    tx: mpsc::Sender<Job>,
    /// A dictation is waiting: a meeting piece in progress stops so it can go first.
    waiting: Arc<AtomicBool>,
    /// Meeting pieces sent and not yet finished (the "keeping up" figure).
    queued: Arc<AtomicUsize>,
}

impl Engine {
    /// `vad_model`: the bundled Silero model. Without it, recordings are passed to Whisper untrimmed. TinyASR's own copy
    /// (silero_vad.onnx) is installed beside it.
    pub fn spawn(vad_model: Option<PathBuf>) -> Engine {
        let (tx, rx) = mpsc::channel::<Job>();
        let (waiting, queued) = (Arc::new(AtomicBool::new(false)), Arc::new(AtomicUsize::new(0)));
        let (w, q) = (waiting.clone(), queued.clone());
        std::thread::Builder::new()
            .name("speech".into())
            .spawn(move || {
                lower_priority();
                let fast_vad = vad_model.as_ref().map(|p| p.with_file_name("silero_vad.onnx"));
                let mut loaded: Option<Loaded> = None;
                let mut vad = vad_model.filter(|_| cpu_supported()).and_then(|p| {
                    let mut c = WhisperVadContextParams::new();
                    c.set_n_threads(1);
                    WhisperVadContext::new(p.to_str()?, c).inspect_err(|e| eprintln!("voice activity model not loaded: {e}")).ok()
                });
                let mut meetings: VecDeque<Job> = VecDeque::new();
                loop {
                    // Everything sent so far: meeting pieces queue up; anything else (a dictation) goes first.
                    let mut next = None;
                    loop {
                        match rx.try_recv() {
                            Ok(j @ Job::Meeting { .. }) => meetings.push_back(j),
                            Ok(j) => {
                                next = Some(j);
                                break;
                            }
                            Err(mpsc::TryRecvError::Empty) => break,
                            Err(mpsc::TryRecvError::Disconnected) => return,
                        }
                    }
                    let job = match next.or_else(|| meetings.pop_front()) {
                        Some(j) => j,
                        None => match rx.recv() {
                            Ok(j) => j,
                            Err(_) => return,
                        },
                    };
                    match job {
                        Job::Load { path, threads, done } => {
                            loaded = None; // free the old model before loading the new one
                            let r = if is_fast(&path) {
                                load_fast(&path, fast_vad.as_ref(), threads).map(|m| {
                                    let _ = run_fast(&m, &vec![0.0; 16000], "", "en"); // warm-up pass
                                    loaded = Some(Loaded::Fast(m));
                                })
                            } else {
                                load(&path).map(|(ctx, mut state)| {
                                    let _ = run(&mut state, &vec![0.0; 16000], threads, "", "en", false); // warm-up pass
                                    loaded = Some(Loaded::Whisper(ctx, state, threads));
                                })
                            };
                            let _ = done.send(r);
                        }
                        Job::Threads(t) => match loaded.as_mut() {
                            Some(Loaded::Whisper(_, _, threads)) => *threads = t,
                            Some(Loaded::Fast(m)) => m.set_threads(t.max(1) as usize),
                            None => {}
                        },
                        Job::Transcribe { pcm, prompt, lang, translate, done } => {
                            w.store(false, Ordering::SeqCst);
                            let r = match (loaded.as_mut(), speech_only(vad.as_mut(), &pcm)) {
                                (None, _) => Err("No speech model is loaded yet.".into()),
                                (Some(_), None) => Ok((String::new(), lang.clone())), // no speech: nothing to transcribe or type
                                (Some(Loaded::Whisper(_, state, threads)), Some(speech)) => run(state, speech, *threads, &prompt, &lang, translate).map(|(t, l)| (clean(&t), l)),
                                (Some(Loaded::Fast(m)), Some(speech)) => run_fast(m, speech, &prompt, &lang).map(|(t, l)| (clean(&t), l)),
                            };
                            let _ = done.send(r);
                        }
                        Job::Meeting { pcm, lang, done } => {
                            let r = match (loaded.as_mut(), speech_only(vad.as_mut(), &pcm)) {
                                (None, _) => Err("No speech model is loaded yet.".into()),
                                (Some(_), None) => Ok(Some(String::new())),
                                (Some(Loaded::Whisper(_, state, _)), Some(speech)) => run_meeting(state, speech, &lang, &w),
                                // shortcut: Fast is not stopped for a waiting dictation (a 10 s piece takes about 0.5 s), add an
                                // abort if meetings on slow PCs make dictations wait
                                (Some(Loaded::Fast(m)), Some(speech)) => run_fast(m, speech, "", &lang).map(|(t, _)| Some(t)),
                            };
                            match r {
                                Ok(None) => meetings.push_front(Job::Meeting { pcm, lang, done }), // stopped for a dictation: again later
                                r => {
                                    q.fetch_sub(1, Ordering::SeqCst);
                                    done(r.map(|t| clean(&t.unwrap_or_default())), pcm);
                                }
                            }
                        }
                    }
                }
            })
            .expect("spawn speech thread");
        Engine { tx, waiting, queued }
    }

    /// EsyMeet: queues a meeting piece (16 kHz mono) behind any dictation; `done` gets its text and the audio later, on
    /// the speech thread (at once, here, if the engine has stopped). Never blocks.
    pub fn meeting(&self, pcm: Vec<f32>, lang: &str, done: MeetingDone) {
        self.queued.fetch_add(1, Ordering::SeqCst);
        if let Err(mpsc::SendError(Job::Meeting { pcm, done, .. })) = self.tx.send(Job::Meeting { pcm, lang: lang.to_string(), done }) {
            self.queued.fetch_sub(1, Ordering::SeqCst);
            done(Err("The speech engine has stopped.".into()), pcm); // so the piece is kept, not dropped
        }
    }

    /// Meeting pieces waiting or in progress.
    pub fn meeting_backlog(&self) -> usize {
        self.queued.load(Ordering::SeqCst)
    }

    /// Blocks until the model is loaded and warmed up; call from a background thread.
    pub fn load(&self, path: PathBuf, threads: i32) -> Result<(), String> {
        let (done, rx) = mpsc::channel();
        self.tx.send(Job::Load { path, threads, done }).map_err(|e| e.to_string())?;
        rx.recv().map_err(|e| e.to_string())?
    }

    pub fn set_threads(&self, threads: i32) {
        let _ = self.tx.send(Job::Threads(threads));
    }

    /// Blocks until done; call from a background thread. `prompt`: the Dictionary hint ("" for none). `lang`: "en",
    /// "auto" or a language code; `translate`: write it in English. Returns the text and the language heard. Gives up
    /// after `timeout(pcm)`, so a stuck engine cannot hold dictation up for ever (0.14).
    pub fn transcribe(&self, pcm: Vec<f32>, prompt: &str, lang: &str, translate: bool) -> Result<(String, String), String> {
        let (done, rx) = mpsc::channel();
        let limit = timeout(pcm.len());
        self.waiting.store(true, Ordering::SeqCst); // a meeting piece in progress stops for it
        self.tx.send(Job::Transcribe { pcm, prompt: prompt.to_string(), lang: lang.to_string(), translate, done }).map_err(|_| "The speech engine has stopped. Restart EsyType.".to_string())?;
        match rx.recv_timeout(limit) {
            Ok(r) => r,
            Err(mpsc::RecvTimeoutError::Timeout) => Err("Transcription took far too long.".into()),
            Err(mpsc::RecvTimeoutError::Disconnected) => Err("The speech engine has stopped. Restart EsyType.".into()),
        }
    }
}

/// How long a dictation of `samples` (16 kHz) may take before it is given up: 2 minutes plus 6 times its length. Small
/// takes about 0.85 s per second of speech on the development PC and 2 to 5 times longer on battery.
fn timeout(samples: usize) -> std::time::Duration {
    std::time::Duration::from_secs(120) + std::time::Duration::from_secs_f64(samples as f64 / 16000.0 * 6.0)
}

/// Voice activity detection as a gate: None when the recording holds no speech (Whisper invents text from
/// silence), otherwise the whole recording. Trimming to the detected speech cost accuracy in testing
/// (4.4% vs 3.4% word errors on the benchmark clips), so the audio is passed through untouched.
fn speech_only<'a>(vad: Option<&mut WhisperVadContext>, pcm: &'a [f32]) -> Option<&'a [f32]> {
    let Some(vad) = vad else { return Some(pcm) };
    match vad.segments_from_samples(WhisperVadParams::new(), pcm) {
        Ok(mut s) => s.next().map(|_| pcm),
        Err(_) => Some(pcm), // detector failed: better to transcribe than to drop the user's words
    }
}

/// Drops output that is only a non-speech annotation ("[BLANK_AUDIO]", "(music)") or punctuation.
pub fn clean(text: &str) -> String {
    let t = text.trim();
    let without_tags: String = {
        let mut out = String::new();
        let mut depth = 0;
        for ch in t.chars() {
            match ch {
                '[' | '(' => depth += 1,
                ']' | ')' if depth > 0 => depth -= 1,
                _ if depth == 0 => out.push(ch),
                _ => {}
            }
        }
        out
    };
    if without_tags.chars().any(|c| c.is_alphanumeric()) { t.to_string() } else { String::new() }
}

/// whisper.cpp is built for AVX2 + FMA + F16C (.cargo/config.toml, not for the build PC). On a processor without them it
/// would crash, so no whisper.cpp code runs there: the app works and says why it can't transcribe.
pub fn cpu_supported() -> bool {
    is_x86_feature_detected!("avx2") && is_x86_feature_detected!("fma") && is_x86_feature_detected!("f16c")
}

fn load(path: &PathBuf) -> Result<(WhisperContext, WhisperState), String> {
    if !cpu_supported() {
        return Err("This processor can't run EsyType's speech models: they need AVX2, which most PCs from 2015 on have. The rest of EsyType works.".into());
    }
    let p = path.to_str().ok_or("Model path is not valid text.")?;
    let ctx = WhisperContext::new_with_params(p, WhisperContextParameters::default()).map_err(|e| format!("The speech model could not be loaded: {e}"))?;
    let state = ctx.create_state().map_err(|e| e.to_string())?;
    Ok((ctx, state))
}

fn is_fast(path: &std::path::Path) -> bool {
    path.to_string_lossy().ends_with(".tzf.gz")
}

/// Loads TinyASR: the model file unpacked in memory (it is kept packed on disk, as downloaded and checked) and its
/// Silero voice model from the installation folder.
fn load_fast(path: &PathBuf, vad: Option<&PathBuf>, threads: i32) -> Result<tinyasr::Models, String> {
    use std::io::Read;
    let vad = std::fs::read(vad.ok_or("The Fast model's voice file is missing. Reinstall EsyType.")?)
        .map_err(|_| "The Fast model's voice file is missing. Reinstall EsyType.".to_string())?;
    let mut asr = Vec::new();
    flate2::read::GzDecoder::new(std::fs::File::open(path).map_err(|e| format!("The speech model could not be opened: {e}"))?)
        .read_to_end(&mut asr)
        .map_err(|e| format!("The speech model could not be unpacked: {e}"))?;
    let mut m = tinyasr::Models::load(tinyasr::Files { asr: &asr, vad: &vad }).map_err(|e| format!("The speech model could not be loaded: {e}"))?;
    m.set_threads(threads.max(1) as usize);
    Ok(m)
}

/// TinyASR on a finished recording: the full-context pass with its default beam. `prompt`, the Dictionary hint, becomes
/// its word biasing (it picks the rare words itself). It writes English here ("auto" and other languages included):
/// Fast is offered as an English model.
fn run_fast(m: &tinyasr::Models, pcm: &[f32], prompt: &str, lang: &str) -> Result<(String, String), String> {
    let _ = lang; // shortcut: always English; offer Russian and Ukrainian (same model) if the owner wants them
    let mut t = tinyasr::Transcription::new(m, "en", tinyasr::DEFAULT_BEAM).map_err(|e| format!("Transcription failed: {e}"))?;
    if !prompt.is_empty() {
        t.set_context(&[(prompt, 1.0)], 0.0);
    }
    t.push(pcm);
    t.finish();
    Ok((join_words(t.by_ref().flatten()), "en".into()))
}

/// TinyASR's words as text: a space between words except before one marked `join`.
fn join_words(words: impl Iterator<Item = tinyasr::Word>) -> String {
    let mut text = String::new();
    for w in words {
        if !w.join && !text.is_empty() {
            text.push(' ');
        }
        text.push_str(&w.text);
    }
    text.trim().to_string()
}

fn run(state: &mut WhisperState, pcm: &[f32], threads: i32, prompt: &str, lang: &str, translate: bool) -> Result<(String, String), String> {
    let mut p = FullParams::new(SamplingStrategy::Greedy { best_of: 1 });
    p.set_n_threads(threads);
    p.set_language(Some(lang)); // "auto" detects; "detect_language" would stop after detecting
    p.set_translate(translate);
    p.set_no_context(true);
    p.set_suppress_blank(true);
    p.set_suppress_nst(true); // no "[music]"-style non-speech tokens
    if !prompt.is_empty() {
        p.set_initial_prompt(prompt); // Dictionary words, as context that nudges spellings
    }
    p.set_print_progress(false);
    p.set_print_realtime(false);
    p.set_print_special(false);
    p.set_print_timestamps(false);
    state.full(p, pcm).map_err(|e| format!("Transcription failed: {e}"))?;
    let text: String = state.as_iter().map(|s| s.to_str_lossy().map(|c| c.into_owned()).unwrap_or_default()).collect();
    let heard = whisper_rs::get_lang_str(state.full_lang_id_from_state()).unwrap_or(lang).to_string();
    Ok((text.trim().to_string(), heard))
}

/// A meeting piece with study 8.0's settings: a window shortened to the piece plus MEETING_MARGIN, on MEETING_THREADS.
/// Ok(None): stopped because a dictation is waiting.
fn run_meeting(state: &mut WhisperState, pcm: &[f32], lang: &str, waiting: &Arc<AtomicBool>) -> Result<Option<String>, String> {
    let mut p = FullParams::new(SamplingStrategy::Greedy { best_of: 1 });
    p.set_n_threads(MEETING_THREADS);
    p.set_language(Some(lang));
    p.set_no_context(true);
    p.set_suppress_blank(true);
    p.set_suppress_nst(true);
    p.set_print_progress(false);
    p.set_print_realtime(false);
    p.set_print_special(false);
    p.set_print_timestamps(false);
    let secs = pcm.len() as f64 / 16000.0;
    if secs < 30.0 {
        p.set_audio_ctx(((secs / 30.0 * 1500.0).ceil() as i32 + MEETING_MARGIN).min(1500));
    }
    // Not set_abort_callback_safe: in whisper-rs 0.16 it reads its closure through the wrong pointer type, so it
    // returned garbage and cancelled most meeting pieces ("failed to encode", found in testing 1 Dec). The plain hook
    // reads the engine's own flag, which outlives this call.
    unsafe extern "C" fn stop_for_dictation(flag: *mut std::ffi::c_void) -> bool {
        unsafe { (*(flag as *const AtomicBool)).load(Ordering::SeqCst) }
    }
    unsafe {
        p.set_abort_callback(Some(stop_for_dictation));
        p.set_abort_callback_user_data(Arc::as_ptr(waiting) as *mut std::ffi::c_void);
    }
    let r = state.full(p, pcm);
    if waiting.load(Ordering::SeqCst) {
        return Ok(None);
    }
    r.map_err(|e| format!("Transcription failed: {e}"))?;
    Ok(Some(state.as_iter().map(|s| s.to_str_lossy().map(|c| c.into_owned()).unwrap_or_default()).collect::<String>().trim().to_string()))
}

/// Speech runs below normal priority so the app being dictated into stays responsive.
fn lower_priority() {
    use windows::Win32::System::Threading::{GetCurrentThread, SetThreadPriority, THREAD_PRIORITY_BELOW_NORMAL};
    unsafe {
        let _ = SetThreadPriority(GetCurrentThread(), THREAD_PRIORITY_BELOW_NORMAL);
    }
}

#[cfg(test)]
mod tests {
    use super::clean;
    #[test]
    fn timeout_grows_with_the_recording() {
        assert_eq!(super::timeout(0).as_secs(), 120);
        assert_eq!(super::timeout(16000 * 600).as_secs(), 120 + 3600, "10 minutes: 62 minutes");
    }

    #[test]
    fn fast_model_words_and_file() {
        let w = |t: &str, join| tinyasr::Word { text: t.into(), start: 0.0, end: 0.0, join };
        assert_eq!(super::join_words([w("Hello,", false), w("world", false), w(".", true)].into_iter()), "Hello, world.");
        assert_eq!(super::join_words(std::iter::empty()), "");
        assert!(super::is_fast(std::path::Path::new(r"D:\m\en-ru-uk.tzf.gz")));
        assert!(!super::is_fast(std::path::Path::new(r"D:\m\ggml-base.en-q5_1.bin")));
    }

    #[test]
    fn drops_non_speech_output() {
        assert_eq!(clean(" [BLANK_AUDIO] "), "");
        assert_eq!(clean("(speaking in foreign language)"), "");
        assert_eq!(clean("..........."), "");
        assert_eq!(clean("Hello (laughs) there."), "Hello (laughs) there.");
        assert_eq!(clean("Meet at 3."), "Meet at 3.");
    }
}
