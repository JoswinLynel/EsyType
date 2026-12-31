<p align="center"><img src="src-tauri/icons/128x128.png" width="96" alt="EsyType icon"></p>

<h1 align="center">EsyType.</h1>

<p align="center"><b>Private voice dictation for Windows, by EsyAI.</b><br>
Hold a shortcut, speak, release. Your words are turned into text on your own PC and typed wherever your cursor is.<br>
No account, no cloud, no subscription, no usage limit.</p>

<p align="center"><a href="https://github.com/JoswinLynel/EsyType/raw/main/download/EsyType_0.16.0_x64-setup.exe"><b>⬇ Download EsyType 0.16.0 for Windows</b></a> (8.1 MB, 64-bit Windows 10 or 11)<br>
On a Mac? <a href="https://github.com/JoswinLynel/EsyType/releases/download/v0.16.0/EsyType-0.7.4.dmg"><b>⬇ Download EsyType 0.7.4 for Mac</b></a> (10 MB, macOS 14 or later) · <a href="https://github.com/niksom406/EsyType">Mac repository</a></p>

![EsyType: hold the shortcut, speak, release](docs/images/dictation-0.13.2.png)

## Install

1. Download [`EsyType_0.16.0_x64-setup.exe`](https://github.com/JoswinLynel/EsyType/raw/main/download/EsyType_0.16.0_x64-setup.exe). The link downloads it straight away.
2. Run it. The installer is not code-signed yet, so Windows SmartScreen may say "Windows protected your PC": choose **More info**, then **Run anyway**.
3. EsyType installs for your Windows account only. No administrator rights are needed.
4. On first start, EsyType asks you to pick a speech model (Fast is recommended) and downloads it once. After that it works fully offline.

SHA-256 of the installer: `24a2ad02aee3a00ebe062eb7edca5f4e5cb0dce6657a926c682fe05c45464a8d`

### On a Mac

EsyType for Mac is its own app, built in its own repository: **[github.com/niksom406/EsyType](https://github.com/niksom406/EsyType)** (MIT licence). Its newest version is always on [its Releases page](https://github.com/niksom406/EsyType/releases/latest); a copy of 0.7.4 is attached to this repository's [v0.16.0 release](https://github.com/JoswinLynel/EsyType/releases/tag/v0.16.0).

1. Download `EsyType-0.7.4.dmg` (SHA-256 `d1c58850d2258688bdcb26968fdc4b1d5f189376d13ec5be272a59b864b8f41d`), open it and drag **EsyType** into **Applications**.
2. It is not notarised by Apple yet, so the first time macOS refuses to open it: open **System Settings ▸ Privacy & Security**, click **Open Anyway** next to EsyType and confirm. Once per version.
3. The welcome guide asks for the microphone, Accessibility (to type) and, for the Right ⌥ hold key only, Input Monitoring, then downloads a speech model.

On the Mac, hold **Right ⌥** to dictate, or press **⌃⌥Space** for hands-free. The rest of this page describes the Windows app.

### Removing EsyType

To remove it: Windows Settings → Apps → EsyType → Uninstall. Tick "Also delete my settings, History, notes and downloaded speech models" if you want nothing left behind: that also removes meeting audio still waiting to be transcribed, kept dictations, the problem log and the app icon cache. Unticked, all of it stays for a reinstall.

## Quick start

1. **Click into any text field**: an email, a chat, Word, a browser, a code editor.
2. **Hold `Ctrl+Space` and speak.** The recording pill appears at the bottom of the screen at once and shows your voice level.
3. **Let go.** Your speech is transcribed **on your PC** by [whisper.cpp](https://github.com/ggerganov/whisper.cpp), or by [TinyASR](https://github.com/dkaraush/tinyasr) with the Fast model (a voice-activity detector, Silero VAD, skips silence). EsyType tidies the text, applies your Dictionary, Snippets and the style for that app, and types it **into the window you started in**.
4. **Check it.** The pill says where the text went, with **Undo** for 60 seconds. If that window has gone, the text is copied instead and the pill tells you.

Prefer not to hold a key? Press **`Ctrl+Shift+Space`** to dictate hands-free, then press it again (or the pill's stop button) to finish. **`Esc`** always cancels.

## The recording pill

<p align="center">
  <img src="docs/images/pill-recording-0.14.2.png" alt="The pill while recording hands-free: voice level, Hands-free, the time, Stop and Cancel" width="520"><br>
  <img src="docs/images/pill-typed-0.14.2.png" alt="The pill after typing into Notepad, with Undo" width="520">
</p>

A small capsule at the bottom of the screen is all you see while you dictate. It never takes the keyboard from the window you are typing in.

| The pill shows | What it means |
|---|---|
| **Red dot, moving bars and a timer** | Recording. The bars are your voice level, so you can see the microphone hears you. **Hands-free** and a **stop** button appear in hands-free mode. **×** (or `Esc`) cancels: nothing is typed. |
| **Transcribing…**, then **Typing…** | Your speech is being turned into text on your PC, then typed. |
| **Typed · Notepad** with **Undo** | Typed into that program. **Undo** (or `Ctrl+Alt+Z`) takes it back. |
| **Typed · cleaned** with **Original** | Clean mode tidied what you said. **Original** copies, or **Use original** puts back, exactly what was heard. |
| **Copied. Press Ctrl+V to paste** | No text field was ready, so nothing was typed somewhere unexpected: the text is on the clipboard. |
| **Not typed** with **Copy** | The program did not take the text; **Copy** puts it on the clipboard. |
| **Amber dot and a message** | Something needs you, such as "No speech heard" or a blocked microphone, with what to do. |
| **Default mic** | The microphone you chose in Settings is not connected, so the Windows default is used. |

The pill is frosted glass while Windows' Transparency effects are on, and solid otherwise; how see-through it is can be set in Settings > General.

## Keyboard shortcuts

| Shortcut | What it does |
|---|---|
| Hold `Ctrl+Space` | Push to talk: dictate while held |
| `Ctrl+Shift+Space` | Hands-free: press to start, press again to stop |
| Hold `Right Ctrl`, `Right Alt` or `Right Shift` | One-key push to talk (optional; tap twice for hands-free) |
| `Esc` | Cancel the dictation in progress |
| `Ctrl+Alt+Z` | Undo the last dictation |
| `Alt+Shift+Z` | Paste the last dictation again |

All of them can be changed in Settings > Shortcuts.

## More

EsyType lives in the system tray and can start with Windows. English by default; with the Small model it also understands about 30 other languages and can translate them into English.

## Features

| | |
|---|---|
| **Clean or Verbatim** | Clean removes "um", "uh" and stutters, writes numbers sensibly, fixes capitals, and understands voice commands such as "new line" and "scratch that". Verbatim types exactly what was heard. |
| **Dictionary** | Teach it names and words, or corrections ("princess" → "Princesa"). Import and export as CSV or JSON. |
| **Built-in product names** (new in 0.3.0) | "chat GPT" becomes ChatGPT, "Superbase" becomes Supabase, "Microsoft co-pilot" becomes Microsoft Copilot: 29 common product and tech names. Your own Dictionary always wins, and it can be switched off. |
| **Snippets** | Say a trigger phrase and get a saved block of text, for example your email signature with today's date. |
| **Style per app** | Standard, Professional, Formal or Casual, chosen for each program. Rules only: they never rewrite your sentences. |
| **History** | Every dictation, searchable, with the original transcription kept beside the edited text. Export to CSV or JSON. You choose how long it is kept, or turn it off. Audio is not kept, except a dictation that could not be finished (not transcribed, or cut off by a crash before its text was saved): its recording is kept on your PC until you try it again or discard it (0.14). |
| **Scratchpad** | Notes for drafts, saved on your PC. |
| **Backup and restore** | One file holds your History, Dictionary, Snippets, notes and settings. |
| **Light, dark or follow Windows** (0.4.0) | Settings > General. Dialogs and notifications are frosted glass while Windows' Transparency effects are on. Every text meets WCAG AA contrast in both themes. |
| **New look** (new in 0.5.0) | A sidebar, an Insights page (words per day, streaks, time saved), redesigned History, Dictionary, Snippets, Style and Scratchpad pages, Settings as a panel, a frosted recording pill and a ten-step first-run setup. |
| **One-key push to talk** (new in 0.5.0) | Hold Right Ctrl, Right Alt or Right Shift to dictate; tap twice for hands-free. Settings > Shortcuts. Optional start and stop sounds, and a maximum recording length. |
| **EsyMeet: meetings** (new in 0.6.0) | Transcribes a meeting on your PC: your microphone as You and what your PC plays as Others, saved line by line. When Teams, Zoom, Meet in a browser or another meeting app starts using the microphone, EsyType offers to start (Settings > Meetings); it never records by itself. Dictation always goes first. Echo from your speakers is skipped, and meeting audio is deleted once it is transcribed; a piece that could not be transcribed keeps its audio until a retry succeeds or the meeting is deleted (0.14). Meeting history (0.7.0): search, copy, Copy for AI, export as TXT, Markdown or JSON, delete, and how long meetings are kept. When the call ends or nobody speaks for a while, it asks "Meeting finished?" and stops by itself if nobody answers (0.8.0). |
| **Speech models** | Fast (TinyASR, new in 0.15.0, recommended: English, a 33 MB download, types 10 s of speech in about 0.3 s), then the Whisper models Base (balanced), Small (most accurate, about 30 languages) and Tiny (low-resource PCs). EsyType says which ones fit your PC and which Whisper model suits it. Models you no longer use can be deleted (0.16.0). Runs on an ordinary CPU; no graphics card needed. |

<table>
<tr><td><img src="docs/images/insights-0.13.2.png" alt="Insights page"></td><td><img src="docs/images/history-0.13.2.png" alt="History page"></td></tr>
<tr><td align="center">Insights: words per day, streaks and time saved</td><td align="center">History: every dictation, kept on your PC</td></tr>
<tr><td><img src="docs/images/dictionary-0.13.2.png" alt="Dictionary page"></td><td><img src="docs/images/style-0.13.2.png" alt="Style page"></td></tr>
<tr><td align="center">Dictionary: names and words spelled your way</td><td align="center">Style: how text is finished in each app</td></tr>
<tr><td colspan="2"><img src="docs/images/settings-0.13.2.png" alt="Settings, Shortcuts"></td></tr>
<tr><td colspan="2" align="center">Settings: shortcuts, including push to talk on one key</td></tr>
</table>

<sub>Screenshots show demo content, not real dictations.</sub>

## Privacy

- Audio and text **never leave your PC**, meetings included: a meeting's audio is deleted as soon as it is transcribed, and a dictation's recording is held in a file on your PC only until its text is typed and saved to History, so a crash cannot lose it (kept longer only if that failed, for Try again). No account, no telemetry, no cloud transcription.
- The internet is used for three things only:
  - the one-time download of the speech model you pick, from the whisper.cpp project's files on Hugging Face, or Telegram's TinyASR files for the Fast model (pinned versions);
  - from 0.9.0, a daily check for a newer EsyType, which reads [`download/latest.json`](download/latest.json) from this repository. Nothing about you is sent, and nothing is installed by itself. Turn it off in Settings > About;
  - a message you write to EsyAI in Help & contact, sent only when you press Send (through the EsyAI website, to info@esyai.co.uk). When you report a problem you can include a problem report: version, Windows, processor, memory, speech model, main settings and EsyType's recent error messages, never your dictations or meetings. You see it before it is sent.
- Your data lives in `%LOCALAPPDATA%\EsyAI\EsyType`: settings, History, Dictionary, Snippets and notes. You can export it, back it up or delete it at any time.

## Accuracy

Measured on 220 test recordings with five voices, including two Indian English voices, using the Base model:

| | Before 0.3.0 | 0.3.0 |
|---|---|---|
| Product names spelled exactly right | 59% | **80%** |
| Word errors in ordinary sentences | 0.8% | 0.8% (not one ordinary clip changed) |
| Word errors on LibriSpeech (standard test audio) | 3.5% | 3.5% |
| Dictation time | unchanged | unchanged |

Full records: [docs/testing/2026-11-22-product-names.md](docs/testing/2026-11-22-product-names.md).

The Fast model (0.15.0) on the same 220 recordings, beside the Whisper models (laptop CPU, 4 threads):

| | Tiny | Base | Fast |
|---|---|---|---|
| Word errors in ordinary sentences | 2.1% | 0.8% | 1.6% |
| Word errors in product names | 15.3% | 12.1% | 9.9% |
| Word errors on LibriSpeech | 6.0% | 3.8% | 3.8% |
| Memory while transcribing | 240 MB | 310 MB | 131 MB |

Fast writes American spellings ("gray") and understands English only. Records: [docs/testing/2026-12-31-fast-model.md](docs/testing/2026-12-31-fast-model.md). Every release passes an automated end-to-end suite that dictates into real Word and Chrome windows. Results are in `docs/testing/`.

## Project status

Version **0.16.0**: Fast is listed first as the best and recommended model, the Whisper model that suits your PC is marked "Recommended for this PC", and a downloaded model you no longer use can be deleted in Settings > Models; 0.15.1 named each card's model (Whisper Tiny, Base, Small or TinyASR); 0.15.0 added a fourth speech model, Fast (TinyASR), English only, about eight times quicker than Base with fewer mistakes on product names; 0.14.3 made the start sound play the moment you press the shortcut; 0.14.2 made recording start at once (Windows no longer slows the idle app down), fixed History's Edit window and tidied the speech model cards; 0.14.1 fixed hands-free stopping itself; 0.14.0 brought reliability (a dictation or meeting piece that fails or is cut off by a crash keeps its recording for Try again, and nothing is typed, saved or counted twice), on the 0.11.0 design ([before and after](docs/design/unslop-2026-12-09)) with a sidebar you can hide, a blue and amber glow behind the window and program logos on Dictation, History and Style. Dictation, EsyMeet meeting transcription with meeting search, update notification, Help & contact, the new design with Insights, one-key push to talk, light and dark themes, Clean mode, Dictionary, built-in product names, Snippets, Styles, Undo, History, Scratchpad, backup and the Windows installer are done and pass automated tests. Next: recognition accuracy on real voices, then optional AI enhancement (see [ROADMAP.md](ROADMAP.md)). Exactly what exists: [IMPLEMENTATION_STATUS.md](IMPLEMENTATION_STATUS.md).

## Documents

| Document | Contents |
|---|---|
| [docs/research/esyai-brand-analysis.md](docs/research/esyai-brand-analysis.md) | The EsyAI visual identity as observed on esyai.co.uk, with exact tokens and screenshots |
| [docs/research/wispr-flow-analysis.md](docs/research/wispr-flow-analysis.md) | Feature-by-feature study of the main competitor and how EsyType differs |
| [docs/research/open-source-evaluation.md](docs/research/open-source-evaluation.md) | Engines, libraries, models and licences, with the choices made |
| [docs/architecture/system-design.md](docs/architecture/system-design.md) | Processes, components, data flow, storage, privacy and security |
| [docs/design/esytype-design-system.md](docs/design/esytype-design-system.md) | Tokens, materials, components and the recording pill |
| [docs/decisions/README.md](docs/decisions/README.md) | Decision records, including the ones still open |
| [docs/testing/benchmark-plan.md](docs/testing/benchmark-plan.md) | What will be measured before any performance claim is made |
| [ROADMAP.md](ROADMAP.md) | Product direction and priorities |
| [TODO.md](TODO.md) | Next actions by phase |
| [CHANGELOG.md](CHANGELOG.md) | What changed and when |

## Built with

Tauri 2 · Rust · React and TypeScript · whisper.cpp · TinyASR (Apache-2.0, in `src-tauri/vendor/tinyasr`) · Silero VAD · SQLite (the optional llama.cpp helper is deferred with AI enhancement)

## Build and run

Requirements are in the section below. From the repository root:

```powershell
npm install
npx tauri build          # release build: src-tauri/target/release/esytype.exe
npx tauri dev            # development build with live reload
cd src-tauri; cargo test --release
```

`npx tauri build` also makes the Windows installer (`src-tauri/target/release/bundle/nsis/EsyType_<version>_x64-setup.exe`). Install or upgrade with it (on this PC into `D:\EsyAI\EsyType\app`, apart from every build folder); it keeps all settings and data. `scripts/install-local.ps1` is the older scripted copy, kept for reference. Installer tests use the separate "EsyType Test" product (`tauri.test.conf.json` and the `installer-test` feature) and `bench/e2e/installer-e2e.ps1`. Test builds (`--features e2e`) go to their own target folder (`CARGO_TARGET_DIR`) and are never installed.

`.cargo/config.toml` restores `/O2` for whisper.cpp; without it transcription is about 7 times slower.

## Development environment

Windows 10 or 11, 64-bit. Requires the Rust toolchain, Microsoft C++ Build Tools 2022 with the Clang component (`LIBCLANG_PATH` set), CMake and Node.js 24.

Development tooling and research evidence are kept outside this repository. Released installers are in [`download/`](download/).
