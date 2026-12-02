//! EsyMeet capture (plan 8.1): your microphone and the PC's sound (WASAPI loopback of the default output) at the same
//! time, each written as 16 kHz mono f32 to its own temporary file on one shared timeline.
//!
//! - **One clock.** Each chunk is placed by the moment Windows says its first sample was captured (WASAPI's
//!   performance-counter position, which cpal passes as the capture timestamp), not by when it reached EsyType, so
//!   Windows' buffering does not shift it. Windows sends no loopback data while nothing plays, so when a source falls
//!   more than `PAD_AFTER` behind, silence is written up to its next chunk. Sample N of either file is therefore
//!   N / 16000 s after `start`, for both sources.
//! - **Devices.** Every `CHECK` the capture thread compares the Windows default devices with the open ones; a change
//!   (headphones plugged in) or a stream error reopens that source. A source that cannot open (microphone unplugged)
//!   is "lost" and retried; the other keeps going, and the lost one is filled with silence when it comes back.
//! - **Temporary files.** Each source is flushed to disk about once a second, so a crash loses at most that much.
//! - **Silence keeps up.** While a source sends nothing, its writer fills in silence up to `KEEP_UP` behind the clock,
//!   so a live reader of the file always sees both sources advance.
//! - The cpal callbacks only copy samples into a channel; resampling and writing happen on one writer thread per source.
//!
//! - **Pieces** (in the app, plan 8.3): each source's file is cut every `piece_secs` into `<src>-00000.f32`,
//!   `<src>-00001.f32`, …, each exactly that long except the last, so piece N starts at N × piece_secs on the timeline.
//!   The probe (`bench/meet-capture`) writes one file per source instead.
//! - **Bounded queue:** a callback never waits. If a writer falls more than `QUEUE` chunks behind (a stalled disk),
//!   new chunks are dropped and counted (`dropped`), so memory cannot grow.
use cpal::traits::{DeviceTrait, HostTrait, StreamTrait};
use cpal::{FromSample, SizedSample};
use std::io::Write;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, AtomicU32, Ordering};
use std::sync::mpsc::{self, Receiver, RecvTimeoutError, Sender, SyncSender};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

pub const RATE: f64 = 16000.0;
/// A source this far behind the clock gets silence up to it (loopback is silent while nothing plays).
const PAD_AFTER: f64 = 0.1;
/// How often the default devices are compared with the open ones. Stream errors are checked every 100 ms.
const CHECK: Duration = Duration::from_secs(2);
/// Chunks waiting per source (about 10 ms each, so about 40 s of audio) before new ones are dropped.
const QUEUE: usize = 4000;
/// While a source sends nothing, its file is kept this close behind the clock with silence. Chunks arrive 10-30 ms
/// after their audio, so they still land where they belong.
const KEEP_UP: Duration = Duration::from_millis(500);

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Source {
    Mic,
    System,
}

impl Source {
    pub fn name(self) -> &'static str {
        match self {
            Source::Mic => "mic",
            Source::System => "system",
        }
    }
}

#[derive(Clone, Debug, Default)]
pub struct Stats {
    pub device: String,
    /// The device's own rate and channels.
    pub format: String,
    /// 16 kHz samples in the file, including padding.
    pub samples: u64,
    /// Of those, silence written from the clock.
    pub padded: u64,
    /// Pads while the source was open and live: for the microphone these are real gaps (it always delivers).
    pub gaps: u32,
    pub reopens: u32,
    /// Discontinuities Windows flagged in the data (some samples may be missing); the stream carries on.
    pub xruns: u32,
    /// Chunks dropped because the writer was more than `QUEUE` chunks behind. Expected 0.
    pub dropped: u32,
    /// Chunks whose place on the timeline was already filled (the file was more than `PAD_AFTER` past it, which
    /// needs a chunk to arrive more than `KEEP_UP` late): appended, so they sit later than they were heard. Expected 0.
    pub late: u32,
    /// Open and delivering.
    pub live: bool,
    /// RMS of the latest chunk, 0..1.
    pub level: f32,
    /// What happened to the device, with seconds since start.
    pub events: Vec<String>,
}

