# EsyMeet: "Meeting finished?" with an auto-stop countdown. Test record

**Date:** 5 December 2026 · **Owner request:** after a real 1-hour meeting the transcription kept running because it was not stopped · **Plan:** approved in the session (two triggers, countdown, settings) · **Build:** e2e test build only · **Production: not changed** (0.7.3) · **Nothing downloaded; no dependency added; no database change**

## 1. What was built

- **When it asks** (only while recording; never while paused):
  - **The call ended:** the session was started from a detected meeting app, and that app has been off the microphone for 15 s. The grace period rides out a mute or a device switch. It asks once per call; if the app takes the microphone again, a later end asks again.
  - **Silence:** no speech piece on either side for 2 minutes. That can be set to 1, 2, 5 or 10 minutes. Echo pieces count as speech. After Not finished, Resume, or a question, counting starts again.
- **The prompt:**
  - It says "Meeting finished?", followed by the app's name when it was started from one.
  - **Stop transcription** fills with purple over the countdown, 5 s by default. When it is full, the transcription stops and is saved, and "Transcription stopped · saved" shows for 3 s.
  - **Not finished** keeps it going.
  - The countdown runs in the app, not in the prompt's page, so it stops the transcription even if that page is slow. Like the "Meeting detected" prompt, it never takes the keyboard.
- **Settings > Meetings > When a meeting ends:**
  - "Ask when a meeting seems finished" (on);
  - "Ask after nobody speaks for" (1, 2, 5 or 10 minutes);
  - "Stop automatically after" (5, 10, 15, 30 or 60 s, or Custom, 5–600 s, kept in range in the app).
- **Code:**
  - `FinishWatch` in `meeting_detect.rs` holds the rules, with no Windows calls.
  - In `main.rs`, the meeting watcher reads the session before taking the prompt lock; it also tracks the session's "heard" time, the countdown thread and `meet_finish`. Stop from the page or tray also hides the question.
  - The detector now keeps the app's name with its microphone use, so a session started from the test stand-in ("Test meeting") follows it too.
- **Test builds only:** `ESYTYPE_TEST_MEET_QUIET_SECS` and `ESYTYPE_TEST_MEET_END_GRACE_SECS` shorten the waits.

## 2. Tests

| Test | Result |
|---|---|
| Unit | **79 of 79**. New: <ul><li>silence asks after the set time, counted from the last speech, and not again straight away;</li><li>Not finished waits a full stretch;</li><li>Resume does not count the pause;</li><li>call ended needs the grace period and asks once per call, again after a new use;</li><li>a session from an app never seen again still counts;</li><li>switched off, it never asks.</li></ul> |
| **"Meeting finished?" (new, `meet-finish-e2e.ps1`)**: both sides of the meeting from files (silence, or the 9.1 talk). Silence set to 20 s, grace to 5 s | **16 of 16, twice**. Details in the rows below |
| ↳ Silence, unanswered | The question appeared 20.7 s after Start. Unanswered, the transcription stopped after 4.8 s (the meeting was saved as done), "Transcription stopped" showed and went, and the page was ready for the next meeting. |
| ↳ Not finished, then Stop | <ul><li>**Not finished:** the question went and the recording went on; it asked again 22 s later.</li><li>**Stop transcription:** clicked, it stopped at once.</li></ul> |
| ↳ Countdown, talk, call ended | <ul><li>**10 s countdown:** the button's name said "in 10 seconds", and it stopped after 10.2 s.</li><li>**Talk:** while the talk played (60 s), it never asked.</li><li>**Call ended:** a session started from the detected stand-in program. When that program let go of the microphone, "Meeting finished? · Test meeting" appeared 6 s later, and Stop transcription stopped it.</li></ul> |
| Picture | `finish-prompt.png` (sent to the owner): 4 s into a 10 s countdown, Stop transcription is 40% filled |
| Affected suites (stopped part-way: the owner needed the PC) | <ul><li>**Passed:** meeting 19/19, session 21/21, long talk 5/5, echo 8/8, meeting history 16/16, and the new suite a third time 16/16.</li><li>**Saving 13/14:** the crash check found 12 recovered lines where the uncut meeting had 11 (word errors 4.3% over the first 140 script words). On the rerun (6 Dec) it passed **14/14**, so Whisper had cut a sentence differently.</li><li>**Finished on 6 Dec:** navigation 17/17; theme 67/67, with the prompt and the new Settings panel in both themes; settings recovery 10/10; data 27/27.</li><li>**Keys:** failed its "hold Right Ctrl" check three times in a row (the key's release never reached EsyType) while the PC was in use, then passed **11/11 three times in a row**. The build from before these changes passed alongside it, so it is not from this change.</li></ul> |

**The microphone in part 5:** the stand-in held the real microphone for 25 s so Windows would report a meeting app. Its recording was deleted at once.

**My separate picture script** at first got no question. Its window search gave up at 20 s, just before the question came (20.5 s). A check that logged the prompt window's visibility from launch showed it never appears on its own; with a 6 s silence, the question came 7.5 s after the start.

## 3. Not tested yet

- **A real Teams or Zoom call ending.** The test used our stand-in program. Some apps may keep the microphone open after a call, or close it while you are muted. The 15 s grace and "Not finished" cover the second case.
- **A long real meeting** with natural pauses: does 2 minutes of silence ever happen mid-meeting?
