# BridgeLab Test Plan

**Version**: 2.2.0
**Last Updated**: November 2026
**Status**: In progress - updated as features are completed

## Purpose

This document defines manual test cases to verify that all BridgeLab functionality works as expected before each release. Tests are grouped by feature area. Each test has a unique ID for tracking.

## Test Execution

- **Test ID format**: `BL-{AREA}-{NN}` (e.g., `BL-PARSER-01`)
- **Status codes**: \u2705 Pass | \u274C Fail | \u26A0 Partial | \u23F8 Skipped | \u2753 Blocked
- **Priority**: P0 (critical) | P1 (major) | P2 (normal) | P3 (minor)
- **Platforms**: Windows 11, macOS 14+, Linux (Ubuntu 22.04+)

### Excel export for tracking

Export the plan to a formatted Excel workbook:

```bash
pip install openpyxl
python scripts/test_plan_to_excel.py
# -> produces TEST_PLAN.xlsx with one sheet per section
```

The Excel has added columns (Tested By, Tested At, Notes) plus color-coded
Priority and Status cells. Share the `.xlsx` with the QA team for execution.

### Automated tests

Three GitHub Actions workflows run on every push:

- **ci.yml** - builds frontend and tests Rust core
- **feature-tests.yml** - CLI feature tests + Rust integration tests +
  license signing roundtrip
- **release.yml** - triggered by `v*` tags for cross-platform builds

See `.github/workflows/` for details.

## Pre-requisites

Before running tests:

- Build the app: `pnpm tauri build`
- Or run dev mode: `pnpm tauri dev`
- Have sample HL7 files ready (see `tests/fixtures/hl7/`)
- Have a FHIR bundle JSON ready (see `tests/fixtures/fhir/`)
- Clean state: remove `~/.local/share/BridgeLab/` (Linux) or equivalent to reset DB/license

## Test Fixtures Required

| File | Purpose |
|------|---------|
| `adt_a01_small.hl7` | Basic ADT^A01 (~500 bytes) |
| `oru_r01_with_base64.hl7` | ORU with base64 PDF section (~5MB) |
| `orm_o01_multisegment.hl7` | ORM with many OBX segments |
| `invalid_structure.hl7` | Missing MSH for validation tests |
| `bundle_patient.json` | Simple FHIR Bundle with Patient + Observation |
| `bundle_many_refs.json` | Bundle with 10+ entries and cross-references |
| `dangling_bundle.json` | Bundle with broken references |
| Message logs and batches | Made by `node scripts/make-message-log.mjs` (`--mode cr`, `crlf`, `mllp`, `batch`, `mirth`, `rhapsody`, `cloverleaf`, `iguana`, `mixed-delimiters`; `--count N` or `--size 20M`): never kept in the repository. Used by sections 4 (BL-PERF-12) and 41 |

---

## 1. Application Launch & UI Shell