pub struct Capture {
    stop: Arc<AtomicBool>,
    thread: Option<std::thread::JoinHandle<()>>,
    stats: Arc<Mutex<[Stats; 2]>>,
    pub start: Instant,
}

impl Capture {
    pub fn stats(&self) -> [Stats; 2] {
        self.stats.lock().unwrap().clone()
    }
    /// Stops both sources and pads each file to the same end, so both cover start..stop.
    pub fn stop(mut self) -> [Stats; 2] {
        self.stop.store(true, Ordering::SeqCst);
        if let Some(t) = self.thread.take() {
            let _ = t.join();
        }
        self.stats()
    }
}

/// What the writers hand on as they write (EsyMeet 9.1): the source, the timeline position of the first sample, the
/// samples (silence filled in included, so the timeline has no holes).
pub type Tap = Sender<(Source, u64, Vec<f32>)>;

/// Starts capturing into `dir`. `mic`: a device name, or None for the Windows default. `piece_secs`: cut each source
/// into pieces of that length (`mic-00000.f32`, …), or None for one file per source (`mic.f32`, `system.f32`).
/// `tap`: also hand every written sample on (the meeting segmenter). Fails only if neither source can be opened.
pub fn start(dir: &Path, mic: Option<String>, piece_secs: Option<u32>, tap: Option<Tap>) -> Result<Capture, String> {
    std::fs::create_dir_all(dir).map_err(|e| e.to_string())?;
    let start = Instant::now();
    let stop = Arc::new(AtomicBool::new(false));
    let stats = Arc::new(Mutex::new([Stats::default(), Stats::default()]));
    let (ready_tx, ready_rx) = mpsc::channel::<bool>();
    let (s2, st2, d2) = (stop.clone(), stats.clone(), dir.to_path_buf());
    let thread = std::thread::spawn(move || run(&d2, mic, piece_secs, tap, start, s2, st2, ready_tx));
    match ready_rx.recv() {
        Ok(true) => Ok(Capture { stop, thread: Some(thread), stats, start }),
        _ => {
            let _ = thread.join();
            Err("Neither the microphone nor the PC's sound could be opened.".into())
        }
    }
}

/// A chunk from a callback: mono samples, the device rate (0: none, a padding or end marker), and when its first
/// sample was captured.
type Chunk = (Vec<f32>, u32, Instant);

/// Counted by a source's callbacks, across reopens.
#[derive(Default)]
struct Counters {
    xruns: AtomicU32,
    dropped: AtomicU32,
}

/// An open source: its stream lives on its own holder thread (see `open`); dropping this closes it.
struct Open {
    stop: Option<Sender<()>>,
    holder: Option<std::thread::JoinHandle<()>>,
    device: String,
    /// The stream's error, if cpal reported one that stops it.
    failed: Arc<Mutex<Option<String>>>,
}

impl Drop for Open {
    fn drop(&mut self) {
        drop(self.stop.take()); // the holder wakes, drops the stream and ends
        if let Some(h) = self.holder.take() {
            let _ = h.join();
        }
    }
}

