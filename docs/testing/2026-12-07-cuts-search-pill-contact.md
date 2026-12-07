# Meeting cuts, meeting search, a smooth pill, and Help & contact. Test record

**Date:** 7 December 2026 · **Owner request:** "build all three" (fewer invented words, problem report, faster meeting search), a contact form that reaches info@esyai.co.uk, and a smooth pill · **Build:** e2e test build · **Released in 0.10.0** (7 Dec, installed over 0.9.0 on the owner's PC) · **Nothing downloaded; no dependency added; database v12 (a search index)**

## 1. What was built

### 1.1 Fewer invented words in long meetings (`meet_segment.rs`)

- **Before:** someone talking for over 15 s without a pause was cut at exactly 15 s, often mid-word. Whisper then "finished" the half word with invented words.
- **Now:** the cut is the quietest 150 ms in the piece's last 5 s.
  - If that moment is as quiet as a pause (a gap between words, such as at a comma), the next piece starts there, with nothing repeated.
  - If there is no such gap, it falls back to the old way: cut at the quietest point, with the next piece starting 1 s earlier and the repeated words removed.

### 1.2 Faster meeting search (`history.rs`, database v12)

- A full-text index of meeting lines (SQLite FTS5, trigram tokenizer), kept up to date by triggers.
- Search works as before (any part of a word, any case, words in order), but searches the index instead of reading every line. Searches of 1 or 2 characters still read the lines, because the index needs 3.
- `secure-delete` is on, so deleting a meeting, the retention period and Delete all also remove its text from the index.
- The upgrade builds the index from existing meetings. A backup is taken first and removed when the upgrade succeeds, as for every upgrade.

### 1.3 A smooth pill (`pill.tsx`, `styles.css`, `main.rs`)

- **Measured cause of the stutter** (old build, `pill-motion-probe.ps1`):
  - On every press the pill appeared at a leftover size (88 px wide, from an earlier message).
  - It then changed size and place four times in its first 90 ms: "Listening…" and the recording pill were different widths, and each change was a resize followed by a separate move.
  - The pop-in also overshot past 100%, so it was clipped by its own window's edges.
- **Fixes:**
  - "Listening" now has the recording pill's shape: wave bars (flat until sound arrives), timer and Cancel. "Listening…" stays for screen readers.
  - Hiding fades the pill out (120 ms). While it is invisible, it takes the next pill's shape before Windows hides the window (220 ms later), so the next press shows it at its final size.
  - Every resize is one step (`SetWindowPos` with size and place together).
  - The entrance is a 200 ms fade and scale from 94% with no overshoot, replayed on every show.

### 1.4 Help & contact (`support.rs`, Settings, sidebar)

- **Where:**
  - A **Help & contact** item in the sidebar, above Settings.
  - The same page in Settings, under "EsyType" next to About.
- **Contact EsyAI:**
  - Choose a topic (Report a problem, Ask a question, Suggest an idea), then fill in name, email and message, and press Send.
  - It is sent to the EsyAI website's own contact endpoint (`esyai.co.uk/api/contact`, the one its Contact page uses), which delivers to info@esyai.co.uk. No new service or account.
  - The fields are the same as on the website's form. The topic and EsyType's version head the message.
  - Errors: "Couldn't send: no connection…" or the website's reason. The message is kept for another try.
  - EsyType sends what you write only when you press Send.
- **Problem report:**
  - "Copy problem report", and "Include the problem report" (on by default when reporting a problem). The report is shown under "See what is in it".
  - It contains:
    - version, Windows and build;
    - processor, threads, cores, AVX2 and memory;
    - speech model and whether it is loaded, threads and language;
    - text mode, shortcuts, and whether a microphone was chosen (never its name);
    - the main on/off settings;
    - EsyType's last 20 error messages.
  - **Never included:** dictations, meetings, notes, file paths or device names.
- **Problem log** (`problems.log` in the data folder, last 50 lines, local only). It records:
  - the pill's error messages (such as "No speech heard.");
  - a speech model failing to load;
  - a meeting that could not start;
  - a crash.
  
  These are EsyType's own messages; never what was said.
- **Wording updated** to name the new use of the internet: About, the privacy panel, first-run setup, README and the design document's list of network requests.
- **Test builds only:** `ESYTYPE_TEST_CONTACT_URL` points Send at a local stand-in server.

## 2. Tests

| Test | Result |
|---|---|
| Unit | **85 of 85**. <ul><li>New: a 0.2 s gap between words at 13 s is where a long talk is cut (no overlap, nothing lost); a steady tone with no gap still cuts by 15 s with a 1 s overlap.</li><li>Search through the index: part of a word, across words, quotes, 2-letter searches; a deleted meeting's lines leave the index.</li><li>The contact message: name split, topic, report attached; empty name, bad emails, an empty or over-long message and an unknown topic are refused.</li></ul> |
| **Long talk, old against new** (`meet-transcript-e2e.ps1 -Long`, new mode): five long sentences with only comma pauses, 95 s, read by Windows' voice and played as the PC's sound from a file | <ul><li>**0.9.0: 9.2% word errors, 1 doubled run.** Invented endings at the cuts, for example "the rent in the city *seems to be*" and "so we will *be able to get to the next one*".</li><li>**New: 0.8% word errors, 0 doubled, 5 of 5.** Every cut fell at a comma.</li><li>Left: the piece after a cut starts with a capital letter ("And from the small…"). The words are right.</li></ul> |
| **Pill motion, old against new** (`pill-motion-probe.ps1`, new): the pill window's visibility, size and place, sampled about every millisecond, over three dictations into the probe's own window (Ctrl+F8) | <ul><li>**0.9.0:** each press showed the pill at a leftover size, then 4 more changes in the first 90 ms (88 → 152 → 289 px wide, each a resize and then a move).</li><li>**New:** shown once at its final size and place (289 px), with no change until the key is released; each later change of shape is a single step.</li></ul> |
| **Help & contact (new, `contact-e2e.ps1`)**: a local Python server stands in for the website; the real website is never contacted | **11 of 11**. <ul><li>The sidebar opens it.</li><li>The copied report has the version, Windows, model and the seeded recent problem, and no user name, paths or folders.</li><li>A problem is sent with the form's fields, topic, message and report; the box clears.</li><li>A question goes without the report.</li><li>A website error and no connection both say why, and keep the message.</li></ul> The clipboard is put back afterwards. |
| First runs of the new suite | It stopped twice when the message box could not be found after switching topic. The box kept its old accessible name ("What happened?") when the label changed to "Message", which a screen reader would also have announced. **Fixed:** the box is a new element per topic. |
| Full regression on the final build | **All passed** (section 4) |

## 3. Not tested yet

- **The real website:** one test message, with the owner's approval (7 Dec), was sent to esyai.co.uk/api/contact in exactly the app's format (topic "Ask a question", no problem report, EsyAI's own address as the reply address). The website answered HTTP 200, "Emails sent successfully", so it accepts messages that do not come from its own page. Still to confirm by the owner: that it arrived at info@esyai.co.uk.
- **The pill by eye:** the probe measures the window, not how it looks. The owner should look at it.
- **A real meeting's long talk:** measured on Windows' voice only.

## 4. Full regression

All 32 suites on the final test build (7 Dec, one at a time, each typing only into its own windows):

- **Meetings:** meeting 19/19, session 21/21, long talk 5/5, echo 8/8, meeting history 16/16 (search through the new index), meeting finished 16/16.
- **Saving and recovery:** 14/14 on the rerun.
  - The full run reported 12/14 because the suite read its reference script from `meet-transcript-e2e.ps1` by collecting every quoted line, so it also took the new `-Long` sentences (489 reference words instead of 229).
  - The saved transcript itself matched the script.
  - The suite now reads only the first script block. Rerun: 4.4% word errors over 229 words, nothing doubled, and recovery reaches the cut.
- **New and updated:** contact 11/11, update 16/16, keys 11/11.
- **Pages:** scratchpad 15/15, first run 34/34, polish 25/25, navigation 17/17 (the new sidebar item and Settings section), home 12/12, insights 15/15, theme 67/67 (AA contrast in both themes).
- **Data and settings:** data 27/27 (backup, restore and Delete all with database v12), settings recovery 10/10.
- **Lists and dictation:** History UI 37/37, Dictionary 18/18, Snippets 14/14, Style 12/12, Clean 10/10, Try it 2/2, History 19/19, slow paste 21/21, Undo 13/13.
- **Word and Chrome:** insertion 18/18, spacing 14/14, Undo in apps 8/8.

## 5. Follow-up the same day (owner: "keep the contact feature aside and do the rest")

- **Capital letter after a cut:**
  - A piece that starts at a gap inside a long talk is now marked (`Piece::after_gap`).
  - If the side's last line did not end a sentence, a capitalised common joining word at its start ("And", "The", "So", "We" and so on) is lower-cased.
  - Names keep their capital: only words on the list are changed.
  - The first try did nothing on the real talk: Whisper ends every piece with a full stop, so the earlier line always "ended a sentence". The piece that ends at the gap (`Piece::before_gap`) now has that full stop turned into a comma; question marks and "..." are kept.
  - **Long talk rerun** (`-Long`): 5 of 5, 0.8% word errors, 0 doubled. All four cuts now read on, for example "…from the trade fair in Birmingham," then "and from the small advertising campaign…". Before: "Birmingham." then "And from…".
- **The problem log is private:**
  - Before, a meeting that could not start wrote the capture error to the log, and that error names the audio device. A path in an error would also have reached the log, and so the problem report.
  - Now each line has the user's folders replaced by `<folder>` (the data, model, LocalAppData, user and program folders, in any case and with either slash) and the names of the PC's audio devices replaced by `<device>`.
  - The device list is read on a background thread, so the pill never waits for it.
  - A crash skips the device list and still removes folders.
- **Crash logging tested:** a test-build-only switch (`ESYTYPE_TEST_PANIC`) makes a thread panic 3 s after start. The contact suite then checks for exactly one crash line in the problem log, without a path or the user name. Contact suite: 13 of 13.
- **Unit:** 87 of 87 (new: the problem log removes folders, in any case and with either slash, and device names; the full stop and capital either side of a gap cut).
- **Regression on the final test build:** meeting-session 21/21, long talk 5/5, echo 8/8, meeting history 16/16, meeting finished 16/16, contact 13/13. The meeting suite and saving-and-recovery suite each stopped once at a page lookup (the page was not ready in time; no check failed). They passed on the rerun: meeting 19/19, saving and recovery 14/14.
