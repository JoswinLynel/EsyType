# 0.14 reliability milestone: never silently lose dictated words or meeting transcripts. Test record

**Date:** 12 December 2026 · **Owner approval:** "EsyType 0.14 — Approval to Begin Reliability Milestone" · **Builds:** e2e test build and a one-off "EsyType Test" installer, both in `D:\AI Projects\Tools\e2e`; the installed EsyType was not touched · **Nothing downloaded; no dependency added; no model, speech or recognition setting changed; database unchanged (v12)** · **Not committed, not released**

## 1. What was built

### 1.1 Meeting pieces that fail are kept and retried (`main.rs`, `stt.rs`, `history.rs`, `meet.tsx`)

- **Before:** a meeting piece whose transcription or save failed was logged and its audio deleted with the rest. The words were gone, and nothing showed they were missing.
- **Now:**
  - The speech engine hands the audio back with every result, including errors and an engine that has stopped.
  - **Kept:** a piece that fails is written to `meeting-audio\<meeting>\failed\<side>-<start ms>-<flags>.f32`. The write goes through a `.part` file, then a rename.
  - **Clean-up:** Stop and crash recovery delete only the `part-*` folders. Failed pieces stay.
  - **Retried:**
    - automatically at the next start;
    - with **Retry** on the meeting (live card or saved transcript).
  - **After a retry succeeds:** the file is deleted, and the folder too once it is empty. Each retried line goes in at its own time.
  - **No duplicates:**
    - A line is not saved twice for the same side and start time.
    - Crash recovery skips audio that a kept piece already covers.
  - **Clearly marked:**
    - The meeting list shows **Not all transcribed**.
    - The transcript says how many pieces, at what times, and that their audio is kept until they are transcribed or the meeting is deleted.
  - **Deleted meetings:** a folder whose meeting no longer exists (deleted, or past the retention period) is removed at start-up. Delete all data removes kept pieces too.

### 1.2 Dictations that fail are kept, with Try again (`main.rs`, `home.tsx`)

- **Before:** if transcription failed (engine error, crash in the pipeline, Quit while transcribing), the recording was dropped.
- **Now:**
  - **When audio is written:** only when a dictation could not be finished, or when EsyType is closed while transcribing. The recording goes to `dictation-retry\<time>.f32` (via `.part`, then a rename). Normal dictations are still never written to disk.
  - **Notice:** the Dictation page says "A dictation (N s) could not be transcribed", with **Try again** and **Discard**.
  - **Try again:** transcribes the oldest kept recording and **copies** the text, ready to paste. It does not type it into whatever window happens to be in front.
  - **Discard:** asks first, then deletes.
  - **The pill:** says the recording is kept.
- **A crash inside the pipeline is caught:**
  - The locks it held are cleared.
  - The pill shows an error.
  - EsyType keeps working, where before every later dictation could fail.
- **Quit while transcribing:** EsyType waits up to 10 s for the dictation to finish. If it can't, the recording is kept, and EsyType then closes.

### 1.3 Microphone and stuck-dictation protection (`audio.rs`, `stt.rs`, `main.rs`)

- **Microphone unplugged or failing mid-dictation:**
  - The recording stops at once.
  - What was heard is transcribed.
  - The pill says the microphone was disconnected.
  - Harmless audio-driver notices (buffer underruns, a device change Windows handles itself) are ignored.
- **Windows blocking the microphone** (Privacy & security): the pill says where to allow it, instead of a silent empty recording.
- **No restart needed:** the next dictation opens the microphone afresh.
- **Transcription time limit:** 2 minutes plus 6 s per second of audio, so 62 minutes for a 10-minute dictation. Base takes about 64 s for that, so the limit only catches a stuck engine. After it, EsyType is usable again and the recording is kept.

### 1.4 Uninstaller clean-up (`installer-hooks.nsh`)

- **Box ticked:** now also deletes the following, which were left behind before:
  - `problems.log`
  - `ui-state.json` (and its `.tmp`)
  - `app-icons\*.bmp`
  - `dictation-retry\`
  - `meeting-audio\<meeting>\part-*\{mic,system}-*.f32`, `offset_ms`
  - `meeting-audio\<meeting>\failed\*.f32`
- **Only these file names are deleted.** Folders are removed only when empty.
- **A folder link inside `meeting-audio` is not followed.**
- **Box unticked (the default):** everything stays, as before.

### 1.5 Wording

- The privacy text said audio is never saved. It now says when it is: a dictation that failed, until you try again or discard it. Changed in:
  - README
  - History
  - setup's privacy step
- EsyMeet's lead says audio isn't kept once it is transcribed.
- README's uninstall line lists what the tick box now removes.

### 1.6 Test switches (test builds only, `#[cfg(feature = "e2e")]`)