/// The capture thread: watches the devices and decides when to reopen. Each stream lives on its own holder thread
/// (cpal streams stay on the thread that made them; see `open`).
#[allow(clippy::too_many_arguments)]
fn run(dir: &Path, mic: Option<String>, piece_secs: Option<u32>, tap: Option<Tap>, start: Instant, stop: Arc<AtomicBool>, stats: Arc<Mutex<[Stats; 2]>>, ready: Sender<bool>) {
    let mut writers = Vec::new();
    let mut opens: [Option<Open>; 2] = [None, None];
    let mut senders = Vec::new();
    let xruns = [Arc::new(Counters::default()), Arc::new(Counters::default())]; // per source, across reopens
    for src in [Source::Mic, Source::System] {
        let (tx, rx) = mpsc::sync_channel::<Chunk>(QUEUE);
        senders.push(tx);
        let (out, st, t) = (Pieces::new(dir, src, piece_secs), stats.clone(), tap.clone());
        writers.push(std::thread::spawn(move || write(src, rx, out, t, start, st)));
    }
    drop(tap);
    // Test builds only: the PC sound (and, for the echo test, the microphone) comes from a file at real-time pace instead
    // of the device, so a test can play a known talk without sound.
    #[cfg(feature = "e2e")]
    let test = [("ESYTYPE_TEST_MEET_MIC_FILE", 0), ("ESYTYPE_TEST_MEET_SYSTEM_FILE", 1)]
        .map(|(k, i)| std::env::var(k).ok().map(|f| test_feed(&f, senders[i].clone(), start, stop.clone(), &stats, i)).is_some());
    #[cfg(not(feature = "e2e"))]
    let test = [false; 2];
    let note = |i: usize, what: String| {
        let mut s = stats.lock().unwrap();
        s[i].events.push(format!("{:.1} s: {what}", start.elapsed().as_secs_f64()));
    };
    // Why each source last failed to open: a lost device is retried every CHECK, but logged only when the reason changes.
    let mut last_fail: [Option<String>; 2] = [None, None];
    for (i, src) in [Source::Mic, Source::System].into_iter().enumerate() {
        if test[i] {
            continue;
        }
        match open(src, mic.as_deref(), &senders[i], &xruns[i], &stats, i) {
            Ok(o) => {
                note(i, format!("opened {}", o.device));
                opens[i] = Some(o);
            }
            Err(e) => {
                note(i, format!("could not open: {e}"));
                last_fail[i] = Some(e);
            }
        }
    }
    let _ = ready.send(opens.iter().any(|o| o.is_some()) || test.contains(&true));
    let mut last_check = Instant::now();
    while !stop.load(Ordering::SeqCst) {
        std::thread::sleep(Duration::from_millis(100));
        // A stream error is acted on at once (a device unplugged); the default devices are compared every CHECK.
        let devices = last_check.elapsed() >= CHECK;
        if devices {
            last_check = Instant::now();
        }
        {
            let mut s = stats.lock().unwrap();
            for i in 0..2 {
                s[i].xruns = xruns[i].xruns.load(Ordering::Relaxed);
                s[i].dropped = xruns[i].dropped.load(Ordering::Relaxed);
            }
        }
        for (i, src) in [Source::Mic, Source::System].into_iter().enumerate() {
            if test[i] {
                continue;
            }
            let failed = opens[i].as_ref().and_then(|o| o.failed.lock().unwrap().clone());
            if failed.is_none() && !devices {
                continue;
            }
            let wanted = if devices || failed.is_some() { default_name(src, mic.as_deref()) } else { None };
            let why = match (&opens[i], failed) {
                (Some(_), Some(e)) => Some(format!("stream error ({e})")),
                (None, _) => wanted.as_ref().map(|_| "device available again".to_string()),
                (Some(o), None) if wanted.as_deref() != Some(o.device.as_str()) => Some(format!("default device is now {}", wanted.clone().unwrap_or_else(|| "none".into()))),
                _ => None,
            };
            if let Some(why) = why {
                opens[i] = None; // drop the old stream before opening the new one
                match open(src, mic.as_deref(), &senders[i], &xruns[i], &stats, i) {
                    Ok(o) => {
                        note(i, format!("{why}; reopened {}", o.device));
                        opens[i] = Some(o);
                        last_fail[i] = None;
                        let mut s = stats.lock().unwrap();
                        s[i].live = true;
                        s[i].reopens += 1;
                    }
                    Err(e) => {
                        stats.lock().unwrap()[i].live = false;
                        if last_fail[i].as_deref() != Some(e.as_str()) {
                            note(i, format!("{why}; lost, retrying every {} s: {e}", CHECK.as_secs()));
                        }
                        last_fail[i] = Some(e);
                    }
                }
            }
        }
    }
    drop(opens);
    {
        let mut s = stats.lock().unwrap();
        for i in 0..2 {
            s[i].xruns = xruns[i].xruns.load(Ordering::Relaxed);
            s[i].dropped = xruns[i].dropped.load(Ordering::Relaxed);
        }
    }
    let end = Instant::now();
    for tx in &senders {
        let _ = tx.send((Vec::new(), 0, end)); // an empty chunk at the end time: pads the file to the end
    }
    drop(senders);
    for w in writers {
        let _ = w.join();
    }
}

