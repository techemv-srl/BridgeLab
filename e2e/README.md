# Release acceptance checks

Drives the **real, installed** BridgeLab binary through
[tauri-driver](https://v2.tauri.app/develop/tests/webdriver/) and checks the
package it came from. No dev server, no mocks: what is exercised here is what
a user installs.

This is the gate a release goes through. Run it on the built packages before
tagging.

## Running it

```bash
# 1. build the Linux packages
pnpm tauri build --target x86_64-unknown-linux-gnu

# 2. install the .deb (the suite tests the installed application)
sudo dpkg -i src-tauri/target/x86_64-unknown-linux-gnu/release/bundle/deb/BridgeLab_<version>_amd64.deb

# 3. run the checks
node e2e/run.mjs
```

`run.mjs` starts Xvfb and tauri-driver itself and stops them afterwards, so
the whole thing is one command. It exits non-zero if any check fails.

### Prerequisites

| Tool | Where from |
|---|---|
| `Xvfb` | `xvfb` package |
| `WebKitWebDriver` | `webkit2gtk-driver` package |
| `tauri-driver` | `cargo install tauri-driver` |

### Options

| Variable | Meaning |
|---|---|
| `BL_APP` | application to drive (default `/usr/bin/bridgelab`) |
| `BL_DISPLAY` | X display to use (default `:99`) |
| `BL_DRIVER_URL` | an already-running tauri-driver |
| `BL_KEEP_PROFILE=1` | run against the current user's profile instead of a fresh one |

By default the app under test gets a **fresh profile** — empty config, data
and cache directories, thrown away afterwards (the cache holds the trial's
anti-reset marker, so it must be part of the reset). That is what a release check is: a
first launch, with no session to restore, no packages beyond the built-in
core, and a new 14-day trial, which is what lets the Pro features (FHIRPath,
the rules builder, the conversion to FHIR) be exercised. Running against a real profile whose trial
has lapsed reports those checks as licence failures, which is the app
behaving correctly and the suite asking the wrong question.

A suite can also be run on its own:

```bash
node e2e/suites/package.mjs path/to/bridgelab_2.2.0_amd64.deb   # no display needed
node e2e/suites/app.mjs                                          # needs a running tauri-driver
```

## What it checks

**`suites/package.mjs`** — reads the `.deb` and, when installed, the system:
version agreement with `package.json`, runtime dependencies declared exactly
once, section/priority, binary and desktop entry and icons present, the
licence and the third-party notices (`THIRD-PARTY-NOTICES.md` as the
repository has it, and `LICENSES/`) beside the app and in
`/usr/share/doc/bridgelab/`, and the
shared-mime-info definition that makes the `.hl7` association work. That last
one exists because the desktop entry's `MimeType=` only says *BridgeLab can
open this*; without a MIME definition nothing maps `*.hl7` to the type and
double-clicking a message never reaches the app.

**`suites/app.mjs`** — the application itself:

- **Shell** — window, menu bar, first-run welcome screen.
- **HL7 v2** — paste, parse, tree, validation report; the segment grid of
  5,000 OBX and of a segment of 20,000 fields drawing only the rows and
  columns in view, and not fetched again while another bottom panel is in
  front; *Show all … in a table* from the tree opening it on that segment
  after the tab changed behind another panel.
- **Message list** — the list of three pasted messages, a click selecting
  the second in the editor and the tree, the search, conditions (All and
  Any, Aa, the written filter, a field that is none), Filter by this value,
  sorting by a header and back to the file's order, a column for a field
  named from the catalogue and remembered, a message opened alone
  in a new tab, the list following an edit and going when the text holds no
  message any more, 5,000 messages drawing only the rows in view, a tab
  switch never showing the other tab's rows, and an engine log opened from
  a file on its first message (no "not parsed" note) with its log column.
  Read one message at a time, the tree, the margin mark, the status bar,
  Show in Tree, F6, Export JSON and the Communication panel follow the
  current message, and a copy made right after the caret moves into
  another message copies that message. From that log, *Export* writes the
  rows as CSV (read back: byte-order mark, the columns shown with a field
  column named from the catalogue, the filter under the rows) and saves the
  messages a search keeps to a new file (read back: the message alone,
  without its log prefix), which then opens in a tab of its own; with no
  row shown *Export* is greyed out. Next and previous message (`Ctrl+Alt+PgDn/PgUp`) in
  that log and in a pasted text read whole; and a 20 MB file of messages
  (written by `scripts/make-message-log.mjs`) opening one message at a
  time, with the time to its first message.
- **Typing in large texts** — Ctrl+S right after typing, in a small
  message and in a 3 MB log, at the start and at the end of the text and
  after switching tabs at once, saves every key typed; closing right after
  typing asks; in a 20 MB log each key and Ctrl+End answer at once (the
  time from each key to the next frame, against the same keys in a small
  message), and a save right after typing has every key.
- **Version catalogue** — every shipped version offered in the XSD export,
  v2.7.1 marked as an alias of v2.7, and the oldest catalogue exporting.
- **FHIRPath** — ten expressions covering three-valued logic, precedence,
  partial-precision dates, unit conversion, duration arithmetic, sorting,
  strings, filtering, `resolve()` across a Bundle, choice elements by base
  name, `trace()`, and a named error for an unknown function.
- **FHIR rules builder** — dialog, presets, both rule forms.
- **HL7 v2 to FHIR** — Tools → Convert to FHIR R4 on a pasted ADT^A01 and
  on the ORU^R01 sample: a new tab named after the message (`ADT^A01 →
  FHIR`), read as FHIR and validated with 0 errors, the Conversion panel
  naming the map (`ADT_A01 · IG v2-to-FHIR 1.0.0`) and the resources made
  (Patient, Encounter; Patient, DiagnosticReport, Observation). A value
  the guide does not map is listed (EVN-1, MSH-12) while the technical
  ones (MSH-1, the Set IDs) are not, and a click on MSH-12 brings the
  source tab to the front with MSH-12 selected in its tree. Community:
  the backend's licence refusal (`UPGRADE_REQUIRED:v2_to_fhir:…`) brings
  the upgrade dialog and no tab. A fresh profile is a trial, which has
  the feature, so that refusal is answered in the page, as the backend
  words it. The checks the command makes before converting (the licence,
  for every tier, then the message) are covered by the Rust tests of
  `commands::convert`; the refusal of a real Community installation is
  checked by hand (BL-CONV-04 in `TEST_PLAN.md`).
- **Profile validation** — the built-in R4 core is listed as such in the
  package manager, a conforming resource comes back clean *and says so*, and
  a misspelled element, a wrong JSON type, a choice element written plainly,
  a missing required element and an uninstalled declared profile are each
  caught. A resource type no package defines is reported as **not** checked
  rather than implied clean.
- **Content security policy** — a request to an arbitrary host is blocked by
  `connect-src`, one to `api.github.com` (the update check) is not, and
  inline styles still apply. Everything above already ran under the policy.
- **Windows and navigation** — the window refuses to load a page that is
  not the app's, and closing the main window ends the app, the manual
  window included. These run last: the second ends the session.

A check that would open a native dialog or the system's browser answers
that IPC request in the page instead, by wrapping `window.fetch`, and
asserts on what the app asked for.

Installing an implementation guide on top goes through a native file dialog
WebDriver cannot drive; for an automated run install it headlessly — same
code, same distilled index, same location:

```bash
cargo run --manifest-path src-tauri/Cargo.toml \
    --example install-fhir-package -- path/to/some.ig.tgz
```

## Writing checks

A check records a pass or a failure and never aborts the run, so one broken
thing does not hide the rest. Prefer asserting on what a user can see, and
keep the failure message carrying the observed value — a check that only says
"failed" costs more time than it saves.

Pass a value a script needs as an argument of `js()` or `waitFor()`, where
the script reads it as `arguments[0]`, `arguments[1]`, …, rather than
splicing it into the script's text with `JSON.stringify`: the script stays a
constant, and code scanning does not take it for code built from data.

Two traps this suite already accounts for, both of which cost an afternoon:

- **Focus decides where a paste goes.** `AppShell` hands the event to Monaco
  when Monaco holds focus, so `paste()` in `lib.mjs` drops focus first.
  Without that, the document silently stays as it was and every later check
  reads the previous resource.
- **Zero tabs is the intended first-run state**, not a failure. Monaco mounts
  when a document exists, so load one before expecting an editor.
- **The shell is interactive before startup has settled.** The menu bar
  mounts first; the welcome card waits for session restore to finish, so
  there is a window with neither it nor an editor on screen. Wait for one of
  the two states, don't sample once — a check that samples passes or fails by
  how fast the machine is that day.