`ESYTYPE_TEST_FAIL_PIECES`, `ESYTYPE_TEST_FAIL_DICTATION`, `ESYTYPE_TEST_PANIC_DICTATION`, `ESYTYPE_TEST_SLOW_DICTATION_SECS`, `ESYTYPE_TEST_DICTATE`, `ESYTYPE_TEST_QUIT_AFTER_SECS`, `ESYTYPE_TEST_MIC_LOST_MS`, `ESYTYPE_TEST_MIC_DENIED`. None exists in the release program.

## 2. Tests

**Unit tests: 92 passed, 0 failed** (5 skipped by design). Run with `LOCALAPPDATA` in a temp folder. New:
- `kept_audio_files`: failed meeting pieces and kept dictations round-trip through their files, and Stop's clean-up keeps the failed pieces. It found a real bug: the "Others" side was misread from the file name. Fixed.
- `timeout_grows_with_the_recording`
- `meeting_exists` asserts in the meeting test

**End to end, on the test build** (own window and own data folder; no keys sent, nothing typed, clipboard not touched):

| Suite | Result | What it shows |
|---|---|---|
| `meet-retry-e2e.ps1` (new) | **13/13** | Two pieces fail: their audio is kept, the meeting is marked and named. Retry: both lines added in time order, files and folder deleted, whole transcript 3.1% word errors, nothing doubled. A piece kept at close is transcribed at the next start (5 s). |
| `dictation-recovery-e2e.ps1` (new) | **13/13** | Failed dictation kept whole, notice with Try again and Discard; Discard asks then deletes; a crash in a dictation keeps the recording and EsyType keeps working; microphone lost at 1.5 s of an 8 s dictation stops the recording at once and keeps the 1.5 s; Quit while transcribing still closes and keeps the recording, offered at the next start; microphone blocked: the pill names the setting, nothing kept |
| `meet-save-e2e.ps1` (regression: crash recovery changed) | **14/14** | Microphone side fed silence, so the room was not recorded |
| `uninstall-cleanup-e2e.ps1` (new, "EsyType Test" product) | **9/9** | Unticked keeps all 18 files. Ticked deletes every EsyType file and folder, keeps the user's files (also one inside a meeting folder), and does not follow a folder link. The owner's EsyType is unchanged after each step. Nothing is left installed. |

First runs of the new suites had test-script faults, fixed:
- an exact-name match;
- a PowerShell 5.1 file-deletion quirk;
- the window reopening on the last page.

## 3. Long dictations (2, 5 and 10 minutes)

**Method:**
- **Audio:** `bench/accuracy/long.py build` joins the accuracy clips into one recording, with 0.4 s between sentences, the five computer voices in turn, and known text.
- **Transcription:** stt-bench with the app's settings (`ESYTYPE_BENCH_APP=1`, 4 threads as the app's Automatic on this PC, greedy, whole recording at once as the app does).
- **Scoring:** `long.py score`.
  - Peak memory is the speech engine's process alone. The app's windows add to this (not measured here).
  - "rep" counts 4-word runs said again within 30 words, a Whisper loop.
  - "drop" is the longest run of script words missing.

| Model | Audio | Word errors | Sub/Del/Ins | rep | drop | Time | Speed | CPU cores | Peak MB |
|---|---|---|---|---|---|---|---|---|---|
| Base (default) | 2 min | **22.8%** | 17/18/8 | 0 | **17** | 11.9 s | 0.10 | 3.84 | 364 |
| Base | 5 min | 11.9% | 38/2/18 | 0 | 1 | 32.3 s | 0.11 | 3.88 | 392 |
| Base | 10 min | 11.5% | 74/3/37 | 0 | 1 | 64.0 s | 0.11 | 3.90 | 438 |
| Base, same 2 min as 25 separate dictations | 1.9 min | 13.8% | 16/2/8 | 0 | 1 | 51.8 s | 0.46 | | 260 |
| Tiny | 2 min | 12.2% | 16/1/6 | 0 | 1 | 6.7 s | 0.06 | 3.81 | 293 |
| Small | 2 min | 11.6% | 13/1/8 | 0 | 1 | 44.7 s | 0.37 | 3.96 | 605 |

