# Changelog

All notable changes to EsyType are recorded here. Dates are ISO 8601.

## 0.16.0 (2026-12-31)

Fast first and recommended on every PC, and unused models can be deleted (asked for by the owner on 0.15.1, 31 Dec 2026; released on the owner's instruction).

- **Download:** `download/EsyType_0.16.0_x64-setup.exe`, SHA-256 `24a2ad02aee3a00ebe062eb7edca5f4e5cb0dce6657a926c682fe05c45464a8d` (8.1 MB). `download/latest.json` says 0.16.0, so installed 0.9.0 and later copies offer it. Also the GitHub release [v0.16.0](https://github.com/JoswinLynel/EsyType/releases/tag/v0.16.0), with a copy of the Mac app (`EsyType-0.7.4.dmg`, unchanged). The release program needs no Visual C++ runtime DLL.
- **Not installed on the owner's PC** by this release: the owner updates through the app's notification.

- **Changed: model order** is Fast, Base, Small, Tiny, in Setup and Settings.
- **Changed: tags.** Fast is tagged "Best · Recommended" on every PC. The Whisper model that suits the PC's free memory and storage (the same choice as before: Base, or Tiny when Base does not fit) is tagged "Recommended for this PC". "Active" stays beside the name of the model in use; "Fits this PC" and the warnings are unchanged.
- **Changed: Setup starts with Fast selected** for a new user. Its sentence is "Fast is the best choice. Of the Whisper models, Base suits this PC." (the model named is the PC's Whisper pick). Spacing on that step is a little tighter, so it still fits without scrolling (538 of 551 px at the default window size). A user who already has a model keeps it selected.
- **New: delete a model.** In Settings > Models, select a downloaded model that is not in use and press **Delete**. EsyType asks first, says how much space it frees, and removes the file (and any unfinished download of it); it can be downloaded again. The model in use cannot be deleted, even through the command itself.
- **Tests:** unit 95/95 (5 skipped by design); `bench/e2e/fast-switch.mjs` 12/12 (now also the card order, the tags, deleting the model in use refused, an unused model deleted through the button and the confirmation); first-run 35/35 (updated: the new sentence, Fast selected first, cards Fast to Tiny); clicks 46/46. Not tested: the light theme and the smallest window size.

## 0.15.1 (2026-12-31)

The speech model cards name their models (asked for by the owner on 0.15.0, 31 Dec 2026; released on the owner's instruction).

- **Download:** `download/EsyType_0.15.1_x64-setup.exe`, SHA-256 `feb0c43704e35f37e8b0a8d39952974e30d12ef488a8cb90e71ce84cbbb852f4` (8.1 MB). `download/latest.json` says 0.15.1, so installed 0.9.0 and later copies offer it. Also the GitHub release [v0.15.1](https://github.com/JoswinLynel/EsyType/releases/tag/v0.15.1), with a copy of the Mac app (`EsyType-0.7.4.dmg`, unchanged). The release program needs no Visual C++ runtime DLL.
- **Not installed on the owner's PC** by this release: the owner updates through the app's notification.

- **Changed: each model card has a Model line** with the model's own name: Whisper Tiny, Whisper Base, Whisper Small or TinyASR (the Fast model). In Setup the space above a card's details is 4 px instead of 12 px, so the model step still fits without scrolling (537 of 551 px at the default window size).
- **Tests:** unit 95/95 (5 skipped by design); Setup and Settings > Models checked in the test build (nothing wraps or overflows). Not tested: Setup at the smallest window size, where the model step may scroll as before.

## 0.15.0 (2026-12-31)

A fourth speech model, **Fast** (Telegram's TinyASR), built on the owner's instruction after an accuracy test ("Yes, build it", 31 Dec 2026; released on the owner's instruction).

- **Download:** `download/EsyType_0.15.0_x64-setup.exe`, SHA-256 `938941b7b99a1c977c27677891fa532a8f1e118b38fdfc5aed5e5b583702189f` (8.1 MB; the Fast model's speech finder, Silero VAD, adds 2.2 MB). `download/latest.json` says 0.15.0, so installed 0.9.0 and later copies offer it. Also the GitHub release [v0.15.0](https://github.com/JoswinLynel/EsyType/releases/tag/v0.15.0), with a copy of the Mac app (`EsyType-0.7.4.dmg`, unchanged). The release program needs no Visual C++ runtime DLL.
- **Not installed on the owner's PC** by this release: the owner updates through the app's notification.

- **New: the Fast model.** English only, a 33 MB download (`en-ru-uk.tzf.gz`, pinned to Hugging Face commit `0b8ad96`, checked by SHA-256 like the others). It types 10 s of speech in about 0.3 s on a 4-core laptop (Base: about 2.6 s) and uses about 135 MB of memory (Base: about 345 MB). On the 220 test recordings: 1.6% word errors in ordinary sentences (Base 0.8%, Tiny 2.1%), 9.9% in product names (Base 12.1%), 3.8% on LibriSpeech (Base 3.8%). It writes punctuation and capitals itself, uses the Dictionary hint when that is on, and works for dictation and meetings. It writes American spellings ("gray"). Base stays the recommended model. Code: TinyASR from GitHub commit `c2e03f2` (Apache-2.0), vendored in `src-tauri/vendor/tinyasr` (the crates.io release is GPL-3.0 and is not used); it chooses AVX2 or AVX-512 at runtime.
- **Changed: model cards.** Setup's model step is wider, so the four cards sit in one row and the page needs no scroll; Settings > Models shows them two by two. Settings > About lists TinyASR and Silero VAD under Acknowledgements.
- **Tests:** unit 95/95 (5 skipped by design); new `bench/e2e/fast-e2e.ps1` 18/18 (dictation into the test's own window, History, clipboard, silence and noise) and `bench/e2e/fast-switch.mjs` 7/7 (damaged and good downloads, switching models while running); `meet-transcript-e2e.ps1 -Model fast` 5/5 (1.3% word errors); first-run 34/34; clicks 46/46. Records: [docs/testing/2026-12-31-fast-model.md](docs/testing/2026-12-31-fast-model.md). Not tested: other PCs, and stopping a meeting halfway through a Fast piece (it finishes that piece first).

## 0.14.3 (2026-12-19)

The start sound plays as soon as the shortcut is pressed (reported by the owner on 0.14.2, 19 Dec 2026; released on the owner's instruction).

- **Download:** `download/EsyType_0.14.3_x64-setup.exe`, SHA-256 `46b36a94a6ebdc1b974c78bb1fe7a3678fc025be2efb619ad889b237e616c9b9`. `download/latest.json` says 0.14.3, so installed 0.9.0 and later copies offer it. Also the GitHub release [v0.14.3](https://github.com/JoswinLynel/EsyType/releases/tag/v0.14.3), with a copy of the Mac app (`EsyType-0.7.4.dmg`, unchanged). The release program needs no Visual C++ runtime DLL.
- **Not installed on the owner's PC** by this release: the owner updates through the app's notification.

- **Fixed: the start sound came after the recording had begun.** Each tone opened the speaker afresh, which took about 0.7 s on the owner's laptop (Speakers, Senary Audio) before its first sound left EsyType, while the microphone was recording after 0.1 s. The speaker is now opened once, when EsyType starts (or when a sound is switched on), and kept ready but paused; a tone only un-pauses it. Measured on the test build over five presses: the tone's first sound left 8 to 37 ms after the shortcut, before the microphone's first samples (about 110 ms). A paused stream holds no audio running, so it does not keep Windows awake. If the default speaker changes (headphones plugged in, a device removed), the next tone opens the new one.
- **Tests:** unit 94/94 (5 skipped by design); start-delay test on Ctrl+F9 with the real microphone and speakers, five presses. Not tested: Bluetooth headphones (which can take a moment to wake by themselves), and the stop sound separately (it uses the same path).

## 0.14.2 (2026-12-19)

Fixes from the owner's reports of 19 Dec 2026 (released on the owner's instruction).

- **Download:** `download/EsyType_0.14.2_x64-setup.exe`, SHA-256 `59c4e993c5f99016862551a4aacf9784a17513efde029fe72e507353a2e3c173`. `download/latest.json` says 0.14.2, so installed 0.9.0 and later copies offer it. Also the GitHub release [v0.14.2](https://github.com/JoswinLynel/EsyType/releases/tag/v0.14.2), which also carries a copy of the Mac app (`EsyType-0.7.4.dmg` from [niksom406/EsyType](https://github.com/niksom406/EsyType), SHA-256 `d1c58850d2258688bdcb26968fdc4b1d5f189376d13ec5be272a59b864b8f41d`). The release program needs no Visual C++ runtime DLL.
- **Not installed on the owner's PC** by this release: the owner updates through the app's notification.

- **Fixed: recording started seconds after the shortcut.** Windows 11 power throttling slows a background program that has been idle a while, and EsyType is always in the background: the pill appeared but the microphone took 2.5 to 3.4 s to open (measured on the test build: 0.18 s on the first press, over 2.5 s by the third). EsyType now opts out of power throttling at start (`no_power_throttling` in main.rs). After: five presses in a row each recorded within 0.11 s. Recognition and audio capture are unchanged; transcription is no longer slowed down by Windows either.
- **Fixed: History's Edit window** was drawn among the rows (they showed through it) and its Cancel and Save could not be clicked: a row's entrance animation trapped the window inside the row. The Edit windows of History, Dictionary and Snippets now open on the page itself. In Snippets, the "Preview:" line now appears only for text with {date}, {time} or {day}; before, it flashed in while typing and moved the Save button.
- **Changed: speech model cards** are tidier: short values (245 MB, 1.2 s, 99 languages), the speed explained once under the cards, rows lined up across the three cards, the fit line at the bottom ("Slow on many PCs"), and in Settings "Recommended" stays beside the name. Setup's model step fits the window without scrolling at the normal window size.
- **Fixed: Settings > Recording > Limits:** the 5/10/20/30 min buttons no longer wrap onto two lines.
- **README:** Quick start, the recording pill and what each state means, keyboard shortcuts, and the Mac app (download and repository).
- **Tests:** unit 94/94 (5 skipped by design). New real-click test `bench/e2e/clicks-e2e.mjs` (mouse clicks hit-tested by the page, as a person's are): 46/46 on every page and Settings section, including History Copy, Edit, Cancel, Save and Delete; it reproduced the Edit fault on 0.14.1. Start delay measured with the real microphone on Ctrl+F9 (never the installed EsyType's shortcut). Not tested with the owner's own voice or a Bluetooth headset (which can add its own delay).

## 0.14.1 (2026-12-13)

Fixes hands-free (Ctrl+Shift+Space) stopping itself with "No speech heard" (reported by the owner, 13 Dec 2026; released on the owner's instruction).

- **Download:** `download/EsyType_0.14.1_x64-setup.exe`, SHA-256 `4d4ad9388522a95bd309a83e37c772c1130af4203fc23c67f3757fdf6501ef42`. `download/latest.json` says 0.14.1, so installed 0.9.0 and later copies offer it. Also the GitHub release [v0.14.1](https://github.com/JoswinLynel/EsyType/releases/tag/v0.14.1). The release program needs no Visual C++ runtime DLL.
- **Not installed on the owner's PC** by this release: the owner updates through the app's notification.

- **Fixed:** holding the hands-free shortcut for more than about half a second made Windows repeat the key, and some repeats arrived as new presses despite MOD_NOREPEAT. The second press stopped the dictation it had just started, so a near-empty recording gave "No speech heard". Now only the first press of a held shortcut counts until it is released (all shortcuts, including Undo and Paste last).
- **Changed:** pressing the hands-free shortcut during a push-to-talk dictation (holding Ctrl+Space and adding Shift, or Space landing a moment before Shift) switches it to hands-free instead of stopping it.
- **Tests:** unit 94/94 (new: a held shortcut counts once; 5 skipped by design; the timing test `style_is_fast` failed once on battery and passed when rerun). Test build with Ctrl+F9 / Ctrl+Shift+F9 (the same overlap, so the installed EsyType was not triggered): a clean press, a held press with key repeat and Shift let go first, and Space before Shift. Before the fix: started, stopped about 0.5 s later, started again. After: started once, stopped only by the second press. With the real microphone, hands-free recorded the full 12 to 14 s until the second press. Not tested with the owner's own voice; recognition and audio capture are unchanged.

## 0.14.0 (2026-12-13)

Reliability: dictated words and meeting transcripts are no longer lost silently (owner approval, 12 Dec 2026; released on the owner's instruction, 13 Dec 2026). Record: `docs/testing/2026-12-12-reliability-0.14.md`.

- **Download:** `download/EsyType_0.14.0_x64-setup.exe`, SHA-256 `5a1dac4e393e7a73f1d020279844adf5b088d5196ce00312331cb74590d629c4`. `download/latest.json` says 0.14.0, so installed 0.9.0 and later copies offer it. Also the GitHub release [v0.14.0](https://github.com/JoswinLynel/EsyType/releases/tag/v0.14.0). The release program needs no Visual C++ runtime DLL.
- **Not run before release** (Windows focus protection kept the test window behind other windows, so no keys were sent; testing doc 8.8): crash recovery cases E–I, the long-dictation cases, History, accuracy, clipboard, reliability and restart.
- **Known issues, still open:** a long dictation can lose its last sentences (speech engine; not changed until the real-voice baseline); Windows shutting down during a transcription is not handled; recordings waiting for Try again are stored unencrypted in the user's own data folder.
- **Not installed on the owner's PC** by this release: the owner updates through the app's notification.

- **Meetings:** a piece that cannot be transcribed or saved keeps its audio, is retried at the next start or with Retry, and is added at its own time without duplicates. The meeting shows "Not all transcribed" until then.
- **Dictation:** a dictation that fails (engine error, a crash in the pipeline, or Quit while transcribing) keeps its recording. The Dictation page offers Try again (copies the text) and Discard. A crash inside a dictation no longer leaves EsyType unusable.
- **Crash recovery for dictations (owner approval, 12 Dec 2026):** a dictation's recording is now on disk (`dictation-retry\<time>.active`) from the start of transcription until its text is in History (with History off: typed or copied). A crash, forced close or power loss at any stage leaves it, and the next start offers it for Try again. If History already has that dictation (same length, saved after it began), it is deleted instead, so nothing is saved twice. Try again still only copies, so nothing is typed twice. A failed History save also keeps the recording. A failed paste whose text is in History does not, because History has the words. Recognition, audio capture and the screens are unchanged.
- **Usage counted once:** a dictation whose History save failed and that was then saved by Try again is no longer counted twice in the Dictation page's words and minutes. Each recording's file name is its id, and an id is counted once.
- **Saved means saved:** a dictation saved to History is no longer kept for Try again when a later step fails (clearing old entries, Dictionary use counts). Before, Try again then saved it a second time.
- **Recordings on disk:** flushed to the disk before they count as written, and given a name no other recording has.
- **Wording:** the Dictation page's notice says "was not finished" instead of "could not be transcribed", because a recording kept after a crash may have been transcribed. The privacy lines on the History page and in first-run setup now match crash recovery.
- **Microphone:** unplugged mid-dictation stops the recording and keeps what was heard. Blocked by Windows: the pill says where to allow it. Ordinary audio-driver notices are ignored.
- **Stuck transcription:** a time limit (2 min plus 6 s per second of audio) returns EsyType to a usable state and keeps the recording.
- **Uninstall:** "Also delete…" now removes meeting audio, kept dictations, the problem log, window state and app icons. Only EsyType's file names are deleted, and folder links are not followed.
- **Privacy wording:** a dictation's recording is on disk only until its text is typed and saved (kept longer only for Try again, until you try again or discard it).
- **Tests:** unit 93/93 (5 skipped by design); dictation (Ctrl+Space) 13/13; crash recovery 22/22 (after the final review: cases A–D 14/14, E–I not rerun); dictation recovery 13/13; History page 37/37; Insights 16/16; meeting retry 13/13, meeting crash recovery 14/14, uninstall clean-up 11/11 (rerun 13 Dec in the real environment, with in-progress recordings).
- **Long dictations** of 2, 5 and 10 minutes measured. Found: Base once dropped the last 17 words of a 2-minute recording, without an error. Not fixed until the real-voice baseline is recorded.

## 0.13.2 (2026-12-11)

Fixes dictation into EsyType's own Scratchpad sometimes not being typed into the note (known fault of 0.13.1).

- **Download:** `download/EsyType_0.13.2_x64-setup.exe`, SHA-256 `2aae37cec346baf6945999a958c4318657f3c770a227854e402b93373e2d5b1c`. `download/latest.json` says 0.13.2, so installed 0.9.0 and later copies offer it. Also the GitHub release [v0.13.2](https://github.com/JoswinLynel/EsyType/releases/tag/v0.13.2). The release program needs no Visual C++ runtime DLL.
- **Tests:** unit 90/90 (5 skipped by design), home 12/12 in 7 runs, scratchpad 15/15 (with Undo in a note), style 12/12, tryit 2/2. The undo suite for other programs could not run: Windows Terminal opens over its test windows on this PC. The Word, Chrome and meeting suites were not repeated.
- **Not installed on the owner's PC** by this release: the owner updates through the app's notification.

- **Fixed:** sometimes a dictation into the Scratchpad was heard and counted but not inserted. The keyboard had been left on the WebView's accessibility helper window, where the paste key is lost. EsyType now gives the keyboard back to the page before it types, pastes or undoes in its own window; other programs are not affected.
- The home suite now moves the keyboard to that helper window on purpose: 0.13.1 fails the check, 0.13.2 passes.

## 0.13.1 (2026-12-11)

Program logos on History and Style as well (owner, 11 Dec 2026).

- **Download:** `download/EsyType_0.13.1_x64-setup.exe`, SHA-256 `fef92fc11f933a35cb16e8761d88fc55211c2515721aa34fdce0f336c10877ac`. `download/latest.json` says 0.13.1, so installed 0.9.0 and later copies offer it. Also the GitHub release [v0.13.1](https://github.com/JoswinLynel/EsyType/releases/tag/v0.13.1). The release program needs no Visual C++ runtime DLL.
- **Tests:** unit 90/90 (5 skipped by design), theme 67/67 (AA contrast in both themes), history-ui 37/37, style 12/12. theme and history-ui ran before the Style rows got their spoken name.
- **Known fault, not new:** the home suite passes 12/12 in most runs, but sometimes a dictation into the app's own Scratchpad is heard and counted and then not inserted (the paste key is never answered; the text is offered on the pill). 0.13.0 does the same: 1 of 5 alternating runs each. Cause not found yet.
- **Not installed on the owner's PC** by this release: the owner updates through the app's notification.

- **History:** the program logos, as on the Dictation page (owner, 11 Dec 2026): beside each dictation, under its time, and on the program filters.
- **Style, Apps:** each app shows its logo and everyday name, with its file name below. Fixed: the letters had slipped out of their boxes onto the names (since 0.5.0). Search also finds the everyday name.
- Store apps whose program file has no icon, such as WhatsApp, show the logo from their package. "WhatsApp.Root" is now called WhatsApp.

## 0.13.0 (2026-12-11)

The rest of the design artifact (owner, 11 Dec 2026). The wave, the "Your words" block, how shortcuts are written, the recording pill and the meeting prompt are unchanged.

- **Download:** `download/EsyType_0.13.0_x64-setup.exe`, SHA-256 `179b530d8c47c29c5fd8fd3292a7d8c15022c040af9ee3205afd3e5f1523730d`. `download/latest.json` says 0.13.0, so installed 0.9.0 and later copies offer it. Also the GitHub release [v0.13.0](https://github.com/JoswinLynel/EsyType/releases/tag/v0.13.0). The release program needs no Visual C++ runtime DLL.
- **Tests:** unit 89/89 (5 skipped by design); firstrun 34/34, polish 25/25, navigation 19/19, home 12/12, insights 16/16, theme 67/67 (AA contrast in both themes), settings-recovery 10/10, history-ui 37/37 and data 27/27. After the other suites had run, the Export menu was fixed so that a screen reader can press CSV and JSON; only data was repeated after that. The dictation, typing and meeting suites were not repeated, because those parts are unchanged.
- **Not installed on the owner's PC** by this release: the owner updates through the app's notification.

- **Glow behind the window:** soft blue at the top left and amber at the bottom right, in both themes. The sidebar and cards are see-through and take its colour; cards have a light sheen at the top.
- **Dictation:** each dictation ends with its program's name and icon. The icon is read from the program on this PC and kept in EsyType's data folder (`app-icons`) so it still shows when the program is closed; Delete all in History and "Delete all EsyType data" remove it. A program whose icon cannot be found shows its first letter. Speed shows Speaking and Typing as two labelled bars. Red banners have a small dot instead of a triangle.
- **History:** the count, Privacy settings, one Export button (CSV or JSON) and Delete all are beside the title. All, Today and This week are one control, apart from the program filters.
- **Insights:** "This week" is a list of days. "Average" stands beside the bars, the last day says Today, and Meetings transcribed shows the meetings kept in EsyMeet instead of a dash.
- **Settings:** the pill glass slider and its preview use the panel's full width; the panel is lighter in light mode.
- In dark mode the faintest text and the red are slightly lighter, so they stay readable on the see-through cards.
- Links are the wave's blue everywhere instead of the browser's default.
- README: the installer's SHA-256 was still 0.11.0's in 0.12.0; it is now this version's.
- Suites: the theme suite's contrast check now counts the glow and the cards' sheen at their strongest.

## 0.12.0 (2026-12-10)

A sidebar you can hide, a bigger sidebar, "Welcome back" with your name, and the switches and theme picker as in the design artifact (owner, 10 Dec 2026). The recording pill and the meeting prompt are unchanged.

- **Download:** `download/EsyType_0.12.0_x64-setup.exe`, SHA-256 `6c7636744f86f8c17751cb9bae504a70b6abcf32e1447663ae3417c517cdc1c1`. `download/latest.json` says 0.12.0, so installed 0.9.0 and later copies offer it. Also the GitHub release [v0.12.0](https://github.com/JoswinLynel/EsyType/releases/tag/v0.12.0).
- **Tests:** the suites that cover these screens pass: firstrun 34/34, polish 25/25, navigation 19/19 (with new Hide and Show sidebar checks), home 12/12, insights 15/15, theme 67/67 (AA contrast in both themes), settings-recovery 10/10 and history-ui 37/37. The full run was not repeated, because dictation, typing and meetings are unchanged.
- **Not installed on the owner's PC** by this release: the owner updates through the app's notification.

- **Hide the sidebar:** the button beside the EsyType name shrinks the sidebar to a 72 px strip of icons. Each icon names its page on hover, and the model status becomes its green dot. EsyType remembers the choice. The sidebar slides and its words fade in about a quarter of a second; the icons stay where they are. With Windows' "Animation effects" off it changes at once.
- **Bigger sidebar:** labels 15 px (were 14), icons 20 px (were 16), rows 40 px (were 36).
- **Welcome back, <first name>** on the Dictation page, with the date, from Settings, General, Your name. Without a name it says "Welcome back".
- **Switches** at the design's size: 52 by 30 px with a 32 by 24 px glass thumb, blue to amber when on.
- **Theme picker** with icons: Follow Windows (a monitor), Dark (a moon), Light (a sun). The chosen one is a glass chip in dark mode and white in light mode, its icon in the wave's colours. The same on the first-run setup screen.
- Suites: home checks the greeting and waits for the speech model before dictating; navigation checks Hide and Show sidebar; history-ui waits for its windows on a busy PC.

## 0.11.0 (2026-12-09)

A new look, approved by the owner on 9 Dec 2026. The design review, with before and after screenshots, is in [`docs/design/unslop-2026-12-09`](docs/design/unslop-2026-12-09). The recording pill and the meeting prompt are unchanged.

- **Installed on the owner's PC** over 0.10.1 after a checked backup (`D:\EsyAI\EsyType\backups\before-0.11.0 2026-12-09 2014`, identical to the data folder). Database v12 intact: integrity ok, 42 dictations and 2 meetings kept. Settings are byte-for-byte unchanged, and start with Windows is kept. The release program needs no Visual C++ runtime DLL.
- **Download:** `download/EsyType_0.11.0_x64-setup.exe`, SHA-256 `8845412acc8c83e476795e2559f9a89e90ee9863701eedbf72bae11fc421e128`. `download/latest.json` says 0.11.0. Also the GitHub release [v0.11.0](https://github.com/JoswinLynel/EsyType/releases/tag/v0.11.0).
- **Tests:** 28 suites pass, including the AA contrast check for every text in both themes (67 of 67). The Word and Chrome typing suites were not rerun, because typing is unchanged.

- **Black and white, lit by the wave.** Violet is gone from the app. Buttons, menus and text are black and white like esyai.co.uk; the wave's blue and amber mark what is on or counted: switches, sliders, the selected page's icon, the Insights chart, the activity grid and new small meters beside your numbers.
- **Liquid Glass controls**, after iOS 26: switches with a glass capsule knob on a blue-to-amber track, glass segmented controls (Theme, ranges), a glass slider thumb, glass buttons, cards and the selected sidebar row.
- **Titles in Instrument Serif italic**, the website's display face, bundled with the app (SIL Open Font License, `src/fonts/OFL.txt`; listed in About, Acknowledgements). Everything else stays Segoe UI, in sentence case: no more capital-letter labels.
- **Dictation** opens with its name and the date instead of "Welcome back". Numbers are written in full (48,881, not 48.9K) with a weekly meter, speaking against typing speed, and the streak.
- **History** shows programs by their everyday names (Word, not WINWORD), keeps its wave card, and the search field says just "Search".
- **Insights**: one strip of four figures, each with a meter; bars in blue and amber with today brightest; "Average" written out.
- **Sidebar** 240 px; the engine status is the same capsule, refined. Delete all is quiet red text. Focus rings are the wave's blue.
- Segmented buttons are 32 px tall, the polish suite's minimum target.
- Suites updated for the new wording and layout: home, navigation, settings-recovery, insights, theme and history-ui.

## 0.10.1 (2026-12-09)

75% is now the recommended glass for the pill and the meeting prompt.

- **Installed on the owner's PC** over 0.10.0 after a checked backup (`D:\EsyAI\EsyType\backups\before-0.10.1 2026-12-09 0111`, identical to the data folder). Database v12 intact (integrity ok, 41 dictations and 2 meetings kept), settings byte-for-byte unchanged (glass stays at 75%), start with Windows kept. No Visual C++ runtime DLL; built for AVX2.
- **Download:** `download/EsyType_0.10.1_x64-setup.exe`, SHA-256 `334a7c8ba54d9fb345d9464c757135279f311c6042af844db135b36e88109579`. `download/latest.json` says 0.10.1. Also the GitHub release [v0.10.1](https://github.com/JoswinLynel/EsyType/releases/tag/v0.10.1).
- **Pill and prompt glass: 75% is now recommended** (owner, 7 Dec 2026, after seeing it on screen; was 94%). New installs start at 75%. The slider's "Recommended" mark and "Use recommended" button use 75%, and the readability note appears below 75%. A saved choice is kept.

## 0.10.0 (2026-12-07)

Long meetings get fewer invented words and read on across cuts, meeting search uses an index, the pill appears smoothly, and you can write to EsyAI from Help & contact.

- **Installed on the owner's PC** over 0.9.0 after a checked backup (`D:\EsyAI\EsyType\backups\before-0.10.0 2026-12-07 2252`, identical to the data folder, integrity ok). The database went from v11 to v12 (integrity ok, 38 dictations and 2 meetings kept, the search index built from the existing meeting lines). Settings are byte-for-byte unchanged and start with Windows is kept. The release program needs no Visual C++ runtime DLL and is built for AVX2.
- **Download:** `download/EsyType_0.10.0_x64-setup.exe`, SHA-256 `e078d9d08d132ed3d3bad677fc22c0adf0015ea46b3d08d276d74030172cbb9a`. `download/latest.json` now says 0.10.0, so installed 0.9.0 copies will offer it. Also published as the GitHub release [v0.10.0](https://github.com/JoswinLynel/EsyType/releases/tag/v0.10.0), the first on the Releases page, with the installer attached.
- **Not yet checked:** that the contact form's test message arrived at info@esyai.co.uk (the website accepted it), and the pill by eye.

### 2026-12-07: Fewer invented words, faster meeting search, a smooth pill, Help & contact

- **Fewer invented words in long meetings:** a long talk is cut at its quietest moment in the last 5 s (usually a comma pause) instead of at exactly 15 s. On a 95 s talk of long sentences, word errors fell from 9.2% to 0.8%, and the invented endings at the cuts are gone.
- **Faster meeting search:** a full-text index of meeting lines (database v12). It finds the same things as before (any part of a word, any case). Deleted meetings leave nothing in the index.
- **Smooth pill:**
  - It appears once, at its final size, and fades in. Before, it jumped four times in its first 90 ms.
  - "Listening" and recording now have the same shape.
  - It fades out.
- **Help & contact** (sidebar, and in Settings):
  - Write to EsyAI to report a problem, ask a question or suggest an idea. Sent only when you press Send, through the EsyAI website, to info@esyai.co.uk.
  - When reporting a problem you can include a **problem report**: version, Windows, processor, memory, speech model, main settings and EsyType's recent error messages. Never dictations, meetings, paths or device names. You see it before it is sent. "Copy problem report" copies it.
- EsyType keeps a short local log of its own error messages (`problems.log`, last 50) for the problem report. Folder paths and audio device names are taken out of each line before it is written. A crash is written to it as well.
- After a cut in a long meeting talk, the next line no longer starts with a capital on a joining word ("and from the small…", not "And from the small…").

## 0.9.0 (2026-12-06)

EsyType tells you when a newer version is out, with a Download button. It never installs anything by itself.

- **Installed on the owner's PC** over 0.8.0 after a checked backup (`D:\EsyAI\EsyType\backups\before-0.9.0 2026-12-06 2044`): database v11 intact (integrity ok), 28 dictations and 2 meetings kept, settings byte-for-byte unchanged, start with Windows kept. The release program needs no Visual C++ runtime DLL and is built for AVX2.
- **Download:** `download/EsyType_0.9.0_x64-setup.exe`, SHA-256 `7f35713052d1b5c4a1e4fb1abebd1e2f750b464bdea11913e3496fcd2179836c`. `download/latest.json` now says 0.9.0, so 0.9.0 is the first version that can tell people about the next one.

### 2026-12-06: Update notification

- **Owner decision:** tell people when a newer EsyType is out; the check is on by default and can be turned off.
- **The check:**
  - About a minute after start, then once a day, EsyType reads `download/latest.json` (a version number only) from GitHub.
  - Offline or a bad file: nothing is shown, and it tries again the next day.
  - Nothing is downloaded or installed by itself.
- **What you see:**
  - **Dictation page:** "EsyType 0.x is available", with Download (opens the installer's link in your browser), What's new (the changelog) and Not now (hidden until the next version).
  - **Tray menu:** "Download EsyType 0.x".
- **Settings > About:** a "Check for updates" switch and Check now.
- **Security:** the links are built from a fixed address and a plain version number, never taken from the file.
- **Releases** now update `download/latest.json`; 0.8.0 is listed there, so nobody is told about anything yet.

## 0.8.0 (2026-12-06)

EsyMeet asks "Meeting finished?" when the call ends or nobody speaks, and stops the transcription by itself if nobody answers.

- **Installed on the owner's PC** over 0.7.3 after a checked backup (`D:\EsyAI\EsyType\backups\before-0.8.0 2026-12-06 1815`): database v11 intact (integrity ok), 28 dictations and 2 meetings kept, settings byte-for-byte unchanged, start with Windows kept; the speech model loads. The release program needs no Visual C++ runtime DLL and is built for AVX2.
- **Download:** `download/EsyType_0.8.0_x64-setup.exe`, SHA-256 `3d9a41001ed5869f4d681e79bc6e223cb58ccd953123ca20c1b5648ce9b77705`.

### 2026-12-05: "Meeting finished?" with an auto-stop countdown

- **Owner request:** a 1-hour meeting kept being transcribed because Stop was forgotten.
- **When it asks:** while recording, EsyMeet asks "Meeting finished?" when the meeting app ends the call (15 s off the microphone), or when nobody on either side speaks for 2 minutes. The silence can be set to 1, 2, 5 or 10 minutes.
- **The prompt:**
  - **Stop transcription** fills up over a countdown (5 s by default) and stops the transcription when full; the meeting is saved.
  - **Not finished** keeps it going.
- **Settings > Meetings > When a meeting ends:**
  - switch it on or off;
  - the silence time;
  - the countdown (5, 10, 15, 30 or 60 s, or a custom 5–600 s).
- **Tests:**
  - Unit 79/79.
  - New suite 16/16, twice: silence, unanswered stop, Not finished, 10 s countdown, no question during talk, the call ending.
  - Affected suites passed: meeting 19/19, session 21/21, long talk 5/5, saving 14/14, echo 8/8, meeting history 16/16, navigation 17/17, theme 67/67, data 27/27, settings recovery 10/10, keys 11/11.
  - Saving's crash check failed once (13/14) and passed on the rerun: Whisper cut a sentence differently.
  - Keys failed its Right Ctrl check three times while the PC was in use, then passed three times in a row. The earlier build behaved the same way.
- Record: `docs/testing/2026-12-05-esymeet-meeting-finished.md`.

## 0.7.3 (2026-12-02)

EsyType runs on other Windows laptops: no Visual C++ Redistributable needed, and transcription built for AVX2 rather than the build PC's AVX-512.

- **Installed on the owner's PC** over 0.7.2 after a checked backup (`D:\EsyAI\EsyType\backups\before-0.7.3 2026-12-02 2222`): database v11 intact (integrity ok), 26 dictations and 2 meetings kept, settings byte-for-byte unchanged, start with Windows kept; the speech model loads (Local · Base · 4 threads).
- **Release program checked:** needs no MSVCP140 or VCRUNTIME140 DLL (dumpbin); whisper.cpp compiled for AVX2 (no AVX-512).
- **Download:** `download/EsyType_0.7.3_x64-setup.exe`, SHA-256 `9b44903f50a5930a90b3d1a5ffc9ef4e6465fe10af5520a8dc5ac7f613b13c2d`.

### 2026-12-02: EsyType runs on other Windows laptops

- **Fixed: "MSVCP140.dll was not found"** on a PC without Microsoft's Visual C++ Redistributable (owner, on another laptop with 0.7.1). The C/C++ runtime is now built into esytype.exe: Rust with `crt-static`, whisper.cpp with `/MT`. The program needs only Windows' own DLLs, including the Universal C Runtime every Windows 10 and 11 PC has.
- **Fixed: transcription would have crashed on most other laptops.** whisper.cpp was built for the build PC's processor (`GGML_NATIVE`), which used AVX-512. Most laptops lack it: Intel 12th gen and later, and AMD before Zen 4.
  - It is now built for AVX2 + FMA + F16C: Intel 4th-gen Core (2013) and later, every AMD Ryzen, and Intel N100-class.
  - On a processor without them, EsyType still starts and says plainly that it can't transcribe. No whisper.cpp code runs there, not even the voice detector.
  - Dictation on the build PC: 1.8 s median (1.7–2.0 s, 8 runs, mains), against 2.2 s before.
- **Checked, no change needed:**
  - The installer adds WebView2 when a PC lacks it.
  - It installs for the current user without administrator rights.
  - The model and the app's data load from folders with accented names (`modèles-tëst`, `localappdata-ünïcødé`), as whisper.cpp opens files by wide-character path.
- **Tests:**
  - Unit 78/78.
  - 25 suites passed: meeting 19/19, session 21/21, long talk 5/5, saving 14/14, echo 8/8, meeting history 16/16, keys 11/11, first run 34/34, Polish 25/25, navigation 17/17, home 12/12, Insights 15/15, theme 67/67, data 27/27, settings recovery 10/10, History 37/37, Dictionary 18/18, Snippets 14/14, Style 12/12, Clean 10/10, Try it 2/2, History (dictation) 19/19, slow paste 21/21, Undo 13/13, Scratchpad 15/15.
  - Scratchpad first failed twice at its snippet step and then passed three times. Focus at that step sits on the window rather than the note in every build, including 0.7.2, which passed twice, so it is a race in the test.
- **Not tested:** a real PC without the Visual C++ Redistributable or without AVX2; the checks above are on this PC (the program's DLL list, the compile flags, the processor check's code).

## 0.7.2 (2026-12-02)

Round dots in the EsyMeet waves, as in the design.

- **Installed on the owner's PC** over 0.7.1 after a checked backup (`D:\EsyAI\EsyType\backups\before-0.7.2 2026-12-02 1946`): database v11 intact (integrity ok), 24 dictations and 2 meetings kept, settings byte-for-byte unchanged, start with Windows kept.
- **Download:** `download/EsyType_0.7.2_x64-setup.exe`, SHA-256 `d8243e049b5619e41fd2741456155fd76ffa39c7a1daa81d55e3a4b93358fa7a`.

### 2026-12-02: Round dots in the EsyMeet waves

- **Checked the GitHub download end to end:** the README link downloaded the whole installer, its SHA-256 matched the README, and it installed over the owner's copy in the same folder (checked backup first; data and settings kept). The app opened with the EsyMeet card and the glass setting. Only one EsyType is installed. The downloaded file was deleted afterwards.
- **Found and fixed:** in 0.7.1 the still waves showed small dashes instead of round dots, because each dot was a squashed bar. Each dot is now a round 3 px dot that stretches up to 24 px with the voice, still by GPU transform.
- **Tests:** session 21/21, theme 67/67.

## 0.7.1 (2026-12-02)

The EsyMeet card in every state with smooth waves in the pill's colours, and a fix for a window freeze when a meeting was stopped and another started straight away.

- **Installed on the owner's PC** over 0.7.0 after a checked backup (`D:\EsyAI\EsyType\backups\before-0.7.1 2026-12-02 1603`): database v11 intact (integrity ok), 23 dictations and 2 meetings kept, settings byte-for-byte unchanged, start with Windows kept.
- **Download:** `download/EsyType_0.7.1_x64-setup.exe`, SHA-256 `e43b1ea8fdfa8e3745a1cf608b082f9ca6f06cced748238d7e023723309c9f06`.

### 2026-12-02: The EsyMeet card, smooth waves, and a freeze fixed

- **One EsyMeet card in every state** (owner, after the Mac design):
  - the "EsyMeet" title gets a Beta badge, and one line says what it does;
  - the card has a dot and a large timer, with Start (or Pause and Stop) on the right;
  - You and Others are shown as rows of dots, then the live transcript while recording;
  - "Ask to transcribe when a call starts in Teams, Zoom, Slack or a browser" has its switch on the card.
  - While nothing is recorded the dots stay still; the microphone is not opened before Start.
- **Waves in the pill's colours** (blue, white, amber; a deeper blue and amber in light theme).
  - Each side's level is read 20 times a second through a small call of its own. The level rises at once and falls over about 0.15 s, so the dots follow speech without jitter.
  - The dots move with a GPU transform and are hidden from screen readers, which hear the side's name and device.
- **Fixed: the window could freeze when a meeting was stopped and another started within about 2 s.**
  - The cause was a deadlock around the tray's "Start/Stop meeting transcription" item. While frozen, the second meeting's time was never saved.
  - The item is now changed only after every lock is released. A check of two meetings in a row now sees both saved every 10 s.
- **Known, not fixed:** in the long-talk test, a sentence cut at 15 s sometimes gets an invented ending from Whisper. Two of the recent runs measured 8–9% word errors instead of about 3%.
- **Tests:**
  - Passed: meeting 19/19, session 21/21, long talk 5/5, saving 14/14, echo 8/8, meeting history 16/16, keys 11/11, Polish 25/25, theme 67/67, Undo 13/13.
  - Navigation stopped at "Esc closes the dialog" three times today. The last committed build (without these changes, built in a separate worktree) fails the same way, so it is not from this change. In isolation the step passes.

## 0.7.0 (2026-12-02)

Meeting history (search, copy, Copy for AI, export, delete, retention), the glass slider for the pill and the meeting prompt, the prompt without the consent line, and a fix to how a meeting's time is saved.

- **Installed on the owner's PC** over 0.6.0 after a checked backup (`D:\EsyAI\EsyType\backups\before-0.7.0 2026-12-02 1238`): database v11 intact (integrity ok), 23 dictations and 2 meetings kept, settings byte-for-byte unchanged, start with Windows kept.
- **Download:** `download/EsyType_0.7.0_x64-setup.exe`, SHA-256 `d8b54d108c360132010c95ac9d19ffa0784a153aa75da52112f6e4a6e09d0d65`.

### 2026-12-02: Glass slider; the meeting prompt without the consent line

- **Pill and prompt glass** in Settings > General > Appearance: a slider from 50% to 100% for how solid the recording pill and the "Meeting detected" prompt are. Both follow it at once.
  - 94% (today's look) is marked Recommended and has a "Use recommended" button.
  - A live preview shows both over a half-light, half-dark sample page as you drag.
  - Below 80% it warns that text can be hard to read over light pages.
  - It applies while Windows' Transparency effects are on; otherwise they stay solid.
- **The prompt** is now just "Meeting detected · <app>" with Start transcription and Not now: "Let people know you're transcribing" is gone from it and from the EsyMeet page (owner, 2 Dec: personal, local use). Picture: `docs/images/meeting-prompt.png`.
- **Fixed:** a meeting's time is saved every 10 s from the meeting's own start. It used to count from the app's start, so a crash could lose up to about 12 s of the length instead of at most 10.
- **Tests:**
  - Unit 78/78.
  - Passed: meeting 19/19, session 21/21, keys 11/11, Polish 25/25, theme 67/67, settings recovery 10/10, Undo 13/13.
  - The theme check skips the preview's always-dark pill, as it does the home page's.
  - The meeting suite now checks the prompt has no consent line.
  - The session suite's crash check waits 15 s.

### 2026-12-01: EsyMeet 10, meeting history

- **Meeting history** on the EsyMeet page: search titles and transcripts, and open a meeting's transcript. Each meeting has Copy, Copy for AI (with a short note on who is who), Export (TXT, Markdown, JSON) and Delete.
- **Keep meetings** in Settings > Meetings: 30 days, 90 days, 1 year or until deleted. A meeting being recorded is never touched.
- **Meetings stay apart from History,** as before.
- **Tests:**
  - Unit 78/78.
  - New meeting-history suite 16/16: search, copy, export round-trip, delete wipes the words from the database files, retention, History not mixed.
  - Affected suites passed.
- Record: `docs/testing/2026-12-01-esymeet-10-meeting-history.md`.

## 0.6.0 (2026-12-01)

EsyMeet, meeting transcription on this PC (milestones 8.0 to 9.3): meeting detection, the session, background transcription with dictation first, saved transcripts with crash recovery, the echo check and side names. Nothing leaves the PC and no meeting audio is kept.

- **Installed on the owner's PC** over 0.5.1 after a checked backup (`D:\EsyAI\EsyType\backups\before-0.6.0 2026-12-01 2320`): database updated in place from v9 to v11 (integrity ok), 23 dictations kept, settings byte-for-byte unchanged, start with Windows kept.
- **Download:** `download/EsyType_0.6.0_x64-setup.exe`, SHA-256 `ad8daae486a1f0aade2cdea1b872517fb1b64b685e9802435e375b3329924622`.
- **Not yet tried on real calls:** the owner's real Teams, Zoom or browser call, the microphone-switch check and a real-room echo check are still open.

### 2026-12-01: EsyMeet 9.3, echo check and side names

- **Echo skipped:** without headphones the microphone hears the speakers. A microphone piece whose loudness follows the PC sound's (within 0.5 s) is echo and is not transcribed. The page says how many pieces were skipped and recommends headphones.
- **Names:** Settings > Meetings > *Names in transcripts* renames "You" and "Others", on every meeting's transcript.
- **Tests:**
  - Unit 77/77.
  - New echo suite 8/8 at 150 ms and 350 ms delay: echo scored 0.92–0.93 and was skipped. Your voice scored 0.00 and was kept, and your words said over the others (0.59–0.62) were kept too.
  - The echo is simulated: a real-room check is still to do.
  - Affected suites passed.
- Record: `docs/testing/2026-12-01-esymeet-9.3-echo-and-names.md`.

### 2026-12-01: EsyMeet 9.2, saved transcripts and crash recovery

- **Saved as it goes:** each transcript line is saved as soon as it is transcribed (database v11, `meeting_lines`). Past meetings open their transcript from Recent meetings.
- **No audio kept:** each 30 s audio file is deleted as soon as everything in it is transcribed, and the rest at Stop.
- **Crash recovery:** after a crash, the next start transcribes the audio that was left, skipping what is already saved, then deletes it.
- **Tests:**
  - Unit 75/75.
  - New saving and recovery suite 14/14: 3.1% word errors over the 229-word talk. A crash at 55 s lost nothing and doubled nothing; the recovered lines match the uncut meeting's.
  - Affected suites passed.
- Record: `docs/testing/2026-12-01-esymeet-9.2-saving.md`.

### 2026-12-01: EsyMeet 9.1, meeting transcription with dictation first

- **Pieces:** each side of a meeting is cut into pieces at natural pauses (at most 15 s, with a 1 s overlap and the repeated words removed) and transcribed in the background. Lines appear live on the EsyMeet page.
- **Dictation first:** a dictation always goes before meeting pieces, and a piece in progress is stopped for it and redone.
- **Settings:** meeting pieces use study 8.0's short window on 2 threads.
- **Avoided a whisper-rs 0.16 fault:** its "safe" abort hook reads the wrong memory and cancelled most pieces. EsyType uses the plain hook instead.
- **Tests:**
  - Unit 75/75.
  - New long-talk test: 2.6% word errors over 229 words, no doubled words at joins, first line after 6.3 s.
  - Dictation 2.2 s with a meeting transcribed against 2.2 s without.
  - Affected suites passed.
- **Not saved after Stop yet:** that's 9.2.
- Record: `docs/testing/2026-12-01-esymeet-9.1-transcription.md`.

### 2026-11-25: EsyMeet 8.3, the meeting session

- **The EsyMeet page:** Start transcription, then a timer, level meters for You and Others, Pause/Resume and Stop, and Recent meetings (with "Interrupted" where a session was cut off). The sidebar no longer says "Soon".
- **Where a session starts:** the page, the "Meeting detected" prompt, or the tray. The tray offers Stop during a session and keeps its recording icon.
- **Audio:** 8.1's capture records both sides into temporary 30-second pieces, all deleted at Stop. No text yet (9.1–9.2), no audio kept.
- **Capture changes from the 8.1 report:** a bounded queue, and stream errors acted on within 100 ms.
- **Database v10:** a `meetings` table. The time recorded is saved every 10 s. After a crash, open sessions are marked interrupted as soon as the database opens, and leftover audio is deleted.
- **Tests:** unit 72/72; new session suite 21/21; full regression passed.
- Record: `docs/testing/2026-11-25-esymeet-8.3-session.md`.

### 2026-11-25: EsyMeet 8.2, meeting detection and the "Meeting detected" prompt

- **When it prompts:** a meeting app or browser that holds the microphone for 5 s gets a capsule prompt at the top of the screen, "Meeting detected · <app>", with Start transcription and Not now. It never records by itself and never takes the keyboard.
- **The rules:**
  - Not now holds for the call.
  - An unanswered prompt fades after 30 s.
  - The tray offers "Start meeting transcription" during a call.
- **Settings ▸ Meetings:** Detect meetings (on), a switch per app (Discord off), and what EsyType reads.
- **Detection:** asks Windows which programs have an active microphone stream (audio sessions), every 2 s, and counts only the meeting allow-list, never EsyType.
  - The plan named the registry record, which had not been updated on this PC since September.
- **Pill and prompt:** now raised above other always-on-top windows when shown.
- **Tests:**
  - Unit 70/70; new meeting suite 18/18; theme 67/67; full regression passed.
  - Watcher about 0.24% of one core.
  - Dictation unchanged: 2.9 s against 3.0 s, on battery.
  - Real calls not yet tested.
- Record: `docs/testing/2026-11-25-esymeet-8.2-meeting-detection.md`.

### 2026-11-25: EsyMeet milestone 8.1, dual-audio capture (test tools only; the app is unchanged)

- **New capture module, not yet in the app:** `src-tauri/src/capture.rs` records your microphone and the PC's sound (WASAPI loopback) on one timeline, placed by Windows' own capture timestamps. It is driven by the probe `bench/meet-capture`.
- **Measured over two 60-minute and two 15-minute runs:**
  - 0 reopens, 0 device errors, 0 clipping
  - every test sentence read back exactly by Whisper
  - no drift
  - under 1% of one core, about 12 MB of memory
  - dictation unchanged with capture running (2.2 s against 2.3 s)
- **Fixed during the study:**
  - Windows' overrun notices no longer reopen healthy streams.
  - Silent PC sound now keeps up with the clock.
  - Chunks are placed by capture time, not arrival time.
- **Found:** the laptop microphone repeats the speakers' speech about 60 ms later, so the two tracks stay separate.
- **Device changes, tested with the owner's Bluetooth earbuds:** first the PC sound was lost after a switch. cpal's virtual default device could not be reactivated. Now the real default device is opened, on its own thread: 14 of 14 sentences captured through two switches. A change of microphone is still untested.
- Report: `docs/testing/2026-11-25-esymeet-capture-study.md`. Architecture: `docs/architecture/esymeet-capture.md`.

### 2026-11-25: EsyMeet study 8.0, the engine for live meetings (test tools only; the app is unchanged)

- **Result:** the short encoder window with a 256-frame margin matches today's accuracy (ordinary 0.8%, LibriSpeech 3.4%). It transcribes a 10-second piece in about 1.3 s on 2 threads, so live meeting text can follow speech by about 2–6 seconds.
- **Cost:** product names spelled exactly drop from 148 to 141 of 250.
- **The November repeats** came from the margin being too small.
- **Your own recordings** are still to be checked.
- Record: `docs/testing/2026-11-25-esymeet-engine-study.md`.

## 0.5.1 (2026-11-25)

### The recording pill is a capsule again

- **Owner's request:** the frosted rounded rectangle looked boxy. The pill is back to the capsule shape from before the redesign, with a lighter frost: mostly dark (94%), a faint top sheen and a thin light edge.
- **Removed:** Windows' Acrylic blur, which can only be drawn in a rectangle, and with it the trick that kept the pill's frame looking active.
- **Unchanged:** the wave, the status dot, Hands-free, Stop, Copy, Original and Undo.
- **Tests:** Undo 13/13 (the pill's buttons), polish 25/25, keys 8 of 8 before the Claude app came to the front (including the pill's "Hands-free" label).
- **Installed on the owner's PC** over 0.5.0 after a checked backup (`D:\EsyAI\EsyType\backups\before-0.5.1 2026-11-25 1627`): settings byte-for-byte unchanged, database v9 intact, 23 dictations kept, start with Windows kept.
- **Download:** `download/EsyType_0.5.1_x64-setup.exe`, SHA-256 `31e78a47e16e827954913e94f9821fb7ac900ebcf8cfe9471e374ea7e69ad8d0`.

## 0.5.0 (2026-11-25)

The Mac design (milestones A to F) for Windows. Installed on the owner's PC over 0.4.0 with History and settings kept (`docs/testing/2026-11-24-mac-design-e-f.md`, section 5).

### 2026-11-24: Mac design, milestones E and F, and the frosted pill

**Added**

- **Settings:**
  - Mac-style rows in every section.
  - **Shortcuts:** push to talk on one key (Right Ctrl, Right Alt or Right Shift). Hold to dictate; double-tap for hands-free, tap to stop.
  - **Recording:** start and stop sounds with volume (off by default); a maximum recording length of 5, 10, 20 or 30 minutes.
  - **Speech:** language choice and Translate to English (Small model only).
  - **About:** a new About page.
- **The recording pill:** a frosted, rounded glass look. The wave is unchanged and centred.
- **First-run setup:** ten steps, including "What should EsyType call you?" and "Light or dark?", with progress capsules and the wave on Welcome.

**Fixed**

- A dark box drawn around the recording pill (0.4.0).
- The Acknowledgements toggle in About was smaller than the 32 px minimum.

**Tests**

- Unit 68/68.
- New keys suite 11/11. Every end-to-end suite passes on an idle PC, including those milestone D left pending.
- Dictation time unchanged: 2.1 s against 2.1 s.
- Record: `docs/testing/2026-11-24-mac-design-e-f.md`.

### 2026-11-24: Mac design, milestone D, the list pages

**Added**

- **History:** a banner with counts; filters (Today, This week, Not inserted, your top programs); day cards; search matches highlighted; Copy, Edit and Delete as icon buttons; an Edit sheet.
- **Dictionary and Snippets:**
  - banner chips
  - a category, note (Dictionary) and on/off switch per entry; switched-off entries are kept but not used
  - clash warnings
  - Edit sheets
  - a preview before any import changes anything
- **Style:** banner chips; clickable style cards with live examples; app rules in the row style; Custom style and Clean's options as switches; Try it as six result cards.
- **Scratchpad:** a banner with the note's word count; "2 minutes ago" times; .txt and .md buttons.
- Database change v9: category, note and on/off for Dictionary entries; category and on/off for snippets.

**Fixed**

- Up and Down between list rows now keep to the same button.

**Tests**

- Unit 66/66 and most suites pass.
- Four key-pressing suites still need an idle PC.
- Record: `docs/testing/2026-11-24-mac-design-d.md`.

### 2026-11-24: Mac design, milestone C, Insights

**Added**

- The Insights page:
  - words dictated, words per minute, time saved (with "How?") and a meetings tile for EsyMeet
  - words per day for 7, 30 or 90 days, with the average
  - an 18-week activity grid with hover details, streak, busiest day and words a day when active
  - this week, split by kind of app
  - your typing speed (new setting, 40 wpm by default)
- Database change v8: processing time and words per kind of app per day. Numbers only, kinds from the program's name only, filled once from your History.

**Tests**

- Insights 15/15, unit 65/65.
- Full regression passed; dictation time unchanged.
- Record: `docs/testing/2026-11-24-mac-design-c.md`.

### 2026-11-24: Mac design, milestone B

**Added**

- The Dictation page from the Mac design:
  - a greeting with your first name (new optional "Your name" in Settings ▸ General)
  - a microphone card when Windows blocks the microphone
  - the hero with your numbers: total words, words per minute and day streak, and your Dictionary and snippet counts
  - the last 40 dictations grouped by day
- Usage totals per day (migration v7, numbers only). They keep counting with History off; they start from your existing History; "Delete all EsyType data" removes them.

**Changed**

- Clean or Verbatim moved to the top of the Style page (still in the tray).
- The "Try it" box left the Dictation page; History's empty state opens the Scratchpad instead.
- The window remembers its page, Settings section and folded banners in EsyType's data folder.
- The recording pill is unchanged.

**Tests**

- New home suite 12/12 and unit tests 64/64.
- Full regression passed.
- Record: `docs/testing/2026-11-24-mac-design-b.md`.

### 2026-11-24: Mac design, milestone A

**Added**

- The Mac app's layout:
  - the new sidebar, with EsyMeet ("Soon") and Insights (placeholder)
  - the last page remembered
  - Settings as a panel over the window with eight sections; Esc or a click outside closes it; Ctrl+, and the tray's Settings… open it
  - a Permissions section showing Windows' microphone privacy switch
- Page heroes with the animated voice wave in EsyType's logo colours (amber, white, blue), folding into a pill beside the title.
- Window 1120 × 740, minimum 860 × 600; the Mac's colours, type and radii.

**Fixed**

- Light amber text was below AA on a selected model card; it is darker now.

**Tests**

- Theme 64/64, navigation 17/17, polish 25/25, data 27/27, first run 32/32, History UI 33/33, unit 63/63.
- Record: `docs/testing/2026-11-24-mac-design-a.md`.

## 0.4.0 (2026-11-24)

### Milestone 6.1: light and dark themes and frosted glass

**Added**

- **Three themes** in Settings > Appearance:
  - **Follow Windows:** the default. It switches with Windows' light or dark mode, even while EsyType is open.
  - **Dark:** as before.
  - **Light:** new.
- **The window follows the theme:** the title bar follows it too, and the choice is kept after a restart. Existing settings files are not rewritten and simply follow Windows.
- **Frosted glass while Windows' Transparency effects are on:**
  - frosted dialogs and notifications over a softly blurred page
  - a glass rim on panels, cards and entries
  - everything solid when the switch is off or in high contrast

**Fixed**

- **Red "Delete all" buttons and the white-on-red Delete buttons in dialogs** were below WCAG AA contrast in the dark theme (4.35:1 and 3.76:1); both now pass. Every visible text on every page passes AA in both themes.

**Changed**

- Every colour in the interface is now a theme token (design system section 3.9).
- The recording pill keeps its dark look in either theme.

**Tests**

- **New theme suite:** 33 of 33, covering:
  - every page and the dialog checked for AA contrast in both themes
  - the setting kept after a restart, and the title bar
  - the pill
  - glass on and off
- **Other checks:**
  - unit tests 63 of 63
  - full regression passed
  - dictation time unchanged against pre-6.1, alternating: idle 2.15 s against 2.15 s, half load 3.40 s against 3.40 s
- **Record:** `docs/testing/2026-11-23-themes.md`.

### 2026-11-22: Recording kit for the real-voice benchmark (test tools only; the app is unchanged)

**Added**

- `bench/accuracy/record`: a small recorder that shows one sentence at a time and saves your reading at the microphone's own rate. It uses EsyType's own microphone library and 16 kHz conversion code; nothing was downloaded.
- `bench/accuracy/owner-script.json`: 70 sentences in 12 sections (everyday, accent, fast, slow, quiet, pauses, noisy room, numbers, product names, technical, a 90-second dictation, mixed), plus room-tone and noise-only takes.
- `run.ps1 -Set owner` and `score.py --script`: transcribe and score your recordings by section, including words written where nothing was said.
- How to record: `docs/testing/recording-kit.md`.

## 0.3.0 (2026-11-22)

### Built-in product names (recognition plan, Proposal A)

**Added**

- A fixed list of 29 product, brand and technology names corrected after the engine: "chat GPT" becomes ChatGPT, "Superbase" Supabase, "Versal" Vercel, "Microsoft co-pilot" Microsoft Copilot, "N8N" n8n, "node.js" Node.js. Only forms that are not English words, or phrases whose context makes the product certain. Kept apart from your Dictionary (yours wins; it can't be edited, deleted or exported), with a switch on the Dictionary page (on by default). Clean and Verbatim; History keeps what was heard.

**Changed**

- Dictionary phrases now also join across a dot inside a name ("node.js").

**Tests**

- Product names spelled right 59% -> 80% on 220 benchmark clips (five voices, including Indian English), with not one ordinary or LibriSpeech clip changed; unit 63; Dictionary end to end 18/18; full regression; dictation time unchanged. Record: `docs/testing/2026-11-22-product-names.md`. Benchmark tools: `bench/accuracy/`.

### 2026-11-22: Phase 5, Milestone 5: Windows installer (0.2.0)

**Added**

- A per-user Windows installer (Tauri's NSIS bundler, no administrator prompt): folder choice, Start menu and desktop shortcuts, an entry in Windows' Apps list, EsyType's icon and side panel. Upgrades keep every setting and all data; an older installer over a newer EsyType is refused.
- An uninstaller that removes the program, shortcuts and start-with-Windows entry and keeps your data unless you tick "Also delete my settings, History, notes and downloaded speech models"; then only EsyType's own files go.
- Version 0.2.0.

**Tests**

- New `installer-e2e.ps1` (36 checks, run on a separate "EsyType Test" product so your EsyType is never touched) and `installer-screenshots.ps1`; full regression on mains; dictation time unchanged. Your PC switched to the installer after a checked backup; settings, History and the startup entry unchanged. Record: `docs/testing/2026-11-22-installer.md`.

### 2026-11-22: Phase 5, Milestone 4: page polish, accessibility and the app icon

**Added**

- One toolbar on every list page: heading with a count; Import, Export CSV, Export JSON, then Delete all; a search box with a clear button (Esc clears). Placeholder rows while loading, one "Nothing matches" line with Clear search, and an empty state with a first action on every page.
- Keyboard: Up/Down between rows, Esc cancels an edit, Enter or Ctrl+Enter saves, focus moves to the next row after a delete. A toast after every delete and saved edit.
- Accessibility: 32 px minimum targets, Windows high-contrast styles everywhere (pill included), a polite live region announcing each dictation in the main window.
- New app icon (the waveform in the pill's colours, drawn for each size) and a tray icon with a red dot while dictating.

**Fixed**

- Focus now returns to the button that opened a dialog (it was lost after every confirmation).
- A hide timer from one dictation could hide the next dictation's pill, and its Undo button, when the two came within about 5 s.

**Tests**

- New `polish-e2e.ps1` (25/25) and `forced-colors.ps1`; unit tests 59; full regression passing on mains with the final build; dictation time unchanged (idle 2.1 s, half load 3.2-3.4 s). Installed 22 Nov; settings, History and the startup entry unchanged. Record: `docs/testing/2026-11-22-page-polish.md`.

### 2026-11-21: Phase 5, Milestone 3: settings and data management

**Added**

- Backups: one `.esytype-backup` file with History, Dictionary, Snippets, notes and settings (not the models; not encrypted). Restore checks the file first, shows what it holds, makes a safety copy and offers Undo restore; a failure puts the data back.
- Settings export and import, showing every change first and never taking another PC's microphone or model folder.
- History export (CSV, JSON; all or the search results).
- Settings, Data and privacy: data and model sizes, History's privacy switches (moved from the History page), internet use, Delete all EsyType data (models only when ticked).

**Tests**

- New `data-e2e.ps1` (27/27, three runs); unit tests 58; full regression; dictation time unchanged. Your data was backed up first, from a copy (`D:\EsyAI\EsyType\backups`). Record: `docs/testing/2026-11-21-data-management.md`.

### 2026-11-21: Phase 5, Milestone 2: first-run wizard

**Added**

- An eight-step setup on first start: welcome, privacy (with a Keep History switch), speech model with this PC's hardware and a recommendation (Base, or Tiny when Base does not fit), download with speed, time left, Cancel, Retry and a visible SHA-256 check, a 3-second microphone test with a level bar, shortcut, Try it, and a summary. Existing users never see it; Settings → About has Run setup again.
- Shortcuts are changed by pressing the keys (wizard and Settings), with EsyType's own shortcuts paused meanwhile and always restored; unusable combinations are refused with a reason.

**Changed**

- Decision 0009: Ctrl+Space stays the default hold-to-talk shortcut; the wizard names its clashes.

**Fixed**

- Changing one shortcut failed when another program held the other one.

**Tests**

- New `firstrun-e2e.ps1` (32/32, four runs) with a local model server (`model-server.py`); `ui-screenshots.ps1 -Setup`; full regression; dictation time unchanged (2.2 s idle, 3.2–3.4 s half load). Record: `docs/testing/2026-11-21-first-run.md`.

### 2026-11-21: Phase 5, Milestone 1: foundation

**Added**

- Sidebar navigation (Dictation, History, Dictionary, Snippets, Style, Scratchpad, Settings) with the engine status always visible; arrow keys move between pages.
- Dictation is now a home page (shortcuts, Try it, last dictation, Clean/Verbatim); every other setting moved, unchanged, to a new Settings page with sections, a Data and privacy section (where data is kept, Open folder) and About.
- In-window confirmation dialogs (instead of the browser's), toasts, banners, empty states, a loading skeleton, line icons, high-contrast and large-text layouts.

**Fixed**

- A `settings.json` that could not be read was silently replaced by defaults on the next save. Now readable values are kept, only bad ones reset, the original is copied aside, and the window says what happened.
- Model speeds showed as "1.2000000476837158 s"; the window could scroll twice.

**Tests**

- New `navigation-e2e.ps1` (14/14) and `settings-recovery-e2e.ps1` (10/10); `ui-screenshots.ps1` for layout checks; full regression; dictation time unchanged (2.2 s idle). Test fixes: spacing and slow-paste counters (PowerShell 5.1 JSON quirk), Word focus in spacing, History's wait. Record: `docs/testing/2026-11-21-foundation.md`.

### 2026-11-21: Automatic speech threads = physical cores

**Changed**

- Automatic processor threads now means one per physical core, at most all logical processors but one (4 on a 4-core, 8-thread PC; was 7). With other programs busy, 10 s of speech now takes 3.4 s instead of a median 43 s (up to 2 minutes, sometimes nothing); idle it takes 2.2 s instead of 1.8 s. A thread count chosen in Settings is kept. Owner approved (decision 0024).

**Tests**

- `bench/e2e/threads-probe.ps1` measures time, responsiveness, warm-up and accuracy by thread count, idle and with other programs busy. Result: the automatic 7 threads take a median 43 s (one failure in six) for 10 s of speech under half load, 4 threads 3.5 s; idle 1.8 s against 2.2 s. Physical cores recommended as the automatic count; **not applied** until the owner approves. Record: `docs/testing/2026-11-21-whisper-threads.md`.

### 2026-11-20: Insertion reliability; AI enhancement deferred

**Fixed**

- Word sometimes inserted the user's clipboard instead of the dictation on a busy PC, while EsyType reported success. Word reads the clipboard several times per paste, and the last read could come after EsyType put the user's clipboard back (250 ms). The dictation now stays on the clipboard for at least 1 s after the target asks (up to 3 s for a slow target), on a separate thread so nothing waits for it; the next paste, Copy buttons and quitting wait for the restore. If something else was copied in that time, the newer copy is kept.
- A program reading the clipboard without a window (as Chrome does) right after the paste key could be counted as the paste. Such reads are now refused for programs known to identify themselves (Word, Excel, PowerPoint, Outlook, OneNote, Notepad, and any program seen doing so).
- No space between text typed by hand and the dictation ("Shopping listWe need milk."), and possible doubled spaces after typing. EsyType now reads the one character before the cursor (UI Automation, or the standard text-box messages; never in password fields, never stored) and adds a space only after a letter, digit or end punctuation. Where the text cannot be read it adds one only when directly continuing its own dictation (within a minute, no typing or clicking in between).

**Changed**

- AI enhancement (Phase 5) deferred by the owner: no language model, AI model download or cloud AI; not cancelled. See `ROADMAP.md` and decision 0022.

**Tests**

- Word, repeated: 35 of 35 (normal, background reader, slow, slow with reader, real compiles); new `word-repeat.ps1`, `slowpaste-e2e.ps1`, `spacing-e2e.ps1` (15 of 15) and measuring tools; clipboard checks wait for the restore. Full regression passed twice on an idle PC. On a heavily loaded PC speech recognition slows to 7–58 s (finding, not yet fixed). Record: `docs/testing/2026-11-20-insertion-reliability.md`.

### 2026-11-20: Scratchpad (Phase 4 complete)

**Added**

- Scratchpad tab: plain-text notes on this PC, saved automatically (half a second after typing or dictating stops, and on switching note or tab, hiding the window or quitting). Search, copy all, export .txt or .md, delete and delete all with confirmation. Dictation goes in at the cursor with Clean, styles, Dictionary and Snippets. Notes are kept until you delete them; History's settings never touch them. Database schema version 6.
- "Open Scratchpad" in the tray menu.
- Tests: note storage unit tests; `bench/e2e/scratchpad-e2e.ps1` (14 of 14) and `tryit-e2e.ps1` (hold and toggle); a full regression pass of every earlier end-to-end suite.

**Fixed**

- Hold-to-talk kept recording after the keys were let go while EsyType's own window was in front (Scratchpad, "Try it"): EsyType now watches the keys itself while holding.
- A hold could be cancelled as too short when recording was slow to start; the hold is now measured from the key press.

### 2026-11-20: Undo last dictation

**Added**

- Undo on the pill and with Ctrl+Alt+Z: sends the app's own Ctrl+Z once, only for the last dictation, within 60 seconds, in the same window and if you have not typed or clicked since; otherwise it tells you why and sends nothing. Never offered in consoles and terminals (and an editable list of programs).
- Use original on the pill: replaces Clean's text with what was heard, in place.
- Paste last (Alt+Shift+Z): pastes the most recent dictation again.
- `{cursor}` in snippets: the caret lands where the marker was.
- History marks undone dictations (database schema version 5).
- Tests: guard unit tests; `bench/e2e/undo-e2e.ps1` (13 of 13) and `undo-apps-e2e.ps1` (Notepad, Word, Chrome: 12 of 12).

**Fixed (found by the tests before release)**

- The keyboard/mouse watch behind "no typing since" did not start; then it kept only the latest input. Both fixed; if the watch cannot start, Undo is refused.
- The pill could become the active window when its buttons were pressed through accessibility tools; it is now a no-activate window.

### 2026-11-20: Writing styles

**Added**

- Style tab: Standard, Professional, Formal, Casual, Concise and Custom, applied by rules in Clean mode to the app you dictate into (spoken forms written out, contractions expanded, end punctuation, stock phrases shortened, hedges dropped). Per-program rules with editable starters, a default for other programs, Custom switches and a try-it box. Styles never change snippet text or dictionary terms, and never apply in Verbatim.
- The pill shows the style used ("Done · Formal"); History records it (database schema version 4).
- Tests: 68 style cases and 5 more unit tests; `bench/e2e/style-e2e.ps1` (12 of 12).

**Changed**

- Speed tests take the best of three runs (single runs were sometimes slowed by parallel tests or power saving).

### 2026-11-20: Snippets

**Added**

- Snippets tab: say a trigger to insert saved text (signatures, addresses, links), line breaks included, exactly as written. Whole-dictation (default) or anywhere in a sentence (triggers of two words or more). `{date}`, `{time}` and `{day}` placeholders with a preview. Add, edit, delete, search, import and export (CSV, JSON), delete all. Works in Clean and Verbatim.
- Database schema version 3 (snippets table); History and Dictionary kept through the upgrade.
- Tests: 50-case matching table and 7 more unit tests; `bench/e2e/snippets-e2e.ps1` (14 of 14).

### 2026-11-19: Dictionary

**Added**

- Dictionary tab: words (spelled exactly as entered) and corrections (when I say X, write Y), in Clean and Verbatim, never changed by Clean's rules. Add, edit, delete, search, import and export (CSV for Excel, JSON), delete all. Use counts.
- After you edit a History entry, EsyType offers to add the change to the dictionary. Nothing is learned silently.
- Optional engine hint (off by default): measured to spell names right far more often but about 40% slower and slightly less accurate on ordinary speech.
- Database schema version 2 (dictionary table); History is kept through the upgrade.
- Tests: 26 unit tests, `bench/e2e/dictionary-e2e.ps1` (13 of 13), `bench/dictionary-hint/` measurement.

**Fixed**

- The first Dictionary field kept its old name for screen readers after switching to Correction.
- Test harness: windows found by process, not title; no hang when another program is not responding.

### 2026-11-19: Clean mode

**Added**

- Clean mode (default) and Verbatim, switchable in the window and from the tray icon. Clean removes fillers ("um", "uh"), follows "scratch that", "new line" and "new paragraph", writes spoken numbers by context (£25, 10%, 3:30 pm, 5 March 2026, 21st, 5 kilometres; zero to nine stay words), and fixes capitals. Rules only, on this PC.
- The original is kept: History shows it with Copy original and Use original instead; the pill offers Original for a few seconds after a dictation Clean changed.
- Options: digits for small numbers; also remove "you know", "I mean", "like", "sort of", "kind of" when set off by commas.
- Tests: 96 rule cases, speed and accuracy checks, `bench/e2e/clean-e2e.ps1` (10 of 10, speech from Windows text-to-speech).

### 2026-11-19: insertion reliability; History complete

**Changed**

- Pasting now confirms that the target program took the text (clipboard promise) and uses Shift+Insert. Success is reported only when confirmed.
- When a paste is not confirmed, the pill says "Not typed" and offers Copy; your clipboard is left as it was; History records `failed`.
- History outcomes are pasted, typed, copied or failed.
- The production copy is installed in `D:\EsyAI\EsyType\app` (`scripts/install-local.ps1`), apart from every build folder; Start menu and start-with-Windows point there.

**Fixed**

- EsyType could report a paste as done when nothing was inserted (a background program reading the clipboard on Ctrl+V made it look successful).
- Text copied after a window change kept the leading space meant for consecutive dictations.

**Tests**

- `bench/e2e/insertion-e2e.ps1`: 24 of 24 (test window, no text field, typed, window change, Word, Chrome, ChatGPT, Notepad) and ChatGPT in Chrome 15 of 15; History regression 19 of 19.

### 2026-11-19: History

**Added**

- History page: every dictation is saved locally after it is inserted; search, copy, edit (with "undo my edits"), delete, and delete all with a confirmation.
- Privacy settings: history on or off (off saves nothing), keep 30 days, 90 days (default) or until deleted, record the program name (executable file name only) and keep the original transcription, each switchable. Audio is never saved.
- Local SQLite database (`esytype.db`) with versioned migrations, a temporary backup during upgrades, and protection for databases from newer versions.
- "English only for now" stated on the main screen.
- Tests: 4 database unit tests; `bench/e2e/history-e2e.ps1` (17 of 17), including history off, a corrupt, a newer and a locked database.

**Changed**

- A dictation whose insertion fails is still kept in History, so the words are not lost.
- Test builds (`e2e` feature) use their own app identity, so they can run while an installed EsyType is open.

**Fixed (History verification)**

- Deleted, expired or replaced history text could linger in the database's write-ahead log; the log is now flushed and emptied after each.
- Entries that expired while EsyType was idle stayed visible until the next dictation; they are now removed whenever History opens.
- Test builds switched off the installed EsyType's start-with-Windows entry (shared startup name); they no longer touch it. The owner's entry was restored.

**Tests**

- `history-ui-e2e.ps1` (33 checks, every History control and real-age retention), `history-apps-e2e.ps1` (Notepad, Word, Chrome), a read-only database case, and three new unit tests.

### 2026-11-19: milestone stabilisation

**Added**

- Configurable model storage with a verified move; the Base model now lives on D:.
- System tray icon; single instance; start with Windows (on by default, starts hidden in the tray).
- Bundled Silero voice activity model: silence and noise no longer produce invented text.
- Full clipboard save and restore (text, HTML, images, file lists), so dictation pastes instead of typing.
- A space between consecutive dictations into the same window.
- Microphone fallback to the Windows default with a warning when the chosen one is missing.
- Tests: insertion into Notepad, Word, Chrome and ChatGPT; clipboard types; VAD; accuracy through the app; restart and persistence; reliability.

**Fixed**

- The recording pill never hid after its first appearance.
- After a login start, keyboard focus went to the hidden pill window.

**Clarified**

- The Windows 11 Notepad paste failure was caused by the test harness (a Notepad prompt it triggered), not by EsyType.

### 2026-11-17: first dictation milestone

**Added**

- Desktop app (`src-tauri`, `src`): global shortcuts (hold Ctrl+Space, toggle Ctrl+Shift+Space, Esc to cancel), microphone capture, floating recording pill, local transcription on a background thread, insertion into the previous app with clipboard restore, a typing fallback and a wrong-window guard.
- Model choice screen: Tiny, Base, Small with size, memory, measured speed and fit; downloads only the chosen model with SHA-256 verification; switch later from the same screen.
- Thread setting: Automatic (logical processors minus one) or a fixed number.
- Tests: 7 unit tests, a local-server download test, a microphone test, and `bench/e2e/dictation-e2e.ps1` (13 of 13 checks passed).

**Known issues**

- Windows 11 Notepad received `"""` instead of the text through the paste path in one run; not reproduced elsewhere.

### 2026-11-17: speech benchmark and model lineup

**Added**

- `bench/stt-bench`: benchmark program using whisper.cpp through `whisper-rs`.
- `docs/testing/2026-11-17-stt-dev-pc.md`: speed, memory, accuracy, cold/warm and thread results for Tiny, Base and Small on the development PC.
- Decision 0012: three speech models (Tiny, Base, Small), Base as the proposed default.

**Changed**

- Architecture: three-model lineup; recommendation computed from measured data and the user's hardware, not a fixed table; only the selected model is downloaded; threads default to logical processors; model warm-up at start-up.
- Open-source evaluation: removed the provisional hardware-to-model table.

**Found**

- whisper.cpp built with the default Rust `cmake` settings on MSVC is unoptimised (about 7 times slower); fixed in `.cargo/config.toml`.
- Shortening the encoder window is 2 to 8 times faster on short clips but caused repetition loops on 2 of 18 clips; left off.

### 2026-11-16: build toolchain

**Development environment changes on the build PC**

- Rust 1.100.0 (minimal profile, clippy, rustfmt) installed in `D:\AI Projects\Tools\rust`.
- Microsoft C++ Build Tools 2022 (MSVC 14.44) with the Clang component installed in `D:\AI Projects\Tools\vs`; Windows SDK 10.0.26100 installed on C: by Microsoft's installer.
- CMake 3.31.6 (bundled) added to the user PATH; `RUSTUP_HOME`, `CARGO_HOME` and `LIBCLANG_PATH` set as user variables.

**Verified**

- whisper.cpp builds through `whisper-rs` and runs on this PC.

**Found**

- `libclang` is a build requirement on Windows: `whisper-rs-sys` 0.15.0's bundled bindings fail to compile here. Recorded in the open-source evaluation's risk table.

### 2026-11-15: research and architecture

**Added**

- Project folder and documentation structure.
- `docs/research/esyai-brand-analysis.md`: brand identity observed on esyai.co.uk with REA, including exact colour, type, glass, radius, shadow and motion values, and 23 reference images in `docs/research/assets/`.
- `docs/research/wispr-flow-analysis.md`: competitor analysis from the public site, 22 public help articles and a measured install footprint.
- `docs/research/open-source-evaluation.md`: evaluation of speech engines, VAD, local language models, desktop frameworks and supporting libraries, with versions, activity and licences read from the live registries.
- `docs/architecture/system-design.md`: process model, components, pipeline, shortcuts, insertion, model management, storage, privacy and packaging.
- `docs/design/esytype-design-system.md`: design tokens, materials and fallbacks, components, recording pill and waveform.
- `docs/decisions/README.md`: eleven decision records.
- `docs/testing/benchmark-plan.md`: benchmark and functional test plan.

**Development environment changes on the build PC**

- Node.js upgraded from 24.13.1 to 24.22.3 (required by REA).
- REA 6.9.0 installed globally and registered with Claude Code.
- ponytail 5.3.3 plugin installed for Claude Code.

**Not done**

- No application code exists.
- No benchmark or test has been run.
- Rust, C++ build tools, CMake and LLVM are not installed.