fn default_name(src: Source, mic: Option<&str>) -> Option<String> {
    let host = cpal::default_host();
    match src {
        Source::Mic => {
            if let Some(name) = mic {
                if let Ok(mut ds) = host.input_devices() {
                    if ds.any(|d| crate::audio::device_name(&d) == name) {
                        return Some(name.to_string());
                    }
                }
            }
            host.default_input_device().map(|d| crate::audio::device_name(&d))
        }
        Source::System => host.default_output_device().map(|d| crate::audio::device_name(&d)),
    }
}

/// Opens one source on a new holder thread, which keeps the stream until the `Open` is dropped, so every (re)open starts
/// with clean per-thread COM state. (On its own this did not fix reopening after a device change; opening the real
/// device does, see `open_here`.) The error names the step that failed and the device, for the events log.
fn open(src: Source, mic: Option<&str>, tx: &SyncSender<Chunk>, xruns: &Arc<Counters>, stats: &Arc<Mutex<[Stats; 2]>>, i: usize) -> Result<Open, String> {
    let (ready_tx, ready_rx) = mpsc::channel::<Result<(String, String), String>>();
    let (stop_tx, stop_rx) = mpsc::channel::<()>();
    let failed = Arc::new(Mutex::new(None));
    let (mic, tx, xruns, f2) = (mic.map(str::to_string), tx.clone(), xruns.clone(), failed.clone());
    let holder = std::thread::spawn(move || match open_here(src, mic.as_deref(), &tx, &xruns, &f2) {
        Ok((stream, name, format)) => {
            let _ = ready_tx.send(Ok((name, format)));
            let _ = stop_rx.recv(); // until the Open is dropped (or the capture ends)
            drop(stream);
        }
        Err(e) => {
            let _ = ready_tx.send(Err(e));
        }
    });
    let (name, format) = match ready_rx.recv() {
        Ok(Ok(r)) => r,
        Ok(Err(e)) => {
            let _ = holder.join();
            return Err(e);
        }
        Err(_) => return Err("the opening thread stopped unexpectedly".into()),
    };
    let mut s = stats.lock().unwrap();
    s[i].device = name.clone();
    s[i].format = format;
    s[i].live = true;
    Ok(Open { stop: Some(stop_tx), holder: Some(holder), device: name, failed })
}

/// Opens and starts the stream on the calling thread: (stream, device name, format text).
fn open_here(src: Source, mic: Option<&str>, tx: &SyncSender<Chunk>, xruns: &Arc<Counters>, failed: &Arc<Mutex<Option<String>>>) -> Result<(cpal::Stream, String, String), String> {
    let host = cpal::default_host();
    // cpal's default device is a virtual one, activated by `ActivateAudioInterfaceAsync`. After Windows invalidates a
    // stream on it, that activation failed for the rest of the process ("Cannot change thread mode after it is set";
    // measured with Bluetooth earbuds, 25 Nov), even from a fresh thread. So the current default is looked up by name
    // and the matching real device opened instead; the virtual one is only the fallback.
    let (default, real) = match src {
        Source::Mic => (host.default_input_device(), host.input_devices().ok().map(|d| d.collect::<Vec<_>>())),
        Source::System => (host.default_output_device(), host.output_devices().ok().map(|d| d.collect::<Vec<_>>())),
    };
    let wanted = match src {
        Source::Mic => mic.map(str::to_string).or_else(|| default.as_ref().map(crate::audio::device_name)),
        Source::System => default.as_ref().map(crate::audio::device_name),
    };
    let device = wanted
        .as_deref()
        .and_then(|w| real.into_iter().flatten().find(|d| crate::audio::device_name(d) == w))
        .or(default)
        .ok_or("no default device")?;
    let name = crate::audio::device_name(&device);
    // Loopback: an input stream on the output device, in the output's own format.
    let config = match src {
        Source::Mic => device.default_input_config(),
        Source::System => device.default_output_config(),
    }
    .map_err(|e| format!("{name}: format: {e}"))?;
    let (rate, channels) = (config.sample_rate(), config.channels() as usize);
    let cfg: cpal::StreamConfig = config.clone().into();
    let format = format!("{rate} Hz, {channels} ch, {:?}", config.sample_format());
    let stream = match config.sample_format() {
        cpal::SampleFormat::F32 => build::<f32>(&device, cfg, channels, rate, tx.clone(), failed.clone(), xruns.clone()),
        cpal::SampleFormat::I16 => build::<i16>(&device, cfg, channels, rate, tx.clone(), failed.clone(), xruns.clone()),
        cpal::SampleFormat::I32 => build::<i32>(&device, cfg, channels, rate, tx.clone(), failed.clone(), xruns.clone()),
        cpal::SampleFormat::U16 => build::<u16>(&device, cfg, channels, rate, tx.clone(), failed.clone(), xruns.clone()),
        f => Err(format!("unsupported sample format {f:?}")),
    }
    .map_err(|e| format!("{name} ({format}): open stream: {e}"))?;
    stream.play().map_err(|e| format!("{name} ({format}): start stream: {e}"))?;
    Ok((stream, name, format))
}

