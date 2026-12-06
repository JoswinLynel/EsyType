# Update notification. Test record

**Date:** 6 December 2026 · **Owner decision:** build it, check on by default · **Build:** e2e test build only · **Released in 0.9.0** (6 Dec, installed over 0.8.0 on the owner's PC) · **Nothing downloaded; no dependency added (reqwest was already used for models); no database change**

## 1. What was built

- **The check (`src-tauri/src/update.rs`):**
  - About a minute after start, then once a day (wall-clock time, so a PC that slept overnight still checks), EsyType reads `https://raw.githubusercontent.com/JoswinLynel/EsyType/main/download/latest.json`.
  - The file holds only `{ "version": "x.y.z" }`. A version that is not three plain numbers, a file over 4 KB, or anything that isn't JSON is ignored.
  - Offline: nothing is shown. The next check is the next day.
- **What you see:**
  - **Dictation page:** an accent banner, "EsyType 0.9.0 is available. You have 0.8.0.", with Download, What's new and Not now. Not now is remembered per version (in `ui-state.json`), so the next version shows again.
  - **Tray menu:** "Download EsyType 0.9.0" at the top.
- **Settings > About:**
  - the "Check for updates" switch (setting `update_check`, on by default);
  - Check now, which says "EsyType x is available" (with Download), "You have the latest version", "Couldn't check: no connection." or "The update information could not be read.".
  - The About privacy sentence, the README and the design doc's list of network requests now name this check.
- **Security:**
  - Download and What's new open only links built from a fixed address and the version number (`update_open`); nothing from the file becomes a link.
  - EsyType never downloads or runs the installer itself; the browser downloads it and the user runs it.
- **Releases:** each release must set `download/latest.json` to the new version in the same commit as its installer. It is now 0.8.0, so no one is told anything yet.
- **Test builds only:** `ESYTYPE_TEST_UPDATE_URL` points the check at a local file server, and the first check comes 3 s after start.

## 2. Tests

| Test | Result |
|---|---|
| Unit | **83 of 83**. New: version parsing (rejects `0.8`, `0.8.0.1`, `v0.8.0`, `0.8.0-beta`, paths, over-long parts); only a newer version counts (0.10.0 > 0.9.0); bad files are errors; the download link |
| **Update notification (new, `update-e2e.ps1`)**: a local Python file server stands in for GitHub; Download and What's new are never clicked (they open the browser) | **16 of 16**. <ul><li>A newer version: the banner with its three buttons; one request at start.</li><li>Not now: the banner goes, stays away after a restart, and comes back for a later version.</li><li>Check now: newer (with Download), older file ("latest version", and the banner goes), bad file, no server.</li><li>Same version as the build: no banner. No server at start: no banner and no error.</li><li>Switched off: no request at all, and the switch shows off.</li></ul> |
| First run of the suite | 14 of 16: the banner's heading was three pieces of text to UI Automation (`EsyType {update} is available.`), so the check missed it, and the "hidden" checks passed without testing anything. Fixed by making the heading one piece of text (also better for screen readers); the hidden checks now also look for the Not now button. |
| Picture | `update-banner.png` (sent to the owner): the Dictation page with a pretend 0.9.0 |

## 3. Not tested yet

- **The tray line:** the tray menu belongs to Windows' taskbar, which the suites do not click. The code that adds it is the same path as the banner (one state, one event).
- **The real GitHub address:** GitHub serves `download/latest.json` (checked with curl). Installed 0.9.0 reads it and finds itself up to date; telling people about a newer version from GitHub itself will first happen with the next release.
- **Download and What's new:** they open the browser, which the tests must not touch. Both use the same `explorer.exe <link>` call as the website link in About.
