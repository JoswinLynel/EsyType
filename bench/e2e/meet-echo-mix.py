"""EsyMeet 9.3 echo test audio. Lays sentences out on one timeline and writes what the PC plays (the "others" voice)
and what a microphone next to the speakers hears: the PC sound later, quieter, with room reverb and noise, plus your
own voice. Usage: meet-echo-mix.py <dir with others-N.wav and you-N.wav> <out dir> [delay_ms]
Writes system.f32 and mic.f32 (16 kHz mono f32) and prints the timeline as JSON."""
import json
import sys
import wave
from pathlib import Path

import numpy as np

RATE = 16000
src, out = Path(sys.argv[1]), Path(sys.argv[2])
delay_ms = int(sys.argv[3]) if len(sys.argv) > 3 else 150


def load(name):
    with wave.open(str(src / name)) as w:
        assert w.getframerate() == RATE and w.getnchannels() == 1 and w.getsampwidth() == 2
        return np.frombuffer(w.readframes(w.getnframes()), dtype="<i2").astype(np.float32) / 32768


# (who, file, start): start in seconds, or "+gap" after the previous item ends. you-3 is said over others-6.
layout = [
    ("others", "others-1.wav", 1.0), ("others", "others-2.wav", "+0.4"), ("others", "others-3.wav", "+0.4"),
    ("you", "you-1.wav", "+2.0"),
    ("others", "others-4.wav", "+2.0"), ("others", "others-5.wav", "+0.4"),
    ("you", "you-2.wav", "+2.0"),
    ("others", "others-6.wav", "+2.0"), ("you", "you-3.wav", "over"), ("others", "others-7.wav", "+0.4"),
]
items, end, last_start = [], 0.0, 0.0
for who, name, at in layout:
    pcm = load(name)
    if at == "over":
        start = last_start + 1.0
    elif isinstance(at, str):
        start = end + float(at)
    else:
        start = at
    items.append((who, name, start, pcm))
    last_start = start
    if at != "over":
        end = start + len(pcm) / RATE
total = int((max(s + len(p) / RATE for _, _, s, p in items) + 2.0) * RATE)

system, own = np.zeros(total, np.float32), np.zeros(total, np.float32)
for who, _, start, pcm in items:
    a = int(start * RATE)
    (system if who == "others" else own)[a:a + len(pcm)] += pcm

# the room: the speakers' sound arrives delay_ms later, with reflections, quieter; your voice is close and louder
echo = np.zeros(total, np.float32)
for extra_ms, g in [(0, 1.0), (23, 0.5), (41, 0.35), (67, 0.2), (110, 0.1)]:
    d = (delay_ms + extra_ms) * RATE // 1000
    echo[d:] += system[:total - d] * g
echo = np.convolve(echo, np.ones(4) / 4, mode="same")  # speakers and room lose the highs
rng = np.random.default_rng(7)
mic = (0.25 * echo + 0.6 * own + rng.normal(0, 0.002, total)).astype(np.float32)

out.mkdir(parents=True, exist_ok=True)
system.astype("<f4").tofile(out / "system.f32")
mic.astype("<f4").tofile(out / "mic.f32")
print(json.dumps([{"who": w, "file": n, "start": round(s, 2), "end": round(s + len(p) / RATE, 2)} for w, n, s, p in items]))