fn build<T: SizedSample + Send + 'static>(device: &cpal::Device, cfg: cpal::StreamConfig, channels: usize, rate: u32, tx: SyncSender<Chunk>, failed: Arc<Mutex<Option<String>>>, xruns: Arc<Counters>) -> Result<cpal::Stream, String>
where
    f32: FromSample<T>,
{
    let xr = xruns.clone();
    device
        .build_input_stream(
            cfg,
            move |data: &[T], info: &cpal::InputCallbackInfo| {
                let mono: Vec<f32> = data.chunks(channels).map(|f| f.iter().map(|s| s.to_sample::<f32>()).sum::<f32>() / channels as f32).collect();
                // Windows' capture time of the first sample, as an age back from now (both on the performance counter).
                let ts = info.timestamp();
                let captured = Instant::now().checked_sub(ts.callback.duration_since(ts.capture)).unwrap_or_else(Instant::now);
                // Never wait in the audio callback: a full queue drops the chunk, and it is counted.
                if tx.try_send((mono, rate, captured)).is_err() {
                    xruns.dropped.fetch_add(1, Ordering::Relaxed);
                }
            },
            // An overrun, or Windows moving the stream to another device by itself, does not stop the stream.
            move |e: cpal::Error| match e.kind() {
                cpal::ErrorKind::Xrun | cpal::ErrorKind::DeviceChanged | cpal::ErrorKind::RealtimeDenied => {
                    xr.xruns.fetch_add(1, Ordering::Relaxed);
                }
                _ => *failed.lock().unwrap() = Some(e.to_string()),
            },
            None,
        )
        .map_err(|e| e.to_string())
}

