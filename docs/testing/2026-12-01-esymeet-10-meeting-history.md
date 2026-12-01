# EsyMeet 10: meeting history. Test record

**Date:** 1 December 2026 · **Plan:** `docs/plans/next-generation-audit-and-plan.md`, milestone 10 · **Build:** e2e test build only · **Production:** 0.6.0, not changed by this milestone · **Nothing downloaded; no dependency added; no database change**

## 1. What was built

The EsyMeet page's list is now **Meeting history**:

- **Search** over titles and transcripts, as you type. Any case; `%` and `_` are taken literally. While searching, the first matching line shows under each meeting.
  - It is a plain text search, as in History. The plan's full-text index is left for when search gets slow; the code says so where the search is.
- **Per meeting,** under its transcript:
  - **Copy** puts the transcript on the clipboard: title, date and length, then `[m:ss] Name: text` per line.
  - **Copy for AI** puts the same lines on the clipboard after a short note. The note says who "You" and "Others" are (others are not told apart), that times run from the start, and that it was transcribed automatically.
  - **Export TXT, Markdown or JSON** saves a file to Downloads, named after the meeting and its start. The JSON keeps every line's speaker, name, start, end and text.
  - **Delete** asks first. It removes the meeting and its transcript, and clears the database log as History's delete does. A meeting still being recorded can't be deleted.
  - One function (`meet_text.rs`) makes the text for Copy and every export, so they always agree. The names come from Settings > Meetings (9.3).
- **Retention:** Settings > Meetings > *Keep meetings*. The choices are 30 days, 90 days, 1 year, or "Until I delete them" (the default).
  - Choosing a limit asks first. Expired meetings are deleted at start, when the list opens and when the setting changes.
  - A meeting still being recorded or paused is never touched.
- **Kept apart from History:** meetings have their own tables and page. History never lists them, and Delete all data removes both.
- **Local times:** dates in transcripts and file names are in the PC's local time (`Clock::at`, through Windows' own time-zone conversion; the `windows` crate already in use gains its `Win32_System_Time` part).

## 2. Tests

| Test | Result |
|---|---|
| Unit | **78 of 78**. New or extended: <ul><li>**formats:** TXT exactly; Markdown and Copy for AI start and end as expected; times past an hour; JSON round-trip;</li><li>**search:** by a transcript word with the line, by title in any case, a literal `%`, empty lists all;</li><li>**retention:** removes only finished meetings, never an open one;</li><li>**delete:** the lines go with the meeting;</li><li>**Delete all data:** removes meetings.</li></ul> |
| **Meeting history (new, `meet-history-e2e.ps1`)**: a test database seeded with 3 meetings and 6 lines, one meeting 40 days old, retention set to 30 days | **16 of 16**. Details in the four rows below |
| ↳ Retention and the list | The old meeting and its line were deleted at start; the other two are listed, newest first. |
| ↳ Search | <ul><li>A transcript word found only its meeting and showed the line.</li><li>A title in other case found only its meeting.</li><li>No match said so.</li></ul> |
| ↳ Copy and export | <ul><li>Copy and Copy for AI put the expected text on the clipboard.</li><li>The three exports were written; the TXT file equals the copied text; the Markdown has the title and named lines.</li><li>**JSON round-trip:** every line came back exactly as saved.</li></ul> |
| ↳ Delete, and History apart | <ul><li>Delete asked first and named the meeting; the meeting left the list and the database, its lines too.</li><li>**Its words, and the expired meeting's, are not in the database files** (main file and log), while a kept meeting's are.</li><li>History's search does not show meeting text.</li></ul> |
| Affected suites on the final build | **All passed**: meeting 19/19, session 21/21, long talk 5/5, saving and recovery 14/14, echo 8/8, keys 11/11, theme 67/67, data 27/27, settings recovery 10/10, History 37/37, navigation 17/17. <ul><li>**Navigation failed twice in a row first,** on its two sidebar keyboard checks (Down ×4 to Dictionary, Up to History). The test window was in front each time, since the suite checks that before sending a key.</li><li>**It then passed twice,** with nothing changed. Nothing in this milestone touches the sidebar, so the cause is unknown: possibly timing, or the PC being used at that moment.</li></ul> |

**Faults in the new suite that were fixed before the final run, all in the test:**
- A one-row result read as a string.
- SQL mangled by command-line quoting.
- A one-line seed flattened by PowerShell, which would have made the retention and wipe checks prove nothing. The suite now checks the seed first.

## 3. Not done or not tested

- **Full-text index:** not built (see above).
- **Search speed:** not measured on a large history.
- **Restoring a backup:** meetings are in backups (the whole database is copied), but restoring with meetings in it is not tested.
- **Renaming a meeting's title:** not part of this plan item.

## 4. Next

The plan's EsyMeet milestones 8 to 10 are built. Open owner checks: a real Teams, Zoom or browser call, the microphone-switch check, and a real-room echo check.
