# tinyasr (vendored)

The speech recognizer behind EsyType's Fast model. Copied unchanged from https://github.com/dkaraush/tinyasr at commit
c2e03f26442ab2e4b9e14c3919a85eede2f86d84 (29 Dec 2026), the first release under the Apache License 2.0 (LICENSE).
Copied rather than taken from crates.io, whose tinyasr 0.1.0 is the earlier GPL-3.0-or-later version.
Only src/, Cargo.toml (its release profile and README entries removed, one lint allowed) and LICENSE are kept.
The model itself (en-ru-uk.tzf.gz, trained by Telegram on YODAS, CC BY 3.0) is downloaded by the app from
https://huggingface.co/TelegramMessenger/TinyASR and checked against its SHA-256. resources/silero_vad.onnx (Silero VAD v5, MIT licence, from the same
commit) is installed with EsyType, because TinyASR needs it to find the speech.