| ID | Priority | Description | Steps | Expected Result | Status |
|----|----------|-------------|-------|-----------------|--------|
| BL-APP-01 | P0 | App starts without errors | Launch app | Window opens, no error dialogs, DevTools console clean | |
| BL-APP-02 | P0 | First launch shows the welcome screen | Launch the app on a fresh profile (or with restore off) | The welcome screen shows, with no tab; *Start with an empty tab*, a paste or the + button creates the first "Untitled" tab | |
| BL-APP-03 | P0 | Trial banner shows on first run | Fresh install, launch | Yellow "Trial: 14 days remaining" banner at top | |
| BL-APP-04 | P1 | Window is resizable | Drag window corners | Window resizes, panels reflow correctly | |
| BL-APP-05 | P1 | Minimum window size respected | Try to resize below 900x600 | Window stops at 900x600 | |
| BL-APP-06 | P1 | App icon is the new bridge design | Check taskbar/dock | Bridge icon with HL7 badge, not placeholder | |
| BL-APP-07 | P0 | Manual opens with content on every OS | On Windows, macOS and Linux: press F1 (and Help → Manual) in English and in Italian; click a Contents entry; rebind a shortcut and reopen | A separate window shows the manual in the UI language, with the contents list and all sections; the entry scrolls to its section; the shortcuts table shows the new binding. Never a blank window | |
| BL-APP-08 | P1 | F1 and closing the main window | Press F1; press F1 again with the manual open; close the manual with its title-bar button and press F1 once; with the manual open and the MLLP listener running, close the main window (Windows, Linux and macOS) | The manual opens; the second F1 brings it to the front (no second window); after closing it, one F1 opens it again; closing the main window (after its usual unsaved-tab question) quits BridgeLab: the manual closes too and the listener port is free | |
| BL-APP-09 | P0 | No webview context menu anywhere | Right-click the status bar, a panel header, the menu bar, a banner, the welcome screen, Settings and the HTTP URL field; in that field use Ctrl+X, Ctrl+C, Ctrl+V; right-click the editor, a tab and a tree node | No browser menu (Back, Reload, Emoji, Inspect…) anywhere, text fields included; cut, copy and paste work with the keys; the editor, tab and tree menus open as before | |
| BL-APP-10 | P1 | Starts when the database cannot be opened | Close BridgeLab; replace `bridgelab.db` in the data folder with a text file (or make the folder read-only); launch; paste a message and close the window (with *Restore open tabs on startup* on); on Linux, also a second launch while the first window is open and no D-Bus session bus is reachable | The window opens on a database in memory; a warning names the file and the reason; tabs, history and preferences work for the session but are not kept; closing the window asks about the unsaved tab (Cancel keeps the window open) instead of dropping it; the second window says it keeps nothing and asks the same at its close; the broken file is left as it was | |
| BL-APP-11 | P2 | Close All Tabs and tab names | Open two files and an Untitled tab; Close All Tabs. Then New, switch the interface to Italian; open a test case named "Untitled"; switch back to English | Close All returns to the welcome screen (no empty tab); the new tab reads "Senza titolo" in Italian and "Untitled" in English; the test case keeps the name "Untitled" in both | |
| BL-APP-12 | P2 | Copy feedback | With the clipboard unavailable (web build without permission, or a locked clipboard on Linux), Tools → Copy Full Message, Copy Truncated Message; right-click a segment → Copy Segment | Each says nothing was copied instead of failing silently | |
| BL-APP-13 | P0 | A dialog takes the keys from the editor | Paste an ADT; click in the editor, then open in turn Settings (Ctrl+,), Help → About and Keyboard Shortcuts, Tools → Export XSD, FHIR validation rules, FHIR profile packages, Generate test messages, Batch validation, Batch anonymize and Anonymize, New from Template (Ctrl+N), Test Case Library (Ctrl+L), File → Sample Messages, Help → Activate License; in each type `zzz`, press Tab a few times, Enter on nothing, then Escape | The typed keys, Tab and Enter never change the message (Tab moves among the dialog's own controls, and wraps); Escape closes every dialog (Settings as Cancel); afterwards typing goes into the editor again, at the caret where it was; a message box over a dialog (e.g. a confirmation) closes first on Escape and gives the focus back to the dialog | |

## 2. Menu Bar & Keyboard Shortcuts

| ID | Priority | Description | Steps | Expected Result | Status |
|----|----------|-------------|-------|-----------------|--------|
| BL-MENU-01 | P0 | File menu opens on click | Click File | Dropdown opens with all entries | |
| BL-MENU-02 | P0 | File menu closes on outside click | Click File then click outside | Dropdown closes | |
| BL-MENU-03 | P1 | All 5 main menus present | Check menubar | File, Edit, View, Tools, Help visible | |
| BL-SHORTCUT-01 | P0 | Ctrl+O opens file dialog | Press Ctrl+O | Native file picker opens | |
| BL-SHORTCUT-02 | P0 | Ctrl+N opens template dialog | Press Ctrl+N | Template selection modal opens | |
| BL-SHORTCUT-03 | P1 | Ctrl+L opens Test Case Library | Press Ctrl+L | Library modal opens | |
| BL-SHORTCUT-04 | P1 | Ctrl+S triggers save | Have modified tab, press Ctrl+S | Save dialog or save to file path | |
| BL-SHORTCUT-05 | P1 | Ctrl+W closes active tab | Press Ctrl+W | Tab closes, next tab becomes active | |
| BL-SHORTCUT-06 | P1 | Ctrl+B toggles tree panel | Press Ctrl+B | Tree panel hides/shows | |
| BL-SHORTCUT-07 | P1 | Re-parse has no default key; F5 never reloads the app | Press F5; then bind Re-parse to F5 in Settings → Keyboard Shortcuts and press F5 | Nothing happens (no reload); after binding, the message is re-parsed | |
| BL-SHORTCUT-08 | P1 | F6 runs validation | Press F6 | Validation panel appears with results | |
| BL-SHORTCUT-09 | P1 | Ctrl+J toggles validation panel | Press Ctrl+J | Panel shows/hides | |
| BL-SHORTCUT-10 | P1 | Ctrl+K toggles communication panel | Press Ctrl+K | Panel shows/hides | |
| BL-SHORTCUT-11 | P1 | Ctrl+P toggles FHIRPath panel | Press Ctrl+P | Panel shows/hides | |
| BL-SHORTCUT-12 | P1 | Ctrl+, opens settings | Press Ctrl+, | Settings modal opens | |
| BL-SHORTCUT-13 | P1 | App shortcuts work inside the editor | Click in the editor, press Ctrl+L, then Ctrl+K | Test Case Library opens; Communication panel toggles | |
| BL-SHORTCUT-14 | P1 | Bare keys and F1 are refused | Settings → Keyboard Shortcuts, rebind Validate, press Q, then F1 | Warning shown, OK disabled; binding unchanged | |
| BL-SHORTCUT-15 | P1 | Capture works with the editor focused | Click in the editor, open Settings → Keyboard Shortcuts, rebind Validate, press Ctrl+F | Capture shows Ctrl+F; no Find widget opens in the editor | |
| BL-SHORTCUT-16 | P1 | Browser keys do not reload (Windows) | Press Ctrl+R and Ctrl+Shift+R with a message open | Nothing happens; tabs and panels stay | |
| BL-SHORTCUT-17 | P1 | Ctrl+Shift+E toggles the Interpretation panel | Open an ADT^A01, press Ctrl+Shift+E twice | The Interpretation panel opens, then closes | |
| BL-SHORTCUT-18 | P1 | Shortcuts wait behind a dialog | Open Settings; press Ctrl+W (⌘W on macOS), Ctrl+O, Ctrl+S, then F1 | Settings stays open; no tab closes, no open or save dialog appears, the window does not close; F1 opens the manual | |
| BL-SHORTCUT-19 | P1 | macOS keys | macOS: ⌘H; ⌃⌘F; in the editor ⌃A / ⌃E; ⌘⌥T and ⌘⌥C on a segment; Option+C and Option+T in a field (US or Italian layout) | The window hides; full screen toggles; caret goes to line start/end; Show Segment in Tree and Copy Segment run; Option+C types ç (or the layout's character) and Option+T its character | |
| BL-SHORTCUT-20 | P2 | Windows/Super key is not Ctrl | Windows or Linux: press Win+S / Super+S with a modified tab; Settings → Keyboard Shortcuts, give Validate the key Ctrl+D | Win+S does not save (the system handles it); assigning Ctrl+D warns that it is an editor key | |

## 3. HL7 Parser (Core)

| ID | Priority | Description | Steps | Expected Result | Status |
|----|----------|-------------|-------|-----------------|--------|
| BL-PARSER-01 | P0 | Parse basic ADT^A01 | Paste ADT^A01 sample | Tree shows MSH, EVN, PID, PV1 segments | |
| BL-PARSER-02 | P0 | Detect message type | Parse any message | Status bar shows correct message type (e.g. ADT^A01) | |
| BL-PARSER-03 | P0 | Detect HL7 version | Parse message with MSH-12=2.5 | Status bar shows "v2.5" | |
| BL-PARSER-04 | P0 | Auto-parse on paste | Paste HL7 text in editor | Tree updates within 500ms (debounced) | |
| BL-PARSER-05 | P0 | Custom delimiters recognized | Parse message with pipe delimiter variants | Delimiters parsed from MSH-1/2 correctly | |
| BL-PARSER-06 | P1 | CRLF line endings supported | Parse message with \\r\\n | Segments split correctly | |
| BL-PARSER-07 | P1 | LF line endings supported | Parse message with \\n only | Segments split correctly | |
| BL-PARSER-08 | P1 | CR line endings supported | Parse message with \\r only | Segments split correctly | |
| BL-PARSER-09 | P1 | Empty fields preserved | Parse `PID\|1\|\|\|MRN` | Empty fields shown in tree | |
| BL-PARSER-10 | P1 | Z-segment support | Parse with ZDS segment | Z-segment appears in tree | |
| BL-PARSER-11 | P0 | BOM stripped | Parse UTF-8 BOM prefixed file | Parses successfully | |
| BL-PARSER-12 | P2 | Invalid message rejected gracefully | Paste "garbage" | Error shown, no crash | |
| BL-PARSER-13 | P1 | Delimiter declaration checked | Open each (here `#` is the field separator): `MSH`, a tab, then `^~\&` (tab as separator); `MSH#^^\&#A` (one character twice); `MSH#^~` then a line break; `MSH#^~\#A#B` (three characters); `MSH#^~\&!@#A` (six characters); `MSH#^~\&&#A` | The first three open as text, the dialog naming the character or the count; three characters parse with `&` as subcomponent separator and a warning MSH-006; six characters parse with warning MSH-007; `^~\&&` opens as text (truncation character equal to the subcomponent separator) | |
| BL-PARSER-14 | P2 | Truncation character kept | Open a v2.7 message starting `MSH#^~\&!#`; select MSH-2; `bridgelab-cli to-json` the file | Tree, inspector and JSON show MSH-2 as `^~\&!` | |

## 4. Large Message Handling (Performance)

| ID | Priority | Description | Steps | Expected Result | Status |
|----|----------|-------------|-------|-----------------|--------|
| BL-PERF-01 | P0 | Open 5MB file <2s | Open `oru_r01_with_base64.hl7` | Tree populated within 2 seconds | |
| BL-PERF-02 | P0 | Open 10MB file <3s | Open larger file | Tree populated within 3 seconds | |
| BL-PERF-03 | P0 | Editor shows folded fields | Open 5MB file | Base64 fields show as a chip such as `⟨Base64 · 4.7 MB #1⟩` | |
| BL-PERF-04 | P0 | Editor remains responsive | Type/scroll in a large message, and in one with 20,000 OBX segments (tree visible); then paste a 10 MB ORU^R01 of about 200,000 short OBX segments and type a few keys at the end of the PID line | Keys show at once and scrolling is smooth; the tree appears within seconds and scrolls smoothly (only the rows in view are drawn). With 200,000 segments the tree appears within about 3 s of the paste and follows each pause in typing; the window still waits now and then: up to about 1 s, twice, while the editor takes the paste in, and about half a second each time a parse comes back; opening such a file holds it once for up to about 1.6 s. Reference (Linux, WebKitGTK, release build, 212,000 segments, a busy 4-core machine): tree 2.6-2.8 s after the paste; the main thread free 0.04-0.23 s after the parse's answer is read; longest waits 1.1-1.3 s and 0.6-0.7 s during the paste, 0.5-1.1 s after a pause in typing | |
| BL-PERF-05 | P0 | A folded field expands inline | Click the chip, or right-click > Expand Folded Field | Field expands in editor | |
| BL-PERF-06 | P0 | Expand All works | Right-click > Expand All Folded Fields | All fields expanded | |
| BL-PERF-07 | P0 | Fold All folds again | Right-click > Fold All Long Fields | Long fields show as chips again | |
| BL-PERF-08 | P1 | Multiple truncated fields per segment | Load message with 2+ truncated in PID | Expand via context menu picks correct field | |
| BL-PERF-09 | P1 | Backend memory on a 10 MB base64 message stays below 300MB | Load a 10 MB file whose bulk is a base64 attachment, monitor RAM of the `bridgelab` process and of the web view (WebKitWebProcess / msedgewebview2 / WebContent) | `bridgelab` <300MB; record the web view's figure (about 900 MB on Linux, about 1.2 GB for the whole app) | |
| BL-PERF-10 | P2 | Parser benchmark test passes | `cargo test test_large_message_performance` | Test passes | |
| BL-PERF-11 | P1 | Parser memory on 10 MB of short segments | Run `bridgelab-cli info` under a peak-memory meter (`/usr/bin/time -v` on Linux, `/usr/bin/time -l` on macOS, Task Manager's peak working set on Windows) on a 10 MB ORU^R01 of 186,000 short OBX segments and on a 10 MB log of ADT^A01 messages | On Linux about 430 MB and 360 MB; a 10 MB base64 message about 55 MB. Record the figures of other platforms | |
| BL-PERF-12 | P0 | 64 MB / 50,000 messages, read one message at a time | Make `make-message-log.mjs --mode cr --count 50000`, `--mode crlf --count 50000` and `--mode mirth --count 50000` (each about 64 MB); open each, answer Yes to the size question; scroll the Messages panel, step with Ctrl+Alt+PgDn, click rows; type in a message and in *Search messages*. Watch the peak memory of the `bridgelab` process and of the web view (as BL-PERF-09) | Within 3 s of Yes: *Message 1 of 50000*, its tree (one message, not 675,000 segments) and the first rows of the list; fewer than 300 rows in the DOM while scrolling; each step or row click shows its message within a moment; `bridgelab` peaks under 400 MB. Record times and both memory figures on Linux, Windows and macOS. Reference (Linux, release backend alone, `cargo test --release --lib current_message_benchmark -- --ignored --nocapture`): the list and message 1 in about 130 ms with a 6 KB answer and +135 MB peak, another message in 0.1 ms, where the whole text read as one message took 3.2 s, a 209 MB answer and +2.4 GB peak. Typing in such a text: BL-PERF-14; the automatic parse waits 2 s there | |
| BL-PERF-13 | P1 | Typing in the filter, sorting and scrolling | On the 64 MB / 50,000-message files of BL-PERF-12 (and on a 10,000-message file read whole): type `OBX-3` *contains* `718-7` letter by letter, change it quickly a few times; sort by *Date/time* and by an added `OBX-5` column; scroll from top to bottom, press End | The window never stops for more than 100 ms while typing or sorting; only the last filter's rows show (earlier scans stop); the first rows of each filter or order come within about a second; fewer than 300 rows in the DOM while scrolling. Record times on Linux, Windows and macOS. Reference (Linux, release backend alone, `cargo test --release --lib message_list_benchmark -- --ignored --nocapture`, 50,000 messages): `OBX-3 ~ 718-7` 47 ms, `PID-8 = F` 20 ms, `MSH-7 <= …` 22 ms, two conditions with Any 20 ms; sorting by date 9 ms, by patient 27 ms, by an `OBX-5` column 43 ms; a search for an accented word (`müller`) about 190 ms. A newer request stops an older scan within 1,024 messages | |
| BL-PERF-14 | P0 | Typing in a large text | Make `make-message-log.mjs --mode cr --size 20M` and `--size 63.9M` (the app opens files of up to 64 MB; `--size 64M` writes a little more); open each (Yes to the size question). Type a few words at the start of a message, with the pauses of normal typing; Ctrl+End and type at the end; press Ctrl+S right after the last key; type and at once click another tab, come back; type and at once Ctrl+W (Cancel); type and at once F6, Copy Full Message, Send in the Communication panel. Repeat in a 3 MB log and in an ordinary message | Every key shows at once, with no stutter between keys and no wait before the text is handed over (about a second after the last key), unless typing started again after a hand-over but before the session was saved with it (on 64 MB, 1 to 1.8 s after the last key): that text is then passed on at the next pause in typing (the exit snapshot after 0.3 s, the session after 0.8 s), each with a wait like those below; the tab and the status bar show the modified mark at the first key; the tree and the list follow about a second after the last key (plus the 2 s parse pause over 16 MB). Each time the whole text is passed on after that (the hand-over, the session snapshot and save, the parse) the window waits a moment: on 64 MB in WebKitGTK (Linux, release build) 4-5 waits of 0.15-0.7 s within about 2.5 s of the last key, 1.5-1.7 s in all; Ctrl+End takes 0.13-0.85 s (the first press the longest) and Ctrl+Home 0.13-0.33 s. The saved file, the tab shown again, the validation, the copy and the message sent have every key typed, the last one included; Ctrl+W asks. A small message behaves as before (its text is handed over at every key). Reference (web build in Chromium, IPC mocked, per key): 20 MB 60-80 ms before, now no task over 50 ms; 64 MB 300-480 ms before, now none over 50 ms, and one of about 0.2 s a second after the last key, when the text is handed over; Ctrl+End about 30 ms; opening 64 MB about 1.5 s of main thread instead of 2.5-3 s. The acceptance suite types in a 20 MB text and saves right after typing ("typing in large texts") | |
| BL-PERF-15 | P1 | Saving and exporting a large list | On the 64 MB / 50,000-message files of BL-PERF-12 (`--mode cr` and `--mode mirth`), with no filter and with `OBX-3` *contains* `718-7` sorted by *Date/time*: *Export* → *Save the messages shown to a new file*, then *Export the list as CSV*; scroll the list and type in *Search messages* while each is written. Repeat on a Latin-1 file of the same size | Each is written within a few seconds of choosing the file, and the window stays responsive meanwhile (the list scrolls, the search filters); the files hold 50,000 (or the filtered) messages or rows. Record the times on Linux, Windows and macOS. Reference (Linux, release backend alone, `cargo test --release --lib list_output_benchmark -- --ignored --nocapture`): the messages saved in 125-150 ms in UTF-8 (all 50,000, 64 MB; 25,143 filtered, 40 MB), 0.7-0.9 s in Windows-1252; the CSV of 50,000 rows and 12 columns in 165-240 ms (6-12 MB) | |

## 5. Editor (Monaco)

| ID | Priority | Description | Steps | Expected Result | Status |
|----|----------|-------------|-------|-----------------|--------|
| BL-EDITOR-01 | P0 | Paste from notepad works | Copy from Notepad, paste in editor | Text appears in Monaco | |
| BL-EDITOR-02 | P0 | Paste triggers auto-parse | Paste valid HL7 | Tree populates after 500ms | |
| BL-EDITOR-03 | P0 | HL7 syntax highlighting | Load HL7 message | Segments colored purple, delimiters distinct | |
| BL-EDITOR-04 | P0 | Dark theme applies | Load message in dark mode | Background #1e1e2e, text light | |
| BL-EDITOR-05 | P0 | Light theme applies | Switch to light theme | Background light, text dark | |
| BL-EDITOR-06 | P1 | Context menu: Show in Tree (field precision) | Right-click inside a specific field (e.g. PID-5), click Show in Tree | Tree panel opens, segment expanded, field node `PID-5` selected & scrolled to | |
| BL-EDITOR-07 | P1 | Context menu: Copy Segment | Right-click, Copy Segment | Line copied to clipboard | |
| BL-EDITOR-08 | P1 | Context menu: Copy Full Message | Right-click, Copy Full | Original full message in clipboard | |
| BL-EDITOR-09 | P1 | Context menu: Copy Truncated | Right-click, Copy Truncated | Truncated version in clipboard | |
| BL-EDITOR-10 | P1 | Cursor position updates | Click in editor | Status bar shows Ln X, Col Y correctly | |
| BL-EDITOR-11 | P1 | Minimap visible by default | Open file | Minimap shown on right side | |
| BL-EDITOR-12 | P1 | Word wrap works | Toggle in settings | Lines wrap at viewport edge | |
| BL-EDITOR-13 | P2 | Undo/redo work | Type, Ctrl+Z, Ctrl+Y | Changes undo/redo correctly | |
| BL-EDITOR-14 | P2 | Find/replace works, folded fields included | Paste an ORU whose long NTE mentions `Smith` twice (folded) and PID-5 = `Smith^John`; Ctrl+H, find `Smith`, Replace All with `Jones`; save | The widget counts 3; the NTE chip opens; after Replace All no `Smith` is left in the editor or the saved file | |
| BL-EDITOR-15 | P1 | Links open outside the app | Paste a message with `https://example.org` and `mailto:a@b.c` in an NTE; Ctrl+click each, and use *Follow link* in the hover; middle-click the e-mail in Help → About; add `file:///etc/hosts`, `mailto:a@b.c?subject=x&attach=/etc/hosts` and `mailto:a@b.c?subject=x%26attach%3D%2Fetc%2Fhosts` and Ctrl+click each | The browser and the mail client open; the app window never navigates; the `file:` link and both e-mail links with `attach` do nothing (no mail client, no attachment) | |
| BL-EDITOR-16 | P1 | Line endings kept on save | Open a file whose segments end CRLF, LF and CR, with a final line break; change one field; delete the CRLF line break and undo; save; compare with the original (`cmp` or a hex view) | Only the edited field differs; every ending, mixed and final, is as before, also after the delete and undo | |
| BL-EDITOR-17 | P2 | New lines in a pasted one-line message | On Windows, paste a one-line `MSH\|…` into a new tab, press End then Enter, type `PID\|1`; save | The new segment line ends with CR (as HL7 v2 wants), not CRLF | |
| BL-EDITOR-18 | P2 | MSH-9 completion inside a component | In MSH-9 type `ADT^` and choose A04 from the completion list | MSH-9 reads `ADT^A04`, not `ADT^ADT^A04` | |
| BL-EDITOR-19 | P1 | Text that looks like a fold chip | A field holding the literal text `{...123 chars}` next to a really long field that folds; save. Then open a file with a 5 KB base64 OBX-5 (shown folded) and a second file whose NTE reads `see ⟨Base64 · 5.0 KB #1⟩ ⟨Base64 · 5.0 KB #2⟩` (or the same note in the first file itself); edit a line of the second and save | The literal texts are saved as written; the folded field is saved whole; a chip's number is six random letters and digits (`#k3f9a2`), never one the file already holds, and each file keeps its own notes, never the other file's attachment in their place | |

## 6. Auto-complete (HL7)

| ID | Priority | Description | Steps | Expected Result | Status |
|----|----------|-------------|-------|-----------------|--------|
| BL-AUTO-01 | P1 | Segment suggestions at line start | Type "P" at new line | Suggestions include PID, PV1, PV2 | |
| BL-AUTO-02 | P1 | MSH-9 message type suggestions | After MSH...\|, position at field 9 | Suggestions include ADT^A01, ORU^R01, etc. | |
| BL-AUTO-03 | P1 | MSA-1 ACK codes | In MSA segment field 1 | AA, AE, AR suggested | |
| BL-AUTO-04 | P1 | PID-8 gender suggestions | In PID-8 | M, F, O, U, A suggested | |
| BL-AUTO-05 | P2 | Hover shows field info | Hover on any field | Tooltip with name, type, required flag | |
| BL-AUTO-06 | P1 | Hints follow MSH-12 | Open a message declaring `2.3` in MSH-12, hover a PID field | Field metadata comes from the 2.3 tables, not 2.5 | |
| BL-AUTO-07 | P1 | Hints for the oldest versions | MSH-12 = `2.1`, then `2.2`; hover a PID field | Tooltip still appears (regression: these lost hints entirely when they were added to the catalogue) | |
| BL-AUTO-08 | P2 | Unknown version falls back | MSH-12 = `2.9` or empty | Hints still shown, from the default tables | |
| BL-AUTO-09 | P1 | Any coded field completes from its table | In OBX-11, then ORC-1, then PV1-2 | Every value of table 0085 / 0119 / 0004 offered with its meaning; no hand-coded list involved | |
| BL-AUTO-10 | P1 | Hover explains the code | Hover PID-8 = `M`, then MSA-1 = `AE` | Tooltip ends with `M — Male (HL7 table 0001)` / `AE — …`; hover a segment the old 15-segment list never had (RXA-5) and the name still shows | |
| BL-AUTO-11 | P2 | Hover flags a value outside a closed table | MSA-1 = `XX` (ID), then PID-8 = `X` (IS) | MSA-1 tooltip says `XX is not in HL7 table 0008`; PID-8 says nothing about the table (user-defined) | |

## 7. Tree View

| ID | Priority | Description | Steps | Expected Result | Status |
|----|----------|-------------|-------|-----------------|--------|
| BL-TREE-01 | P0 | Tree shows segments | Parse message | Segments listed with position | |
| BL-TREE-02 | P0 | Expand segment shows fields | Click arrow on PID | Fields PID-1 to PID-30 shown | |
| BL-TREE-03 | P0 | Expand field shows components | Click arrow on field with components; then on PID-3 = `111^^^H^MR~222^^^H^SS` | Components 1-N shown; PID-3 lists PID-3(1) and PID-3(2), each with its components | |
| BL-TREE-04 | P0 | Lazy loading works | Expand large segment | Children fetched on demand, no freeze | |
| BL-TREE-05 | P1 | Field names shown | Hover/inspect field | HL7 standard name displayed (e.g. "Patient Name") | |
| BL-TREE-06 | P1 | Truncated fields have `{...}` button | Load large field | Red `{...}` button visible | |
| BL-TREE-07 | P1 | Click `{...}` opens expansion | Click the button on a short and on a multi-megabyte field (the 5 MB base64 fixture) | The window shows the value; for one longer than 65,536 characters, the first 65,536 and the full length, without freezing; *Copy to Clipboard* copies the whole value | |
| BL-TREE-08 | P1 | Modal "Copy to Clipboard" works | In expansion modal, click Copy | Full content in clipboard | |
| BL-TREE-09 | P1 | Resize splitter works | Drag splitter between tree and editor | Panels resize, position saved | |
| BL-TREE-10 | P1 | Tree panel hideable | Ctrl+B | Panel hides, editor takes full width | |
| BL-TREE-11 | P2 | Badge shows field count | Check unexpanded segments | Count badge shown | |
| BL-TREE-12 | P2 | Click node navigates editor | Click segment in tree | Editor scrolls to corresponding line | |
| BL-TREE-13 | P1 | Coded values explained inline | Expand PID, MSH, PV1 of an ADT^A01 | Rows read `PID-8  M — Male`, `MSH-9  ADT^A01 — ADT message`, `MSH-11  P — Production`, `PV1-2  I — Inpatient`; free-text fields (PID-5) have no suffix | |
| BL-TREE-14 | P1 | Components explained from their own table | Expand MSH-9, then PID-3 | `MSH-9.2  A01 — ADT/ACK - Admit/visit notification`; `PID-3.5  MR — Medical record number`; `PID-3.1` has no suffix | |
| BL-TREE-15 | P2 | Unknown code has no suffix; first repetition rules | PID-8 = `Q`; OBX-8 = `H~A` | PID-8 shows just `Q`; OBX-8 reads `H~A — Above high normal` | |
| BL-TREE-16 | P1 | Segment grid opens on the most repeated segment | Open the sample *Lab results: complete blood count*; View → Segment Grid (Ctrl+Shift+G) | Bottom panel *Segment Grid* shows OBX (12): 12 rows, columns OBX-1…OBX-14 that hold values with their names (e.g. *Observation Value*), OBX-8 cells showing `L — Below low normal` / `H — …` | |
| BL-TREE-17 | P1 | From the tree, filter, navigate | Right-click the ORC segment in the tree → *Show all ORC in a table*; pick OBX again, filter `below low`; click an OBX-5 cell | The grid switches to ORC; the filter keeps only OBX-2 and OBX-3, the two results flagged `L — Below low normal` (the filter matches any cell and the code meanings, so a single letter such as `L` matches every row); the click selects that OBX-5 in the editor | |
| BL-TREE-18 | P2 | Follows edits; HL7 v2 only | Delete an OBX line and re-parse; open a FHIR resource | The grid shows 11 rows; with FHIR the panel is not offered | |
| BL-TREE-19 | P1 | Tree keeps its state across edits | Expand PID and select PID-5; edit PID-5 and wait for the auto-parse | PID stays expanded, PID-5 stays selected and the inspector shows the new value | |
| BL-TREE-20 | P1 | Keyboard navigation | Click a segment row, then use Down/Up, Right (expand), Left (collapse / go to parent), Home/End, PageDown | Selection moves row by row and the tree scrolls with it, past the rows drawn at first | |
| BL-TREE-21 | P1 | Insert segment at the standard position | ADT^A01 `MSH, EVN, PID, PV1, ROL`, Show Schema Fields, right-click greyed NK1 → Insert; then Ctrl+Z | NK1 lands between PID and PV1 (not after ROL); in a `#`-delimited message it is `NK1#…`; Ctrl+Z removes it and earlier edits stay undoable | |
| BL-TREE-22 | P2 | Schema rows with another component separator | Show Schema Fields; open an ADT^A01 declaring `MSH\|#~\&\|`, then an ADT^A01 declaring `MSH\|^~\&\|`; search the tree for a value found once | Standard-structure rows appear for both and follow the second message's separator; the search says "1 match" | |
| BL-TREE-23 | P1 | A large segment grid opens at once | Paste an ORU with 5,000 OBX (and, separately, a segment of 20,000 fields); press Ctrl+Shift+G; scroll to the last row and the last column; bring another bottom panel to the front and type in the editor; then show the grid again. With the grid on PID of an ADT and the Interpretation in front, open a tab of an ORU and right-click an OBX in the tree → *Show all OBX in a table* | The grid opens within a second or two, the window stays responsive while scrolling, and only the rows and columns in view are drawn (rows numbered 1 to 5,000, the last column reachable); while another panel is in front, typing stays quick and the grid is fetched again only when it is shown; *Show all OBX in a table* brings the grid to the front on the ORU's OBX, not on PID | |

## 8. Multi-Tab Support

| ID | Priority | Description | Steps | Expected Result | Status |
|----|----------|-------------|-------|-----------------|--------|
| BL-TAB-01 | P0 | Open multiple files | File > Open 3 files sequentially | 3 tabs visible | |
| BL-TAB-02 | P0 | Tab switching preserves state | Switch between tabs | Content, cursor, tree restored per tab | |
| BL-TAB-03 | P0 | Close tab with X | Click X on tab | Tab closes, next one active | |
| BL-TAB-04 | P1 | Middle-click closes tab | Mouse middle button on tab | Tab closes | |
| BL-TAB-05 | P1 | Modified indicator | Edit without saving | Dot or asterisk shown on tab | |
| BL-TAB-06 | P1 | New tab button (+) | Click + | Empty tab created | |
| BL-TAB-07 | P1 | Tab context menu | Right-click tab | Shows Close, Close Others | |
| BL-TAB-08 | P1 | Opening same file twice | Open file already open; also through `./`, `../` and a symlinked folder | Focuses existing tab, doesn't duplicate | |

## 9. File Operations

| ID | Priority | Description | Steps | Expected Result | Status |
|----|----------|-------------|-------|-----------------|--------|
| BL-FILE-01 | P0 | Open .hl7 file | File > Open File, select .hl7 | File loads in new tab | |
| BL-FILE-02 | P0 | Open .txt file | Open .txt with HL7 content | Parses correctly | |
| BL-FILE-02b | P1 | Lenient opening | Open files with a leading blank line, a UTF-16 (Notepad "Unicode") encoding, MLLP framing, an FHS/BHS batch header, an engine log of two messages whose first line is a time stamp, and one starting `XYZ|` | The first four parse; the log opens on its first message, read one message at a time, with no dialog (*Message 1 of 2*, the tree of message 1); the last opens as text with a dialog saying why it is not parsed (so does a single message after a line of text) | |
| BL-FILE-03 | P0 | Open .json FHIR | Open FHIR resource .json | Detected as FHIR, tree shows resource | |
| BL-FILE-04 | P1 | Save overwrites file | Edit, Ctrl+S | Original file updated | |
| BL-FILE-05 | P1 | Save As to new file | Ctrl+Shift+S on an HL7, a FHIR JSON and a FHIR XML tab; type a name without an extension | New file created at the chosen path; the dialog offers HL7 Messages, FHIR JSON or FHIR XML to match the tab, plus All Files; the name gets `.hl7`, `.json` or `.xml`, with a question first if that file exists | |
| BL-FILE-06 | P1 | Recent files list | Open file, reopen app | File in File > Recent Files | |
| BL-FILE-07 | P1 | Recent file click | Click entry in Recent | File opens | |
| BL-FILE-08 | P1 | Clear recent | File > Clear Recent | List emptied | |
| BL-FILE-09 | P2 | Drag & drop file | Drag .hl7 into window | File opens | |
| BL-FILE-10 | P0 | Open and save a Latin-1 file in the app | Open `tests/fixtures/hl7/adt_a01_latin1.hl7`; edit PID-8; Save | Opens with accented names intact (no error); the saved file is still ISO-8859-1 (`file` reports ISO-8859 text) | |
| BL-FILE-11 | P0 | A read-only file is not replaced | Linux/macOS: `chmod 444 m.hl7`; Windows: Properties → Read-only. Open it, edit, Ctrl+S | An error names the file as read-only; the file on disk is unchanged and no `.bridgelab-tmp` file is left; Save As to another name works | |
| BL-FILE-12 | P0 | Size limits when opening | Open HL7 files of about 5, 20 and 100 MB (an ORU whose OBX segments are repeated up to that size); open `/dev/zero` or a named pipe on Linux/macOS | 5 MB opens at once; 20 MB asks first and opens on Yes; 100 MB, the device and the pipe are refused with a message giving the size or the reason; the app stays responsive. A 20 MB file of many messages (`make-message-log.mjs --mode cr --size 20M`) also asks first, then opens read one message at a time: *Message 1 of N* in the status bar and the tree of message 1 alone. Pasting the 20 MB text (Ctrl+V in the editor, Edit → Paste, and on the welcome screen) asks first; *No* leaves the tab as it was; the 100 MB text is refused | |
| BL-FILE-13 | P2 | File name that is not valid UTF-8 (Linux) | Copy a message to a name holding a Latin-1 byte (`cp m.hl7 "$(printf 'caf\351.hl7')"`); launch BridgeLab with it, then drop it on the window | BridgeLab starts; the file is reported as not openable because of its name, not as missing; nothing crashes | |
| BL-FILE-14 | P2 | Linux without xdg-open and gio | On a minimal Linux without xdg-utils or gio (installed from the .tar or AppImage): Settings → Plugins → Open plugins folder; click a link in About | Each says what is missing and shows the folder or the address to copy; nothing navigates the window | |
| BL-FILE-15 | P2 | Names with a backslash; dropped links | Linux/macOS: open `a\b.hl7`; check the Welcome recent list and a test-case import label; drag a web link from the browser onto the window | The recent list shows `a\b.hl7` whole; the dropped link is reported as a link, not "File not found" | |
| BL-FILE-16 | P1 | A launch file still opening does not hold up startup | During the trial, with a custom shortcut set: launch BridgeLab with a 20 MB `.hl7` file and leave the *Large file* question ("Open it anyway?") unanswered; answer it, then close the window with a modified tab open | While the question waits, the trial banner shows and the custom shortcut works; closing afterwards goes through the usual unsaved-tabs question (restore off) | |

## 10. Validation

| ID | Priority | Description | Steps | Expected Result | Status |
|----|----------|-------------|-------|-----------------|--------|
| BL-VALID-01 | P0 | Valid message: no errors | Load `adt_a01_small.hl7`, F6 | 0 errors, maybe warnings | |
| BL-VALID-02 | P0 | Detect missing MSH | Load invalid file, F6 | Error STRUCT-001/002 reported | |
| BL-VALID-03 | P0 | Detect missing MSH-9 | Message without MSH-9 | Error MSH-001 or MSH-002 | |
| BL-VALID-04 | P1 | Detect missing MSH-10 | Message without MSH-10 | Error REQ-MSH-10, reported once (no MSH-003 warning beside it) | |
| BL-VALID-05 | P1 | Detect missing required field | PID without PID-3 or PID-5 | Error REQ-PID-3/5 | |
| BL-VALID-06 | P1 | Field length validation | Field exceeds max_length | Warning LEN-... | |
| BL-VALID-07 | P1 | Data type validation (SI) | Non-numeric in SI field | Warning TYPE-SI-... | |
| BL-VALID-08 | P1 | Validation panel shows results | F6 | Bottom panel shows issues list | |
| BL-VALID-09 | P1 | Filter by severity | Click error/warning/info badges | List filters to chosen severity | |
| BL-VALID-10 | P1 | Sort by severity/segment | Use sort dropdown | Issues reorder | |
| BL-VALID-11 | P2 | Click issue navigates to field | Press F6 on a message with blank lines between segments; click the PID-7 issue | The editor selects PID-7 and the tree selects PID-7; the row shows the segment number | |
| BL-VALID-12 | P2 | Report follows edits | Press F6, then delete an OBX line | With auto-parse on, the counts and issues update; with it off, the panel says the report is out of date | |
| BL-VALID-21 | P1 | Close validation panel | Click X or Ctrl+J | Panel hides | |
| BL-VALID-13 | P1 | Required fields for every standard segment | ORU^R01 with an OBX lacking OBX-11; VXU with RXA lacking RXA-5 | `REQ-OBX-11` and `REQ-RXA-5` errors (neither segment was in the old fixed list); `adt_a01_small.hl7` still validates with no issues | |
| BL-VALID-14 | P2 | Required fields follow the declared version | Same PID in a message declaring `2.1` and one declaring `2.5` | Findings differ where the standards differ; no crash on a v2.1 message with fields beyond its 20 | |
| BL-VALID-15 | P1 | Data types: dates, timestamps, numbers | Validate `PID-7 = 19801399`, `MSH-7 = 2024-01-01 12:00`, `EVN-2 = notadate`; an OBX with OBX-2 `NM` and OBX-5 `abc`, then OBX-5 `6.2` | Warnings TYPE-DTM-PID-7, TYPE-DTM-MSH-7, TYPE-DTM-EVN-2, TYPE-NM-OBX-5; `6.2` and `20240229` are accepted, `20230229` is not | |
| BL-VALID-16 | P2 | Second MSH reported | Paste two messages one after the other and validate | Warning STRUCT-004 on the second MSH | |
| BL-VALID-17 | P2 | Unknown MSH-12 version named | Validate a message declaring `2.8`, then `2.5` | `2.8`: info MSH-005 naming v2.5 as the catalogue used; `2.5`: no MSH-005 | |
| BL-VALID-18 | P2 | Lengths in characters | PID-5 of 132 accented characters (262 UTF-8 bytes) in a v2.5 message | No LEN-PID-5 warning (limit 250) | |
| BL-VALID-19 | P2 | MSH-9 missing, segment numbers | Validate a message with MSH-9 empty and a message whose third segment breaks the structure | One error for MSH-9 (not two); messages number segments from 1, as the editor gutter does | |
| BL-VALID-20 | P2 | Plugin rules on unescaped values | A pack with a `pattern` rule `^A&B$` on PID-5.1 and a `not_empty` rule on ZPI-1; validate `PID\|1\|\|1\|\|A\T\B` with no ZPI segment | The pattern rule passes (the value is read as `A&B`); the not_empty rule fires for the missing ZPI segment | |

## 11. FHIR Support

| ID | Priority | Description | Steps | Expected Result | Status |
|----|----------|-------------|-------|-----------------|--------|
| BL-FHIR-01 | P0 | FHIR JSON auto-detected | Paste `{"resourceType":"Patient",...}` | Format "FHIR JSON" in status bar | |
| BL-FHIR-02 | P0 | FHIR tree view | Parse FHIR Patient | Tree shows resourceType, id, name, etc. | |
| BL-FHIR-03 | P1 | Expand array in tree | Click arrow on name array | Shows [0], [1] entries | |
| BL-FHIR-04 | P1 | FHIR XML detection | Paste FHIR XML | Format "FHIR XML" detected | |
| BL-FHIR-05 | P1 | FHIR validation | Load Patient, F6 | Validation report (error on bad gender, etc.) | |
| BL-FHIR-06 | P1 | FHIR Bundle analysis | Load bundle, Tools > Bundle Visualizer | Modal opens with entries | |
| BL-FHIR-07 | P1 | meta.profile surfaced | Load a resource declaring `meta.profile`, F6 | Info finding lists the canonical URL | |
| BL-FHIR-08 | P1 | Unchecked conformance is stated | Load a resource whose `resourceType` no package defines (e.g. a typo), F6 | Info finding says conformance was **not** checked for that type and points at Tools → FHIR profile packages | |
| BL-FHIR-09 | P0 | Bundle entries are validated | Load a `message` Bundle whose entry Observation has no `status`, F6 | Error "Observation.status is required" at `Bundle.entry[n].resource.status` from the built-in core; status bar counts it | |
| BL-FHIR-10 | P0 | urn:uuid entries need no id | Same Bundle: `urn:uuid:` fullUrls, no `id` anywhere | No finding about ids on entries (only the root's info) | |
| BL-FHIR-11 | P1 | Persistent fullUrl agrees with id | Entry `fullUrl` `http://…/Patient/1` with resource `id` `2` | Warning at `entry[n].fullUrl` ("disagrees") | |
| BL-FHIR-12 | P1 | Dangling reference in a message Bundle | `DiagnosticReport.result.reference` → a urn no entry carries | Warning at `entry[n].resource.result[0].reference` ("does not resolve") | |
| BL-FHIR-13 | P1 | Contained resources are validated | Observation with a `contained` Patient whose `gender` is `yes` | Error at `contained[0].gender`; the built-in core also reports the contained resource's structure | |
| BL-FHIR-14 | P1 | Entry profile honoured | Package installed; entry declares a profile requiring `gender`, none given | Error at `Bundle.entry[n].resource.gender` | |
| BL-FHIR-15 | P1 | Endpoint without scheme | Package installed; `MessageHeader.destination.endpoint` = `https//host/x` | Warning "no scheme" on that element; a `url` elsewhere written relatively is not reported | |
| BL-FHIR-16 | P2 | Primitive lexical checks | Package installed; `birthDate` `2018-13-40`, a `dateTime` without time zone | Errors naming the type and the expected form | |
| BL-FHIR-17 | P1 | resolve() over urn:uuid | Message Bundle, FHIRPath `Bundle.entry.resource.ofType(Observation).subject.resolve().name.family` | The Patient's family name | |
| BL-FHIR-XML-01 | P0 | FHIR XML typed like JSON | Validate `<Patient><active value="true"/><multipleBirthInteger value="2"/>…`; FHIRPath `Patient.active = true`; an Observation with `valueQuantity/value = 6.30`: `Observation.value.value > 6.2` and `Observation.value.ofType(Quantity)` | No type errors; `true`; `true` and one Quantity — the same answers as the JSON encoding | |
| BL-FHIR-XML-02 | P1 | XML meta.profile applied | A Patient in XML with one `<meta><profile value="…"/></meta>` naming an installed profile that requires birthDate, without birthDate; also as a test case expected valid | The profile's findings appear exactly as for the JSON encoding; the test case fails (no false pass) | |
| BL-FHIR-18 | P1 | Property written twice | Validate `{"resourceType":"Patient","gender":"male","gender":"femal"}` | An error names the duplicated `gender`; the second value is not silently taken | |
| BL-FHIR-XML-03 | P1 | FHIR XML namespaces | Validate a Patient in XML without `xmlns="http://hl7.org/fhir"`, then one whose `text.div` has no XHTML namespace | Both are reported (outside the FHIR namespace; narrative div not XHTML); a normal resource with `<div xmlns="http://www.w3.org/1999/xhtml">` is clean | |
| BL-FHIR-19 | P2 | Profile for another type | A Patient whose meta.profile names an Observation profile; a Bundle whose meta.profile names a DomainResource profile | Each mismatch is reported on meta.profile and the profile is not applied | |
| BL-FHIR-20 | P1 | FHIR JSON that does not parse, in your language | View > Language > Deutsch. Open a FHIR Patient in JSON, open the FHIRPath panel, delete the last `}`; point at the status bar's warning; press F6 | The panel's notice and the tooltip say the text ends before the JSON is complete, with its line and column, in German, without "Parse error:" or the parser's English; F6 reports that one error, nothing about an MSH segment | |
| BL-FHIR-21 | P1 | JSON that is no FHIR resource | View > Language > Italiano. Paste `{"name": "x", "version": "1.0"}` and press F6; then paste `[1, 2]` and press F6; open both from files too; on each, Tools > Anonymize | F6 reports one error, in Italian, that the JSON is not a FHIR resource because it has no `resourceType`; nothing about an MSH segment or a header too short. Opening either file says the same in its note. Anonymize says the text in the tab is not an HL7 v2 message, not that the tab holds a FHIR resource (which it says for a Patient) | |
| BL-FHIR-22 | P1 | JSON that does not parse, a message in a string | Save a Parameters resource whose `valueString` holds `MSH\|^~\&\|A\|B\|C\|D\|20260302\|\|ADT^A01\|1\|P\|2.5\rPID\|1\|\|123^^^H^MR\|\|DOE^JOHN` with its backslash not escaped, the same as a Communication whose `contentString` holds the message with real line breaks, and a pretty-printed array of resources cut short after its first `},`. Open each, press F6, Save As; then `bridgelab-cli convert f.json --ndjson` and `bridgelab-cli validate f.json` on each; then open the `--mode iguana` log of BL-LIST-03 | Each opens as JSON that does not parse, with its line and column; no message list; F6 reports that one error, nothing about an MSH segment or a header too short; Save As proposes `.json`. `convert` exits 1, "a FHIR resource, not an HL7 v2 message", and writes no Bundle; `validate` says "Invalid JSON … at line N". The Iguana log still opens on message 1 with its list | |

## 12. FHIR Bundle Visualizer

| ID | Priority | Description | Steps | Expected Result | Status |
|----|----------|-------------|-------|-----------------|--------|
| BL-BUNDLE-01 | P0 | Open visualizer | Tools > FHIR Bundle Visualizer | Modal opens with the entry list and the detail pane (details, references out and in, raw JSON) | |
| BL-BUNDLE-02 | P0 | List shows all entries | Load bundle with 10 entries | 10 entries shown | |
| BL-BUNDLE-03 | P0 | Click entry shows details | Click any entry | Right pane shows resource JSON | |
| BL-BUNDLE-04 | P0 | Outgoing references clickable | Entry has refs | References listed, click navigates | |
| BL-BUNDLE-05 | P0 | Incoming references | Select referenced entry | Shows "Referenced by" list | |
| BL-BUNDLE-06 | P0 | Dangling reference highlighted | Load bundle with broken ref | Reference shown with "dangling" badge | |
| BL-BUNDLE-07 | P1 | Search filter works | Type in search | List narrows to matching entries | |
| BL-BUNDLE-08 | P1 | Type filter works | Select type from dropdown | List shows only that resource type | |
| BL-BUNDLE-09 | P1 | Resource type counts | Check header | Shows bundle type, entry count, dangling refs | |
| BL-BUNDLE-10 | P1 | Patient display name | Load Patient with name | Display name shown correctly | |
| BL-BUNDLE-11 | P1 | Observation display | Load Observation | Code text displayed | |
| BL-BUNDLE-12 | P2 | Rejects non-Bundle | Try on single Patient | Error message shown | |
| BL-BUNDLE-13 | P1 | References resolve on their own server | A Bundle with `http://a/fhir/Patient/1`, `http://b/fhir/Patient/1` and an Observation under `http://a/fhir` referencing `Patient/1`; then add an identical Observation under `http://b/fhir`; FHIRPath `Bundle.entry.resource.subject.resolve()` | Each Observation links to its own server's patient in the graph and in resolve(); a reference with no patient on its own server dangles; an Encounter's status shows once | |

## 13. FHIRPath Evaluator

| ID | Priority | Description | Steps | Expected Result | Status |
|----|----------|-------------|-------|-----------------|--------|
| BL-FP-01 | P0 | Panel opens | Ctrl+P | FHIRPath panel opens at bottom | |
| BL-FP-02 | P0 | Simple path works | `Patient.gender` | Returns gender value | |
| BL-FP-03 | P0 | Array flatten | `Patient.name.family` | All family names listed | |
| BL-FP-04 | P0 | Array index | `Patient.name[0].family` | First family name | |
| BL-FP-05 | P0 | count() function | `Bundle.entry.count()` | Returns number | |
| BL-FP-06 | P0 | first() / last() | `Patient.name.first().family` | First result only | |
| BL-FP-07 | P0 | where() filter | `Bundle.entry.where(resource.resourceType = 'Patient')` | Filtered entries | |
| BL-FP-08 | P1 | select() | `Bundle.entry.select(resource.resourceType)` | List of types | |
| BL-FP-09 | P1 | distinct() | `Bundle.entry.select(resource.resourceType).distinct()` | Unique types | |
| BL-FP-10 | P1 | Invalid expression error | `Patient.name[` | Error names the problem, not a silent empty result | |
| BL-FP-11 | P1 | Example chips work | Click an example | Expression run | |
| BL-FP-12 | P2 | History persists | Run 3 queries | History chips show | |
| BL-FP-13 | P0 | Boolean logic is three-valued | `true and {}` then `false and {}` | Empty collection, then `false` | |
| BL-FP-14 | P0 | Operator precedence | `1 + 2 * 3` | `7` | |
| BL-FP-15 | P0 | Choice element by base name | `Observation.value.unit` on a valueQuantity | Unit returned (no need to write `valueQuantity`) | |
| BL-FP-16 | P1 | Partial-precision dates | `@2015-02-04 = @2015-02` | Empty collection (indeterminate), not true/false | |
| BL-FP-17 | P1 | Quantity unit conversion | `4 'g' = 4000 'mg'` | `true` | |
| BL-FP-18 | P1 | Date duration arithmetic | `Patient.birthDate + 18 years` | Date 18 years later, same precision | |
| BL-FP-19 | P1 | resolve() follows a Reference | On a Bundle: `Bundle.entry.resource.ofType(Observation).subject.resolve().id` | Referenced Patient id | |
| BL-FP-20 | P1 | sort() orders results | `(3 \| 1 \| 2).sort()` then `sort(-$this)` | Ascending, then descending | |
| BL-FP-21 | P1 | trace() shows captures | `Patient.name.trace('names').count()` | Count returned **and** a "names" block listed under the result | |
| BL-FP-22 | P1 | Unknown function reported | `Patient.nosuchfn()` | "Unknown function" error | |
| BL-FP-23 | P2 | Singleton misuse reported | `Patient.name.given > 1` | Error mentioning a single value | |
| BL-FP-24 | P2 | Conformance suite | `./scripts/fetch-fhirpath-suite.sh` then `BL_FHIRPATH_SUITE=… cargo test --test fhirpath_suite` | Pass rate at or above the recorded baseline | |
| BL-FP-25 | P1 | A runaway expression stops | On a Patient with ten names evaluate `%resource.name.where(%resource.name.where(%resource.name.where(%resource.name.where(%resource.name.where(%resource.name.where(%resource.name.where(%resource.name.where(%resource.name.where(%resource.name.exists()).exists()).exists()).exists()).exists()).exists()).exists()).exists()).exists()).count()`; meanwhile open and save a file | The panel shows "The expression takes too long to evaluate (more than 50 million steps); narrow it down" within seconds; open and save stay responsive | |
| BL-FP-26 | P2 | Unit conversion | `1 'mmol/L' = 1000 'umol/L'`, `1 'g' = 1000 'mg'`, `1 'mg/dL' = 10 'mg/L'` | All true | |
| BL-FP-27 | P1 | Decimals keep their digits | `6.30 + 1.00`, `6.30 * 2`, `'6.30'.toDecimal()`, `1.005.round(2)`, `12345678901234567890.5`, then `(6.30 + 1.00).precision()` | `7.30`, `12.60`, `6.30`, `1.01` and `12345678901234567890.5`, shown with every digit; then `2` | |
| BL-FP-29 | P1 | Long decimals, quotients and quantities stay exact | `1000000000000000000000000000000000000000.5 - 1000000000000000000000000000000000000000.0`, `1000000000000000000000000000000000000000.555.round(2)`, `0.99999999999999999999999999999999999999999.floor()`, `0.3 / 0.1`, `6.30 / 2`, `1 / 3`, `12345678901234567890.5 / 3`, `1.00000000000000000001 'mg' = 1.0 'mg'`, `1.005 'mg' ~ 1.01 'mg'`, `(1.1 'g' + 1 'mg').toString()` | `0.5`, `1000000000000000000000000000000000000000.56`, `0`, `3.0`, `3.15`, `0.3333333333333333`, empty (a quotient with no end, from more digits than floating point holds), `false`, `true`, the string `1.101 'g'`; the same in `bridgelab-cli fhirpath` | |
| BL-FP-28 | P2 | Decimals written with an exponent | Open `{"resourceType": "Parameters", "parameter": [{"name": "a", "valueDecimal": 9.5e2}, {"name": "b", "valueDecimal": 1.5E-3}]}`; evaluate `Parameters.parameter.value.select(toString())`, then `Parameters.parameter.value.select(precision())`, then `Parameters.parameter.where(name = 'a').value.lowBoundary()` | The strings `"950"` and `"0.0015"`; then `0` and `4`: the digits after the point of the value written out; then `945.00000000`: the boundaries follow the digits written, so `9.5e2` is known to the tens | |

## 14. Communication - MLLP

| ID | Priority | Description | Steps | Expected Result | Status |
|----|----------|-------------|-------|-----------------|--------|
| BL-MLLP-01 | P0 | Open communication panel | Ctrl+K on each tab (MLLP, HTTP, SOAP, History); drag the panel smaller, close and reopen it | Panel opens at the bottom tall enough to show every setting of the tab without a scrollbar (at most about 70% of the window); a smaller height shows a scrollbar and is kept until the panel closes; reopened, it fits again. The empty connection profile reads "—" | |
| BL-MLLP-02 | P0 | MLLP tab shows current message | Have message, open panel | Shows tab name and byte count | |
| BL-MLLP-03 | P0 | Send without message disabled | No message loaded | Send button disabled | |
| BL-MLLP-04 | P0 | Send to localhost | Start receiver on 2575, click Send | Connection attempt, success/fail | |
| BL-MLLP-05 | P0 | ACK detection | Server sends MSA\|AA | Result labeled "ACK (Accept)" | |
| BL-MLLP-06 | P0 | NACK AE detection | Server sends MSA\|AE | Result labeled "NACK (Application Error)" | |
| BL-MLLP-07 | P0 | NACK AR detection | Server sends MSA\|AR | Result labeled "NACK (Application Reject)" | |
| BL-MLLP-08 | P1 | Connection timeout | Non-existent host | Error "Connection timed out" after timeout | |
| BL-MLLP-09 | P1 | Listen for incoming | Click Listen on port 2576 | Waits for connection | |
| BL-MLLP-15 | P0 | Listener is local by default | Fresh start, Listen with the defaults; from another machine `nc <host> 2576`; then click *Accept connections from other machines*, restart the listener, repeat | Default bind `127.0.0.1` with the "only this computer" hint; the remote connection is refused. After the switch the field reads `0.0.0.0`, the network warning shows, and the remote connection is accepted | |
| BL-MLLP-10 | P1 | Auto-ACK on receive | Send message to listener with auto-ack | Sender receives ACK | |
| BL-MLLP-11 | P1 | Received message opens in new tab | Listener receives | New tab with received content | |
| BL-MLLP-12 | P1 | Advanced settings toggle | Click "Advanced MLLP Settings" | Panel expands with extra fields | |
| BL-MLLP-13 | P2 | Custom framing chars | Change start/end chars | Used in MLLP frame | |
| BL-MLLP-14 | P1 | Console filters by outcome | Listener with ACK code AA receives 2 messages; switch to AE, receive 1; turn auto-ACK off, receive 1; send garbage bytes | Chips read `All 5 · AA 2 · AE 1 · AR 0 · No ACK 1 · Errors 1`; each chip narrows the rows to that outcome; `Clear` resets counts to 0 | |
| BL-MLLP-16 | P1 | Listener with the panel closed | Listen on port 23410 with ACK AE; Ctrl+K to close the panel; `bridgelab-cli send msg.hl7 --host 127.0.0.1 --port 23410` three times; Ctrl+K | Each send opens an *Inbox* tab while the panel is closed; reopened, the status reads `Listening on 127.0.0.1:23410 · 3 received`, the console has 3 rows and `AE 3`; Stop, close and reopen: port 23410 and ACK AE are still in the form | |
| BL-MLLP-17 | P2 | Console counts past 200 rows | *Open received messages in a new tab* off; receive 12 messages with ACK AE, then 288 with AA | Status `300 received`; chips `All 300 · AA 288 · AE 12`; a line above the list says only the last 200 rows are kept; `Clear` resets everything to 0 | |
| BL-MLLP-18 | P1 | A burst opens at most 20 tabs | With *Open received messages in a new tab* on, send 50 messages to the listener without touching the window; then press a key and send 5 more | 20 tabs open; one notice above the editor counts the others, with a button to the console where all 50 are listed; after the key, the next messages open in tabs again. Then send five 9 MB messages without touching the window: only the first opens in a tab (16 MB budget), the notice counts the other four | |
| BL-MLLP-19 | P1 | Listener limits | Open 70 idle connections to the listener; on another one send half an MLLP frame and wait 2 minutes | Connections past 64 are closed at once and say so in the console; the half message is dropped after 2 minutes; the listener keeps serving new senders and still shows *Listening* | |
| BL-MLLP-20 | P1 | A large send asks first | Open a 12 MB message; Send via MLLP, then POST it in the HTTP tab and send it by SOAP; answer No, then Yes | Each asks first, naming the size and the 10 MB limit of BridgeLab's own listener; No sends nothing; Yes sends it and the window keeps answering while it goes | |
| BL-MLLP-21 | P1 | Replies that do not acknowledge the message | Send to a peer answering `MSA\|AA\|OTHER`, then one answering plain text, then `MSA\|AA` with no MSA-2, then `MSA\|АА\|<MSH-10>` (Cyrillic А) and `MSA\|aa\|<MSH-10>`; then send a message without MSH-10 to the `MSA\|AA` peer | The first five turn amber ("ACK of another message", "not HL7", "ACK naming no message", and twice "Response" with MSA-1 named as no acknowledgement code, Cyrillic letters escaped); History shows them with no badge and lists them under No ACK, as `bridgelab-cli send` refuses them; the message without MSH-10 is a green ACK (Accept) | |
| BL-MLLP-22 | P1 | Character sets in Auto | Encoding Auto: send a message with MSH-18 `ISO IR87`; a tab of two messages, `8859/1` then `UNICODE UTF-8` with "Müller" in the second; the same tab with plain ASCII; then the Müller tab with encoding UTF-8 chosen | IR87 and the Müller tab are refused, naming the message and the charsets; the ASCII tab and the explicit UTF-8 send go out | |
| BL-MLLP-23 | P2 | Wire text | Send a message with no final line break and two trailing blank lines to a peer that logs bytes | The frame ends with one CR after the last segment; no empty segments are sent | |
| BL-MLLP-24 | P2 | Listener settings | Listener: clear Listen on, Start; then port 0; then Listen on `[::1]`; clear Read timeout; connect with `nc` and send nothing | Empty Listen on listens on this computer only; port 0 shows the port the system gave; `[::1]` is accepted; a cleared timeout is explained before Start; the idle connection closes after the timeout with a grey console row | |
| BL-MLLP-25 | P1 | Unreadable frames are refused | Listener with ACK code AA; with `nc` send the frames `MSH`, `MSHELLO\|^~\\&\|A` and `hello`, each between VT and FS CR; then `MSH\|^^\\&\|A\|B\|C\|D\|1\|\|ADT^A01\|X2\|P\|2.5`; then a valid message | The first three get `MSA\|AR` with "Message header cannot be read" or "Not an HL7 message" in MSA-3, each with a red console row giving the reason; the fourth gets an AR that starts `MSH\|^~\\&\|` (not `MSH\|^^\\&`), with `MSA\|AR\|X2`; the valid message gets `MSA\|AA\|<its MSH-10>` | |
| BL-MLLP-26 | P1 | A readable header without MSH-10 | Listener with ACK code AA; with `nc` send the frames `MSH\|^~\\&` and `MSH\|^~\\&\|A\|B\|C\|D\|20240101\|\|ADT^A01\|\|P\|2.5`, each between VT and FS CR; set the ACK code to AE, restart the listener and send the first again | Each is answered with the configured code, not AR, and an empty MSA-2: `MSA\|AA\|` twice, then `MSA\|AE\|`; the ACK of the first has `ACK` in MSH-9; no red console row | |

## 15. Communication - HTTP

| ID | Priority | Description | Steps | Expected Result | Status |
|----|----------|-------------|-------|-----------------|--------|
| BL-HTTP-01 | P0 | GET request works | Set URL to public API, method GET, Send | Response shown | |
| BL-HTTP-02 | P0 | POST request with body | POST to test endpoint | Body sent, response received | |
| BL-HTTP-03 | P0 | Response status shown | After request | Status code + text displayed | |
| BL-HTTP-04 | P1 | Custom headers sent | Add "Content-Type: application/fhir+json" | Header in request | |
| BL-HTTP-05 | P1 | Response headers expandable | Click "Response Headers" | List of headers shown | |
| BL-HTTP-06 | P1 | Timeout respected | Short timeout, slow server | Fails after timeout | |
| BL-HTTP-07 | P1 | Basic auth | Enable Basic Auth, set user/pass | Authorization header sent | |
| BL-HTTP-08 | P1 | Bearer token | Enable Bearer, set token | Authorization: Bearer sent | |
| BL-HTTP-09 | P1 | Body fallback to active tab | Empty body, message in tab | Tab content sent as body | |
| BL-HTTP-10 | P1 | Certificate and proxy errors are named | Send to `https://self-signed.badssl.com` and `https://expired.badssl.com`; then set `HTTPS_PROXY` to an unreachable proxy and send to a local server on `http://127.0.0.1:<port>` | Each certificate error says the certificate was refused and why, not "connection failed"; the local request is answered directly, without the proxy | |
| BL-HTTP-11 | P2 | Basic auth and builder errors | Basic auth with password `pässwörd€`; then a header named `X Bad`; then Follow redirects off against a URL that answers 302 | The Authorization header is base64 of the UTF-8 text; the bad header is named with the reason (not "builder error"); the result says the redirect was not followed because the setting is off | |
| BL-HTTP-12 | P2 | Session IDs are credentials | Community: GET `http://localhost/x;jsessionid=ABC` and `http://localhost/x?PHPSESSID=ABC`, then `?sid=STUDY42` | The first two ask for Pro and are masked in History; `sid=` is an ordinary parameter | |
| BL-HTTP-13 | P1 | Proxy, credentials and fragments | Start BridgeLab with `HTTPS_PROXY` set to a logging proxy and GET an `https://` URL; then, with only `HTTPS_PROXY` set, GET an `http://` URL on another computer whose server redirects to `https://` on the same host, Follow redirects on; then, against a server that logs headers, GET `http://user:pw@host/x` with an `Authorization: Bearer t` header; then GET `http://host/Patient/1#name` | The first result reads "Through the proxy http://…:port" (no password), and a request to `localhost` shows no proxy line; the redirected request also names the proxy, which logged the https hop; the server sees one Authorization header, `Bearer t`; the fragment request shows no "redirect followed" line | |
| BL-HTTP-14 | P2 | SOAP payload with a DOCTYPE | SOAP tab: send a payload starting with `<?xml version="1.0"?><!DOCTYPE note SYSTEM "note.dtd"><note/>`; then the same without the DOCTYPE | The first is not sent and the error names the document type declaration; the second is sent | |
| BL-HTTP-15 | P2 | SOAP template with a DOCTYPE | SOAP tab, Advanced: a custom envelope template `<?xml version="1.0"?><!DOCTYPE s:Envelope [<!ENTITY org "ACME">]><s:Envelope xmlns:s="http://schemas.xmlsoap.org/soap/envelope/"><s:Body>{payload}</s:Body></s:Envelope>`; send to a server that logs the request; then remove the `<!DOCTYPE …>` and send again | The first is sent with the template as written, the declaration included, and the result shows a warning about the document type declaration; the second is sent with no warning | |
| BL-HTTP-16 | P0 | Choosing a profile replaces its fields | Against a server that logs headers: save profile A with URL `…/a` and `Authorization: Bearer SECRET-A`, then profile B with URL `…/b` and an empty Headers box; choose A, then B, and send a GET. Then save profile C with an empty Headers box on a second server (another port) that logs headers; choose A, empty the Headers box, type a token under Advanced → Authentication → Bearer and send; choose B and send; choose C and send. Repeat with two SOAP profiles, the second with an empty endpoint, and with WS-Security user and password typed for a SOAP profile of one server, then a SOAP profile of another server chosen | Choosing B empties the Headers box and the request to `/b` carries no Authorization header. The token goes to A and to B (the same server) and stays in its box; choosing C empties it, and C's server gets no Authorization header. The second SOAP profile empties the endpoint; the SOAP profile of the other server empties the WS-Security user and password | |

## 16. History

| ID | Priority | Description | Steps | Expected Result | Status |
|----|----------|-------------|-------|-----------------|--------|
| BL-HIST-01 | P1 | MLLP send logged | Send MLLP message | Entry appears in History tab | |
| BL-HIST-02 | P1 | HTTP request logged | Send HTTP request | Entry appears in History | |
| BL-HIST-03 | P1 | Click entry shows detail | Click in history | Detail panel shows all fields | |
| BL-HIST-04 | P1 | Clear history | Click Clear All | List empties | |
| BL-HIST-05 | P2 | Persists across restart | Close, reopen app | History still present | |
| BL-HIST-06 | P1 | MLLP send records its ACK code | Send to a listener answering AA, then to one answering AE (Listen tab, ACK code = AE) | Rows show a green `AA` / red `AE` badge after the OK status; detail says `OK · ACK AE`; an HTTP row has no badge | |
| BL-HIST-07 | P1 | Filter chips with counts | With the rows above, click `AE`, then `Failed`, then `All` | Chips read e.g. `All 3 · AA 1 · AE 1 · AR 0 · No ACK 0 · Failed 1`; `AE` shows the one row; a chip whose count is 0 is disabled; `All` restores the list | |
| BL-HIST-08 | P2 | Upgrade keeps old rows, without their credentials | Open a database written before this version whose history holds `https://u:pw@host/x`, `https://host/x#access_token=abc` and `https://host/x?subscription-key=k` | History still lists; old rows have no ACK badge and fall under `No ACK` only when they are MLLP OK rows; the password, the fragment token and the key show as redacted, and new requests are stored the same way | |

## 17. Anonymization

| ID | Priority | Description | Steps | Expected Result | Status |
|----|----------|-------------|-------|-----------------|--------|
| BL-ANON-01 | P0 | Open dialog | Tools > Anonymize | Modal opens with PHI list | |
| BL-ANON-02 | P0 | Detect PID-5 (name) | Message with PID-5 set | Name flagged HIGH sensitivity | |
| BL-ANON-03 | P0 | Detect PID-7 (DOB) | Has birthdate | Flagged HIGH | |
| BL-ANON-04 | P0 | Detect PID-19 (SSN) | Has SSN | Flagged HIGH | |
| BL-ANON-05 | P1 | High sensitivity: REDACTED | Anonymize | Text fields become REDACTED | |
| BL-ANON-06 | P1 | High sensitivity: 0s for numeric | Anonymize SSN | Numeric becomes 000000000 | |
| BL-ANON-07 | P1 | Medium sensitivity: X*** | Anonymize NK1-2 | First char kept, rest *** | |
| BL-ANON-08 | P1 | Anonymized opens in new tab | Click Open in New Tab | New tab with anonymized content | |
| BL-ANON-09 | P1 | Copy to Clipboard works | Click Copy | Clipboard has anonymized version | |
| BL-ANON-10 | P2 | Structure preserved | Compare original vs anonymized | Same segments, same positions | |
| BL-ANON-11 | P0 | Every PHI field of the covered segments is masked | Message with PID-23/29, NK1-5/6/16/30..33/37, GT1-2/7/8/16..19, IN1-18/19/44/49, IN2-2/63, PV1-19 and an `OBX\|1\|TX` free-text result, all filled; Tools > Anonymize > Anonymize; search the output for each original value | Every field is listed in the dialog; none of the values is in the output; a numeric OBX (`NM`) result and the insurer's name are unchanged | |
| BL-ANON-12 | P1 | No false "no PHI" | Message whose only PHI is IN2-2 and GT1-8 | The dialog lists both fields; a message with no PHI at all says the fields BridgeLab checks hold none and that free text elsewhere is not checked | |
| BL-ANON-13 | P1 | v2.3 identifiers stay valid | *Lab order* sample (v2.3) → Anonymize → F6 | PID-3 reads `000…^^^HOSP^MR`-style (authority and type kept); no length error | |
| BL-ANON-14 | P0 | Batch anonymize never replaces a file | A/patient.hl7 (patient NEWPAT) and B/patient.hl7 (another message); Tools → Batch anonymize…, input A/patient.hl7, output folder B; then on Linux/macOS put a symlink and a hard link to a selected source in the output folder and run again | The row says a file of that name already exists; B/patient.hl7 and the sources are unchanged; the output column shows no `\\?\` prefix on Windows | |
| BL-ANON-15 | P1 | Generator "Save all" never replaces a file | `echo OLD > gen/adt_a01_001.hl7`; generate 3 ADT^A01; *Save all to folder…* → gen | "Saved 2 of 3 files"; adt_a01_001.hl7 listed as not saved and still reads OLD; a seed of `-1`, `1.5` or `1e20` gives the whole-number message | |
| BL-ANON-17 | P0 | Multi-byte names | Paste a message with PID-5 `李小龍^Jan` and PID-11 city `Västerås`; Tools → Anonymize → Anonymize; then set PID-7 to `1990051年` and press F6; open a Big5 file declaring `BIG-5` | The masked message opens in a new tab and the app keeps running; F6 reports a PID-7 type error; the Big5 file shows the name correctly, with no charset warning | |
| BL-ANON-18 | P0 | Indented and lower-case segments are masked | Paste a message whose PID line starts with two spaces and whose NK1 is written `nk1\|…`; Tools → Anonymize; repeat with Batch anonymize and `bridgelab-cli anonymize` | The names, dates and addresses in both segments are masked in all three | |
| BL-ANON-16 | P0 | Tools work on the editor text | Settings → Parser: auto-parse off. Paste message A (ALPHA^ANNA), select all and type message B (BRAVO^BORIS); Tools → Anonymize; then Export JSON | The dialog lists BRAVO^BORIS and the output is message B masked; the export is message B; text that does not parse says so instead of using the old parse | |
| BL-ANON-19 | P2 | Batch keeps line endings; year-only dates | Batch anonymize a CRLF file with a final line break and a PID-7 of `1980` | The output keeps CRLF and the final line break; PID-7 becomes `1900` | |
| BL-ANON-20 | P0 | Each message masked with its own delimiters | Paste the output of `node scripts/make-message-log.mjs --mode mixed-delimiters --count 4 --seed 7` (messages 2 and 4 declare `*` as field separator); Tools → Anonymize; repeat with Batch anonymize on the saved file, Test Case Library → Save Current Message → Export with *Mask personal data*, and `bridgelab-cli anonymize` | The dialog lists the PID fields of all four messages and the count covers them all; in every output no name, identifier, address or birth date of any of the four patients is left, and messages 2 and 4 still use `*` | |

## 18. Templates

| ID | Priority | Description | Steps | Expected Result | Status |
|----|----------|-------------|-------|-----------------|--------|
| BL-TMPL-01 | P0 | Open template dialog | Ctrl+N | Modal opens with template list | |
| BL-TMPL-02 | P0 | Search templates | Type "adt" | List filters to ADT templates | |
| BL-TMPL-03 | P0 | Preview on select | Click template | Preview shown in right pane | |
| BL-TMPL-04 | P0 | Create from template | Click Create Message | New tab with template content | |
| BL-TMPL-05 | P1 | Double-click creates | Double-click template | Same as Create button | |
| BL-TMPL-06 | P1 | Timestamps populated | Create ADT^A01 | MSH-7 has current time, MSH-10 unique | |
| BL-TMPL-07 | P1 | Categories shown | Browse list | Templates grouped by category | |
| BL-TMPL-08 | P1 | Sample messages open from the welcome screen and File menu | Welcome screen → *Sample messages*; File → *Sample Messages…* | The same dialog: 13 samples grouped by category, a version chip per version (2.3, 2.5, 2.5.1) plus *All versions*, a preview, the note that data are fictional | |
| BL-TMPL-09 | P0 | A sample opens parsed and clean | Pick *Lab results: complete blood count*, *Open in new tab*, press F6 | A new tab named `ORU^R01 v2.5.1` with the message parsed (12 OBX in the tree) and validation reporting no errors or warnings; the same for any other sample | |
| BL-TMPL-10 | P1 | Templates validate and are stamped in local time | With TZ Europe/Rome, create SIU^S12 and MDM^T02 from templates, F6; create two ADT^A01 in the same second | No errors; MSH-7 is the local time with `+0200`/`+0100`; the two MSH-10 differ | |
| BL-TMPL-11 | P2 | Filters | In *Sample messages* type `A40`, then `merge`; clear it and pick the 2.3 chip | `A40` leaves only the ADT^A40 sample; `merge` leaves ADT^A40 and also ADT^A01, whose description says "Emergency" (the search matches names, descriptions and message types); 2.3 leaves the ORM and the metabolic panel; *Open* is disabled when the selected sample is filtered out | |

## 19. Test Case Library

| ID | Priority | Description | Steps | Expected Result | Status |
|----|----------|-------------|-------|-----------------|--------|
| BL-TCLIB-01 | P0 | Open library | Ctrl+L | Modal opens | |
| BL-TCLIB-02 | P0 | Save current message | Have message loaded, click Save Current | Form populated, save button enabled | |
| BL-TCLIB-03 | P0 | Save new test case | Fill form, click Save | Test case appears in list | |
| BL-TCLIB-04 | P0 | Load test case | Select case, click Load in Editor | Opens in new tab | |
| BL-TCLIB-05 | P1 | Edit test case | Select, click Edit | Form opens with current values | |
| BL-TCLIB-06 | P1 | Delete test case | Click Delete, confirm | Removed from list | |
| BL-TCLIB-07 | P1 | Search filter | Type in search | List filters by name/description/tags | |
| BL-TCLIB-08 | P1 | Category grouping | Save cases with different categories | Grouped in list | |
| BL-TCLIB-09 | P1 | Tags shown as chips | Save case with tags | Chips visible | |
| BL-TCLIB-10 | P2 | Persist across restart | Save, close, reopen | Cases still present | |
| BL-TCLIB-11 | P0 | Export a pack | Library with an HL7 v2 case holding a patient name and a FHIR case; *Export…* with no search, save | The export panel lists the HL7 v2 case with PID-5 among its fields and the FHIR case as "not checked"; the file is `format: bridgelab-test-cases`, `format_version: 1`, with both cases and their ids; with a search active only the matching cases are exported | |
| BL-TCLIB-12 | P1 | Export with PHI masked (Pro) | Same library under Pro (or trial): tick *Mask personal data*, export; then under Community | Pro: the file's HL7 v2 content has the PHI masked, the library still shows the original; the result names how many cases were masked. Community: the box is disabled with a PRO badge | |
| BL-TCLIB-13 | P0 | Import preview and conflicts | Export a pack, edit one case, delete another, import the pack | Preview lists: the deleted one as *New*, the untouched ones as *Already in the library*, the edited one as *Differs* with a choice; *Keep mine* leaves it, *Replace* restores the exported version (creation date kept), *Keep both* adds "… (imported)"; the summary counts match what is written | |
| BL-TCLIB-14 | P1 | Import respects the Community cap | Community with 9 cases; import a pack with 3 new cases | The preview warns that there is room for 1; *Import* is disabled; nothing is written. Under Pro the same import adds all 3 | |
| BL-TCLIB-15 | P2 | Foreign or future files | Import a plugin pack JSON, a non-JSON file, and a pack with `format_version: 2` | Clear error each time ("Not a BridgeLab test case pack", "Not a JSON file", "made by a newer BridgeLab"); the library is unchanged | |
| BL-TCLIB-16 | P2 | Search, dates and re-import | Search for a control ID that is only in a case's message text; with TZ Europe/Rome note a case's *Updated* time; import a hand-written pack with `"category": ""` twice | The case is found; *Updated* shows the local time of the save; the second import lists the case as already in the library, not *Differs* | |
| BL-TCLIB-17 | P2 | Pack export keeps its extension | *Export…*, type `cases` with no extension | The file is `cases.bltests.json` | |
| BL-TCLIB-18 | P1 | FHIR case on a profile that is not installed | Save `{"resourceType":"Patient","id":"u","meta":{"profile":["http://example.org/StructureDefinition/NotInstalled"]},"gender":"female"}` expected valid, next to passing cases; *Run all*; export the pack and run `bridgelab-cli test` on it | The case shows `~` (not checked) with "Profile http://example.org/StructureDefinition/NotInstalled is declared but not installed"; the summary reads `N/M passed, 1 not checked`, as the CLI's | |
| BL-TCLIB-19 | P2 | Masked pack export and import dates | Export a pack with masking on, holding one case with PHI and one without; import a pack whose `created_at` is `yesterday` | Only the case with PHI is counted and changed, keeping its line endings; the imported case gets the import time | |

## 20. Export

| ID | Priority | Description | Steps | Expected Result | Status |
|----|----------|-------------|-------|-----------------|--------|
| BL-EXP-01 | P1 | Export JSON | Tools > Export JSON | A save dialog proposes `<tab>.json`; the file is written where chosen; typing a name without extension (Linux) saves `name.json`, asking first if that file exists | |
| BL-EXP-02 | P1 | Export CSV | Tools > Export CSV | A save dialog proposes `<tab>.csv`; the file is written where chosen; a name typed without extension gets `.csv` | |
| BL-EXP-05 | P1 | Names typed without an extension (Linux) | Export JSON and Export CSV: type `/tmp/x`; Export message schema as XSD… → *Save as…*: type `/tmp/s`; Batch validation → *Export CSV*: type `/tmp/b`; then type `/tmp/x` again for JSON | `/tmp/x.json`, `/tmp/x.csv`, `/tmp/s.xsd` and `/tmp/b.csv` are written, no "forbidden path"; the second JSON export asks before replacing `x.json` | |
| BL-EXP-03 | P1 | JSON structure correct | Open exported JSON (and `bridgelab-cli to-json`) | Contains message_type, version, segments; each segment's fields in message order (MSH-2 before MSH-10) | |
| BL-EXP-04 | P1 | CSV structure correct | Open CSV in Excel (Windows, Italian or German regional format) with PID-5 `Müller^José` and an OBX-5 of `-2.3` | Header: Segment,Position,Field,Value; accents shown correctly (UTF-8 BOM); `-2.3` is a number, a value starting with `=` gets a leading `'`. With a `;` list separator Excel may still put rows in one column: use Data → From Text/CSV | |
| BL-EXP-06 | P1 | Several messages, file names | Export JSON of a tab holding two messages (the second with `MSH*`); Export CSV of a tab named "ORU^R01 v2.5.1" | A JSON array with one document per message, each with its own delimiters; the proposed name keeps the version (no mangled dots) | |
| BL-EXP-07 | P2 | Copy Truncated follows the fold threshold | Settings fold threshold 100; a field of 60 emoji and a field of 100 plain letters; Copy Truncated Message; then threshold "never fold" | The emoji field is cut (it is folded on screen), the 100-letter field is kept; with never fold everything is copied whole | |

## 21. Theme & Appearance

| ID | Priority | Description | Steps | Expected Result | Status |
|----|----------|-------------|-------|-----------------|--------|
| BL-THEME-01 | P0 | Dark theme default | Fresh install | Dark colors | |
| BL-THEME-02 | P0 | Switch to light | View > Theme > Light | Light colors applied | |
| BL-THEME-03 | P0 | Monaco respects theme | Switch theme | Editor background matches | |
| BL-THEME-04 | P1 | Theme persists | Close and reopen | Previous theme restored | |
| BL-THEME-05 | P1 | Settings modal theme consistency | Open Settings in both themes | Colors consistent | |
| BL-THEME-06 | P2 | All panels themed | Open all panels | All use theme colors | |
| BL-THEME-07 | P2 | Light theme contrast | Light theme: check the status bar, links, tree hints, "Ctrl+O to open a file" under the empty tree and placeholder text (tree search, MLLP host) with a contrast checker | Every one is at least 4.5:1 on its background | |

## 22. Internationalization (i18n)

| ID | Priority | Description | Steps | Expected Result | Status |
|----|----------|-------------|-------|-----------------|--------|
| BL-I18N-01 | P0 | Switch to Italian | View > Language > Italiano | Menu, dialogs, tooltips in IT | |
| BL-I18N-02 | P1 | Switch to French | Select Français | UI in French | |
| BL-I18N-03 | P1 | Switch to Spanish | Select Español | UI in Spanish | |
| BL-I18N-04 | P1 | Switch to German | Select Deutsch | UI in German | |
| BL-I18N-05 | P0 | Language persists | Restart app | Previous language loaded | |
| BL-I18N-06 | P1 | About dialog translated | Open About in each language | Copyright and description translated | |
| BL-I18N-07 | P1 | Status bar translated | Check the segments and folded-fields labels | Translated | |
| BL-I18N-08 | P2 | Plugin and licence texts translated | Italian UI: install a pack with an error, exceed the plugin limit, open License Activation | The pack warning, the plugin-limit note and the feature names are Italian | |

## 23. Settings

| ID | Priority | Description | Steps | Expected Result | Status |
|----|----------|-------------|-------|-----------------|--------|
| BL-SET-01 | P0 | Open settings | Ctrl+, or Edit > Settings | Modal opens with 8 sections: Editor, Display, Keyboard Shortcuts, Parser, Performance, Plugins, Privacy, License Activation | |
| BL-SET-02 | P0 | Change font size | Set to 16, save | Editor font increases | |
| BL-SET-03 | P1 | Change font family | Pick different font | Editor font changes | |
| BL-SET-04 | P1 | Theme switcher inside settings | Display section, click Light | Theme updates after save | |
| BL-SET-05 | P1 | Language switcher | Display section, pick lang | UI updates after save | |
| BL-SET-06 | P1 | Fold threshold | Change *Fold fields longer than* to 50 in Parser; paste a message with a 120-character OBX-5 | OBX-5 shows as a fold chip and the status bar says 1 folded; the text and a saved file keep all 120 characters | |
| BL-SET-07 | P1 | Settings persist | Close, reopen | Values retained | |
| BL-SET-08 | P2 | Cancel discards changes | Edit, click Cancel | No changes applied | |

## 24. Licensing

Cases marked **debug build only** use simple `BL-FREE/PRO/ENT-…` keys, which
are compiled only into debug builds (`pnpm tauri dev`); a release build
accepts only signed licenses. Cases marked **maintainer only** need a license
signed with the private keygen, which is not part of the public repository.
None of these cases is covered by CI.

| ID | Priority | Description | Steps | Expected Result | Status |
|----|----------|-------------|-------|-----------------|--------|
| BL-LIC-01 | P0 | Trial starts on first launch | Fresh install | 14 days trial active | |
| BL-LIC-02 | P0 | Trial banner shows days | Check top of window | Yellow banner with days remaining | |
| BL-LIC-03 | P1 | Banner urgent ≤3 days | Simulate ≤3 days remaining | Red, non-dismissible banner | |
| BL-LIC-04 | P0 | Open activation dialog | Click *Activate* on the trial banner | Dialog opens | |
| BL-LIC-05 | P0 | Activate Free license (**debug build only**) | Enter `BL-FREE-ABCD1234EFGH` | Free activated | |
| BL-LIC-06 | P0 | Activate Pro license (**debug build only**) | Enter `BL-PRO-12345678ABCD` | Pro activated | |
| BL-LIC-07 | P0 | Activate Enterprise (**debug build only**) | `BL-ENT-ENTERPRISEKEY` | Enterprise activated | |
| BL-LIC-08 | P1 | Invalid key rejected | Enter "INVALID" | Error shown | |
| BL-LIC-09 | P1 | Short key rejected (**debug build only**) | `BL-PRO-ab` | Error (too short) | |
| BL-LIC-10 | P1 | Hardware ID shown | Open activation | BL-XXXXXXXXXXXXXXXX visible | |
| BL-LIC-11 | P1 | Feature list correct | After Pro activation | Shows fhir, mllp, http, anonymize, export | |
| BL-LIC-12 | P1 | Deactivate works | Click Deactivate | Returns to trial | |
| BL-LIC-13 | P0 | License persists | Activate, close, reopen | Still active | |
| BL-LIC-14 | P1 | Signed Ed25519 key (**maintainer only**) | Activate a key signed with the maintainers' keygen | Key activates, signature verified | |
| BL-LIC-15 | P1 | Buy links open the pricing page | Help → Buy a License…; activation dialog → *See prices & buy* on Pro and on Enterprise; trial banner → *Compare plans*; trigger a Pro-only feature on Community → *See prices* | Each opens the browser at `…/BridgeLab/?utm_source=app&utm_medium=…#pricing` (medium: `menu`, `activation`, `trial_banner` or `upgrade_prompt`), scrolled to the pricing cards; *Close* on the prompt opens nothing | |

## 25. bridgelab-cli

| ID | Priority | Description | Steps | Expected Result | Status |
|----|----------|-------------|-------|-----------------|--------|
| BL-CLI-01 | P0 | Validate valid file | `bridgelab-cli validate good.hl7` | OK, exit 0 | |
| BL-CLI-02 | P0 | Validate invalid file | Invalid file, strict mode | Errors listed, exit 1 | |
| BL-CLI-03 | P0 | JSON output | `--format json` | Valid JSON on stdout | |
| BL-CLI-04 | P0 | JUnit XML output | `--format junit`, then `--format junit --output junit.xml` | Valid XML on stdout; the same XML in `junit.xml` (UTF-8 even in PowerShell 5.1) | |
| BL-CLI-05 | P1 | Glob pattern | `"*.hl7"` | All files processed | |
| BL-CLI-06 | P1 | Info command | `info file.hl7` | Metadata table shown | |
| BL-CLI-07 | P1 | Info --json | `info file.hl7 --json` | Structured JSON | |
| BL-CLI-08 | P1 | Anonymize to stdout | `anonymize file.hl7` | Anonymized HL7 printed | |
| BL-CLI-09 | P1 | Anonymize to file | `anonymize file.hl7 -o out.hl7` | File written | |
| BL-CLI-10 | P1 | to-json converts | `to-json file.hl7` | Structured JSON on stdout | |
| BL-CLI-11 | P1 | Batch directory | `batch ./messages` | Summary printed | |
| BL-CLI-12 | P1 | Batch --json | `batch ./dir --json` | JSON summary | |
| BL-CLI-13 | P2 | Help text | `bridgelab-cli --help`; `bridgelab-cli validate --help` | All commands listed; both end with ready-to-use examples | |
| BL-CLI-14 | P0 | FHIR file validated | `bridgelab-cli validate tests/fixtures/fhir/bundle_patient.json` | Report kind FHIR; entries validated; exit 0 | |
| BL-CLI-15 | P0 | Same findings as the app | Validate the same HL7 and FHIR files in the app (F6) and in the CLI | Identical findings and counts | |
| BL-CLI-16 | P1 | Packages directory override | `validate x.json --fhir-packages <dir with a distilled IG>` | The IG's profiles are applied; built-in R4 core still present | |
| BL-CLI-17 | P1 | Free, no licence read | Machine with a Pro licence activated, and one without; run `validate`, `batch`, `anonymize`, `fhirpath` | Same results on both; the Community plugin cap applies on both; no licence file is read | |
| BL-CLI-18 | P1 | Release asset | Download `bridgelab-cli-<target>` from a release | Runs; `--version` prints the CLI version and build code (`bridgelab-cli 2.2.0 (build YYYYMMDD.<hash>)`) | |
| BL-CLI-19 | P1 | Standard input | `cat x.hl7 \| bridgelab-cli validate -`, same for `info -`, `to-json -`, `anonymize -` | Same output as with the file name; the report names the input `-` | |
| BL-CLI-20 | P1 | `fhirpath` | `fhirpath 'Bundle.entry.count()' bundle.json`; `--json`; a broken expression | One value per line; the JSON result with count and trace; the broken expression prints the parser error and exits 1 | |
| BL-CLI-21 | P1 | `xsd` Community set | `xsd "ADT^A01"`; `xsd SIU_S12`; `xsd FOO_X01` (in Windows `cmd.exe` too: an unquoted `^` is dropped there) | ADT_A01 is a well-formed XSD; SIU_S12 exits 1 naming the Community set and Pro; the unknown code exits 2 | |
| BL-CLI-22 | P0 | `send` over MLLP | Against a listener answering AA, then AE; then a closed port | AA: ACK printed, exit 0. AE: ACK printed, exit 1. Closed port: "Connection failed", exit 1. A file with LF line endings arrives with CR segment separators | |
| BL-CLI-23 | P0 | `test` runs packs | Export a pack from the app; `test pack.bltests.json`, then `--format junit`; edit one expectation so it fails | Every case listed ✓/✗ with the reason; valid JUnit with one suite per pack; exit 1 when a case fails | |
| BL-CLI-24 | P0 | Legacy charset files | `tests/fixtures/hl7/adt_a01_latin1.hl7` (ISO-8859-1, MSH-18 `8859/1`): `validate`, `to-json`, `anonymize -o out.hl7`, `send` to a listener; `send --encoding FOO` | Valid; PID-5 reads `Müller^Jörg`; out.hl7 is ISO-8859-1 with PV1-3 `Lettò 2` intact; the listener receives Latin-1 bytes and the ACK is AA; the unknown encoding exits 2 | |
| BL-CLI-25 | P0 | Nothing silently skipped | `validate good.hl7 missing.hl7`; `test pack.bltests.json missing.bltests.json`; `batch` on a folder with `BAD.HL7`, with `--extension .hl7`, and on an empty folder | The missing path is reported (NOT FOUND / pack error) and exit 1; BAD.HL7 is found; the empty folder exits 1 | |
| BL-CLI-26 | P1 | Not checked is not a pass | `validate x.json --fhir-packages /nonexistent --format junit` | Warning on stderr and a FHIR-PACKAGES warning in the result; the JUnit test case is `skipped` with the reason | |
| BL-CLI-27 | P1 | Multi-message send | A file with two messages, to a listener answering AA; then an ACK whose MSA-2 names another message | Two frames, each acknowledged, exit 0; the mismatched ACK, and an AA with an empty MSA-2, exit 1 | |
| BL-CLI-29 | P0 | Multi-byte names never crash | An ADT^A01 with PID-5 `李小龍^Jan`, PID-7 `19900515` and PID-11 city `Västerås`; run `anonymize`, then set PID-7 to `1990051年` and run `validate --format junit`; repeat with Lindström | `anonymize` exits 0 with the name and city masked; `validate` exits 1 with a PID-7 type error and a complete JUnit report; never exit 101 | |
| BL-CLI-30 | P0 | East Asian charsets | The same message with MSH-18 `BIG-5`, encoded in Big5 (陳四明 in PID-5), then GB 18030 and EUC-KR (`GB 18030-2000`, `KS X 1001`); `to-json`, `anonymize -o anon.hl7`; then MSH-18 `CNS 11643-1992` | PID-5 reads 陳四明^Jan and PID-7 is the birth date; anon.hl7 is in Big5 with the birth date masked; the CNS file is refused with the reason, exit 1 | |
| BL-CLI-31 | P0 | Send refuses what the charset cannot hold; UTF-16 input | `send utf.hl7 --encoding ASCII` with Müller/€ in PID-5, to a listener; then a UTF-16LE file with a BOM, no `--encoding` | The first exits 1 naming the characters and the listener receives nothing; the UTF-16 file arrives as UTF-8 (no BOM) and its AA exits 0 | |
| BL-CLI-32 | P1 | Anonymize on a terminal | `anonymize tests/fixtures/hl7/adt_a01_latin1.hl7` in cmd.exe and in a Linux terminal, then with `-o out.hl7` | The terminal shows "Lettò" correctly, one segment per line, exit 0; out.hl7 is Latin-1 | |
| BL-CLI-33 | P1 | Container image | `docker run --rm -v "$PWD:/work" ghcr.io/techemv-srl/bridgelab-cli:<version> validate "messages/*.hl7"`; then `anonymize message.hl7 -o safe.hl7` with `--user "$(id -u):$(id -g)"` | Same output and exit code as the binary; the written file belongs to your user | |
| BL-CLI-28 | P1 | Patterns ignore case; read-only output refused | `g/a.hl7`, `g/B.HL7`, `g/c.Hl7`: `validate "g/*.hl7" --no-plugins`; `chmod 444 golden.json` then `to-json in.hl7 --output golden.json` | All three files are validated; the `to-json` exits 1 naming the file as read-only and golden.json is unchanged | |
| BL-CLI-34 | P1 | Report inside the inputs | `validate "*.json" --format json --output report.json` twice; `batch ./fhir --extension json --output ./fhir/report.json` twice | The second run gives the same exit code and report: the report is not read as an input | |
| BL-CLI-35 | P2 | Hidden files and odd inputs | `validate "**/*.hl7"` over a folder holding `._a.hl7` and `.cache/b.hl7`; `validate ".cache/**/*.hl7"`; `validate <(cat x.hl7)` | Hidden files are skipped; the explicit `.cache` pattern reads `.cache/b.hl7` but not hidden names below it; process substitution is read | |
| BL-CLI-36 | P2 | send refusals | `send` a plain-text file; `send --json` a file whose second message declares `ISO IR87`; `xsd ADT^A04^ADT_A01`; `to-json patient.json` | Plain text exits 1 before connecting; the JSON report has `delivered: false` and a `refused` object naming message 2; xsd writes ADT_A01; to-json says the input is a FHIR resource | |
| BL-CLI-37 | P2 | FHIR packages folder | `validate p.json --fhir-packages dir` with `dir` holding `A.JSON`, `notes.txt`, `pkg.tgz` | `A.JSON` is read; the other two are named as ignored, with a hint for the .tgz | |
| BL-CLI-38 | P0 | `convert` an ADT and an ORU | `convert tests/fixtures/hl7/adt_a01_small.hl7 --timezone +01:00`; `convert src-tauri/resources/samples/oru_r01_cbc_v2.5.1.hl7 -o oru.fhir.json`; `cat tests/fixtures/hl7/adt_a01_latin1.hl7 \| convert - --compact`; `convert --help` | A `message` Bundle on standard output, MessageHeader first; the ORU's Bundle in the file with Patient, DiagnosticReport and Observations; the Latin-1 names intact; one line per message on stderr (`Converted ADT^A01 (ADT_A01): N resources, N fields not converted, 0 errors`), exit 0; the help ends with examples and cites the HL7 v2-to-FHIR guide (1.0.0), its licences and TECHEMV SRL's changes | |
| BL-CLI-39 | P0 | `convert` several messages | A file with FHS, two messages and FTS: `convert f.hl7`; `--ndjson`; `--ndjson -o all.ndjson`; `--output-dir out`; `-o one.json`; then `node scripts/make-message-log.mjs --mode iguana --count 12 --seed 7 --out i.log` and `convert i.log --ndjson` | Without `--ndjson`/`--output-dir`: exit 2, nothing written. NDJSON: two lines, one Bundle each. `out/f-1.fhir.json` and `out/f-2.fhir.json`, numbered as the app's message list numbers them; no envelope segment in either. The Iguana log (first line `[2026/03/02 …]`): exit 0, 12 Bundles, not refused as a FHIR resource | |
| BL-CLI-40 | P0 | `convert` refusals and exit codes | `convert src-tauri/resources/samples/dft_p03_v2.5.hl7`; a FHIR JSON file; a missing path; a file whose second message has an unreadable MSH, then one whose second header is a bare `MSH` line; `-o a.json -d dir`; `--option colour=red`; `--list`; `convert m.hl7 -d out` once, then `-d out --report out/m.fhir.json`, `--report ./out/../out/m.fhir.json`, `--report` with the absolute path, and (Linux, macOS) `ln -s out link` and `-d link --report out/m.fhir.json`; `convert m.hl7 "out/*" -d out` | DFT: exit 1, "no map for DFT^P03"; FHIR: exit 1, "a FHIR resource, not an HL7 v2 message"; missing: exit 1; the unreadable message fails alone, the others are converted, exit 1; usage errors exit 2; the report on the Bundle's file, however spelled: exit 2, "--report and the Bundle of m.hl7 … name the same file", and `out/m.fhir.json` still holds the Bundle; the earlier Bundle matched as an input: exit 2, "would be written over the input", nothing written; `--list` names ADT_A01 … ORU_R01 with their events, the A03 fallback and the mappings' notice | |
| BL-CLI-41 | P0 | `convert --report` keeps values out | A message with a Z segment holding a name and PID-7 `19800230`: `convert m.hl7 -o m.json --report r.json`, then with `--report-values`; then `--fail-on-unmapped` | Without values: `r.json` lists ZPI-2 and PID-7 by position, name and reason, and neither the name nor the date appears anywhere in it. With values: both appear. `--fail-on-unmapped` exits 1 | |
| BL-CLI-42 | P1 | `convert` options and validation | `--timezone +05:30` on a message without offsets, then without `--timezone`; `--random-ids` twice; `--bundle-type transaction`; `--option service-request=on` on an ORU; `--option provenance=off`; a plugin pack with a FHIR rule failing on Patient, then `--no-plugins`, `--no-strict`, `--no-validate` | Times written with `+05:30`; without it, a note on stderr that the local time zone was used; ids differ between random runs and are equal otherwise; every entry has a `POST` request; a ServiceRequest with the ordering provider; no Provenance; the rule's error exits 1, and 0 with `--no-plugins`, `--no-strict` or `--no-validate` (the summary then says "not validated") | |
| BL-CLI-43 | P1 | `convert` on a terminal | A file named with an escape sequence, whose MSH-9 holds one: `convert` it in a terminal | The summary shows `\x1B…` escapes; the screen is not cleared or retitled | |
| BL-CLI-44 | P1 | `licenses` from the bare binary | Copy `bridgelab-cli-<target>` from a release into an empty folder; run `licenses`, then `convert --list` | `licenses` prints `LICENSE`, `THIRD-PARTY-NOTICES.md`, `LICENSES/Apache-2.0.txt`, `LICENSES/CC-BY-4.0.txt`, `LICENSES/CDLA-Permissive-2.0.txt` and `LICENSES/monaco-editor-ThirdPartyNotices.txt`, each under `==> name <==` and as the release's source has them (hl7-dictionary with Copyright (c) 2015 Fernando Serrano and its MIT text, the HL7 v2-to-FHIR guide with TECHEMV SRL's changes, FHIR R4 core, the full Apache License 2.0; Monaco Editor with its MIT text, Codicons and the Mozilla root certificates of `webpki-roots`, each marked as built into the desktop app only), exit 0; the notice `convert --list` ends with says the licence is in `LICENSES/Apache-2.0.txt` and that `bridgelab-cli licenses` prints it, and never "in this directory" | |
| BL-CLI-45 | P1 | Notices in the container image | `docker run --rm --entrypoint ls ghcr.io/techemv-srl/bridgelab-cli:<version> -R /usr/share/doc/bridgelab-cli`; `docker run --rm --entrypoint cat ghcr.io/techemv-srl/bridgelab-cli:<version> /usr/share/doc/bridgelab-cli/THIRD-PARTY-NOTICES.md`; `docker run --rm ghcr.io/techemv-srl/bridgelab-cli:<version> licenses`. Before a release, also build the image from the repository root as in `tools/bridgelab-cli/README.md` | `LICENSE`, `THIRD-PARTY-NOTICES.md` and the four texts of `LICENSES/` (`Apache-2.0.txt`, `CC-BY-4.0.txt`, `CDLA-Permissive-2.0.txt`, `monaco-editor-ThirdPartyNotices.txt`); the notices are the release's file; `licenses` prints the same texts. The local build succeeds: `Dockerfile.dockerignore` lets `THIRD-PARTY-NOTICES.md` and `LICENSES/` into the context, and the build stage needs them | |
| BL-CLI-46 | P1 | Logs with text before the first message | `node scripts/make-message-log.mjs --mode mirth --count 7 --seed 1 --out log.hl7`, then `validate log.hl7`, `info log.hl7`, `to-json log.hl7` and `anonymize log.hl7`; repeat with `--mode rhapsody` | Every command reads the file, as the app and `convert` do: `validate` and `info` show the first message's type, `to-json` gives 7 documents and no log text, `anonymize` starts with the first log line or prefix and masks every patient; a text with no MSH at all is still refused with what it starts with; `send log.hl7 --host 127.0.0.1 --port <a listener>` is refused with `not sent` and nothing reaches the listener. Then a file that starts with the end of a message (`PID\|1\|\|111^^^H^MR\|\|ROSSI^MARIO\|\|19800101`, `PV1\|1\|I`, then a whole message), and one whose first header is written `msh\|`: `anonymize` keeps those lines and masks their patient too (no `ROSSI`, `111` or `19800101` in the output), exit 0 | |

## 26. Updater

| ID | Priority | Description | Steps | Expected Result | Status |
|----|----------|-------------|-------|-----------------|--------|
| BL-UPD-01 | P2 | Check for updates | Help > Check for Updates | Shows "latest version" or update available | |
| BL-UPD-02 | P2 | No update dialog | If no update | Alert "You are running the latest version" | |
| BL-UPD-03 | P2 | Update available | Run an older build; Help > Check for Updates | Dialog names the newer version and opens the GitHub release page on confirm. Nothing is downloaded or installed by the app itself | |
| BL-UPD-04 | P1 | Startup check announces a newer release | Run a build older than the latest GitHub release with a fresh profile; answer *Yes, check* to the first-start question | Accent-coloured banner "BridgeLab X is available (you have Y)" with Download / Skip this version / ×; no dialog. Download opens the release page | |
| BL-UPD-05 | P1 | Once a day, skip, and off switch | Restart within 24 h; then press Skip and advance the clock a day; then untick Settings → Privacy → Check for new versions at startup | No second request within 24 h; a skipped version is not announced again (a later one is); with the box unticked no request is made at all (check with a proxy log) | |
| BL-UPD-06 | P1 | Silent offline | Start with the network down, or behind a proxy that blocks api.github.com | No banner, no error, no delay in startup | |
| BL-UPD-07 | P1 | Windows installer asks once | Fresh Windows machine: run the NSIS setup in each installer language; answer No; start the app. Re-run the setup over it | The setup asks (Yes preselected) in its own language; with No, Settings → Privacy shows the box unticked and no request goes out; re-running the setup does not ask again; `setup.exe /S` never asks | |
| BL-UPD-08 | P1 | Machine policy locks it off | Set `BRIDGELAB_DISABLE_UPDATE_CHECK=1`, start; unset it, create `policy.json` with `{"disable_update_check": true}` in the platform folder, start | No request in either case; the Settings box is unticked, disabled, and the hint names the environment variable or the file path; a malformed policy file changes nothing | |
| BL-UPD-09 | P1 | First-start question where the installer did not ask | Fresh profile from the AppImage/deb/dmg/MSI (no `installer.json`): start; wait ~10 s. Close with ×, restart. Answer *No*, restart. Fresh Windows NSIS install answered Yes/No: start | Banner asks (no request before answering); × asks again at next start; *No* stores the choice (Settings box unticked) and no request is made; *Yes, check* checks immediately. After an NSIS install that asked, no question appears | |

## 27. Tree ↔ Editor Navigation

| ID | Priority | Description | Steps | Expected Result | Status |
|----|----------|-------------|-------|-----------------|--------|
| BL-NAV-01 | P0 | Editor → Tree (segment) | Right-click on the segment name (e.g. "PID"), Show Segment in Tree; repeat with blank lines between segments | Tree opens, `seg{N}` node selected, scrolled to view; blank lines do not shift it | |
| BL-NAV-02 | P0 | Editor → Tree (field) | Right-click inside `Doe` of PID-5, Show Segment in Tree; then inside `SEND` of MSH-3 | Tree opens, segment expanded, PID-5.1 selected; then MSH-3 | |
| BL-NAV-03 | P0 | Editor → Tree (MSH-1 separator) | Right-click on the first `\|` in MSH, Show Segment in Tree | Tree selects MSH field at position 1 (Field Separator) | |
| BL-NAV-04 | P0 | Editor → Tree (MSH-2 encoding chars) | Right-click on `^~\&`, Show Segment in Tree | Tree selects MSH-2 node | |
| BL-NAV-05 | P0 | Tree → Editor (segment) | Right-click segment node in tree, Show in Editor | Monaco reveals the segment line, cursor at column 1 | |
| BL-NAV-06 | P0 | Tree → Editor (field) | Right-click field node (e.g. PID-5) in tree, Show in Editor | Monaco reveals the line, cursor at field start, field text selected | |
| BL-NAV-07 | P1 | Tree → Editor (component) | Right-click component node (e.g. PID-5.1), Show in Editor | Selection narrows to the component within the field | |
| BL-NAV-08 | P1 | Same-target re-trigger | Show in Editor, click elsewhere, Show in Editor on same node | Selection re-applies (stamp forces effect to re-run) | |
| BL-NAV-09 | P1 | Navigation localized | Switch to IT, right-click on tree node | Menu shows "Mostra nell'Editor" | |
| BL-NAV-10 | P2 | Placeholder suppresses Show in Editor | Enable Schema Fields, right-click a placeholder field | "Show in Editor" entry is hidden (no physical position) | |

## 28. Field Inspector

| ID | Priority | Description | Steps | Expected Result | Status |
|----|----------|-------------|-------|-----------------|--------|
| BL-INSP-01 | P0 | Panel visible by default | Load a message, look at tree panel bottom half | Inspector shown with "Select a node..." placeholder | |
| BL-INSP-02 | P0 | Toggle from View menu | View → Field Inspector | Inspector shows/hides | |
| BL-INSP-03 | P0 | Toggle from tree header ⓘ button | Click the ⓘ in the tree panel header | Inspector shows/hides | |
| BL-INSP-04 | P0 | Segment selection | Click a segment node (e.g. PID) | Inspector shows segment code, name, description, field count | |
| BL-INSP-05 | P0 | Field selection with schema | Click PID-5 | Inspector shows position "PID-5", name "Patient Name", data type "XPN", required Yes, max length 250, description | |
| BL-INSP-06 | P1 | Required flag highlighted | Click a required field (e.g. MSH-9) | "Required: Yes" rendered with emphasized color | |
| BL-INSP-07 | P1 | Repeating flag shown | Click PID-3 (Patient Identifier List) | "Repeating: Yes" | |
| BL-INSP-08 | P1 | Current value displayed | Select a populated field | Value box shows the text, length reported | |
| BL-INSP-09 | P1 | Truncated badge & View Full | Select a truncated base64 field | Red "truncated" badge + "View full value" button visible | |
| BL-INSP-10 | P1 | View Full opens modal | Click "View full value" on a short and on a multi-megabyte field | The full-value window opens: the whole value, or for one longer than 65,536 characters the first 65,536 and the full length; *Copy to Clipboard* copies the whole value | |
| BL-INSP-11 | P1 | Z-segment schema unknown | Click a ZDS field node | Inspector shows "Not in HL7 standard (Z-segment or custom)" | |
| BL-INSP-12 | P1 | Inspector translates | Switch to FR/IT/ES/DE | All inspector labels localized | |
| BL-INSP-13 | P2 | No selection fallback | Deselect / reload | Shows placeholder text | |
| BL-INSP-14 | P1 | Closed table: allowed values + warning | Select MSA-1 (ID, table 0008), value `AA`; then edit it to `XX` | Header "Allowed values · HL7 0008"; `AA` row highlighted; with `XX` the "not in the HL7 table" warning appears | |
| BL-INSP-15 | P1 | Open table: suggested values, never a warning | Select PID-8 (IS, table 0001), value `X` | Header "Suggested values (user-defined table) · HL7 0001"; no warning; the six standard codes listed | |
| BL-INSP-16 | P1 | Component has its own table | Expand MSH-9, select MSH-9.2 (`A01`) | Table 0003 Event type listed, `A01` highlighted; select MSH-9.1 → table 0076 | |
| BL-INSP-17 | P2 | User-defined table without standard values | Select IN1-2 (table 0072) | No table section; the rest of the metadata shown | |
| BL-INSP-18 | P1 | Any standard segment has metadata | Select RXA-5 in a VXU, then a field of a v2.1 message | Name, type and length shown (the old fixed list had no RXA); v2.1 metadata differs from v2.5 where the standard does (PID has 20 fields in v2.1) | |
| BL-INSP-19 | P2 | Lengths and long segments | Select a folded field of 50,000 characters, then a segment longer than the inspector shows | The inspector shows the full length of the field; the segment offers "View full value" | |

## 29. Schema-aware Tree

| ID | Priority | Description | Steps | Expected Result | Status |
|----|----------|-------------|-------|-----------------|--------|
| BL-SCHEMA-01 | P1 | Toggle from View menu | View → Show Schema Fields | Setting toggles on/off | |
| BL-SCHEMA-02 | P1 | Expanding segment injects placeholders | Enable the flag, expand PID in a minimal message | All PID-1..PID-20 slots shown; missing positions rendered dim/italic | |
| BL-SCHEMA-03 | P1 | Placeholders dimmed | Inspect placeholder rows | Opacity ~0.5, italic, trailing ` ·` marker | |
| BL-SCHEMA-04 | P1 | Real fields unaffected | Compare populated vs missing fields in same segment | Real fields full opacity, placeholders dim | |
| BL-SCHEMA-05 | P1 | Inspector still works on placeholders | Click a placeholder, and OBX-5 of a greyed OBX | Inspector shows schema info and "Not in this message" (no current value) | |
| BL-SCHEMA-06 | P1 | Show in Editor hidden on placeholders | Right-click a placeholder | Context menu has no "Show in Editor" entry | |
| BL-SCHEMA-07 | P1 | Toggling re-initializes tree | Expand PID, toggle flag twice | Placeholders appear/disappear consistently | |
| BL-SCHEMA-08 | P1 | Sort by field position | Expand PID with flag on | Fields ordered by numeric position (1, 2, 3, ... 20) | |
| BL-SCHEMA-09 | P2 | Flag localized in menu | Switch language, open View menu | "Show Schema Fields" translated | |
| BL-SCHEMA-10 | P2 | Unknown segment falls back | Expand a Z-segment with flag on | Only actual fields shown (no schema to merge) | |

## 30. Monaco Hover / Overflow

| ID | Priority | Description | Steps | Expected Result | Status |
|----|----------|-------------|-------|-----------------|--------|
| BL-HOVER-01 | P0 | Hover visible near top of editor | Hover on an MSH field with the cursor near the top | Tooltip renders completely (below the line), not clipped by the editor frame | |
| BL-HOVER-02 | P1 | Hover near right edge | Hover on a field near the right margin | Tooltip flows outside the editor bounds via `fixedOverflowWidgets` | |
| BL-HOVER-03 | P1 | Hover delay consistent | Hover and wait 300ms | Tooltip appears after delay, stays sticky | |
| BL-HOVER-04 | P2 | Hover content reflects schema | Hover on a known field | Shows HL7 field name / type / required metadata | |

## 31. Session Persistence (Notepad++-style)

| ID | Priority | Description | Steps | Expected Result | Status |
|----|----------|-------------|-------|-----------------|--------|
| BL-SESSION-01 | P0 | Tabs restored after relaunch | Open 2 files + 1 pasted untitled tab, close app, reopen | All 3 tabs re-appear with same content, labels, active tab | |
| BL-SESSION-02 | P0 | Unsaved edits survive close | Type changes in Untitled, close app, reopen | Typed text is back, `isModified` flag still set | |
| BL-SESSION-03 | P0 | Active tab preserved | Switch to 2nd tab, close, reopen | 2nd tab is focused on startup | |
| BL-SESSION-04 | P0 | Tree/inspector rehydrate | After restore | Auto-parse runs on each restored tab so tree populates | |
| BL-SESSION-05 | P1 | Toggle off in Settings | Uncheck "Restore open tabs on startup", save, close, reopen | The welcome screen (no tabs); the saved tabs were deleted when the box was unticked (`session_tabs` is empty) | |
| BL-SESSION-06 | P1 | Debounced autosave | Type rapidly | Only one save IPC ~800ms after the last keystroke | |
| BL-SESSION-07 | P1 | Cursor position persists | Move cursor, close, reopen | Cursor returns to same line/column | |
| BL-SESSION-08 | P1 | File path association | Open a .hl7 file, close, reopen | Tab reopens with filePath intact; Ctrl+S saves back to same file | |
| BL-SESSION-09 | P2 | Large message session | Session with 10 MB file | The tab shows a loading notice and "Loading the message…" in the status bar until it is parsed; restore completes in <3s | |
| BL-SESSION-10 | P2 | Empty session fallback | Fresh DB | The welcome screen shows, with no tab | |
| BL-SESSION-11 | P0 | macOS: Cmd+Q goes through the close prompt | macOS only. Untick *Restore open tabs on startup*, paste a message, press Cmd+Q; then BridgeLab → Quit BridgeLab; then with restore on, type a character, press Cmd+Q within 0.5 s and relaunch | Cmd+Q and the menu item both ask about the unsaved tab (Cancel keeps the app open, Discard quits); with restore on the last character is back after relaunch; with the manual open, Quit closes it too | |
| BL-SESSION-12 | P1 | macOS: shortcuts shown with ⌘ | macOS only. Settings → Shortcuts; F1 → Keyboard Shortcuts | Bindings read ⌘O, ⌘⇧S…; the editor rows read Replace ⌘⌥F, Redo ⌘⇧Z, Go to Line ⌃G, and those keys do that in the editor | |
| BL-SESSION-13 | P0 | Saving a restored large tab keeps its file | Open a 10 MB file and a small one, select the small tab, quit; relaunch, click the large tab and press Ctrl+S at once | The editor is read-only until the text is shown; the save waits for it; the file on disk keeps its size | |
| BL-SESSION-14 | P0 | Unsaved tabs survive the system ending the app | Untick *Restore open tabs on startup*, paste a message and edit an opened file; end the app without closing the window: Linux `pkill -TERM bridgelab` (or log out), macOS *Quit* from the Dock or log out, Windows sign out or restart. Relaunch; repeat and pick *Discard*; then close the window normally (Discard in its prompt) and relaunch | After the system ending, the launch asks *Restore unsaved tabs?* naming both tabs: *Restore* reopens them modified, with the last keystrokes (Linux, macOS signal) or those up to a third of a second before (Windows, macOS Dock or logout); asked once only, never again after either answer. After a normal close nothing is offered. With restore on, `pkill -TERM` 0.2 s after typing brings the session back with that last character; on Windows, type, wait half a second, sign out: the session comes back with the edit and nothing is offered twice | |

## 32. Plugin Packs (declarative)

| ID | Priority | Description | Steps | Expected Result | Status |
|----|----------|-------------|-------|-----------------|--------|
| BL-PLUG-01 | P0 | Plugins dir auto-created | Open Settings → Plugins on fresh install | `validation/`, `fhir/` and `anonymization/` subdirs exist under `<config>/BridgeLab/plugins` | |
| BL-PLUG-02 | P0 | Open plugins folder button | Click "Open plugins folder" | OS file manager reveals the plugins directory | |
| BL-PLUG-03 | P0 | Drop validation pack, reload | Copy `examples/plugins/validation/sample-validation.json` into plugins dir, click Reload | Pack appears in list with rule_count=4, kind=validation | |
| BL-PLUG-04 | P0 | Custom rule fires on F6 | Load a PID without PID-3 populated, F6 | Validation panel includes `SAMPLE-PID-001` warning | |
| BL-PLUG-05 | P0 | Regex rule with component | Load a PID with lowercase family name, F6 | `SAMPLE-PID-002` info issue appears | |
| BL-PLUG-06 | P0 | one_of rule | Load a PV1 with `Q` as patient class, F6 | `SAMPLE-PV1-001` error appears | |
| BL-PLUG-07 | P1 | max_length rule | Load a PID with SSN 20 chars long, F6 | `SAMPLE-PID-003` warning appears | |
| BL-PLUG-08 | P0 | PHI plugin extends anonymizer | Drop `examples/plugins/anonymization/sample-eu-phi.json`, reload, load a message with `ZPI\|1\|NAT123\|INT456` and an IN2 segment with IN2-8 set, run Anonymize | ZPI-2, ZPI-3 and IN2-8 (the pack's fields) are masked; built-in fields such as PID-5 are masked once, not twice | |
| BL-PLUG-09 | P1 | Toggle plugin off | Uncheck enable for `sample-validation`, F6 | Plugin rule ids no longer appear in the report | |
| BL-PLUG-10 | P1 | Toggle persists | Close app, reopen, open Settings → Plugins | Plugin remains disabled | |
| BL-PLUG-11 | P1 | Bad JSON surfaces error | Drop a malformed .json, Reload | Plugin shows with red error text, toggle disabled, registry unaffected | |
| BL-PLUG-12 | P1 | Severities mapped | All three severities in one file | Report counts (error/warning/info) increment correctly | |
| BL-PLUG-13 | P2 | Reload during session | Edit pack on disk, click Reload | Live rules update without restart | |
| BL-PLUG-14 | P2 | Plugins folder path shown | Check Settings → Plugins | Absolute path printed next to the toolbar | |
| BL-PLUG-15 | P2 | Pack slots and a broken state file | Community: add an empty pack and three packs with rules; add a fourth FHIR pack; edit `.state.json` into invalid JSON, toggle a pack; repeat with a UTF-16 `.state.json` | The empty pack takes no slot; FHIR results carry PLUGIN-CAP for the fourth; each broken state file is reported and kept as `.state.json.broken`, then `.broken.1`, and the toggle is saved | |

## 33. Packaging & Installer

| ID | Priority | Description | Steps | Expected Result | Status |
|----|----------|-------------|-------|-----------------|--------|
| BL-PKG-01 | P1 | Windows NSIS installer launches | Run `BridgeLab_<ver>_x64-setup.exe` | Language selector, welcome screen, license page shown | |
| BL-PKG-02 | P1 | NSIS license page shows MIT text | Progress through installer | LICENSE file contents rendered | |
| BL-PKG-03 | P1 | NSIS install mode: current user | Default flow | App installed under `%LOCALAPPDATA%\Programs\BridgeLab` | |
| BL-PKG-04 | P1 | NSIS language selector offers 5 langs | Language combo | English, Italian, French, Spanish, German | |
| BL-PKG-05 | P1 | macOS DMG layout | Mount `.dmg` | Window shows the app icon and the Applications shortcut side by side (no background image) | |
| BL-PKG-06 | P1 | Linux .deb and .rpm list correct deps | `dpkg -I *.deb`; `rpm -qpR *.rpm` | `Depends:` includes libwebkit2gtk-4.1-0, libgtk-3-0 and xdg-utils; the .rpm requires webkit2gtk4.1, gtk3 and xdg-utils | |
| BL-PKG-07 | P1 | Linux .deb section utils | `dpkg -I *.deb` | `Section: utils`, `Priority: optional` | |
| BL-PKG-08 | P1 | AppImage runs without GStreamer bundled | Run the AppImage on a distro without GStreamer, offline | App starts, parses and validates; the file is about 78 MB | |
| BL-PKG-09 | P2 | File association `.hl7` | Install, double-click .hl7 | Opens in BridgeLab | |
| BL-PKG-10 | P2 | About dialog version matches installer | Launch the installed build, Help → About; run `bridgelab-cli --version` from the same release | About shows the installer's version and *Build YYYYMMDD.&lt;short hash&gt;*; the CLI prints the same version and build code | |
| BL-PKG-11 | P1 | Windows uninstall with "Delete the application data" | Install, activate a license, use the app (history, test case, a plugin), then uninstall ticking *Delete the application data*; then uninstall once more without the box on a second install; then run the setup over an existing install (update) | Ticked: `%APPDATA%\BridgeLab` keeps only `license.json` and `trial.json`, everything else gone; `%APPDATA%\BridgeLab\.bl-state.json` and `%LOCALAPPDATA%\BridgeLab\.bl-state.json` still there; reinstall is licensed and the setup asks the update question again. Unticked or updating: nothing under `%APPDATA%\BridgeLab` is touched | |
| BL-PKG-12 | P1 | Windows: deleting one folder does not restart the trial | Fresh trial, use it a day (or set the clock), quit; delete `%LOCALAPPDATA%\BridgeLab`, start; then quit, delete `%APPDATA%\BridgeLab\.bl-state.json` only, start. Also upgrade a 1.8.1 install mid-trial | The trial keeps its start date each time (days left unchanged); after the upgrade the days left are the same as before | |
| BL-PKG-13 | P1 | Windows: hardware ID without reg.exe | Note Settings → License Activation → Hardware ID; enable the policy *Prevent access to registry editing tools* (silent mode blocked), `gpupdate /force`, restart the app | The Hardware ID is unchanged and an activated licence stays valid | |
| BL-PKG-14 | P1 | Linux package installs over the earlier `bridge-lab` | With the 2.0 `bridge-lab` .deb installed, `sudo apt install ./bridgelab_<ver>_amd64.deb` (Fedora: `sudo dnf install ./bridgelab-<ver>-1.x86_64.rpm`); then `dpkg -l | grep bridge` and open the applications menu | `bridge-lab` is removed and `bridgelab` installed in one step, with no conflict error; one BridgeLab entry in the menu; `/usr/lib/BridgeLab` is gone; settings, licence and saved tabs are kept | |
| BL-PKG-15 | P1 | Third-party notices installed | Install on each OS and open the installation folder: Windows `%LOCALAPPDATA%\Programs\BridgeLab`, macOS `BridgeLab.app/Contents/Resources`, Linux `/usr/lib/bridgelab` (`dpkg -c` / `rpm -qpl`; the AppImage with `--appimage-extract`); on Linux also `/usr/share/doc/bridgelab/`. Then Help → About | `THIRD-PARTY-NOTICES.md` and `LICENSES/` (`Apache-2.0.txt`, `CC-BY-4.0.txt`, `CDLA-Permissive-2.0.txt`, `monaco-editor-ThirdPartyNotices.txt`) beside `LICENSE.txt` everywhere, and in `/usr/share/doc/bridgelab/` next to `copyright` in the .deb and .rpm; the notices name Monaco Editor, Codicons and the Mozilla root certificates (`webpki-roots`) at the versions the release builds in; the file About names is the one there | |

## 34. Regression / Bug Verification

Tests for bugs fixed in previous releases, run to prevent regressions.

| ID | Priority | Description | Steps | Expected Result | Status |
|----|----------|-------------|-------|-----------------|--------|
| BL-REG-01 | P0 | Monaco no onDestroy crash | Open files, switch tabs many times | No TypeError in console | |
| BL-REG-02 | P0 | Paste works on first tab | Fresh start, paste in empty editor | Text appears and parses | |
| BL-REG-03 | P0 | A folded field expands only from its chip | With a base64 OBX-5 shown folded (`⟨Base64 · … KB⟩`), click elsewhere on the line, then click the chip; fold it again, put the caret next to the chip and press Alt+Enter | A click beside the chip only moves the caret; a click on the chip, or Alt+Enter, expands that field | |
| BL-REG-04 | P0 | The right one of two folded fields expands | A segment with two folded fields; click the second chip (or put the caret next to it and use right-click → *Expand Folded Field*) | The second field expands; the first stays folded | |
| BL-REG-05 | P0 | i18n reactive | Change language | All UI updates immediately | |
| BL-REG-06 | P0 | Settings modal visible | Open Settings | Modal appears centered, not cut off | |
| BL-REG-07 | P0 | HTTP Send button not cut | Open HTTP panel, scroll down | Send button visible above status bar | |
| BL-REG-08 | P0 | Typing does not reset cursor | Type additional characters mid-line in a parseable message | Cursor stays where typed, characters persist after the 500ms auto-parse fires | |
| BL-REG-09 | P0 | Auto-parse preserves content | Paste, wait >500ms, continue typing | `tab.content` not overwritten by parser's truncated_text | |
| BL-REG-10 | P1 | Show in Tree passes field position | Right-click inside a field (not on segment name) | Tree highlights the exact field, not just the segment | |

---

## 35. Online Activation & Telemetry (1.3.0)

For network cases, point the app at a controllable endpoint with
`BRIDGELAB_LICENSE_SERVER=http://127.0.0.1:<port>/api/v1` (a tiny local mock
server, or an unroutable port to simulate "network down") and observe
requests server-side or with a packet capture. A release build takes the
variable only with an `https://` address, or an `http://` one to this
computer (`localhost`, `127.0.0.0/8`, `::1`).

| ID | Priority | Description | Steps | Expected Result | Status |
|----|----------|-------------|-------|-----------------|--------|
| BL-OA-01 | P0 | Online activation happy path | Fresh install, paste valid `BL-PRO-…` code, Activate | License active (Pro features); `license.json` contains `activation_code` and `activated_at` | |
| BL-OA-02 | P0 | Wrong code | Paste well-formed but unknown code | Server message shown under the input; app state unchanged | |
| BL-OA-03 | P1 | Revoked code | Activate with revoked code | Server's revocation message shown verbatim | |
| BL-OA-04 | P0 | No seats left | Activate same code on a 3rd machine | Clear NO_SEATS message; after Deactivate on machine 1, machine 3 activates | |
| BL-OA-05 | P0 | Network down | Disable network, paste valid code | Error mentions checking connection / offline keys; app stays usable (trial/free) | |
| BL-OA-06 | P0 | Legacy Base64 key still works | Paste a signed offline key | Activates via the offline path, no server call | |
| BL-OA-07 | P0 | 1.2.0 license.json untouched | Start with a pre-1.3 `license.json` | Loads and validates unchanged; no new fields added on re-save | |
| BL-OA-08 | P0 | Deactivate with network down | Deactivate an online-activated license offline | Local license removed regardless; no error blocks the flow | |
| BL-OA-09 | P1 | Debug simple key unaffected | (debug build) `BL-PRO-ABCD1234EFGH` | Falls through to the simple-key path, not the online path | |
| BL-OA-10 | P1 | Weekly re-check | Online license expiring in > 14 days, last check 8 days ago; start the app with the server reachable | One activation request; license unchanged or updated; no prompt | |
| BL-OA-11 | P0 | Revoked code at re-check | Revoke the code server-side (or refund), make the last check older than 7 days, start the app | License set aside as `license.revoked.json`, notice banner shows the server message, status is Community without a restart | |
| BL-OA-12 | P0 | Server unreachable at re-check | Same as above with the network off (or server HTTP 500 / proxy page) | License and tier unchanged, no error shown | |
| BL-OA-13 | P1 | Plain http to another host refused | Release build, `BRIDGELAB_LICENSE_SERVER=http://<another machine>:<port>/api/v1` with a listener there; paste a valid `BL-PRO-…` code, Activate | Error naming `BRIDGELAB_LICENSE_SERVER` and asking for an https:// address; nothing reaches the listener; with `http://127.0.0.1:<port>/api/v1` the request arrives | |
| BL-TEL-01 | P0 | Telemetry off = zero requests | Default install, use the app, watch the endpoint | No telemetry request ever sent | |
| BL-TEL-02 | P0 | Telemetry on = one POST per 24 h | Enable in Settings → Privacy, restart twice same day | Exactly one POST; `telemetry_last_sent` updated | |
| BL-TEL-03 | P1 | Send now | Enable, press "Send now" | POST fires; inline confirmation text | |
| BL-TEL-04 | P0 | Preview matches payload | Open "Show what is sent", compare with captured POST body | Identical JSON (timestamps aside) | |
| BL-TEL-05 | P0 | No PII in payload | Inspect captured payload | No hostname, username, file names, message content; installation_id is a random UUID | |
| BL-TEL-06 | P1 | Revoked notice | Mock telemetry response with `revoked: true` | Dismissible banner appears; local license NOT deleted by telemetry; the next start re-checks the code with the license server (BL-OA-11); dismiss clears it | |
| BL-TEL-07 | P0 | Machine policy forces telemetry off | Enable telemetry. Set `BRIDGELAB_DISABLE_TELEMETRY=1`, start and wait past the 10-min loop; unset it, put `{"disable_telemetry": true}` in the platform `policy.json`, start | No telemetry request in either case, also with *Send now* unavailable; the Settings box is unticked, disabled and the hint names the variable or the file; `disable_update_check` alone leaves telemetry untouched, and vice versa | |

## Test Matrix by Platform

Run full suite on each:

| Platform | Version | Status | Last Tested | Notes |
|----------|---------|--------|-------------|-------|
| Windows 11 | - | | | |
| Windows 10 | 22H2 | | | Oldest Windows the site names |
| macOS Apple Silicon | 14+ | | | |
| macOS Intel | 13+ | | | |
| macOS 11 or 12 | Safari 16.4+ | | | Oldest macOS the DMG installs on (Tailwind 4 needs Safari 16.4) |
| Ubuntu 22.04 | - | | | |
| Debian 12 | - | | | Named on the site and in the CLI README |
| RHEL / Rocky / Alma 9 | - | | | Named on the site and in the CLI README |
| Fedora 39+ | - | | | |

## 36. FHIR Validation Rules (builder)

Rules live in `<config>/BridgeLab/plugins/fhir/*.json`; the builder owns
`user-rules.json`. Reference pack: `examples/plugins/fhir/sample-fhir-rules.json`.

| ID | Priority | Description | Steps | Expected Result | Status |
|----|----------|-------------|-------|-----------------|--------|
| BL-FRULE-01 | P0 | Editor opens | Tools → FHIR validation rules… | Dialog opens, lists existing rules and the pack path | |
| BL-FRULE-02 | P0 | Preset creates a usable rule | Click "Must have identifier", Save | Rule saved; pack file exists on disk | |
| BL-FRULE-03 | P0 | Invariant fires | Save `identifier.exists()` on Patient, open a Patient without one, F6 | Error finding with the rule's message | |
| BL-FRULE-04 | P0 | Invariant passes | Same rule, Patient **with** an identifier | No finding | |
| BL-FRULE-05 | P0 | Selector + check fires | `telecom.where(system='phone').value` + regex, open a Patient with an odd phone, F6 | Finding naming the offending value | |
| BL-FRULE-06 | P0 | Cardinality check | `name` + cardinality min 1, Patient with no name | Finding says "expected at least 1, found 0" | |
| BL-FRULE-07 | P0 | Bad FHIRPath rejected on save | Type `identifier.exists(` and Save | Save refused with a parse error; nothing written to disk | |
| BL-FRULE-08 | P0 | Test on open resource | Load a Patient, edit a rule, click Test; then a selector rule whose path nests criteria (`%resource.name.where(… .where(…).exists())`, nine levels) on a Patient with ten names | Pass/fail shown **and** the values the selector matched; the slow rule stops within seconds with an error, and the Test does not pass when not every value could be listed | |
| BL-FRULE-09 | P1 | Test says when a rule does not apply | Rule scoped to Observation, Patient open, Test | "Did not apply" — not a pass | |
| BL-FRULE-10 | P1 | Rule reaches Bundle entries | Rule scoped to Patient, open a Bundle with a non-conforming Patient, F6 | Finding path starts `entry[n].resource.` | |
| BL-FRULE-11 | P1 | Broken rule is reported | Hand-edit the pack to use `nosuchfn()`, Reload, F6 | Finding says the rule failed to evaluate (not silently skipped) | |
| BL-FRULE-12 | P1 | Severity respected | One rule per severity | Error/warning/info counts increment correctly | |
| BL-FRULE-13 | P1 | Hand-written pack loads | Copy the sample pack into `plugins/fhir/`, Reload | Appears in Settings → Plugins with kind `fhir` | |
| BL-FRULE-14 | P2 | Delete a rule | Select a rule, Delete, Save | Rule gone from the file after reload | |
| BL-FRULE-15 | P2 | Editor gated in Community | Community tier, open the editor and Save | Upgrade prompt; existing rules still run | |
| BL-FRULE-16 | P2 | Rules editor in your language | Italian UI: save a rule with the pattern `[`; save two rules with the same id | The messages are Italian; the pattern error says why the pattern is invalid | |

## 37. FHIR Profile Packages & Conformance

Packages live in `<config>/BridgeLab/fhir-packages/`. Get
`hl7.fhir.r4.core` from packages.fhir.org, or run
`./scripts/fetch-fhir-core-package.sh`.

| ID | Priority | Description | Steps | Expected Result | Status |
|----|----------|-------------|-------|-----------------|--------|
| BL-PROF-01 | P0 | Manager opens | Tools → FHIR profile packages… | Dialog opens and lists the built-in R4 core (not removable) and any installed packages | |
| BL-PROF-02 | P0 | Install core package | Install `hl7.fhir.r4.core` 4.0.1 `.tgz` | Row appears: name, version, FHIR 4.0.1, ~653 profiles | |
| BL-PROF-03 | P0 | Survives restart | Restart the app, reopen the manager | Package still listed; no re-read of the archive | |
| BL-PROF-04 | P0 | Conforming resource stays clean | Load a spec example Patient, F6 | No profile findings; report states profiles were applied | |
| BL-PROF-05 | P0 | Unknown element caught | Change `gender` to `genderr`, F6 | Error: not defined by Patient | |
| BL-PROF-06 | P0 | Wrong JSON type caught | `"active": "yes"`, F6 | Error: must be a boolean | |
| BL-PROF-07 | P0 | Cardinality and JSON shape caught | `"gender": ["male","female"]`, F6; then `"name": {"family": "A"}` | Gender: two errors, "allows 0..1 but found 2" and "Patient.gender does not repeat, so in JSON 'gender' must be a single value, not an array"; name: "Patient.name repeats, so in JSON 'name' must be an array, even with one item" | |
| BL-PROF-08 | P0 | Required element caught | Observation with no `status`/`code`, F6 | Error naming each required element | |
| BL-PROF-09 | P0 | Choice element caught | Write `value` instead of `valueQuantity` on an Observation, F6 | Error: not defined (the plain form is not legal) | |
| BL-PROF-10 | P1 | Two choice forms at once | Both `deceasedBoolean` and `deceasedDateTime`, F6 | Error: only one of its forms | |
| BL-PROF-11 | P1 | Declared profile applied | Install a package defining a profile, declare it in `meta.profile`, F6 | That profile's constraints are enforced on top of the base | |
| BL-PROF-12 | P1 | Missing profile reported | Declare a profile no installed package defines, F6 | Warning: declared but not installed | |
| BL-PROF-13 | P1 | Nested type checked | Break a field inside `name` (e.g. add `nosuchfield`), F6 | Finding path points at `Patient.name[0].nosuchfield` | |
| BL-PROF-14 | P1 | Remove a package | Click Remove on an installed IG | Row disappears; its profiles are no longer applied. The built-in core row has no Remove button | |
| BL-PROF-15 | P1 | Install gated in Community | Community tier, try to install | Upgrade prompt; already-installed packages keep validating | |
| BL-PROF-16 | P2 | Bad archive rejected | Install a `.tgz` that is not a FHIR package | Clear error; existing packages unaffected | |
| BL-PROF-17 | P2 | Whole-package regression | `BL_FHIR_PACKAGE=… BL_FHIR_EXAMPLES=… cargo test --test fhir_profiles` | Findings rate under the recorded threshold | |
| BL-PROF-18 | P0 | Built-in core listed and applied | Fresh install, Tools → FHIR profile packages… | `hl7.fhir.r4.core 4.0.1` listed as built-in, 653 profiles; F6 on a Patient with `genderr` reports the unknown element with no package installed | |
| BL-PROF-19 | P1 | Installed copy supersedes the built-in | Install `hl7.fhir.r4.core` 4.0.1 by hand | Two rows (built-in + installed), profile count unchanged; remove the installed copy and the built-in keeps validating | |
| BL-PROF-20 | P1 | Package install limits | Tools → FHIR profile packages… → install a named pipe given a package name (Linux/macOS: `mkfifo pipe.tgz`), and a `.tgz` larger than 256 MB (the dialog lists only `.tgz`/`.gz` files, so these are the inputs it can return) | Each is refused at once with the reason; the app stays responsive and the installed packages are unchanged | |
| BL-PROF-21 | P2 | Reload and remove a deleted package | Copy a package into the packages folder by hand, click Reload; delete another package folder by hand, then Remove it in the dialog | Reload lists the new package; Remove succeeds and the package leaves the list | |
| BL-PROF-22 | P1 | Limits on what is kept from a package | Install a `.tgz` of under 1 MB whose StructureDefinitions have URLs of tens of MB (15 definitions with 64 MB URLs compress to about 1 MB); install one with definitions of a few thousand elements whose short descriptions together pass 32 MB. Then copy into the packages folder five distilled `.json` files: one over 32 MB; one under 32 MB holding more than 500,000 items (an element with 8 million one-letter type codes); one holding more than 50,000 definitions without elements; one whose short description is 5 KB long; one holding 20,000 versions of one canonical URL. Click Reload and restart the app. Try it with the interface in Italian too | Each install is refused at once with the reason in the interface language (a text over 4 KB, naming where; more than 32 MB); the app's memory rises by no more than what reading one file of the package takes (not by gigabytes), and nothing is written to the packages folder. The files over 32 MB, 500,000 items and 50,000 definitions are not loaded: the dialog names each with the reason, and memory rises by no more than the largest package that loads takes (not by hundreds of MB). The file with the long short description loads, with the description cut to 4 KB; the one with 20,000 versions loads in under a second. The other packages load, and the start is no slower than without the copied files. Real packages (R4, R4B and R5 core, US Core, IPS, the extensions packs) install as before | |

## 38. HL7 Version Catalogue

| ID | Priority | Description | Steps | Expected Result | Status |
|----|----------|-------------|-------|-----------------|--------|
| BL-VER-01 | P0 | Ten versions offered | Tools → Export message schema as XSD… | Dropdown lists 2.1, 2.2, 2.3, 2.3.1, 2.4, 2.5, 2.5.1, 2.6, 2.7, 2.7.1 | |
| BL-VER-02 | P0 | v2.7.1 labelled as an alias | Look at the dropdown entry | Shown as `HL7 v2.7.1 (= v2.7)` | |
| BL-VER-03 | P0 | Export works for a new version | Pick v2.5.1, choose a message, preview | XSD generated without error | |
| BL-VER-04 | P1 | Oldest versions are small but real | Pick v2.1 | Message list is short (~39) and exports cleanly | |
| BL-VER-05 | P1 | Tree follows MSH-12 | Open messages declaring 2.3 and 2.6 with schema-aware tree on | Placeholder rows differ per version | |
| BL-VER-06 | P2 | Counts agree across the UI | Welcome card, manual, landing FAQ, README | All say ten versions / 2,320 **selectable** message structures; the README also gives 1,965 distinct definitions | |

## 39. Release Checklist

Run before every tag; none of these is a feature test, all three have bitten a release.

| ID | Priority | Description | Steps | Expected Result | Status |
|----|----------|-------------|-------|-----------------|--------|
| BL-REL-01 | P0 | Local checks equal CI | In `src-tauri/`: `cargo check --all-targets`, `cargo test --all`; root: `pnpm check`, `pnpm build` | All clean — the integration tests under `src-tauri/tests/` compile too (a lib-only run let 1.7.0 ship with a red test job on the mirror) | |
| BL-REL-02 | P0 | Comparison table verified | Open every vendor site linked in the footnote of the landing's *Why a new HL7 editor* table; re-check FHIR, platforms, XSD export, list price, latest release per row | Every cell matches the vendor's site today; "Not advertised" / "Quote on request" where the site is silent; footnote date updated; no judgement words ("slow", "struggles", "minimal") anywhere in the table — Directive 2006/114/EC | |
| BL-REL-03 | P1 | Dependency advisories | `cargo audit` in `src-tauri/`, `tools/bridgelab-cli/`, `tools/hl7-schema-importer/`, `tools/v2-fhir-importer/`; `pnpm audit` at the root, development dependencies included; the last run of the weekly *Rust advisories* workflow | No fixable advisory left; unfixable ones named in the CHANGELOG, saying whether they reach the shipped app or only development tooling, and in the `--ignore` list of `.github/workflows/cargo-audit.yml` with the reason; the workflow's last run is green | |
| BL-REL-04 | P1 | Release assets | After the release workflow on the mirror: count the assets; check the container registry | 11 assets: Windows setup `.exe` and one `en-US` MSI, two macOS `.dmg` (Apple silicon, Intel), Linux `.deb`, `.rpm` and `.AppImage`, and the CLI for Linux, Windows and both Macs; no `.app.tar.gz`; `ghcr.io/techemv-srl/bridgelab-cli` has the version tag and `latest`, and the package is public | |
| BL-REL-05 | P2 | Release note footer | Open the published release on the mirror | After the text, a horizontal rule and *BridgeLab is built by TECHEMV SRL · info@techemv.it*, the company name linked to techemvee.eu/en/; below it only the SourceForge download button for the version | |
| BL-REL-06 | P1 | Release text from the repository | Before the tag: `docs/releases/<version>-release-body.md` on `main`. After the release workflow: open the draft or the published release on the mirror | The release text is that file, word for word; the *Release text* step of the workflow names the file and shows no warning. A text fixed by hand on the published release is copied back into the file, so the two stay the same | |

## 40. Interpretation Panel

| ID | Priority | Description | Steps | Expected Result | Status |
|----|----------|-------------|-------|-----------------|--------|
| BL-INTERP-01 | P0 | Reads a message in sentences | Open an ADT^A01, View → Interpretation | One block per segment; PID reads like "Patient DOE, JOHN Q, Male, born 1980-01-01, identifiers …"; codes carry their meaning | |
| BL-INTERP-02 | P1 | Values select their field | Click the patient's name and an OBX value | The field is selected in the editor and in the tree | |
| BL-INTERP-03 | P1 | Unknown and Z-segments | Add a `ZPI\|1\|abc` segment | It is read field by field with the field names of the message's version (or as numbered fields) | |
| BL-INTERP-04 | P2 | Long messages | Open an ORU with 500 OBX | The first 200 segments show, with a button for the next 200; the window stays responsive | |
| BL-INTERP-05 | P1 | Follows the language and the edits | Switch the interface to Italian; change PID-8 in the editor | The sentences are in Italian (codes' meanings stay English); the PID block follows the edit | |

## 41. Message List

Files of many messages for these checks come from `scripts/make-message-log.mjs` (`--mode cr`, `crlf`, `mllp`, `batch`, `mirth`, `rhapsody`, `iguana`, `mixed-delimiters`; `--count` or `--size`); they are not kept in the repository.

| ID | Priority | Description | Steps | Expected Result | Status |
|----|----------|-------------|-------|-----------------|--------|
| BL-LIST-01 | P0 | A file of three messages | Open a file of three ADT messages; click the second row | The Messages panel opens on its own with 3 rows: number, line, date/time, type, control ID, sender, patient ID and patient filled in; the click selects the second MSH line in the editor (status bar `Ln` on it, *Message 2 of 3*) and its MSH segment in the tree | |
| BL-LIST-02 | P0 | Batch envelopes | Open `make-message-log.mjs --mode batch --count 250` | FHS, BHS, BTS and FTS have rows of their own, in file order, with BHS-7 date, batch ID and BTS-1 count; the panel and the status bar count 250 messages | |
| BL-LIST-03 | P0 | Engine logs | Open `--mode mirth`, `--mode rhapsody` and `--mode iguana` files | Every message has a row and a *Log line* column shows the time stamp line or prefix; text between messages has *⋯ N lines of text* rows. A log that starts with a line of text opens with no dialog, read one message at a time on message 1 (BL-LIST-18); double-clicking a row opens that message parsed in a new tab | |
| BL-LIST-04 | P0 | MLLP captures and line ends | Open `--mode mllp`, `cr`, `lf` and `crlf` files made with the same seed | The same messages and boundaries in each; glued `<FS><VT>` frames split | |
| BL-LIST-05 | P1 | Conditions | On the three-ADT file and on `make-message-log.mjs --mode cr --count 2000`: *+ Condition* `PID-8` *is* `F`; add `MSH-9` *starts with* `ORU`, `OBX-3` *contains* `718-7`, `PID-19` *is empty*; switch *All conditions* / *Any condition*; type `f` with *Aa* off and on; type `PID` as a field and leave it; choose *is one of* and type `,`; choose *before* and type `March`; *Copy filter*; *Clear conditions* | Each condition filters once it has a field and a value (a half-typed one is not sent); the summary says *N of M messages*; *Any condition* keeps the messages meeting one of them; with *Aa* on `f` finds no message whose PID-8 is `F`; leaving `PID` says it is not a field, `,` asks for values separated by commas, `March` says it compares as text; under the conditions the filter reads `PID-8 = F and MSH-9 ^= ORU …` (`or` with Any, `[Aa]` after the field with Aa on) and *Copy filter* puts that text on the clipboard; *Clear conditions* brings every row back | |
| BL-LIST-06 | P1 | What the comparisons mean | A file whose messages have MSH-9 `ORU^R01^ORU_R01` and `ORU^R01`, some without PID, MSH-7 on 1, 2 and 3 March and OBX-5 values 9, 20 and 100: `MSH-9` *is* `ORU^R01`, then *starts with* `ORU^R01`; `PID-8` *is not* `F`; `MSH-7` *up to* `20260302` and *up to* `2026-03-02`; `OBX-5` *before* `20`; on `--mode mixed-delimiters`, `MSH-9` *starts with* `ADT^A01` | *is* finds only the messages whose whole MSH-9 is `ORU^R01` (as the manual says), *starts with* both; *is not* keeps the messages without PID; both date forms take in all of 2 March and nothing of the 3rd; `OBX-5 < 20` takes in 9, not 100; the mixed-delimiter file's messages are found whatever their separators | |
| BL-LIST-07 | P1 | Columns | *Columns* → add `OBR-4.2`, then `PID-3`; show *Receiver*; move a column left; drag a header's edge; restart the app and open another file; try `PID` and `OBR-4.2` again; *Default columns* | The new columns are headed with the path and the catalogue's name (`OBR-4.2 Universal Service Identifier › Text`); a field with more values in the message shows *+N*, its tooltip says how many; after the restart and in the other file the same columns, order and widths; `PID` is refused as no field and `OBR-4.2` as already shown; *Default columns* brings back the default set and widths | |
| BL-LIST-08 | P1 | Sorting | Click *Date/time*, then again; click *#*; add an `OBX-5` column on a file of numeric results and sort by it; on a batch file (`--mode batch`) sort by *Type*; select a message first | Ascending, then descending; rows with equal values keep the file order and empty ones come last; *#* goes back to the order of the file with envelopes and text rows in place; OBX-5 sorts 9.5, 20, 100 (as numbers), text values after; while sorted the footer says envelope and text rows are hidden; the selected message stays selected and in view | |
| BL-LIST-09 | P1 | Keyboard | In the panel: ↑/↓, Home/End, PgDn, Enter, Alt+Enter, Ctrl+F, Esc (twice) | The active row moves and the editor follows after a pause without taking the keyboard; Enter goes to the message and focuses the editor; Alt+Enter opens it in a new tab; Ctrl+F goes to *Search messages*; Esc empties the box, then returns to the editor | |
| BL-LIST-10 | P1 | Open in a new tab, copy | On a Latin-1 file without MSH-18: right-click a row → *Open in a new tab*, then Save As; right-click another → *Copy message* and paste in a new tab | The tab is named `file.hl7 · #N TYPE^EVENT`, is parsed, and Save As writes Windows-1252 bytes (not UTF-8); the copied text is the message from MSH to its last segment, without log text | |
| BL-LIST-11 | P1 | Save the messages shown | On `make-message-log.mjs --mode batch --count 250`, `--mode mirth --count 200` and `--mode mllp --count 100`: *Export* → *Save the messages shown to a new file* with no search or condition; then with `MSH-9` *starts with* `ORU` and sorted by *Date/time* descending; choose *Open it*. Repeat on a Latin-1 file without MSH-18 (as BL-LIST-10), on a file whose second header is `MSH\|^~`, and right after typing in a message (auto-parse off, the rows dimmed). Pick the tab's own file, then a symbolic link to it and a hard link to it (`ln -s`, `ln`; on Windows `mklink`, `mklink /H`), and, for a tab opened through such a link, the file it leads to; filter until no row is left; try the row's right-click menu | The note counts the messages written. The file holds the messages shown, in the order shown, each from its MSH to its last segment, ended by the line ending the messages use (CR for these files); no FHS, BHS, BTS or FTS, no log lines or prefixes, no MLLP bytes. Opened, it is a file tab of its own (path, charset) whose list shows the same messages and no other rows; with no filter, the batch and MLLP files come out as their messages alone. The Latin-1 file's new file is in Windows-1252 (`file -i`, and Save As there keeps it); the message with the unreadable header is written as it is, in its place; after typing, the list is refreshed first and the file has the keys just typed. The tab's own file is refused with a note under each of its names, and is unchanged on disk; with no row shown *Export* is greyed out; the row menu offers the same two items | |
| BL-LIST-12 | P1 | Export the list as CSV | On the three-ADT file: add an `OBR-4.2` column, move *Type* left, hide *Sender*, type a search and add two conditions (*Any condition*), sort by *Control ID*; *Export* → *Export the list as CSV*; open the file in LibreOffice Calc and in Excel. Repeat on `--mode batch --count 250` in the order of the file with no filter; on a message whose `PID-5` is `=1+1` and whose OBX-5 holds 300 characters; with the app in Italian. Export to a symbolic link named `list.csv` that leads to the tab's own file | The file starts with a UTF-8 byte-order mark; the header names the columns shown in the panel's order and language (`OBR-4.2 Universal Service Identifier › Text` for the field); the rows are those shown, in their order, with whole values (the 300 characters, not the 120 of the panel) and accented letters right; `=1+1` shows as text, not a formula. On the batch file the FHS, BHS, BTS and FTS lines are rows in their place, as written, with their line number. After an empty row come `Search` and `Filter` rows, the filter as the panel writes it (`… or …`); in Italian `Ricerca`, `Filtro` and the Italian column names. The link to the tab's own file is refused with a note, and the file is unchanged on disk. With no row shown *Export* is greyed out | |
| BL-LIST-13 | P1 | Edits and refresh | Edit a message in the editor with auto-parse on; then turn auto-parse off (Settings → Parser), edit again, press *Refresh*; repeat with F6 | While the text is not parsed again the panel says the text changed and its rows are dimmed and inert; with auto-parse on the list follows within the delay; with it off, *Refresh* and F6 bring it up to date; the search and the selected message stay | |
| BL-LIST-14 | P1 | Flags | A file whose second header is `MSH\|^~` and whose third message declares `UNICODE UTF-8` while the file is Latin-1; then one whose second header is a bare `MSH` line followed by another patient's PID | Both rows show ⚠ (and the bare `MSH` row too, with its own patient's segments); the tooltip says why (header cannot be read, with the reason; MSH-18 names another charset); their messages are not merged into the one before | |
| BL-LIST-15 | P2 | When the panel opens | Turn off *Show the message list when opening a file of several messages* and open a log; turn it on; paste three messages; restart with session restore on | With the setting off no panel opens; pasting and restoring never open it; the status bar shows *3 messages* (or *Message i of N* with the caret in a message) and a click on it, View → Messages or Ctrl+Shift+M toggle the panel. On a tab of one message View → Messages says the list is for texts of several messages | |
| BL-LIST-17 | P1 | Search messages | Type a patient name, then a log time stamp, in *Search messages* | Only the messages that hold the text remain (case ignored, log line included), counted *N of M messages*; envelopes and text rows are hidden and the footer says so | |
| BL-LIST-18 | P0 | One message at a time | Open a `--mode mirth` log; move the caret into message 5 (keys, a click); click the 9th row; put the caret on a log line between two messages; use Show in Tree (Alt+T) on a field of the current message's MSH (after its prefix) and on a later segment; click nodes in the tree, a cell in the Segment Grid and a value in the Interpretation; press F6 and click an issue | After a short pause the tree, Field Inspector, Segment Grid and Interpretation show the message the caret is in (or the row's), with its segment count in the tree header and the status bar (*Message 5 of N*, type and version of that message); a bar in the editor's margin marks its lines and its number stands out in the list; on the log line the current message stays. Every jump between tree, grid, interpretation, validation and editor lands on the right line and field, past the log prefix. F6 validates the current message only (no STRUCT-004); the report follows another current message | |
| BL-LIST-19 | P1 | Long lists | Open `--mode cr --count 10000` (about 13 MB) and scroll; press End | Fewer than 300 rows in the DOM; End reaches the last message; the window stays responsive while scrolling and searching. Note the time to the first rows | |
| BL-LIST-20 | P1 | Next and previous message | In a pasted file of three messages (read whole) and in a log (one at a time): View → Next Message / Previous Message and Ctrl+Alt+PgDn / Ctrl+Alt+PgUp (⌘⌥ on macOS), from inside a message and from a log line between two; past the last and the first; on a tab of one message; then edit the text and press Ctrl+Alt+PgDn at once | Each goes to the MSH of the message after or before (the current one's, from a line between messages read one at a time), selected in the editor and the tree; past either end nothing moves; on a tab of one message a note says the list is for several messages; after an edit the text is parsed first and the step uses the new boundaries. The keys do nothing else in the editor | |
| BL-LIST-21 | P1 | Tools on the current message | In a log read one message at a time, with the caret in message 3: Copy Truncated Message, Copy Full Message (Tools and the editor's menu), Export JSON and CSV, Anonymize, then the Communication panel (MLLP, HTTP, SOAP); edit message 3 and send at once; move the caret into message 4 and at once Copy Full Message, Send, F6; edit, then press Ctrl+Alt+PgDn at once | The copies, the exports and the anonymized tab hold message 3 only; the save dialogs and the Anonymize dialog say *Message 3 of N*; the Communication panel will send `log · #3 TYPE^EVENT` and sends message 3 as just edited, never its earlier version. Right after the caret moves, each action takes message 4, never message 3; when the caret's message cannot be had the action does not run and a note says so. After the edit the step still moves. Save, Save As, Find/Replace and Compare work on the whole file | |
| BL-LIST-22 | P1 | A current message that cannot be read | A log whose second message's header is `MSH\|^~`; step to it | The list flags it (⚠ with the reason); with it current the tree is empty and the status bar says *Not parsed*, *Message 2 of N*; F6 reports the reason and a hint; the tools refuse with the reason; the next step goes on to message 3 | |
| BL-LIST-23 | P1 | Filter by this value | Right-click the *Patient ID* cell of a message and choose *Filter by this value*; then a *Type* cell, a *Sender* cell, a cell of an added `PID-8` column; right-click the *#*, *Line* and ⚠ cells; edit the text and at once use the item on a row | The filter gains `PID-3.1 = <id>` (every message of that patient), `MSH-9 ^= ADT^A01`, `MSH-3.1 = <application>`, `PID-8 = <value>`, each once; the *#*, *Line*, *Segments*, ⚠ and log line cells have no such item; while the rows are dimmed after the edit nothing is added | |
| BL-LIST-24 | P1 | Filters per tab, edits and loading | Two tabs with lists, each with its own search, conditions and order; switch between them; type a condition's value and edit the text at once (auto-parse on); on a 50,000-message file change a condition while the first rows are loading | Each tab keeps its search, conditions and order, and never shows the other tab's rows; the list made by the edit is filtered with what was typed; an earlier filter's rows never replace a newer one's | |

## 42. HL7 v2 to FHIR R4 Conversion (Pro)

Messages for these checks: the samples (*File → Sample messages*: the ADT^A01 and the ORU^R01 complete blood count) and the files of `src-tauri/tests/fixtures/v2fhir/`. A Pro licence or a valid trial unless the case says Community.

| ID | Priority | Description | Steps | Expected Result | Status |
|----|----------|-------------|-------|-----------------|--------|
| BL-CONV-01 | P0 | Convert an ADT | Open the ADT^A01 sample; Tools → Convert to FHIR R4… | A new tab *ADT^A01 → FHIR* holds a pretty-printed `message` Bundle, MessageHeader first, parsed as FHIR (tree, status bar *FHIR JSON*); the Validation panel shows 0 errors; the Conversion panel is in front: *ADT_A01 · IG v2-to-FHIR 1.0.0*, the resources (Patient, Encounter…), *Validation: 0 errors, N warnings*; the source tab is unchanged | |
| BL-CONV-02 | P0 | Convert an ORU | The ORU^R01 sample; Ctrl+Shift+F (⌘⇧F on macOS) | *ORU^R01 → FHIR* with Patient, DiagnosticReport and an Observation per OBX; 0 errors; the Bundle visualizer button shows them and their references, none dangling | |
| BL-CONV-03 | P0 | The report's rows lead to the message | In the ORU's Conversion panel, click a *Not converted* row (e.g. *MSH-12* or an OBX field), then a note with a place | The source tab comes to the front and the field is selected in the editor and in the tree, as a click in the tree does | |
| BL-CONV-04 | P0 | Community | With an expired trial and no licence: Tools → Convert to FHIR R4… | The upgrade dialog (*requires the Professional edition*, *See prices*); no tab opens; the menu item has no badge and is always there | |
| BL-CONV-05 | P0 | Which message | Paste three messages (ADT, ORU, ADT) ending with a line break; put the caret in the second and convert; put it on the blank line between two and convert; put it on the empty last line and convert; open a `make-message-log.mjs --mode batch --count 3` file and convert with the caret on its FHS line; open a `--mode mirth` log, move to message 5 and convert at once | The second message is converted (*converted message 2 of 3*, *ORU^R01 → FHIR*); between two messages a note asks to put the caret in one and nothing opens; on the empty last line the third message is converted, on the FHS line the first; in the log, message 5 (the one the status bar names), never the one before, and no log text in it | |
| BL-CONV-06 | P1 | Converting right after typing | In a 3 MB log, change PID-5 of the current message and press Ctrl+Shift+F at once | The Bundle holds the new name: the keys were handed over and the text parsed before the conversion | |
| BL-CONV-07 | P1 | Unsupported and refused messages, character sets | Convert the DFT^P03 sample; a FHIR tab; an empty tab; a message whose MSH-18 is `ISO IR87`; then save the ADT sample with MSH-18 `UNICODE UTF-16` from Notepad as *Unicode* (UTF-16 with a byte-order mark), open it and convert | DFT: a dialog says there is no map for DFT^P03 and lists the supported structures with their events (ADT_A01: ADT^A01, ADT^A03, ADT^A04…; ORU_R01); FHIR and empty: the usual notes of the HL7 tools; ISO IR87: a dialog says the character set cannot be decoded; no tab in any of these. The UTF-16 file opens without a warning and converts | |
| BL-CONV-08 | P1 | ADT^A03 | Convert `src-tauri/tests/fixtures/v2fhir/sample_adt_a03_v2.5.hl7` | The panel's header says ADT^A03 was converted with the ADT_A01 map; the Bundle validates with 0 errors | |
| BL-CONV-09 | P1 | Filters, groups, technical values | In an ORU's panel: untick *Not converted*, *Warnings*, *Info* one by one; tick *Show technical values*; group *By reason* | Each kind hides and shows; Set IDs and MSH-1/MSH-2 appear only with the box ticked; by reason, the groups are named after the reason (the guide does not map it, the value is not valid…) | |
| BL-CONV-10 | P1 | A source that changed or closed | After a conversion, type a character in the source tab and come back to the converted tab; then close the source tab | The panel says the text changed and its rows are inert, with the reason in their tooltip; after closing, that the tab was closed; converting again makes the rows lead to the message again | |
| BL-CONV-11 | P1 | Settings → FHIR conversion | Set *Transaction*, a fixed offset `+05:30`, ids off, Provenance off, ServiceRequest on, DG1 *Encounter*; convert an ORU twice and an ADT with DG1; type `+25:00` as offset | Every entry has a POST request; times without an offset end `+05:30`; two conversions give different ids; no Provenance; a ServiceRequest with the ordering provider; Encounter.diagnosis; the local zone is shown with its name and offset; `+25:00` is refused with a note and the stored zone is kept; while Provenance is off, *Include the original message* is greyed out and says it needs the Provenance resources | |
| BL-CONV-12 | P1 | Copy and export the report | *Copy report*, paste in a text editor; *Export report JSON…* | The text has the map, the message type and one line per row with the values; the JSON has the notes and the values not converted with positions and values, the options and the validation counts, no Bundle | |
| BL-CONV-13 | P1 | Large results | Convert an ORU with 8,000 OBX | The conversion finishes within seconds; the panel draws its rows a page at a time and stays responsive while scrolling and filtering | |
| BL-CONV-14 | P2 | After a restart | Convert, keep the tab, restart the app with session restore on | The converted tab comes back as an ordinary FHIR tab without the Conversion panel; View → Conversion says the tab holds no converted message | |
| BL-CONV-15 | P2 | Languages and About | Switch to each language; Help → About | The menu item, the panel, the notes, the reasons and Settings are translated; About names the HL7 v2-to-FHIR guide's data with THIRD-PARTY-NOTICES.md (in the installation folder, BL-PKG-15) and says HL7® and FHIR® are registered trademarks of Health Level Seven International | |
| BL-CONV-16 | P1 | The original message | Settings: Provenance on, *Include the original message* on; convert the ADT sample; Export report JSON; then turn Provenance off and convert again | With Provenance: a DocumentReference holds the message in base64 and the Provenance points at it; the exported options say `embed_source: true`. Without Provenance: no DocumentReference, and the options say `embed_source: false`; turning Provenance back on finds *Include the original message* still ticked | |
| BL-CONV-17 | P1 | A message the whole text reads otherwise | Paste an ADT, then on the next line `2024-01-02 12:00:00 IN ` followed by the ORU sample's MSH line, and the rest of the ORU; put the caret in the ORU, convert, and click the *MSH-12* row and an OBX row; repeat with an ORU that declares `MSH#^~\&#…` instead | The ORU is converted (*converted message 2 of 2*); MSH-12 is selected in the editor on the ORU's MSH line, after the log text, and the OBX field on its line; the tree selects the ORU's MSH segment, and the OBX field as usual. With `#` as its separator, the fields the ORU declares are selected in the editor, never a neighbour, and the tree selects their segment | |

## Test Execution Log

Log of test runs; append new sessions at bottom.

### 2026-04-14 (v0.1.0 baseline)
- **Tester**: TBD
- **Platform**: TBD
- **Status**: Initial test plan created, execution pending

---

## Notes & Known Issues

Add observations during testing here:

- (none yet)

## Automated Tests

Separately from this manual plan, the following automated tests run on every commit (see `.github/workflows/feature-tests.yml`):

- **CLI feature tests** (BL-CLI-01..12, 19..27, 38..41, 44) - validate, JSON, JUnit, info, anonymize, to-json, batch, standard input, fhirpath, xsd, MLLP send (against a one-shot ACK server, `tests/tools/mllp_ack_server.py`), test packs
- **Rust core tests** - `cd src-tauri && cargo test --all` (unit + integration, 335 tests)
- **Schema lookup** (BL-INSP-05 partial) - `get_segment_info` / `get_field_info` for MSH/PID/PV1
- **Parser fixtures** (BL-PARSER-01/02/03, BL-PERF-03) - smoke over `tests/fixtures/hl7/` via CLI
- **MLLP roundtrip** (BL-MLLP-04/05/09/10) - in-process listener with auto-ACK verified both from the
  client side (ACK received) and the server side (decoded message), plus connection-refused path
- **HTTP roundtrip** (BL-HTTP-01/02/04/06) - in-process HTTP/1.1 server exercises GET and POST
  with custom headers, body echo and connection-refused error reporting
- **Frontend check** - `pnpm check` (svelte-check) runs with 0 errors threshold
- **Frontend build** - `pnpm build` succeeds
- **Frontend unit tests** - `pnpm test` (vitest: stores, MSH-12 version detection)

Before every release, `pnpm e2e` runs the **acceptance suite** against the
installed desktop application (see `e2e/README.md`). It drives the real
binary through tauri-driver and covers, automatically, a large part of what
this document describes by hand: the package itself (BL-PKG), the shell,
HL7 parsing and validation, the version catalogue (BL-VER), the FHIRPath
engine (BL-FP), the FHIR rules builder (BL-FRULE), profile validation
(BL-PROF) and the conversion from HL7 v2 to FHIR (BL-CONV-01 and 03). A case covered there does not need manual repetition; the manual
plan stays authoritative for everything the suite cannot reach — native file
dialogs, installers on Windows and macOS, MLLP and HTTP against real
endpoints, and anything requiring human judgement about appearance.

Two conformance suites run against third-party corpora that are **not
vendored**; both skip cleanly when the data is absent, so a plain
`cargo test` stays offline:

- **FHIRPath** (BL-FP-24) - `./scripts/fetch-fhirpath-suite.sh`, then
  `BL_FHIRPATH_SUITE=.fhirpath-suite cargo test --test fhirpath_suite`.
  Runs the official HL7 FHIRPath suite and fails if the pass rate drops
  below the baseline recorded in the harness.
- **FHIR profiles** (BL-PROF-17) - `./scripts/fetch-fhir-core-package.sh`,
  then `BL_FHIR_PACKAGE=… BL_FHIR_EXAMPLES=… cargo test --test fhir_profiles`.
  Validates every resource in the HL7 R4 core package; a findings rate
  above the threshold means a validator bug, since HL7's own resources
  conform to HL7's own definitions.

### Memory / performance tuning

**BridgeLab does not require manual memory configuration.** The Rust backend
indexes a message without copying its text, so what it takes grows with the
number of fields more than with the file's size: the `bridgelab` process
stays under 300 MB on a 10 MB message whose bulk is base64 (BL-PERF-09),
while 10 MB of short segments takes the parser to several hundred MB
(BL-PERF-11). The web view that draws the window takes more (about 900 MB on
Linux for a 10 MB base64 message). Monaco's virtual scrolling keeps the
editor light. _Settings → Parser → Fold fields longer than_ only changes
which fields the editor shows folded (the file keeps the full text); it does
not change how much memory a message takes.

## How to Add Tests

When adding a new feature:

1. Add tests to the appropriate section (or create new `## N. Feature` section)
2. Use next available ID in format `BL-{AREA}-{NN}`
3. Include: Priority, clear steps, expected result
4. Commit this file along with the feature

Keep this document in sync with the product.

