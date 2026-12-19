//! Start and stop sounds (Mac design: Settings, Recording, Sounds): two short soft tones made here, played on the
//! default output device. Off by default. Nothing is downloaded or stored.
use cpal::traits::{DeviceTrait, HostTrait, StreamTrait};
use std::collections::VecDeque;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{mpsc, Arc, Mutex, OnceLock};

/// The tone for a start (rising) or a stop (falling), as mono samples at `rate`, scaled by `volume` (0 to 1).
pub fn tone(start: bool, rate: u32, volume: f32) -> Vec<f32> {
    let (a, b) = if start { (660.0, 880.0) } else { (880.0, 660.0) };
    let note = (rate as f32 * 0.07) as usize; // 70 ms per note
    let mut out = Vec::with_capacity(note * 2);
    for (k, f) in [a, b].iter().enumerate() {
        for i in 0..note {
            let t = i as f32 / rate as f32;
            let x = (k * note + i) as f32 / (note * 2) as f32;
            let env = (x * std::f32::consts::PI).sin().powf(0.6); // soft in and out, no click
            out.push((2.0 * std::f32::consts::PI * f * t).sin() * env * 0.25 * volume.clamp(0.0, 1.0));
        }
    }
    out
}

/// The speaker, opened once and kept ready but paused: opening it for each tone took about 0.7 s, so the start
/// sound came after the recording had begun. A paused stream holds no audio running, so Windows can still sleep.
struct Out {
    stream: cpal::Stream,
    queue: Arc<Mutex<VecDeque<f32>>>,
    rate: u32,
    device: String,
    broken: Arc<AtomicBool>,
}

fn open() -> Option<Out> {
    trace!("sound: opening");
    let dev = cpal::default_host().default_output_device()?;
    let cfg = dev.default_output_config().ok()?;
    if cfg.sample_format() != cpal::SampleFormat::F32 {
        return None; // shortcut: Windows' shared mode is 32-bit float; other formats stay silent rather than convert
    }
    let (channels, rate) = (cfg.channels() as usize, cfg.sample_rate());
    let queue = Arc::new(Mutex::new(VecDeque::<f32>::new()));
    let broken = Arc::new(AtomicBool::new(false));
    let (q, b) = (queue.clone(), broken.clone());
    let stream = dev
        .build_output_stream(
            cfg.into(),
            move |data: &mut [f32], _| {
                let mut q = q.lock().unwrap_or_else(|e| e.into_inner());
                #[cfg(feature = "e2e")]
                {
                    static SAID: AtomicBool = AtomicBool::new(false);
                    if q.is_empty() {
                        SAID.store(false, Ordering::Relaxed);
                    } else if !SAID.swap(true, Ordering::Relaxed) {
                        trace!("sound: first samples out");
                    }
                }
                for frame in data.chunks_mut(channels) {
                    let v = q.pop_front().unwrap_or(0.0);
                    frame.iter_mut().for_each(|s| *s = v);
                }
            },
            move |_| b.store(true, Ordering::Relaxed), // unplugged or changed: opened again for the next tone
            None,
        )
        .ok()?;
    stream.pause().ok()?;
    trace!("sound: ready");
    Some(Out { stream, queue, rate, device: name(&dev), broken })
}

fn name(d: &cpal::Device) -> String {
    d.description().map(|x| x.name().to_string()).unwrap_or_default()
}

fn sender() -> &'static Mutex<mpsc::Sender<Option<(bool, f32)>>> {
    static TX: OnceLock<Mutex<mpsc::Sender<Option<(bool, f32)>>>> = OnceLock::new();
    TX.get_or_init(|| {
        let (tx, rx) = mpsc::channel::<Option<(bool, f32)>>();
        std::thread::spawn(move || {
            let mut out: Option<Out> = None;
            for job in rx {
                // Still the default speaker and working? Otherwise (headphones plugged in, device gone) open it again.
                let now = cpal::default_host().default_output_device().map(|d| name(&d));
                if out.as_ref().is_some_and(|o| o.broken.load(Ordering::Relaxed) || Some(&o.device) != now.as_ref()) {
                    out = None;
                }
                if out.is_none() {
                    out = open();
                }
                let (Some(o), Some((start, volume))) = (out.as_ref(), job) else { continue }; // None: only open it
                let samples = tone(start, o.rate, volume);
                let ms = samples.len() as u64 * 1000 / o.rate.max(1) as u64;
                o.queue.lock().unwrap_or_else(|e| e.into_inner()).extend(samples);
                trace!("sound: play");
                if o.stream.play().is_ok() {
                    std::thread::sleep(std::time::Duration::from_millis(ms + 150));
                }
                let _ = o.stream.pause();
                o.queue.lock().unwrap_or_else(|e| e.into_inner()).clear();
            }
        });
        Mutex::new(tx)
    })
}

/// Opens the speaker in the background, so the first tone is as quick as the rest.
pub fn warm() {
    let _ = sender().lock().unwrap_or_else(|e| e.into_inner()).send(None);
}

/// Plays the tone without waiting; a missing or busy speaker is ignored (sounds are a nicety).
pub fn play(start: bool, volume: f32) {
    if volume <= 0.0 {
        return;
    }
    let _ = sender().lock().unwrap_or_else(|e| e.into_inner()).send(Some((start, volume)));
}

#[cfg(test)]
mod tests {
    #[test]
    fn tones_are_short_soft_and_silent_at_zero() {
        let t = super::tone(true, 48_000, 1.0);
        assert_eq!(t.len(), 2 * 3360, "two notes of 70 ms");
        assert!(t.iter().all(|v| v.abs() <= 0.25), "soft");
        assert!(t[0].abs() < 0.01 && t[t.len() - 1].abs() < 0.01, "fades in and out");
        assert!(super::tone(false, 48_000, 0.0).iter().all(|v| *v == 0.0));
    }
}
