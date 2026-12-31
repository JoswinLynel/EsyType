# The Fast model (TinyASR), 31 December 2026

EsyType 0.15.0 adds a fourth speech model, **Fast**: Telegram's TinyASR (a Zipformer transducer, 4-bit), English pack `en-ru-uk.tzf.gz` (33.4 MB), pinned to Hugging Face commit `0b8ad96`. Its code is vendored from GitHub `dkaraush/tinyasr` at commit `c2e03f2` (Apache-2.0) in `src-tauri/vendor/tinyasr`. The crates.io release 0.1.0 is GPL-3.0 and is not used. It finds speech with Silero VAD (`resources/silero_vad.onnx`, MIT).

Test PC: Intel i5-11320H (4 cores, 8 threads), 16 GB, no graphics card.

## Accuracy (220 recordings, 4 threads)

The same 210 synthetic sentences in five voices (two Indian English) and 10 LibriSpeech clips as [2026-11-22-product-names.md](2026-11-22-product-names.md), scored with `bench/accuracy/score.py`. Runner: a small program calling TinyASR directly, with beam 4 as in the app. Run on battery; accuracy does not depend on power.

| Model | Ordinary WER | Product-name WER | LibriSpeech WER | Names spelled exactly | Peak memory |
|---|---|---|---|---|---|
| Whisper Tiny | 2.1% | 15.3% | 6.0% | 143 of 250 | 240 MB |
| Whisper Base | 0.8% | 12.1% | 3.8% | 149 of 250 | 310 MB |
| Fast | 1.6% | 9.9% | 3.8% | 166 of 250 | 131 MB |
| Fast with hint phrases | 1.6% | 9.0% | 3.8% | 177 of 250 | 126 MB |

Fast's 8 ordinary errors: "gray" for "grey" (4, American spelling), "plowed" and "flawed" for "clawed" (Indian voices), "Germany" for "Gemini" (2; Base got these wrong too). The app passes the Dictionary hint (off by default) to TinyASR's context biasing.

## Speed (on mains power)

10-second clip (`1320_10s`), 4 threads, three runs: 0.12, 0.13 and 0.27 s to transcribe (Base: about 2.6 s on this PC). The model card says 0.3 s. Loading takes about 0.2 s.

## In the app (e2e test build)

| Test | Result |
|---|---|
| `bench/e2e/fast-e2e.ps1`: loads at start; four dictations into the test's own window; History outcome and text; clipboard put back; silence and noise type nothing; Base and Fast from one folder | 18 of 18. From releasing the keys to the History entry for the 10 s clip: 1.1 s |
| `bench/e2e/fast-switch.mjs`: a damaged download refused and removed; a good one checked (SHA-256), made active and loaded; switching Base / Fast / Base in the running app | 7 of 7 |
| `bench/e2e/meet-transcript-e2e.ps1 -Model fast`: a 102 s talk transcribed in 16 pieces | 5 of 5: WER 1.3%, no doubled words, first line after 6.3 s, never behind |
| `bench/e2e/firstrun-e2e.ps1` (Setup, now with four cards) | 34 of 34 |
| `bench/e2e/clicks-e2e.mjs` | 46 of 46 |
| Unit tests | pass |

Setup's model step is 816 px wide, so the four cards sit in one row without scrolling at the default window size (521 of 551 px used); Settings > Models shows them two by two.

## Limits

- English only; the language setting does not apply to Fast.
- A meeting piece being transcribed by Fast cannot be stopped halfway (pieces are short).
- Tested on one PC.