/// One source's writer: resamples to 16 kHz, pads from the clock, appends to the file.
fn write(src: Source, rx: Receiver<Chunk>, mut out: Pieces, tap: Option<Tap>, start: Instant, stats: Arc<Mutex<[Stats; 2]>>) {
    let i = src as usize;
    let hand_on = |at: u64, v: &[f32]| {
        if let (Some(t), false) = (&tap, v.is_empty()) {
            let _ = t.send((src, at, v.to_vec()));
        }
    };
    let mut rs: Option<(u32, Resampler)> = None;
    let (mut written, mut last_flush, mut reopens) = (0u64, Instant::now(), 0u32);
    loop {
        let (chunk, rate, at) = match rx.recv_timeout(Duration::from_millis(250)) {
            Ok(c) => c,
            // Nothing arrived (loopback is silent while nothing plays): fill in silence up to KEEP_UP behind the clock.
            Err(RecvTimeoutError::Timeout) => (Vec::new(), 0, Instant::now().checked_sub(KEEP_UP).unwrap_or(start)),
            Err(RecvTimeoutError::Disconnected) => break,
        };
        if rate != 0 && rs.as_ref().map_or(true, |(r, _)| *r != rate) {
            rs = Some((rate, Resampler::new(rate as f64))); // a reopened device may have another rate
        }
        let samples = rs.as_mut().map(|(_, r)| r.push(&chunk)).unwrap_or_default();
        // Where this chunk starts on the clock; pad if the file is behind it.
        let due = (at.duration_since(start).as_secs_f64() * RATE) as i64;
        let behind = due - written as i64;
        let mut s = stats.lock().unwrap();
        if !chunk.is_empty() && (behind as f64) < -PAD_AFTER * RATE {
            s[i].late += 1;
        }
        if behind as f64 > PAD_AFTER * RATE {
            // Padding on an open microphone is a real gap: it always delivers. (Not at the start or across a reopen.)
            if src == Source::Mic && s[i].live && written > 0 && s[i].reopens == reopens {
                s[i].gaps += 1;
            }
            let pad = vec![0.0; behind as usize];
            out.write(&pad);
            hand_on(written, &pad);
            written += behind as u64;
            s[i].padded += behind as u64;
        }
        out.write(&samples);
        hand_on(written, &samples);
        written += samples.len() as u64;
        s[i].samples = written;
        reopens = s[i].reopens;
        // The level follows speech at once and falls back over about 0.15 s, so a meter that reads it now and then moves
        // smoothly instead of catching single quiet moments. Silence (nothing arrived) falls back too.
        let (rms, secs) = if samples.is_empty() { (0.0, 0.25) } else { ((samples.iter().map(|v| v * v).sum::<f32>() / samples.len() as f32).sqrt(), samples.len() as f32 / RATE as f32) };
        s[i].level = rms.max(s[i].level * (-secs / 0.15).exp());
        drop(s);
        if last_flush.elapsed() > Duration::from_secs(1) {
            let _ = out.flush();
            last_flush = Instant::now();
        }
    }
    let _ = out.flush();
}

/// Test builds only: feeds a 16 kHz f32 file as source `i` (0 microphone, 1 PC sound), 10 ms at a time at real-time
/// pace, as if captured then.
/// `ESYTYPE_TEST_MEET_LOOP=1` plays it again and again (a meeting that never ends, for timing).
#[cfg(feature = "e2e")]
fn test_feed(file: &str, tx: SyncSender<Chunk>, start: Instant, stop: Arc<AtomicBool>, stats: &Arc<Mutex<[Stats; 2]>>, i: usize) {
    let pcm: Vec<f32> = std::fs::read(file).unwrap_or_default().chunks_exact(4).map(|b| f32::from_le_bytes([b[0], b[1], b[2], b[3]])).collect();
    {
        let mut s = stats.lock().unwrap();
        s[i].device = "Test audio".into();
        s[i].format = "16000 Hz, 1 ch, F32".into();
        s[i].live = true;
    }
    let again = std::env::var("ESYTYPE_TEST_MEET_LOOP").is_ok();
    std::thread::spawn(move || {
        let mut k: u64 = 0;
        loop {
            for c in pcm.chunks(160) {
                if stop.load(Ordering::SeqCst) {
                    return;
                }
                let at = start + Duration::from_millis(10 * k);
                if let Some(wait) = at.checked_duration_since(Instant::now()) {
                    std::thread::sleep(wait);
                }
                let _ = tx.try_send((c.to_vec(), 16000, at));
                k += 1;
            }
            if !again {
                return;
            }
        }
    });
}

/// A source's output: one file, or pieces of a fixed length on the shared timeline.
struct Pieces {
    dir: PathBuf,
    src: Source,
    /// Samples per piece; None: one file.
    len: Option<u64>,
    index: u64,
    in_piece: u64,
    out: Option<std::io::BufWriter<std::fs::File>>,
}

impl Pieces {
    fn new(dir: &Path, src: Source, piece_secs: Option<u32>) -> Self {
        Pieces { dir: dir.to_path_buf(), src, len: piece_secs.map(|s| s as u64 * RATE as u64), index: 0, in_piece: 0, out: None }
    }