**Findings:**
- **Speed and memory are fine up to the 10-minute limit.** A 10-minute dictation takes about 1 minute with Base. Memory rises by about 75 MB from 2 to 10 minutes. CPU stays at the 4 threads set.
- **Long recordings are not less accurate than short ones**, apart from the drop below: 11.5–11.9% at 5 and 10 minutes against 13.8% for the same sentences one by one. Most errors are product names (for example "Chat GPT", "Easy Type"), as in the earlier accuracy baseline.
- **No repeated or looping text at any length.**
- **Found: Whisper can silently skip the end of a long dictation.** The 2-minute Base recording lost its last two sentences (17 words), with no error.
  - Same 2 minutes with 1 s of silence added at the end: the same loss.
  - Eight other lengths (1.5, 2.5, 2.9, 3.5, 4, 4.4, 5 and 10 minutes): no loss.
  - Tiny and Small: no loss on the 2-minute recording.
  - Greedy decoding is repeatable, so it is a property of where the 30-second windows fall, not chance.
  - **Not fixed:** the approval says not to change recognition until the real-voice baseline is documented. A likely fix, for the owner to decide after the baseline, is cutting long dictations at pauses into pieces under 30 s, as EsyMeet already does. Recovery does not catch this, because no error is raised.
- **Recovery for long dictations:** the transcription limit for 10 minutes is 62 minutes (1 minute needed). A kept 10-minute recording is 38 MB on disk.
- **Not measured:** a long dictation typed into a real program (insertion of about 1,000 words) needs the owner's permission, because it types and uses the clipboard.

## 4. Real-voice baseline

**Not recorded yet: it needs the owner.** The kit is ready (`docs/testing/recording-kit.md`, about 15 minutes of reading). Recordings stay in `D:\AI Projects\Tools\bench\audio\owner` and are never uploaded or committed. After recording, the scoring commands in that document give word and character error rates by section, product names, and recurring errors. No recognition setting will change before that baseline is written up.

## 5. Known limitations

- ~~A crash between transcription and typing loses that text.~~ Fixed the same day: section 7.
- **A stopped speech engine:** if the speech thread itself dies, Try again and Retry need a restart. The audio stays on disk.
- **Windows shutdown or sign-out while a dictation is being transcribed** is not handled, unlike Quit. Meetings are, through crash recovery.
- **Exports:** a retried meeting piece has no gap marker before it.
- **Meetings removed by the retention period** lose their kept pieces at the next start, not at once (Delete removes them at once).
- **Try again works on the oldest recording first, one at a time.**
- **The 2-minute end-of-dictation loss in section 3 is not fixed.**
- **Insertion into Word, Chrome, Notepad and ChatGPT** was not tested: the owner's conditions allow only the test build's own window (section 6).
- **unslop** (`CLAUDE.md`) was not run. No screen was added or redesigned: the notices use the existing Banner and chip components, and the recording pill's design is unchanged (existing error messages only).

## 6. Interactive tests, 12 Dec 2026 (owner approval, same day)