    /// The file sample `index` × piece length starts: `<src>-<index>.f32`, or `<src>.f32` without pieces.
    pub fn name(src: Source, piece: Option<u64>) -> String {
        match piece {
            Some(i) => format!("{}-{i:05}.f32", src.name()),
            None => format!("{}.f32", src.name()),
        }
    }

    fn write(&mut self, mut v: &[f32]) {
        while !v.is_empty() {
            if self.out.is_none() {
                let name = Self::name(self.src, self.len.map(|_| self.index));
                self.out = std::fs::File::create(self.dir.join(name)).ok().map(|f| std::io::BufWriter::with_capacity(64 * 1024, f));
                self.in_piece = 0;
            }
            let room = self.len.map_or(v.len() as u64, |l| l - self.in_piece) as usize;
            let (now, rest) = v.split_at(room.min(v.len()));
            if let Some(o) = self.out.as_mut() {
                let bytes: Vec<u8> = now.iter().flat_map(|x| x.to_le_bytes()).collect();
                let _ = o.write_all(&bytes);
            }
            self.in_piece += now.len() as u64;
            v = rest;
            if self.len.is_some_and(|l| self.in_piece >= l) {
                if let Some(mut o) = self.out.take() {
                    let _ = o.flush(); // a finished piece is complete on disk
                }
                self.index += 1;
            }
        }
    }

    fn flush(&mut self) {
        if let Some(o) = self.out.as_mut() {
            let _ = o.flush();
        }
    }
}

/// Box-filter downsampling to 16 kHz that carries its position across chunks, so chunk edges add no drift.
struct Resampler {
    ratio: f64,
    pending: Vec<f32>,
    /// Position of the next output sample in `pending`, in input samples.
    pos: f64,
}

impl Resampler {
    fn new(rate: f64) -> Self {
        Resampler { ratio: rate / RATE, pending: Vec::new(), pos: 0.0 }
    }
    fn push(&mut self, input: &[f32]) -> Vec<f32> {
        if (self.ratio - 1.0).abs() < 1e-9 {
            return input.to_vec();
        }
        self.pending.extend_from_slice(input);
        let mut out = Vec::with_capacity((input.len() as f64 / self.ratio) as usize + 1);
        while self.pos + self.ratio <= self.pending.len() as f64 {
            let (a, b) = (self.pos as usize, ((self.pos + self.ratio) as usize).max(self.pos as usize + 1));
            out.push(self.pending[a..b].iter().sum::<f32>() / (b - a) as f32);
            self.pos += self.ratio;
        }
        let used = self.pos as usize;
        self.pending.drain(..used);
        self.pos -= used as f64;
        out
    }
}

#[cfg(test)]
mod tests {
    use super::Resampler;
    #[test]
    fn pieces_are_cut_on_the_timeline() {
        let dir = std::env::temp_dir().join(format!("esytype-pieces-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let mut p = super::Pieces::new(&dir, super::Source::Mic, Some(1)); // 1 s = 16000 samples
        for len in [10_000, 10_000, 20_000, 3_000] {
            p.write(&vec![0.25; len]);
        }
        p.flush();
        let size = |n: &str| std::fs::metadata(dir.join(n)).map(|m| m.len() / 4).unwrap_or(0);
        assert_eq!((size("mic-00000.f32"), size("mic-00001.f32"), size("mic-00002.f32")), (16_000, 16_000, 11_000));
        let mut one = super::Pieces::new(&dir, super::Source::System, None);
        one.write(&vec![0.5; 40_000]);
        one.flush();
        assert_eq!(size("system.f32"), 40_000);
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn resampler_keeps_length_across_chunks() {
        // 44.1 kHz in uneven chunks: one second in gives one second out (within a sample), and DC stays DC
        let mut r = Resampler::new(44100.0);
        let mut n = 0;
        for len in [441, 1000, 37, 2000, 40622] {
            let y = r.push(&vec![0.5; len]);
            assert!(y.iter().all(|v| (v - 0.5).abs() < 1e-6));
            n += y.len();
        }
        assert!((n as i64 - 16000).abs() <= 1, "{n}");
        let mut r = Resampler::new(48000.0);
        assert_eq!(r.push(&vec![0.0; 480]).len(), 160);
    }
}