Rules followed: only the e2e test build (`esytype-e2e.exe`, its own identifier and scratch data folders) and its own test windows. Keys were sent only while a test window was in front. The meeting suites' microphone side was fed a silent file. The clipboard was backed up before the run (text and HTML; two Chromium-internal formats cannot be kept) and restored and verified afterwards. The installed EsyType was closed only for the Ctrl+Space suites and was restarted from the owner's terminal. Logs: `D:\AI Projects\Tools\e2e\logs-1212\`; runner: `D:\AI Projects\Tools\e2e\run-1212.ps1`.

### 6.1 New tests (`bench/e2e/retry-long-e2e.ps1`), 8 of 9

| Check | Result |
|---|---|
| A failed dictation is kept | pass |
| Try again copies the transcribed text | pass: 2.0 s, 4.4% word errors over 23 words |
| The recording and the notice then go | pass |
| 2-minute dictation typed into the window | pass: 175 of 189 words in 10 s, 403 MB peak |
| 2 minutes: nothing dropped | **fail, as expected**: 18.0% word errors, 18 words missing, longest missing run 17. This is the end-of-dictation loss from section 3, now seen in the app itself |
| 2 minutes: clipboard put back | pass |
| 10-minute dictation typed into the window | pass: 1,007 words (993 in the script) in 54 s, 525 MB peak |
| 10 minutes: nothing dropped | pass: 6.8% word errors, 2 missing, longest run 1, no repeats |
| 10 minutes: clipboard put back | pass |

### 6.2 Existing suites with the installed EsyType running: 372 of 373 checks

All passed: contact 13, keys 11, scratchpad 15, firstrun 34, polish 25, navigation 19, home 12, data 27, settings-recovery 10, history-ui 37, dictionary 18, snippets 14, style 12, clean 10, tryit 2, slowpaste 21, undo 13, insertion 12, spacing 12, meet-session 21 and meet-history 16. history passed 18 of 19.

- **history, "No audio or other files written": fail, outdated check.** The file it found is `app-icons\powershell.exe.bmp`, the program-logo cache added in 0.13.0. The check predates that and was not updated. This is not a 0.14 change.
- insertion and spacing ran with `-Apps none` (test window only). undo-apps has no checks without real programs (0 of 0).

### 6.3 Ctrl+Space suites (installed EsyType closed)

| Suite | Result |
|---|---|
| dictation | 13 of 13 (see the note below) |
| accuracy | no failures: 3.8% word errors through the app on 680 words (whisper.cpp alone: 3.4%), 6 to 10 s from release to text |
| clipboard-vad | 15 of 15 |
| reliability | 11 of 13. **Both failures also happen on 0.13.2**, run as a separate test build from a worktree of `main`: "Mouse Stop on pill" and "20 repeated dictations" (0/20 counted, although the window text grew by one transcript on every repeat, which points to the check's own counting) |
| restart | 7 of 8. **"First dictation after a restart has no leading space" also fails on 0.13.2** |

**Note on the dictation suite:** its first run failed 5 of 13 because the script's default program was a non-test developer build from 11 Dec (`src-tauri\target\release\esytype.exe`). That build records the real microphone, so each dictation heard the room for about 1.5 s. Nothing was transcribed ("No speech heard") and nothing was saved. Its data went to the scratch folder. It also wrote a startup entry, but only in the test shell's private copy of the registry: the real startup entry still points to the installed app (6.4). The default now points to the e2e build, and the rerun on the e2e build passed 13 of 13.

### 6.4 Production unchanged

Snapshots of the real installation (`D:\AI Projects\Tools\e2e\prod-before.json` and `prod-after.json`, both taken in the owner's own terminal) match: the app file hashes, the data files with their sizes and hashes, the settings hash, the database row counts (59 transcripts, 3 meetings, 4 meeting lines, 1 dictionary entry, schema 12), the startup entry (`D:\EsyAI\EsyType\app\esytype.exe --minimized`), the Apps entry (0.13.0) and the Start menu shortcut. The only difference is the process id, because the app was restarted.

**Correction to section 2:** the "your EsyType untouched" checks in the uninstall-cleanup and installer tests read the test shell's private copy of `%LOCALAPPDATA%` and of the registry, not the owner's real ones. The test product was installed into that same private view, so the owner's real data was never exposed. But those checks did not prove it either. 6.4 is the real check.

### 6.5 The three open issues (investigated, nothing changed)

- **A crash between transcription and typing.** The kept recording is dropped as soon as transcription returns (`main.rs`, `in_flight = None` right after `transcribe`). History is written only after insertion. Smallest fix: clear `in_flight` only after the History save. A crash in that window then leaves the recording for Try again. Try again only copies the text, so a crash after typing would at worst offer the same words again.
- **Windows shutdown during transcription.** There is no end-of-session handling (no `WM_QUERYENDSESSION`, `WM_ENDSESSION` or `ShutdownBlockReasonCreate`). Proposed fix: while a dictation is in flight, register a block reason ("Finishing a dictation") and answer `WM_QUERYENDSESSION`. On `WM_ENDSESSION`, write the recording with the existing `keep_dictation` (a 2-minute recording is about 7.7 MB). The `windows` crate with `Win32_UI_WindowsAndMessaging` is already a dependency; the shutdown functions may need one more feature flag. The window procedure needs a subclass of the main window.
- **Silent word loss in long dictations.** whisper.cpp (`whisper_full`, "single timestamp ending - skip entire chunk", upstream PR 2629) jumps a whole 30-second window when the decoded text ends on a lone timestamp. At the end of a recording, that skips the remaining speech without any error. This fits the drop: deterministic, at the end, at some lengths only. Options, all for after the real-voice baseline:
  1. Detection only: compare where the voice-activity check last heard speech with where the last segment ends. If speech goes on for more than about 1 s past it, warn and keep the recording for Try again. No change to recognition.
  2. Repair the tail: transcribe only the missed tail as a second pass, and append it.
  3. Cut long dictations at pauses into pieces under 30 s, as EsyMeet already does. This was the most accurate at 2 minutes (13.8%, against 22.8% in one piece) but about 4 times slower.

  Recognition settings and chunking are unchanged, as instructed.

### 6.6 Not covered

- Real programs (Word, Chrome, Notepad, ChatGPT), the real microphone and the real-voice baseline.
- Windows shutdown, sign-out and power loss: not simulated.
- One run each, so timing figures carry some noise.
- unslop: no screen changed.

## 7. Crash recovery for dictations (owner approval, 12 Dec 2026)

### 7.1 Before

A dictation's recording lived only in memory. It was written to disk only when transcription failed, or on Quit. A crash, a forced close or a power cut lost it at any stage. After transcription the recording was dropped at once, before the text was typed or saved, so a crash or panic there lost the words.

### 7.2 Now (`main.rs`, `history.rs`, `installer-hooks.nsh`)

- **Kept until safe.** When transcription starts, the recording is written to `dictation-retry\<time>.active`. It is deleted only when its words are safe: in History, or with History off, typed or copied.
- **When it is kept.** It becomes a normal kept dictation (`.f32`, shown with Try again) if any of these happen:
  - transcription fails;
  - the dictation panics;
  - the History save fails;
  - with History off, the paste fails.
- **Next start** (`recover_dictations`, before any shortcut works): a `.active` file left by a crash is deleted if History already has that dictation, meaning the same length was saved after the file's date, so only its clean-up was missed. Otherwise it goes back to Try again. Half-written `.part` files are removed.
- **No duplicates.** Try again still copies and never types, so nothing is typed twice. History is checked as above, so nothing is saved twice.
- **Try again** renames the kept file to `.active` while it runs. A crash during Try again is therefore handled in the same way.
- **A failed paste with History on** keeps nothing: History has the text, and the pill's Copy button offers it. Keeping the recording as well would give a second History row on Try again. The owner's brief asked to keep the recording when typing fails; this exception follows the brief's no-duplicates rule.
- **Quit, Delete all data and the uninstaller** handle `.active` too.
- **Unchanged:** recognition, the model, audio capture, the screens, the History schema, and recordings already kept.
- **Test-only switches:**
  - `ESYTYPE_TEST_CRASH_AT=transcribe|insert|history|cleanup` ends the process at that point.
  - With `ESYTYPE_TEST_CRASH_PANIC`, it panics there instead.
  - `ESYTYPE_TEST_FAIL_HISTORY=N` and `ESYTYPE_TEST_FAIL_INSERT=N` make the History save or the paste fail.

### 7.3 Tests

| Suite | Result |
|---|---|
| Unit tests | 93 of 93 (5 skipped by design). New: `crash_recovery_finds_a_saved_dictation`, and the file lifecycle in `kept_audio_files` |
| **crash-recovery** (new, `bench/e2e/crash-recovery-e2e.ps1`) | **22 of 22, in 2 runs in a row**. The cases: crashes before transcription, between transcription and typing, after typing and after the History save; a panic after transcription; a failed History save; a failed paste; a normal dictation; History off |
| dictation-recovery | 13 of 13. The Quit check now accepts the `.active` file, which the next start turns into a Try again entry (also checked) |
| retry-long (Try again and long dictations) | 8 of 9. Try again: 4.4% word errors. 10 minutes in 54 s, the same time as before the change. The failure is the known 2-minute end loss (section 3) |
| keys, home, data, settings-recovery, history-ui, dictionary, snippets, clean, tryit, slowpaste, undo, insertion, spacing | all passed (213 checks) |
| history | 18 of 19: the outdated app-icon check (6.2), as before |

**Test-script fixes made on the way:**
- Windows PowerShell reports an exit code only if the process handle was read early.
- The confirmation's Discard button is now told apart from the notice's own Discard button. This race also explains the one-off Discard failures seen in earlier runs.
- The test window saves its text a moment after a paste, so the script now waits for it.

**Safety:** the test build and its own window only. Ctrl+F7 and Ctrl+F8 were used, so the installed EsyType stayed open. The clipboard was backed up and verified after every run. Production snapshot `prod-after2.json` matches `prod-before.json`, apart from the restarted process. Logs: `D:\AI Projects\Tools\e2e\logs-1212\`.

**Not run:**
- The Ctrl+Space suites (dictation, reliability, restart), which need the installed EsyType closed. The shortcut code did not change.
- The uninstaller with the new line: building a test installer was not allowed.
- A real power cut. A process exit stands in for it, but a power cut can also leave a half-written file, which the next start deletes.

### 7.4 Remaining risks

- **Audio on disk.** Every dictation's recording is now on disk for a few seconds, until its text is saved: about 64 KB per second of speech, 38 MB for 10 minutes. It is not encrypted, as with the kept recordings before. The README privacy text now says so.
- ~~**Wording after a crash.**~~ Reworded in section 8.3.
- ~~**Usage counted twice.**~~ Fixed in section 8.1.
- **The History check matches by length and time.** It cannot match a different dictation: dictations run one at a time, and no new one can start before the check runs. With History off, a crash after typing comes back as a Try again that only copies.

## 8. Final review before 0.14 (owner approval, 12 Dec 2026)

### 8.1 Usage counted once per dictation (`history.rs`, `main.rs`)

- **The bug:** usage (the Dictation page's words and minutes) is counted before the History save. When that save failed, the recording was kept, and Try again counted the dictation a second time.
- **The id:** each dictation's id is its recording's file name (`<milliseconds>`). It stays the same from the first attempt (`.active`, then `.f32`) through every Try again and restart.
- **Counting:** `add_usage` now takes the id and writes it to a new table, `usage_counted`, in the same transaction as the totals. An id already there is not counted again.
- **Clean-up:**
  - The id is forgotten when its recording is deleted: done with, or Discard.
  - At start, ids whose recording is gone are dropped too. This covers a crash between the History save and the clean-up.
- **Schema:** the table is created with `CREATE TABLE IF NOT EXISTS`, not as a new schema version. 0.13 can therefore still open the database, and a backup restored from either version works.
- **Unit test** (in `crash_recovery_finds_a_saved_dictation`): same id counted once; no id always counted; a kept id stays counted; a forgotten id counts again.
- **e2e check:** case F of crash-recovery now also checks that usage grows by one, not two.
- **Edge case left:** if writing the recording fails when transcription starts (a full disk), the dictation has no id. If it then fails and is kept, Try again can count it again. It cannot cause a duplicate History row.

### 8.2 Recording privacy

| Point | Finding | Change |
|---|---|---|
| Folder permissions | `%LOCALAPPDATA%\EsyAI\EsyType`, checked with `icacls` in the owner's terminal: only the owner's account, SYSTEM and Administrators, inherited from the user profile. `dictation-retry` inherits the same. Other users of the PC cannot read it | none needed |
| Whole file or nothing | The file was written to `.part`, then renamed | It is now also flushed to the disk (`sync_all`) before the rename. It is created with `create_new`, so an existing file is never overwritten |
| Unique names | The name was the current millisecond. On Windows, a rename silently replaces an existing file, so two recordings in the same millisecond could overwrite each other (unlikely, since dictations run one at a time) | The name now moves on by a millisecond while any `.f32`, `.active` or `.part` file has it |
| Deleted after success | Deleted as soon as the text is in History (with History off: typed or copied); checked by crash-recovery case H | none |
| Problem reports and the contact form | `support::report` sends a text summary of the settings and the last 20 problem lines, which have no folder paths or device names. It reads no files. The contact form sends that text only. The recovery notes in the log give a count, never a name or text | none |
| Backups | A backup holds the database and settings only, never recordings | none |
| Not encrypted | As before 0.14. The README says the audio stays on this PC until its text is saved | none (would need a key store) |

### 8.3 Wording (`home.tsx`, `history.tsx`, `setup.tsx`)

- **The notice:** it now says "A dictation (12 s) was not finished." (or "3 dictations were not finished."), true whether transcription failed or a later stage did. The rest of the notice is unchanged. It is the same Banner component, with the same buttons and layout.
- **The pill:** it already gave the real reason at the time ("could not be saved", "could not be typed" and so on). Not changed.
- **History and first-run setup:** the privacy lines said audio is saved only "if a dictation could not be transcribed". That has not been true since crash recovery. They now say the recording is kept only until its text is saved, or, if that did not finish, until Try again or Discard.
- **Test scripts:** the three that looked for the old words now look for "not finished".
- **unslop:** not run. These are wording changes in existing components; no screen was added or redesigned.

### 8.4 State review: every stage

Code read in full for each step; the e2e case that proves each line is in brackets.

| Stage | What happens to the recording | What happens to History | Typed | Usage |
|---|---|---|---|---|
| Recording (before Stop) | In memory only | — | — | — |
| Transcription starts | Written to `<id>.active` (flushed). If that write fails, the dictation goes on and is written later if needed | — | — | — |
| Transcription fails, sticks or panics | Becomes `<id>.f32`, with the notice (A, C, dictation-recovery) | none | no | not counted |
| No speech heard | Deleted: nothing to save | none | no | not counted |
| Crash before typing | `.active` stays; the next start offers it (A, B) | none | no | not counted |
| Typed, History on | Deleted after the save (H) | 1 row | once | once |
| Paste fails, History on | Deleted: History has the text (outcome "failed"), and the pill offers Copy (G) | 1 row | no | once |
| Clipboard fallback (paste not possible) | Same as typed: the text is on the clipboard and in History | 1 row | copied | once |
| History save fails | Becomes `<id>.f32`, with the notice (F) | none | once | once |
| Saved, but a later step fails (old-entry purge, Dictionary use counts) | **Before this review:** kept, so Try again saved a second History row. **Now:** treated as saved and deleted. The error still shows on the History page | 1 row | once | once |
| Crash after typing, before the save | `.active` stays; the next start offers it (D) | none, then 1 row on Try again | once (Try again only copies) | once |
| Crash after the save, before the clean-up | The next start finds it in History and deletes it (E) | 1 row | once | once (its id is dropped at start) |
| History off, typed or copied | Deleted (I) | none | once | once |
| History off, paste fails | Becomes `<id>.f32` (I) | none | no | once |
| Try again | `<id>.f32` → `<id>.active` while it runs; copies, never types; saved, then deleted (A, D, F) | +1 row | never | not again (8.1) |
| Try again fails | Back to `<id>.f32` (dictation-recovery) | none | never | not again |
| Discard | Asked first, then deleted; its id forgotten (B) | none | — | unchanged |
| Quit during transcription | `.active` is already on disk, so nothing more to write; the next start offers it (dictation-recovery 5) | none | no | not counted |
| Restart | `.active` found in History is deleted; otherwise it becomes `.f32`. `.part` files are deleted. Usage ids for gone recordings are dropped | unchanged | no | unchanged |

**Can a recording be deleted before its words are safe?** Only these paths delete one: the save succeeded; no speech; a failed paste whose text is in History; History off and the text typed or copied; Discard (asked first); and the start-up check. The start-up check deletes only when History has a row with the same length, saved after the recording began. Dictations run one at a time and the check runs before any shortcut works, so that row can only be this dictation's own.

**Bug found and fixed in this review:** the "Saved, but a later step fails" row. A failed purge or Dictionary update after a successful save marked the save as failed. The recording was kept, and Try again then added a second History row.

### 8.5 The two outstanding test failures

**Long dictation 8/9: a real product failure, in the speech engine.**
- **Evidence:** the 2-minute recording through stt-bench with the app's settings (`ESYTYPE_BENCH_SEGMENTS=1`, a test-only print added to stt-bench). The last segment says it runs from 106.6 to 119.4 s with only 7 words. The last three sentences are at 105.9–121.2 s, about 28 words.
  - So whisper.cpp closed its last window early and gave one short segment for 13 s of speech. Nothing after it was decoded.
  - Total: 169 words for a 183-word script.
- **Cause:** the same in whisper.cpp alone and in the app, so the app's pipeline is not at fault. It matches whisper.cpp's "single timestamp ending" skip (6.5).
- **Not fixed:** no recognition change and no chunking, as instructed. It stays a known limitation of 0.14. The options are in 6.5.

**History 18/19: a test defect.**
- **Evidence:** the file found is `app-icons\powershell.exe.bmp`.
  - Program icons were added in 0.13.0 by the owner's decision (11 Dec). They are read only for programs already named in History or Style rules, and deleted with the History.
  - The check dates from 0.3.0 and was never updated.
- **Fix:** the check now allows `app-icons\*.bmp`. It also fails on any audio file (`.f32`, `.wav`, `.active`, `.part`) anywhere in the data folder, which is what it is for.

### 8.6 Tests after this review

| Suite | Result |
|---|---|
| Unit tests | 93 of 93 (5 skipped by design), with the new usage assertions |
| dictation-recovery | 13 of 13 |
| history-ui | 37 of 37 |
| insights (usage figures) | 16 of 16 |
| crash-recovery | **Cases A to D passed (14 of 14), then stopped before case E**, twice |
| retry-long | **Case 1 (Try again) passed (3 of 3), then stopped**, twice |
| history | **Stopped at the start**, twice |

- **Why the three stopped:** each time, the suite's own test window could not be brought to the front, because another program was in front (Windows Terminal, and later another app). The PC was in use. By design the scripts then send no keys and stop. No key went anywhere else, and no test checks failed.
- **What did not run:**
  - crash-recovery cases E to I, including the new usage check in F. Usage counting is covered by the unit test.
  - retry-long's long dictations, which last passed in round 2 with the same result (the 2-minute end loss).
  - history with its corrected check.
- **Still to do:** rerun these three while the PC is not in use.
- **Clipboard:** backed up before both runs, restored, and verified ("matches the backup"). The backups were then deleted.
- **Production:** snapshot `prod-after3.json`, taken in the owner's terminal, matches `prod-before.json` apart from the snapshot time and the earlier restart. No test processes left.

### 8.7 Uninstaller clean-up with the one-off test installer (owner approval, 13 Dec 2026)

- **Build:** `npx tauri build --config src-tauri/tauri.test.conf.json --features installer-test`, into `D:\AI Projects\Tools\e2e\target-installer`.
  - The result is `EsyType Test_0.13.2_x64-setup.exe` (6.07 MB).
  - The NSIS tools already on D: were used; nothing was downloaded.
- **Isolation, from the configuration:**
  - The product name is "EsyType Test", with id `uk.co.esyai.esytype.test` and program `esytype-test.exe`.
  - It has its own Apps entry, startup entry and data folder (`EsyAI\EsyType Test`), and its own browser-engine folder.
  - It was installed to `D:\AI Projects\Tools\e2e\uninstall-test\app`.
  - Nothing it writes or deletes carries the production name.
- **Run in the owner's own terminal**, so the Apps list, startup entries and data folders it checked were the real ones (unlike the November runs, see 6.4).
- **Result: 11 of 11.**
  - Unticked: all 20 seeded files kept, including an in-progress recording (`.active`) and a half-written one (`.part`).
  - Ticked: every EsyType file deleted, recordings included, and the emptied folders removed. A file of the user's in the data folder was kept, and so was one inside a meeting folder. A folder link was not followed.
  - Afterwards nothing of the test product was left: program, data, Apps and startup entries, shortcuts, browser data, processes.
  - "Your EsyType untouched", checked after each of the three steps, now covers its process, settings, History, startup entry, program file hash, Apps entry, number of data files and browser data.
- **Production:** snapshots before and after (`prod-before-installer.json`, `prod-after-installer.json`) are identical apart from the time they were taken.

### 8.8 Final regression run, 13 Dec 2026 (owner: "PC is free", installed EsyType closed 00:32–01:08)

| Suite | Result |
|---|---|
| dictation (Ctrl+Space) | **13 of 13** |
| crash-recovery | Cases A–D: 14 of 14. **Stopped before case E** in all three runs |
| retry-long | Case 1 (Try again): 3 of 3. **Stopped before the long dictations** in all three runs |
| history | **Stopped before its first dictation**, 3 runs |
| accuracy, clipboard-vad, reliability, restart | **Stopped before their first key**, 2 runs |

**Why they stopped: the test window could not be brought to the front, so no keys were sent.** No check failed.
- **Run 1:** each test window's own console opened as a Windows Terminal window, which took the front. Fixed in the 7 scripts: the test window is now started without a console window of its own (`-NoNewWindow`).
- **Run 2:** with the fix, your ChatGPT app was in front, and the tests could not take the front from it. Nothing was sent to it.
- **Run 3:** the Claude app was in front, with the same result.
- **Probe** (`front-probe.ps1`, no EsyType, no keys): a freshly started test window, asked to come forward from a background script, stays behind the window in front. This is Windows' focus protection. The earlier passing runs of 12 Dec had the same scripts, so focus rights at the time decide it.
- **Not used,** because they break the owner's rules: tricks that bypass that protection by pressing a key in, or attaching to, the app in front.
- **Likely way through:** start the runner from a PowerShell window that is itself in front, and leave the PC alone. Programs started by the window in front may bring their own windows forward. The suites run safely from the owner's own shell:
  - each uses its own data folder (`LOCALAPPDATA` redirected);
  - test builds have their own identity (`.e2e`);
  - test builds never change the startup entry (`apply_autostart` returns early in e2e builds).

**Another test defect fixed:** reliability cleaned up only at its very end. When it stopped early, its test window and test EsyType kept running, and the run waited on them. They were stopped by process id (both started by the run). Now a stop anywhere closes what the suite started.

**Final checks after the run:**
- **Your EsyType** was restarted minimized from `D:\EsyAI\EsyType\app` at 01:08 (new process 14964).
- **Production snapshot** `prod-after-final.json` matches the original `prod-before.json`: program files, Apps entry, Start menu shortcut, startup entry, settings hash, database rows (59 transcripts, schema 12), the model file hash and all data files. Only the process differs, because of the restart.
- **Clipboard:** verified after each of the three runs ("matches the backup"). The backups were then deleted.
- **Test processes:** none left.
