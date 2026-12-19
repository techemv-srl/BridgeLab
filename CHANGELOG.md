# Changelog

All notable user-facing changes to BridgeLab. Dates are UTC.

## [Unreleased]

### Changed
- `bridgelab-cli to-json --help` and `anonymize --help` say what happens
  to a file of several messages: `to-json` writes a JSON array, one
  document per message; `anonymize` masks each message with the
  delimiters its own MSH declares and keeps the log text around them.

## [2.2.0] — 2026-12-19

What is new, and what changes if you build BridgeLab yourself, is
summarised in [docs/releases/2.2.0.md](docs/releases/2.2.0.md).

### Added
- **Message list.** A text that holds several HL7 v2 messages (an
  interface engine's log, an FHS/BHS batch file, an MLLP capture, an
  export) now comes with a list of them. View → Messages (`Ctrl+Shift+M`)
  opens a bottom panel with one row per message: number, line, date and
  time, type, control ID, sender, patient ID and name, the log line the
  message came with, and a mark for a header that cannot be read or for a
  message whose MSH-18 names another charset than the file's. Batch
  envelopes and the text between messages have rows of their own, in
  their place in the file; only the rows in view are drawn. A click
  selects the message in the editor and in the tree, the arrow keys move
  through the rows with the editor following, and a double click,
  `Alt+Enter` or the context menu opens a message on its own in a new tab
  (`file.hl7 · #12 ORU^R01`), in the file's charset; the menu also copies
  it. *Search messages* keeps the messages that hold some text, in the
  message or its log line. Conditions on fields narrow the list further
  (`PID-8 = F`, `MSH-9 ^= ORU`, `OBX-3 ~ 718-7`, `PID-19` is empty): all
  of them or any, capitals counting only at a click on *Aa*, dates and
  numbers compared as such (`MSH-7 <= 2026-03-02` takes in the whole day,
  `OBX-5 < 20` leaves out 100), the filter written out to copy; *Filter
  by this value* in a cell's menu adds one for that cell, such as every
  message of a patient. Columns for any field (`OBR-4`, `PV1-19`), named
  after it in the HL7 catalogue, and for the receiver, version and
  segment count can be added, moved, widened and hidden, and are
  remembered for every file; a click on a header sorts the rows by it
  (dates as dates, numbers as numbers, empty values last), and `#` goes
  back to the order of the file. The panel opens by itself when a file of
  several messages is opened (Settings → Parser can turn that off);
  otherwise the status bar shows "3 messages", or "Message 2 of 3" with
  the caret in one, and a click on it opens the panel. A message starts at
  a line that starts with MSH, or at MSH after a log time stamp on its
  line, and ends at its last segment; a line holding only `MSH` starts a
  message whose header cannot be read. View → Next Message and Previous
  Message (`Ctrl+Alt+PgDn`, `Ctrl+Alt+PgUp`) go from message to message.
  The panel's *Export* menu saves the messages shown, in the order shown,
  to a new file: each as written, without log text or batch envelopes, in
  the charset the tab itself is saved in, with an offer to open it (with
  no filter, a log comes out as its messages alone). It also exports the rows
  shown as CSV, with the columns shown and whole values, the search and the
  filter under them, ready for a spreadsheet. A text edited since its list
  was made is parsed first, so the latest edits are what is written.
  Neither is written over the tab's own file, by whatever name it is
  chosen: its path spelled another way, a symbolic link or a hard link.
- **One message at a time.** An interface engine's log that starts with a
  line of its own, and any text of several messages over 16 MB, are no
  longer parsed as one message: such a log used to open unparsed, and a
  64 MB file of 50,000 messages took several GB and seconds to open. The
  tree, the Field Inspector, the Segment Grid, the Interpretation,
  validation (F6), the status bar ("Message 3 of 120"), the Communication
  panel and the tools that work on the message (Copy Full and Copy
  Truncated Message, Export JSON and CSV, Anonymize, their dialogs naming
  it) take the message the caret is in, or the one chosen in the list,
  which a bar in the editor's margin marks; only that message is parsed,
  in a few ms. Save, Find/Replace and Compare work on the whole text. Such
  a log opens on its first message, with no "not parsed" note. A text of
  several messages that starts with MSH and is up to 16 MB is still read
  as one message, as before.
- **`bridgelab-cli convert`: HL7 v2 to FHIR R4, free.** The CLI turns HL7
  v2 messages into FHIR R4 Bundles with the mappings of the HL7 Version 2
  to FHIR implementation guide (1.0.0): ADT (the A01, A02, A05, A06, A09,
  A11 and A17 structures and the events that use them; A03 with the A01
  map in A03's own segment order, noted) and ORU^R01; `convert --list`
  names them. Segments a message sends out of the guide's order are
  converted where they belong, with a note; OBX values of type ED (base64,
  hex or text) become attachments; an AL1 that says the patient has no
  known allergies (NKA, NKDA) carries the SNOMED CT code that says so. One
  Bundle per
  message, to standard output or `--output`, one per line with `--ndjson`,
  or one file each with `--output-dir`; each is validated as `validate`
  does, and errors exit 1 (`--no-strict`, `--no-validate`). The same
  message always gives the same Bundle (`--random-ids` for random ids);
  `--timezone` sets the zone of times that carry none, `--bundle-type`
  makes a collection or a transaction, and `--option` turns the guide's
  optional parts on or off (Provenance, ServiceRequest, where a diagnosis
  goes). `--report` writes the notes, the values the Bundle does not hold
  and the findings as JSON, by position only, with no value from the
  message unless `--report-values` is given; `--fail-on-unmapped` exits 1
  when values are left out. No licence is needed. A field repeated many
  times converts in time proportional to its size: 20,000 identical OBX-5
  values in under a second, 160,000 identifiers or doctors in seconds.
- **HL7 v2 to FHIR R4 in the app (Pro).** Tools → Convert to FHIR R4…
  (`Ctrl+Shift+F`) turns the message the caret is in into a FHIR R4
  Bundle, with the mappings of the HL7 Version 2 to FHIR implementation
  guide (1.0.0): ADT (the A01, A02, A05, A06, A09, A11 and A17 structures
  and the events that use them; A03 with the A01 map, noted) and
  ORU^R01. In a text of several messages it is the message the status bar
  names; in a log read one message at a time, the current one. The Bundle
  opens in a new tab (`ORU^R01 → FHIR`), validated at once, with the new
  Conversion panel: the map and guide used, the resources made, the
  validation's errors and warnings, and the list of the message's values
  the Bundle does not hold and why, by segment or by reason, each a click
  away from its field in the message. Copy report and Export report JSON
  take it along; the Bundle visualizer is one click away. Settings → FHIR
  conversion chooses the Bundle type, the time zone of times without one,
  stable or random ids, Provenance, a ServiceRequest for results, where a
  diagnosis goes, and whether the original message goes into the Bundle
  with the Provenance.
  Community sees the command and is offered the upgrade; the trial has it.
  Help → About names the guide's data and the HL7 and FHIR trademarks.
- **Third-party notices in every download.** The installers, the CLI's
  container image and the CLI downloads now include the third-party
  notices (`THIRD-PARTY-NOTICES.md`) and the licence texts they refer to;
  `bridgelab-cli licenses` prints them.

### Changed
- A pasted or edited message is parsed off the window's thread: the window
  no longer waits for the parse itself, only a moment for its result
  (about half a second for a message of 200,000 segments).
- Typing in a large text is quicker: the editor no longer reads its whole
  text back after each key it has just reported. Over 16 MB the automatic
  parse waits at least 2 seconds after the last key, as each parse sends
  the whole text again.
- Typing in a text of tens of MB no longer stutters: the editor hands a
  text over 1 MB to the rest of the app after a pause in typing, and at
  once whenever it is needed (saving, parsing, the tools, sending,
  copying, another tab, closing), so every key typed is saved.
- Bundled libraries updated to their latest compatible releases: Tauri
  2.13 with its dialog 2.9, file system 2.8 and opener 2.7.3 plugins; on
  Linux, the newer GTK and WebKitGTK bindings that come with it (the old
  `glib` 0.18, with an unsoundness advisory, is gone); rustls 0.23.49,
  hyper 1.13 and tokio 1.54.2; Svelte 5.61, SvelteKit 3.5 and Vite 8.4.
  The HTTP and SOAP tools still send a header value with accented letters
  (a name in a custom header, a SOAP action) as its UTF-8 bytes: the
  updated `http` library no longer accepts such a value given as text.
- Export JSON and `bridgelab-cli to-json` split a text of several messages
  where each message really starts: a message logged after a time stamp on
  its MSH line (`… Received: MSH|^~\&|…`) is now a document of its own, and
  log text between messages or before the first one is no longer exported
  as segments of a message. Batch headers stay with the first message and
  trailers with the last, and a later header that cannot be read still
  stays with the message before it.
- The FHIRPath conformance figures now come from the current official
  HL7 test suite, which has grown: 1,327 of its 1,521 runnable cases
  pass. The 2.1 figure, 984 of 1,053 (93%), was measured on an older,
  smaller version of the suite, and that version still gives the same
  result. `scripts/fetch-fhirpath-suite.sh` now fetches the suite at a
  fixed commit, the one these figures are measured on.
- **A message of many short segments no longer freezes the window after
  each parse.** Each parse of a message of about 200,000 short segments
  (10 MB) held the window for seconds when its result came back: 2 to 3
  on a paste, 3 to 6 after every pause in typing, about 6 on opening the
  file. The window is now free again soon after the result is read, and
  the tree shows about 2 s after a paste. Such a message still holds the
  window up to about a second, twice, while the editor takes a 10 MB paste
  in, about half a second after each pause in typing, and once up to about
  1.6 s when the file is opened.
- **Typing in a large text holds the window less after a pause.** The
  first key in a large file made its tab modified, and the session
  snapshot (0.3 s later) and the autosave (0.8 s later) each sent the
  whole text from before the key, 67 MB for a 64 MB log, just before the
  editor handed the text over and both were sent again with the keys: two
  extra waits of 0.2 to 0.9 s. A timed snapshot or autosave that would add
  no text now waits for the hand-over; text handed over since the last
  save is still saved at the next pause, keys waiting or not, so a crash
  loses no more than before. On a 64 MB log the window is held 1.5 to 1.7
  s in all after typing, instead of 2.6 to 2.9 s, in a few waits of 0.2 to
  0.7 s; Ctrl+End still takes up to about 0.8 s.

### Fixed
- **A file BridgeLab is started with no longer holds up the rest of
  startup.** While it opened (the question before a large file waiting
  for an answer, a file on a network share that did not respond), closing
  the window did not ask about unsaved tabs, and the trial banner and
  custom shortcuts did not appear until the open was done, or ever. Such
  files now open alongside the rest of startup.
- **The MLLP listener refuses a message whose header cannot be read.** A
  frame starting with MSH whose MSH-1 and MSH-2 do not declare the
  delimiters (`MSH` alone, `MSHELLO|…`, one character declared twice) was
  acknowledged with the configured code, AA by default, in an ACK whose
  MSA-2 was empty. It is now answered AR whatever the configured code,
  with "Message header cannot be read" in MSA-3, as a frame that is not
  HL7 already was, and its red row in the console gives the reason. The
  AR is written with the standard delimiters `|^~\&`, not the ones it
  refuses, so that the sender can read it, and its MSA-2 names the
  message when MSH-10 can be found; an ACK generated in the editor for
  such a message is built the same way. A header that can be read is
  answered with the configured code, as before, also without MSH-10: the
  ACK's MSA-2 is then empty.
- **The HTTP result says a redirect was followed only when one was.** A URL
  with a fragment (`…/Patient/1#name`), which is not sent to the server,
  was answered with "Answered by … (redirect followed)".
- **SOAP: a payload with a document type declaration is refused.** XML
  starting with `<!DOCTYPE …>` (after its own `<?xml …?>` declaration,
  comments and processing instructions) went into the Body as it was,
  where no XML parser accepts it, and SOAP 1.1 and 1.2 forbid one in a
  message. The send now stops with the reason; remove the declaration,
  and replace any entity it declares with its text. A custom envelope
  template that starts with one is still sent as written, now with a
  warning in the result: a receiver whose parser reads the declaration
  takes what it declares, external entities included.
- **FHIRPath decimal arithmetic keeps the digits.** `+`, `-`, `*` and
  `mod` on decimals went through floating point and dropped trailing
  zeros: `6.30 + 1.00` gave 7.3, `6.30 * 2` 12.6, so `precision()` and
  `toString()` of the result disagreed with the values written. They are
  now exact, as integers already were: 7.30 and 12.60, also on a
  quantity in one unit (`6.30 'mmol/L' + 1.00 'mmol/L'`), a quantity
  times a number, `-` before a quantity and `abs()`, and on values with
  more digits than floating point holds. A result too large for any
  number is empty, as for an integer that overflows; it used to be a
  `null` in the results. `-` before a Money (an amount and a currency,
  not a quantity) is now an error, as `abs()` already was; it gave a
  quantity with no unit and no currency.
- **FHIRPath `toDecimal()` and `toQuantity()` keep the digits.**
  `'6.30'.toDecimal()` gave 6.3 (`precision()` 1), and
  `'6.30 \'mmol/L\''.toQuantity()` 6.3 'mmol/L'; both now keep 6.30. They
  convert only the form the specification gives (`'1e5'`, `'NaN'` and
  `'inf'` no longer convert, and `'NaN'.toDecimal()` is no longer a
  `null` in the results). `toString()` now writes a decimal that a
  resource gives with an exponent (`9.5e2`, `1.5E-3`) without one (`950`,
  `0.0015`), so the string converts back. `precision()` of such a value
  counts the digits after the point of the value written out: 0 for
  `9.5e2`, 4 for `1.5E-3`.
- **FHIRPath `round()` rounds the decimal written.** It went through
  floating point: `1.005.round(2)` gave 1.0 and `6.30.round(2)` 6.3. They
  are now 1.01 and 6.30, with as many digits after the point as asked
  for; more than a decimal can be written with (`1.5.round(999999999)`)
  is empty, no longer a `null` in the results. `floor()`, `ceiling()` and
  `truncate()` of a value past the largest Integer are empty, as an
  integer that overflows is; they gave 9223372036854775807.
- **The FHIRPath panel shows numbers with all their digits.** The
  results and `trace()` captures went through the page's JavaScript,
  which reads every number as a double: 7.30 showed as 7.3 and
  `12345678901234567890.5` as 12345678901234567000. The panel now shows
  each value as the engine writes it, as `bridgelab-cli fhirpath` does.
- **FHIRPath `matches()` compiles its pattern once.** `matches()`,
  `matchesFull()` and `replaceMatches()` compiled the regular expression
  again for every value they were applied to, so a rule such as
  `telecom.all(value.matches('…'))` on every entry of a large Bundle spent
  most of its time compiling the same pattern. The patterns used last are
  now kept compiled: up to 32, each up to 4 KB of text, two of them at
  most among those that compile to megabytes (a long `\w{80}`).
- **FHIRPath decimals with a huge exponent.** A decimal read from a
  resource with an exponent beyond 2,147,483,647 (`1.5e-99999999999`)
  was taken for 1.5: `precision()` gave 1 and `lowBoundary()` 1.45. Its
  boundaries are now empty, as for any value too large for them, and so
  is `precision()` when the count of digits is more than an Integer
  holds.
- **FHIRPath durations past 2^53 units.** `@T10:00 + 9007199254740993
  hours` gave 18:00: the count went through floating point, which reads
  it as 9007199254740992. A duration counts the whole units written, and
  past 9007199254740992 of them it is empty, as it already was further
  out.
- **Plugin packs: rules under a misspelt key next to the right one.** A
  pack with zero rules already named its unknown key (`"rules"` for
  `"validation_rules"`), but a pack with some rules said nothing about a
  second list under a key BridgeLab does not read (`"fhir_rule"`): those
  rules did not run. Settings → Plugins and the CLI now name such a key.
  A pack whose rules sit in another kind's folder (FHIR rules in
  `validation/`) no longer reads "it checks nothing": its rules run.
- **The preview of a pasted offline key is in your language.** Help →
  Activate License listed the features of a pasted offline key by their
  internal tags (`core`, `hl7v2`, `fhir_parse`…) and labelled its e-mail
  address "Email" in every language. Both are now in your language, as
  in the rest of the dialog.
- **A JSON file that does not open says what is wrong in your language.**
  The note shown when a file is opened as text because it is not valid
  JSON gave the JSON parser's English message ("EOF while parsing an
  object at line 1 column 5"). It now says what is wrong and where in
  your language: "The text ends before the JSON is complete, at line 1,
  column 5." A message the app has no words for is still shown as it
  came. The same words now explain a FHIR JSON that stops parsing while
  you edit it, in the FHIRPath panel's notice and the status bar's
  tooltip, and a test case whose FHIR JSON does not parse; none of them
  starts with an English "Parse error:" any more.
- **F6 on a FHIR resource that does not parse says why.** It reported
  the checks of an HL7 header instead: "Message header too short
  (minimum 8 bytes)" for a JSON whose first line is `{`, "First segment
  must be MSH" with a hint about `MSH|` otherwise. It now reports the
  parser's reason, in your language for JSON. The report of an HL7
  message that does not parse no longer says "Parse error:" twice.
- Saving or exporting onto a named pipe no longer waits for another
  program to open it and then puts a regular file in its place or writes
  into it: Save, every export (Tools → Export JSON and CSV, the conversion
  report and the XSD and batch validation exports included) and the CLI's
  `--output` refuse a path that is a named pipe, a device or a folder, say
  so, and leave it as it is; an export to `/dev/null` no longer vanishes
  without a word. Importing a test-case pack from such a path is refused
  at once, where it held up the app (a pipe) or filled its memory
  (`/dev/zero`).
- A file whose name is over 223 bytes long (about 110 accented letters)
  can be saved: the name of the save's temporary file, 32 bytes longer,
  went past the 255-byte limit and every save of it failed.
- **An engine log whose first line is a time stamp in brackets opens as
  HL7 v2.** Iguana's log, and any log whose lines start with a time stamp
  in brackets (`[2026/03/02 08:00:07] …`) or braces, was taken for JSON.
  It opened as text with "not valid JSON … line 1, column 6", with no
  message list and nothing parsed, and `bridgelab-cli convert` refused it
  as a FHIR resource. A text that starts with `{` or `[` is now read as
  HL7 v2 when it holds a message header the parser can read: outside the
  quoted strings of JSON where the text goes on as JSON does, anywhere
  where it goes on with a time stamp or a word, so a quote in the log's
  own text (a Windows folder ending in a backslash) does not matter. Such
  logs open on their first message with their list, and convert
  converts them. JSON that does not parse is still reported with the line
  and column where it breaks, including a resource with a message pasted
  into one of its strings. A log whose lines start with `<134>` (syslog)
  is no longer called an XML document. The editor, F6, the Tools commands,
  the test case library and Save As now decide the same way as opening a
  file and the CLI.
- **F6 on JSON that is not a FHIR resource says so.** `{"a":1}`, a
  package.json or a JSON array got the checks of an HL7 header, "Message
  header too short (minimum 8 bytes)", in every language. F6 now reports
  one error in your language: the JSON is not a FHIR resource because it
  has no `resourceType`. JSON that does not parse, such as an array cut
  short, is reported with the line and column where it breaks. The Tools
  commands say that such a text is not an HL7 v2 message, and say the tab
  holds a FHIR resource only when it does.
- **`bridgelab-cli` reads a log with text before its first message.**
  `validate`, `info`, `batch`, `to-json` and `anonymize` refused an engine
  log that starts with a line of its own, or whose first MSH follows a log
  prefix (`… Received: MSH|^~\&|…`), with "Message does not start with
  MSH", while the app and `convert` read its messages. They now read the
  file from its first header, as the app's message list finds it.
  `anonymize` keeps the text before that header and also masks the patient
  in any segment there: a log rotated, or a capture started, in the middle
  of a message starts with the end of one whose MSH is not in the file.
  `send` still refuses such a file (exit 1, nothing sent), because it
  would put the log text on the wire.
- **The Segment Grid opens at once on large messages.** It drew every
  occurrence and every column at once: 5,000 OBX took about 15 s to open,
  20,000 ran the window out of memory, and a segment of 100,000 fields
  froze it for minutes. It now draws only the rows and columns on screen,
  so it opens within a second or two and scrolls smoothly. While another
  bottom panel is in front, it is no longer fetched and drawn again after
  every edit; it catches up when it is shown. *Show all … in a table* in
  the tree opens it on that segment even when the tab was switched, or the
  text edited, while the grid was behind another panel.
- **A dialog takes the keyboard from the editor, and Escape closes every
  dialog.** A dialog opened from the editor (`Ctrl+,`, a shortcut or a
  menu) left the keyboard in the editor behind it. What was typed into
  Settings went into the message, Tab inserted whitespace, Enter split a
  segment, and the editor took Escape, so the dialog stayed open. License
  Activation, Export XSD, FHIR validation rules, FHIR profile packages,
  Anonymize and the Bundle visualizer did not close on Escape at all.
  Every dialog now takes the keyboard as it opens, keeps Tab among its own
  controls and closes on Escape; a message box over a dialog closes first.
  When it closes, the editor has the keyboard back, with the caret where
  it was. New from Template, the Test Case Library, Sample Messages and
  License Activation used to leave nothing with the keyboard after
  closing.
- **Closing the window asks about unsaved tabs when the database is in
  memory.** When the database file could not be opened, or in a second
  window working on a database in memory, the session written at close
  lived only in memory. With session restore on, closing the window asked
  nothing, and the unsaved tabs were gone at the next launch. Closing now
  asks before unsaved tabs are dropped, as it does with restore off.
- **The Interpretation panel marks a long note or text result as cut.** A
  note (NTE-3) or a TX or FT result longer than the 200 characters the
  panel reads ended with a plain period, with nothing to say the rest was
  left out. Each repetition cut short now ends with "…", as a long ST
  result already did.
- **FHIRPath decimals past 38 digits, quotients and quantity comparisons
  stay exact.** With more than 38 digits, `+`, `-`, `*`, `div`, `mod`,
  `round()`, `floor()`, `ceiling()` and `truncate()` went through floating
  point and showed its rounding as the value.
  `1000000000000000000000000000000000000000.5 -
  1000000000000000000000000000000000000000.0` gave 0.0, and the floor of
  0.99999999999999999999999999999999999999999 was 1. `/` did the same at
  any length: `0.3 / 0.1` gave 2.9999999999999996, and `6.30 / 1` gave
  6.3. `=`, `~`, `<` and `>` compared quantities as floating point
  numbers: `1.00000000000000000001 'mg' = 1.0 'mg'` was true, and `1.005
  'mg' ~ 1.01 'mg'` was false. They now all work digit by digit. A
  quotient that ends keeps every digit (`0.3 / 0.1` is 3.0, `6.30 / 2` is
  3.15). So do a quantity divided by a number and a quantity converted to
  another unit: `1.1 'g' + 1 'mg'` is 1.101 'g', and `1 'kg' + 500 'g'` is
  1.500 'kg'. A quotient or conversion that never ends (`1 / 3`, minutes
  in hours) is rounded by floating point as before, and two quantities
  one of which would need such a conversion are compared as floating
  point compares them, in the smaller unit whichever comes first, so
  that `a = b` and `b = a` agree. It is empty when a
  value has more digits than floating point holds, and so is a result an
  Integer cannot hold, as for an integer that overflows. `=`, `<` and `>`
  on numbers also compare digit by digit, and now give an answer for
  numbers beyond floating point (`1e400 > 1`), where they gave empty.
- **FHIR rules that cannot run are named, not passed.** A FHIR rule that
  could not run as written held on every resource with no warning in
  Settings or the CLI, so a CI run read as a clean pass. This covered a
  misspelt key (`expresion`, `chek`), a `path` with no `check`, a resource
  type in lower case, and a key its check does not read (a cardinality
  check written with `"Max"` ran with its `min` alone). When a pack loads,
  Settings and the CLI now list such rules, as they already list HL7
  rules: a key that looks misspelt or that a check ignores, a rule with no
  expression or path, a path with no check, a check or a path the rule
  ignores, a cardinality check with no bound, and a resource type in other
  capitals or that no FHIR R4 or R5 resource has. Every validation also
  reports a rule that cannot run, with its severity, as "cannot run". A
  rule on "patient" now runs on a Patient.
- **A FHIR rule with a broken pattern gives the reason on one line.** It
  reported the regex library's whole message on every validation (a
  header, the pattern, a caret and the reason). It now gives the reason
  alone, as HL7 rules do: "invalid pattern: unclosed character class".
- **The FHIR rules builder no longer corrupts a pack that is not UTF-8.**
  A user-rules.json saved in Latin-1 (by an older Windows editor) was read
  with its accented characters replaced by U+FFFD. Save then wrote the
  replacement back over the description, the owner and the messages, so
  the characters were lost for good, with no warning. The builder now
  neither lists nor saves such a file. It says the file is not UTF-8 text,
  on which line, and to save it as UTF-8 in a text editor. The file is
  left untouched.
- **Third-party notices name Monaco, its Codicons and Mozilla's root
  certificates.** The app builds in the Monaco Editor (MIT), the Codicons
  font that comes with it (CC-BY-4.0), and Mozilla's root certificates
  through the webpki-roots crate (CDLA-Permissive-2.0, which asks that its
  text come with the data). THIRD-PARTY-NOTICES.md named none of them, and
  LICENSES/ held only the Apache License. The notices now give each its
  source, version, copyright, licence and changes (none), and say which
  program carries it. LICENSES/ adds the CDLA-Permissive-2.0 and CC-BY-4.0
  texts and Monaco's own third-party notices. Every package ships them
  beside the others, and `bridgelab-cli licenses` prints them.

### Security
- **The HTTP tool sends one Authorization header.** With a user:password
  in the URL and an Authorization header set as well, the request carried
  two Authorization headers, the URL's as Basic credentials and the one
  set, which servers settle differently: the first, the last, or a 400.
  Only the header set is now sent, as curl does, and the URL's user name
  and password are left out of the request.
- **The HTTP and SOAP results name the proxy a request went through.** A
  proxy set in `HTTPS_PROXY`, `HTTP_PROXY` or `ALL_PROXY`, perhaps for
  another program, or in the system settings carried messages and
  credentials with no sign of it in the result. The result now reads
  "Through the proxy http://proxy.example.org:3128", never with the
  proxy's own user name or password. A redirect followed from http to
  https can go through another proxy than the first request (the one for
  https, when only `HTTPS_PROXY` is set): the HTTP result then names
  each proxy used. The manual also names `ALL_PROXY` and the lower-case
  spellings, which were read as well.
- **The text of a new file is no longer readable by other users while
  it is saved.** Since 2.1 the temporary file of a save over an existing
  file is readable by its owner only; that of a save creating a file still
  had the default permissions (readable by every local user under the
  usual settings) from its first byte, and was never removed when the save
  was interrupted. It is now readable by its owner only until it takes the
  file's place, when it gets the permissions any new file gets in that
  folder, and the next save in the folder removes one an interrupted save
  left behind.
- **`bridgelab-cli send` no longer shows a lookalike code as "ACK AA".**
  The line after a send showed the peer's MSA-1 as it came, so Cyrillic
  letters, an invisible character or a second code after spaces could make
  an answer that accepted nothing read "ACK AA" (the exit status was
  right). A code other than AA, AE, AR, CA, CE and CR is now shown in
  quotes, escaped, and named as no acknowledgment code. On a terminal
  each line of the peer's reply now starts with `< `, so the reply cannot
  add a line that reads like the CLI's own, such as a second "Sent to …
  — ACK AA" (piped, standard output is still the reply alone). All text
  output also shows the characters that reorder or hide text without
  being seen (bidirectional overrides and isolates, the zero-width space,
  the byte-order mark) as `\u{202E}`-style escapes, and a line break
  inside a value, such as a FHIR string quoted in a `validate` finding or
  a file name, as `\x0A`: it started a line of the input's own at the
  left edge, which could read as a result.
- **The license server is reached only over HTTPS.** The variable that
  points the app at a test or staging license server,
  `BRIDGELAB_LICENSE_SERVER`, was used with any address, plain `http://`
  included, so the activation code and the hardware ID could cross the
  network readable and anyone on the way could answer that the license
  was revoked. The released app now takes it only with an `https://`
  address, or an `http://` one to this computer for a local test server;
  any other value stops online activation with an error naming the
  variable, and nothing is sent.
- The release, preview and test builds run their third-party GitHub
  Actions at fixed commits instead of version tags that can be moved, and
  compile with exactly the dependency versions of the lockfiles
  (`--locked`).
- `serde_json` 1.0.157 (RUSTSEC-2026-0650, -0649, -0659). A FHIR JSON
  file built to nest deeply through serde_json's internal raw-value key
  could get past the nesting limit and end the app or the CLI with a stack
  overflow when it was opened or validated. The other two advisories
  concern code BridgeLab does not use (`RawValue` read back from a map,
  maps with `bool` keys).
- `url` 2.5.9 (RUSTSEC-2026-0592, GHSA-hrj5-67jp-wqp9): `Url::origin()`
  no longer recurses on nested `blob:` URLs. BridgeLab calls it only in
  the navigation check of a development build.
- `cookie` 0.18.3 (GHSA-8wcq-xq25-7fhm). Tauri pulls it in without its
  private-cookie feature, so the affected code was not compiled.
- Development and test tooling only: `ws` 8.23 through
  `selenium-webdriver` 4.55 for the end-to-end tests (GHSA-37g9-w4hg-h9qr),
  and `css-what` 8.1 through `node-html-parser` 9.0.22 for the script that
  builds the Word manual (GHSA-4x64-245j-54h4).
- Not changed: `curve25519-dalek` 4.1.3 (RUSTSEC-2026-0620), used through
  `ed25519-dalek` for licence signatures. The fault is in its AVX-512
  backend, which version 4.1.3 builds only with a nightly compiler;
  BridgeLab is built with stable Rust. The fixed release is 5.1, a new
  major version that `ed25519-dalek` does not use yet.
- **No update installer is left in the app.** The updater and restart
  plugins were still built in and callable from the window, set up with a
  placeholder signing key and a live download address, though nothing
  used them: Help → Check for updates compares versions and opens the
  release page. Both are removed; the check works as before.
- **A link can no longer put your files on an e-mail.** Some mail clients
  (Thunderbird, Evolution, KMail) attach a file of the computer to a new
  message when a `mailto:` link names it with `attach=`, and such a link,
  clicked in a message or opened by a page's own script, went to the mail
  client as it was. E-mail links are now handed on only when they ask for
  nothing but recipients, a subject and a body, however a mail client
  decodes them (some read a `#` part, or a `%26` in a subject, as the
  start of another request); any other is not opened. The app's windows
  also no longer load `http(s)://tauri.localhost` on Linux and macOS,
  where it is a web address and not the app (it goes to the browser like
  any web link), nor an empty page in place of the app.
- **The manual window can no longer see received messages or open
  files.** It had the main window's basic permissions: it could listen to
  every message the MLLP listener received and make the main window open
  any file. It now has no permission at all, and its links open as
  before. The main window, for its part, keeps only the file system
  plugin's write permission, limited as before to the files and folders
  picked in a dialog: the plugin's read permission and its access to the
  app's own folders, which nothing used, are gone.
- **Deleted text no longer stays in the database's write-ahead log.** A
  closed tab, a test case deleted, edited or imported again, and a
  connection profile saved again (a token taken out) left their old text,
  patient data and tokens included, readable in `bridgelab.db-wal` next
  to the database (or in the database, until the log was next written
  into it), across quit and restart. The log is now emptied after
  each of these, when BridgeLab ends and when it starts; the database
  itself already overwrote deleted rows. Text replaced while typing, and
  an untitled tab closed just as a new untitled tab is opened, leave the
  log when BridgeLab ends.
- **Anonymization masks every message of a text.** In a text of several
  messages (an engine log, a batch file), a message whose MSH declares
  another field separator than the first one (`MSH*^~\&*…` after
  `MSH|^~\&|…`) was not split into fields. Its patient was copied in clear
  and left out of the list of PHI fields, while Tools → Anonymize, Batch
  anonymize, the Test Case Library export with *Mask personal data* and
  `bridgelab-cli anonymize` all reported success. Each message is now read
  and masked with the delimiters its own MSH declares, as the message list
  reads it, and the dialog lists the fields of every message. In a message
  whose header cannot be read, each PHI field is masked whole.
- **Text that reads like a fold chip is saved as written.** Fold chips
  were numbered from #1 and recognised by their text alone. A note in a
  message that read like a chip, such as `⟨Base64 · 5.0 KB #1⟩`, was saved
  with the folded field of that number in its place, even another
  patient's attachment open in another tab. Chip numbers are now random,
  and a new chip never takes the text of chip-like text the message
  already holds, so such text is always saved as it was written.
- **Choosing a connection profile no longer sends one server's credentials
  to another.** An HTTP profile saved with an empty Headers box, once
  chosen, kept the headers of the profile chosen before, an
  `Authorization` header included: they went to its server and into any
  profile saved next. A SOAP profile saved with no endpoint kept the one
  before. The user, password and token under Advanced HTTP settings →
  Authentication, and the WS-Security user and password, stayed as typed
  whichever profile was chosen. Choosing a profile now sets the URL (or
  endpoint), the Headers box (or SOAPAction) and the timeout to what it
  saved, empty ones included, and empties those credentials when its
  server (scheme, host and port) is not the one in the form; a profile of
  the same server keeps them.
- **The Communication panel no longer takes an MSA-1 that only looks like
  a code for an acknowledgment.** An MLLP reply whose MSA-1 held letters
  that look like AA (Cyrillic `АА`), an AA with an invisible character, a
  lower-case `aa` or two codes showed a plain green "Response", a neutral
  badge in the History and a row counted under no filter but All; a
  lower-case `aa` even counted as AA. Only AA, AE, AR, CA, CE and CR as
  written count now: any other MSA-1 shows the reply in amber, naming the
  code as no acknowledgment code, with no History badge, and is listed
  under *No ACK*, rows kept from earlier versions included. `bridgelab-cli
  send` says why on its "Not accepted:" line too.
- **A small FHIR package can no longer make BridgeLab hold gigabytes of
  memory, or slow or stop its start.** The limits on a package applied to
  its archive only: what BridgeLab keeps from it, read whole at every
  start, had none, so a 1 MB package of definitions with 64 MB URLs
  installed and made the app hold 2.1 GB at every launch. What is kept
  from a package now has limits of its own, far above any published
  package: at most 32 MB, 50,000 definitions and 500,000 items (elements,
  their types and reference targets, the parts of fixed values and
  patterns), no URL, name, path or code over 4 KB and no fixed value or
  pattern over 64 KB; a longer short description or package title is cut.
  A package past a limit is not installed, and the package dialog says why
  in the interface language. A distilled file in the packages folder past
  a limit (installed by an earlier version, or put there by hand) is not
  loaded, nor read further than the limit it passes; the dialog names it,
  and `bridgelab-cli` names it as it does other files it skips. Many
  versions of one definition also took a minute to load for 20,000, before
  the window opened, and a hundred or so versions such as `4.0.1-1`,
  `4.0.1-snapshot` and `4.0.1` of one definition could stop the app at
  start; they now load in a fraction of a second.

## [2.1.0] — 2026-11-20

What is new, and what changes if you build BridgeLab yourself, is
summarised in [docs/releases/2.1.0.md](docs/releases/2.1.0.md).

### Added
- **Interpretation panel.** View → Interpretation (`Ctrl+Shift+E`) reads
  the open HL7 v2 message in plain words, one block per segment, in your
  language: "Patient DOE, JOHN Q, Male, born 1980-01-01, identifiers
  123456 (Medical record number)." — "Glucose (GLU): 98 mg/dL, Above
  high normal, status Final results." Every value is a link that selects
  its field in the editor and in the tree. MSH, EVN, PID, NK1, PV1, ORC,
  OBR, OBX, AL1, DG1 and NTE have their own wording; any other segment,
  Z-segments included, is read field by field, codes explained from the
  HL7 value tables. Long results are drawn 200 segments at a time.
- **FHIRPath `lowBoundary()` and `highBoundary()`.** On decimals,
  quantities, dates, dateTimes and times, computed exactly from the
  precision written in the value (`12.500.lowBoundary(4)` is 12.4995,
  `@2014.highBoundary(6)` is `@2014-12`); `precision()` on a decimal now
  counts its trailing zeros (`1.58700.precision()` is 5).
  Against the official HL7 test suite the engine now passes 984 of 1,053
  runnable cases.
- **Docker image of the CLI.** Every release is also published as
  `ghcr.io/techemv-srl/bridgelab-cli` (version tag and `latest`), for CI
  pipelines that run containers: `docker run --rm -v "$PWD:/work"
  ghcr.io/techemv-srl/bridgelab-cli validate "messages/*.hl7"`. The CLI
  README has GitLab CI and `--user` examples.
- **Build code.** About shows a build code next to the version (for
  example `Version 2.1.0 · Build 20261117.762cc1c`: the date and short
  hash of the commit it was built from), and `bridgelab-cli --version`
  prints it too, so two builds with the same version number can be told
  apart. It also goes into the quote request e-mail with the version.
- **Examples in the CLI help.** `bridgelab-cli --help` and each command's
  `--help` now end with a few ready-to-use examples (validating a folder
  with a JUnit report, anonymizing from standard input, sending over
  MLLP…), so the usual invocations are there without opening the README.
- **Unsaved tabs survive the system ending BridgeLab.** When you log out,
  shut down or choose Quit from the Dock with unsaved tabs, BridgeLab now
  keeps them even with session restore off, and offers them at the next
  start with Restore and Discard. With restore on, the last edits are saved
  first. On Windows, and for the Dock's Quit and logout on macOS, edits
  made in the last fraction of a second may be lost; a forced kill or a
  power cut still loses what was not saved.
- **Reload for FHIR packages.** Settings → FHIR packages has a Reload button
  that reads the package folder again, and Remove works on a package
  already deleted by hand.
- **`--output` for every CLI report.** `validate`, `test` and `batch` write
  their report to a file with `--output FILE`, as `anonymize`, `to-json`
  and `xsd` already did, and never read that file back as an input when
  it lies inside the pattern or folder they check. Use it in Windows
  PowerShell 5.1, where `>` writes UTF-16 that CI tools cannot read.

### Changed
- **Clearer "Opened as text" message.** When a file opens as text because
  it is not a message BridgeLab can read, the dialog now says why in your
  language and suggests a fix: a missing M at the start of `MSH`, a
  header in lower case, an `MSH` too short to declare its delimiters,
  something before the header, XML or JSON that is not a FHIR resource,
  JSON with a syntax error (with the line and column). The F6 report on
  the same text gives the same hint.
- **Tauri 2.12.** The desktop framework and its plugins (dialog, file
  system, opener, process, single instance, updater) move to their
  current releases.
- **Frontend stack.** SvelteKit 3 and Vite 8. Building BridgeLab from
  source now needs Node.js 22.17 or later.
- **The Linux package is called `bridgelab`.** The .deb and .rpm were
  named `bridge-lab`; installing the new one over it replaces it in one
  step, with one menu entry, and keeps your settings, licence and saved
  tabs. Both packages now depend on xdg-utils, so links and Open plugins
  folder work on a minimal system.
- **macOS keyboard.** ⌘H, full screen (⌃⌘F) and Control-key text editing
  work again. Show Segment in Tree and Copy Segment are now ⌘⌥T and ⌘⌥C
  (Alt+T and Alt+C elsewhere), so ⌥T and ⌥C type their characters again.
  On every system Ctrl in a shortcut is Control on Windows and Linux and
  Command on macOS, never both: the Windows/Super key no longer runs Ctrl
  shortcuts, and on macOS Control is no longer taken for Command.
- **Shortcuts wait while a dialog is open.** A shortcut pressed with
  Settings or another dialog open does nothing behind it, and its key goes
  nowhere else either; F1 still opens the manual. Giving a shortcut one of
  the editor's own keys (Ctrl+D, Ctrl+/…) now warns you.
- **Delimiters are checked before a message is split.** A header that
  declares a tab, a line break, a non-ASCII character, a letter or one
  character twice as a delimiter, or two encoding characters or fewer,
  now opens as text with the reason, instead of showing values split the
  wrong way. A header with three encoding characters (`MSH|^~\|`) still
  opens, with `&` as the subcomponent separator, and validation warns
  about it (MSH-006). v2.7's fifth encoding character, the truncation
  character, is checked like the others and kept in the tree, the
  inspector and `to-json`; characters after the fifth are taken as data,
  with a warning (MSH-007).
- **`to-json` and Export JSON give one document per message.** A file that
  holds several messages becomes a JSON array with one document per
  message, each with its own type, version and delimiters, instead of one
  document with every segment.
- **MLLP checks the character set of every message.** In Auto encoding a
  message whose MSH-18 names a character set BridgeLab cannot write
  (ISO IR87, UNICODE UTF-16…) is refused instead of going out as UTF-8
  under that header, and so is a tab whose messages declare different
  character sets when sending them in one would change their text.
  `bridgelab-cli send` does the same before it sends anything.
- **Light theme.** Grey secondary text, placeholders in fields, links and
  the status bar are darker: at least 4.5:1 on every background.

### Fixed
- **Saving a restored tab no longer empties its file.** A large file tab
  restored from the last session is read from its file when first shown;
  Ctrl+S pressed during that read (about a second for a 10 MB file) wrote
  an empty file, and the tab gave no sign of it. A save now waits for the
  read, the editor stays read-only until the text is there, and a tab
  whose file could not be read says so instead of saving nothing.
- **Anonymization masks indented and lower-case segments.** Segment lines
  indented with spaces or a tab (text pasted from an e-mail) or written in
  lower case (`pid|…`) were not recognised: the dialog said no PHI was
  found, and Batch anonymize and `bridgelab-cli anonymize` wrote the
  patient's data in clear. They are masked like any other segment, and a
  plugin PHI rule written in lower case now applies too.
- **Several cursors cannot cut into a folded field.** Only the main
  cursor was kept out of a fold chip: a cursor added with
  Shift+Alt+Down (Ctrl+Alt+Down on Windows, Cmd+Option+Down on macOS) or
  Ctrl+D could type or delete inside it, and the save then wrote the chip
  text, or another field's content, in place of the folded value. Every
  cursor now jumps over a chip and selects it before deleting it.
- **Expand Folded Field opens the field you right-clicked.** With two
  folded fields side by side, the context menu opened the next one.
- **Long validation reports no longer freeze the window.** The
  Validation panel lists 200 issues at a time and draws the next ones as
  you scroll to the end of the list or click *Show more*. The badges, the
  filter and the sorting still cover the whole report, and checking the
  message again after an edit stays fast with tens of thousands of issues.
- **Opening a huge field value no longer freezes the window.** For a very
  large value, such as a multi-megabyte embedded PDF, the Full Field
  Content window shows the first 65,536 characters and the full length;
  *Copy to Clipboard* still copies the whole value.
- **The red {…} button of a long field is visible in the tree again.** At
  the default tree width it was pushed out of view. The value now shortens
  with an ellipsis and the button stays on screen.
- **Dropdowns are readable in the dark theme on Linux.** They were drawn
  as light widgets with light text; they now follow the theme, as do
  scrollbars and checkboxes.
- **Resetting a single shortcut no longer gives one key to two actions.**
  If another action has taken the entry's default key, the reset button
  now warns, as picking a key does, and *Reassign* moves the key back.
  Duplicates already saved are cleaned up when the app starts.
- **The schema-aware tree follows the version a message declares.** A
  message whose MSH-12 carries extra components (`2.3.1^ITA`) or a patch
  release BridgeLab has no catalogue for (`2.7.2`) showed v2.5's segments
  and fields in the tree, while validation used the declared release. The
  tree now shows the structure the message is validated against, and
  expanding a node no longer re-reads the whole catalogue.
- **A v2.7 or v2.7.1 message is no longer flagged as an unknown
  version.** The Field Inspector and the hover said MSH-12 `2.7` was not in
  HL7 table 0104, and explained `2.5.1` as "Release 1.5.1". The table now
  lists every release BridgeLab supports, with the right descriptions.
- **The listener keeps working with the Communication panel closed.**
  While the panel was closed the MLLP listener still acknowledged
  messages, but they no longer opened in a tab or reached the console, and
  reopening it showed an empty console and "0 received". Received messages
  are now handled whether the panel is open or not, and the panel shows the
  running listener, its console and the settings it was started with.
- **The listener console counts every message, not only the last 200.**
  The outcome chips were counted from the rows the console keeps, so after
  12 AE and 288 AA they read "AE 0". The counts now cover every message
  since the console was last cleared, and the console says when only the
  last 200 rows are kept.
- **SOAP accepts XML files that start with their own declaration.** A CDA
  or FHIR XML file beginning with `<?xml …?>`, or with a byte-order mark,
  was put into the SOAP Body as it was, and the envelope was not valid
  XML. The file's own declaration and byte-order mark are now left out,
  with the default envelope and with a custom template.
- **Exports save a name typed without an extension on Linux.** Export
  JSON, Export CSV, the XSD dialog's Save as and the batch validation CSV
  failed with "forbidden path" when the name was typed without its
  extension, and nothing was written. The file is now saved with the
  extension added, as 2.0.0 intended, after asking if that file already
  exists.
- **Run all no longer passes a FHIR case that was not fully checked.** A
  FHIR resource declaring a profile that is not installed, or of a type no
  installed package defines, was marked "All expectations met". The Test
  Case Library now marks it *not checked*, with the reason, and counts it
  apart ("4/8 passed, 1 not checked"), as `bridgelab-cli test` does.
- **Plugin packs with heavy patterns no longer stall BridgeLab.** Each
  pattern was compiled again for every rule on every validation, so a pack
  of a few hundred long `\w{300}`-style rules delayed startup and Reload by
  twenty seconds, and every validation as long. Patterns are now compiled
  once when the pack loads, packs load without holding back the window (a
  validation started meanwhile waits for them), and a pattern too large or
  slow to compile is named under its pack.
- **Plugin rules on a lower-case segment now work, and mistakes are
  listed.** A rule written for `"pid"` never fired. Segment names now match
  in any case, and Settings → Plugins and the CLI list rules with a
  malformed segment name, field 0 or component 0, and packs with an empty
  id or name.
- **FHIR validation checks the JSON array shape.** An element that can
  repeat written as a single value (`"name": {…}`), or a single-valued one
  written as an array (`"gender": ["male"]`), validated clean in F6 and
  `bridgelab-cli validate`, though FHIR servers refuse both. Each one is
  now an error that names the element (JSON only: XML has no arrays). A
  profile that narrows an element to one value does not change its shape:
  `Patient.name` stays an array.
- **FHIRPath decimals from the resource keep their precision.**
  `precision()`, `lowBoundary()`, `highBoundary()` and `toString()`
  ignored the trailing zeros of a decimal read from a JSON or XML
  resource: for a `valueQuantity.value` of 6.30, `precision()` gave 1 and
  `lowBoundary()` 6.25, where the literal `6.30` gives 6.295. They now use
  the digits as written, and a value with more than 17 digits is no longer
  shown as `1.2345678901234567e+19`.
- **FHIRPath lists of hundreds of terms work.** A list of codes
  (`Patient.gender in ('c0' | … | 'female')`) or a chain of `or`
  alternatives was refused from its 64th term as "nested more than 64
  levels deep", in the FHIRPath panel, the CLI and custom FHIR rules. A
  list joined by operators now counts as one level up to 4,096 terms;
  real nesting (parentheses, function arguments) stays limited to 64
  levels.
- **Opening a file can no longer take the app out of memory.** A file up
  to 16 MB opens at once, one up to 64 MB after a question, and a larger
  one, or a device or named pipe, does not open; a message names the size
  and the limit. A session tab whose file has grown past a limit comes
  back empty with the reason, instead of crashing the app at every start.
- **Large messages ask before they slow the window down.** Pasting more
  than 16 MB of text now asks first, as opening a file that size does, and
  more than 64 MB is refused: a 20 MB paste kept the window busy for about
  six seconds and took several GB. Sending a message over 10 MB by MLLP,
  HTTP or SOAP asks first too, since many receivers refuse one that large,
  BridgeLab's own listener included. Received messages that open in tabs
  by themselves stop at 16 MB in a burst as well as at 20 tabs, so a run
  of 10 MB messages cannot fill the memory; the others wait in the console.
- **The HL7 parser takes far less memory on files of many short
  segments.** 10 MB of short OBX segments went from about 1.1 GB to about
  430 MB. The published memory figures now say what was measured and for
  which kind of message.
- **Right-clicking no longer opens the webview's own menu.** It opened on
  the status bar, the panels, the menu bar, the banners, the welcome screen
  and Settings, with Back, Forward and Reload; with "Restore open tabs on
  startup" off, Reload dropped every unsaved tab without asking. In text
  fields WebView2 showed its own browser menu (Emoji, password import,
  "More tools"). It no longer opens anywhere: Cut, Copy and Paste keep
  their keys, the editor, tabs and tree keep their own menus, and anything
  else that would reload the window while unsaved work could be lost asks
  first.
- **The Communication panel opens showing all its settings.** It opened at
  the height of the other bottom panels, so the connection and send fields
  needed a scroll or a resize every time. It now opens tall enough for its
  content (up to most of the window), and a scrollbar appears only if you
  make it smaller. The empty connection profile is shown as "—" instead of
  the literal text "\u2014".
- **F1 always shows the manual.** With the manual open, F1 did nothing
  visible, and after the manual window was closed a first F1 could do
  nothing either. F1 now brings an open manual to the front, or opens it.
- **Closing the main window ends BridgeLab, the manual included.** With
  the manual (F1) open, closing the main window left BridgeLab running with
  only the manual: the MLLP listener stayed active, and a double-clicked
  .hl7 or a new launch showed nothing until the manual was closed.
- **A file whose name is not valid UTF-8 no longer stops BridgeLab.** On
  Linux, double-clicking a file named in Latin-1, or one in such a folder,
  ended the app before any window appeared. BridgeLab now starts and says
  that the file cannot be opened because of its name, and `bridgelab-cli`
  reads such names when the shell passes them to `validate`, `info` and
  `test`.
- **BridgeLab starts even when its database cannot be opened.** A damaged
  or locked database, a full disk or a data folder without write access
  ended the app at startup without a word (on Windows nothing was shown at
  all). BridgeLab now starts without it and says so, naming the file and
  the reason; the editor works, but session tabs, recent files, history,
  profiles, test cases and preferences are not kept until the cause is
  fixed. The file is never deleted or overwritten.
- **Saving keeps a file's ACL and extended attributes.** Save replaced the
  file with a new one that lost its access control list and extended
  attributes (macOS Finder tags among them); on Linux this could give the
  owning group access it did not have and lock out the users the ACL
  named. They are now carried over; on Windows the file keeps its ACL,
  attributes and alternate data streams. This covers Save, Save As, test
  pack and rule pack export, and the CLI's `--output`.
- **Save As offers the right file type for FHIR resources.** FHIR JSON and
  XML tabs were offered only "HL7 Messages (*.hl7)". Save As now offers
  FHIR JSON, FHIR XML or HL7 to match the document, with All Files, and on
  Linux a name typed without an extension gets one, after asking if that
  file already exists.
- **Links open in your browser or mail client, and nothing else can
  replace the window.** A middle click on the e-mail address in About or
  in the manual, or the webview's own "Open Link", replaced the window
  with "The URL can't be shown"; Ctrl+click and "Follow link" on a URL in
  the editor did nothing. Web and e-mail links now always open outside
  the app, and the window never loads anything but BridgeLab's own pages.
- **A burst of received messages no longer buries the window in tabs.**
  The listener opens at most 20 tabs while nobody is at the window; the
  rest stay in the console and History, and one notice counts them.
- **FHIRPath date arithmetic far past the year 9999 no longer closes the
  app.** Adding a very large number of days, weeks or seconds to a date
  crashed; years and months wrapped, and date-times stopped at 292 years.
  A result outside the years 1 to 9999 is now empty, as an integer
  overflow is.
- **A FHIRPath expression can no longer exhaust memory.** One string an
  operation builds holds at most 16 MB, and one evaluation builds at most
  about 512 MB in all; past either limit the panel and rule packs report
  an error naming the limit.
- **Requests to this computer no longer go through the proxy.** With a
  proxy set, in the system settings or in `HTTPS_PROXY`, HTTP-tool and SOAP
  requests to `localhost`, `127.0.0.1` or `::1` were sent to the proxy.
  They now always go direct. The manual explains which proxy settings
  BridgeLab reads; proxy auto-configuration (PAC, WPAD) is not read.
- **A refused certificate is reported as such.** The HTTP tool and SOAP
  showed the same "Connection failed" for an untrusted, expired or
  wrong-name certificate as for a closed port, and activation said the
  license server could not be reached. They now say what happened, in the
  user's language; activation explains that the server's certificate is
  not trusted, usually because of a company proxy whose root certificate
  is not installed, and still offers the offline key.
- **A slow FHIRPath expression or FHIR rule stops instead of running for
  hours.** Criteria nested in criteria multiply their work: a 500-byte rule
  pack kept Validate, the rules builder's Test and `bridgelab-cli validate`
  busy for hours. One evaluation now does at most 50 million steps and runs
  at most 60 seconds; past that, the FHIRPath panel, the CLI and the rule
  say "The expression takes too long to evaluate". The rules of one
  validation share twice that budget; when it is spent, the remaining rules
  are not run and one error says how many checks were left out. Rules that
  resolve references in a large Bundle are also much faster.
- **Validating no longer stops open, save and the FHIRPath panel.** FHIR and
  HL7 v2 validation ran on the threads every other command shares, so a few
  presses of Validate with a slow rule pack left opening, saving and the
  FHIRPath panel unanswered. Validation, the rules builder's Test and FHIR
  package installs now run on their own threads.
- **Installing a named pipe as a FHIR package no longer stalls BridgeLab.**
  A folder, device or named pipe is now refused at once, as when opening a
  file, and a package file over 256 MB is refused.
- **The MLLP listener no longer spends seconds of CPU on one large
  message**: the end of a frame is now searched only in the bytes each read
  adds.
- **`bridgelab-cli` finds every file a `**` pattern reaches on Linux.** A
  file whose name is not valid UTF-8 was skipped without a word by
  `"**/*.hl7"` and by patterns with a wildcard folder, and the run could
  exit 0 without checking it. Such files and folders are now matched at
  any depth.
- **Smaller fixes.**
  - *HL7 v2:* saving keeps mixed and trailing line endings exactly, also
    after undo and redo, and lines added to a pasted one-line message end
    with CR on every system; Batch anonymize keeps each file's line endings.
    Text that looks like a fold chip is no longer replaced by another
    field's content on save. MSH-9 completion no longer doubles the message
    code. The standard-structure rows appear with any component separator,
    and MSH-11 is explained in v2.3 messages. A missing MSH-9 counts as one
    error, and segment numbers in validation count from 1. Interpretation
    reads results such as "<5" and "1:128". Plugin rules check values with
    HL7 escapes resolved, and a `not_empty` rule fires when its segment is
    missing.
  - *FHIR:* a property written twice is reported, and so is FHIR XML
    outside the FHIR namespace or a narrative `div` outside the XHTML
    namespace. A profile declared for another resource
    type is reported and not applied (a DomainResource profile on a
    Bundle, Binary or Parameters included). The Bundle view, `resolve()`
    and the dangling-reference check follow a relative reference only to
    the entry on the referring entry's own server; when that server is not
    known (a `urn:` entry), only to a resource the Bundle holds once, and
    the check names a reference that matches different resources. An Encounter's status shows once. FHIRPath converts metric
    prefixes and concentrations (`1 'mmol/L' = 1000 'umol/L'`). The FHIR
    rules editor speaks your language, and a pattern error says why.
  - *Communication:* a reply that is not HL7, an ACK whose MSA-2 names
    another message, or an AA whose MSA-2 is empty when the message sent
    has an MSH-10, is no longer shown as accepted, and History lists it
    under No ACK. MLLP, HTTP and SOAP send HL7 v2 as the CLI does: the last
    segment ends with CR, and blank lines are not sent as empty segments.
    HTTP Basic authentication sends user and password in UTF-8. A bad
    header, URL or unfollowed redirect is named with the reason instead of
    "builder error". An empty "Listen on" means this computer only, a bad
    port or read timeout is explained before Start, port 0 listens on a
    free port and shows which one, `[::1]` counts as this computer only,
    a link-local IPv6
    address with its zone (`fe80::1%3`) can be listened on, and an idle
    connection is closed after the read timeout with an ordinary console
    row.
  - *Tools and plugins:* masked test-pack export changes only cases that
    hold personal data, and keeps their line endings; a birth or death date
    given as a year alone is masked to 1900. Export JSON/CSV proposes the
    right file name for tabs such as "ORU^R01 v2.5.1". Copy Truncated
    Message cuts at the fold threshold set in Settings. Pack import
    replaces a creation date that is not RFC 3339 with the import time. A
    plugin pack with no rules no longer takes one of the three Community
    slots, adding a pack while the app is closed no longer switches off one
    in use, and an unreadable `.state.json` is reported and kept as
    `.state.json.broken` (then `.broken.1`, `.broken.2`…) instead of being
    reset. FHIR, anonymization and
    batch results say when packs were left out by the limit.
  - *CLI:* folder names in patterns ignore case, and hidden files such as
    macOS `._name.hl7` are skipped unless the pattern starts with a dot;
    named pipes and process substitution are accepted. `--fhir-packages`
    reads `.JSON` in any case and names every file it ignores. `send`
    refuses input that is not HL7 v2, `xsd` accepts a whole MSH-9 such as
    `ADT^A04^ADT_A01`, and `to-json` and `anonymize` say when the input is
    a FHIR resource.
  - *Interface:* Close All Tabs returns to the welcome screen, and with no
    tab open the status bar shows no parse state or cursor position. Sizes
    in questions and in the status bar use the interface language's
    decimal separator. "Untitled"
    tabs follow the interface language. Copy commands say when nothing was
    copied. A large restored tab shows that it is loading. The Field
    Inspector shows the full length of a cut value and can open a long
    segment whole. The recent list and test-case export keep names with
    backslashes on Linux and macOS, and a dropped web link is reported as a
    link. Plugin warnings, the plugin-limit note and licence feature names
    are translated.
  - *Platforms:* on Linux without xdg-open or gio, links and Open plugins
    folder say what is missing and show the address or folder. A
    `policy.json` that cannot be used is named with the reason in Settings
    → Privacy, in the interface language, and the manual says where the policy variables must be set
    on each system. Windows writes a hard-linked file in place on save.
    Linux keeps every file when several are opened at once on a first
    start, and without a D-Bus session a second window says it cannot
    reach the first instead of overwriting its saved tabs. A zeroed or
    "uninitialized" `/etc/machine-id` no longer gives several machines the
    same hardware ID; licences activated before keep working, and
    activation says when the ID is based on the computer and user name.

### Security
- Bundled components move to their patched releases: SQLite 3.54.1
  (rusqlite 0.41, RUSTSEC-2026-0459; the history database uses the
  write-ahead log the advisory concerns), the updater's `zip` 9.1.3
  (RUSTSEC-2026-0367/0368/0369/0429/0548), Tauri 2.12
  (GHSA-w28w-mhc8-qvjv) and its file-system plugin's scope check,
  `rustls-webpki`, `webpki-roots`, `webpki-root-certs`, `tokio` and
  `rustix`. `quinn-proto` and `quinn-udp` are locked but not compiled
  (HTTP/3 is off) and are updated too. The CLI lockfile follows.
- SvelteKit 3 closes GHSA-3r8g-jcqq-3p5j, GHSA-6cf5-gc4q-fm3x,
  GHSA-pfhg-q3qv-9q6r and GHSA-27mw-82g8-phjj; 2.70.4 had closed
  GHSA-rqp5-r3wg-vg35 and GHSA-mw6w-2fmv-pvw3. None of them reached the
  app, which has no server-side routes, form actions or remote
  functions. Build and test tooling (devalue, source-map-js, Vite,
  Vitest) is on patched releases as well.
- **A save no longer leaves the message readable by other users.** The
  new text sat, while a file was being saved, in a temporary file next to
  it that every local user could read, whatever the file's own
  permissions, and an interrupted save left it behind. The temporary file
  is now readable by its owner only, and the next save in the folder
  removes the leftovers of interrupted saves.
- **A field value can no longer add links or images to the editor
  hover.** A coded field containing a backtick could put a link with any
  text, or an image, into that field's hover; values are now always shown
  as written.
- **The CLI no longer passes escape sequences to the terminal.** `send`
  printed the MSA-1 of the reply as received, so a hostile peer could
  clear the screen, retitle the window or make a rejection read "ACK AA";
  plugin-pack rule ids and file names, FHIR package file names, a
  message's MSH-18 character set and command-line values reached standard
  error raw too. All of it now goes through the same escaping as the rest
  of the text output, and JSON and JUnit output escape DEL and the C1
  controls.
- **One peer can no longer stop the MLLP listener or fill the computer's
  memory.** A failed accept (for example "too many open files" after a
  peer opened about a thousand connections) ended the listener for good
  while the panel still said "Listening", and connections, the memory of
  messages still arriving and the time a message could take had no limit.
  The listener now serves at most 64 connections at once, messages still
  arriving may hold 64 MB in all, and a message must arrive within 2
  minutes of its first byte (or within the read timeout if that is
  longer). A failed accept is reported and retried, and if the listener
  stops anyway the panel shows it stopped, with the reason. Ordinary test
  traffic never comes near these limits.
- **The request history no longer keeps a password from a URL that does
  not parse, or a token from the fragment.** Both are now replaced by
  `***`, and so are `subscription-key` and other service key parameters.
  History rows written by earlier versions are cleaned once at start.
- **A crafted FHIR package can no longer take gigabytes of memory during
  the install.** A long-name or PAX header entry was read whole before any
  size check (a 3 MB package declaring a 3 GB name took 6.4 GB). Such an
  entry over 64 KB now refuses the package before any of it is read, and
  no more than the package may hold (1 GB) plus 64 MB is ever
  decompressed.
- A trial record in the format written before 1.3.0 is accepted only
  when it dates from before 1.3.0; a newer one is treated as tampered.
- **On Windows, `policy.json` must belong to Administrators.** It is
  honoured only when the file and its folder belong to Administrators or
  SYSTEM, so a standard user can no longer lock settings for everyone.
- **Check for Updates opens only BridgeLab's own releases page.**
- **Session IDs in a URL are masked.** A `;jsessionid=` in the path and a
  `PHPSESSID` parameter count as authentication (Pro) and are masked in
  History.
- `cargo audit` reports no vulnerability in the three lockfiles. What it
  still lists has no fix BridgeLab can take: `glib` 0.18
  (RUSTSEC-2024-0429, an unsound iterator BridgeLab does not call; the fix
  is in 0.20, which Tauri's Linux toolkit does not use yet) and crates
  marked unmaintained with no successor release (`chrono`,
  RUSTSEC-2026-0543; `proc-macro-error`, RUSTSEC-2024-0370; `zbus_names`,
  `zvariant` and `zvariant_derive`, RUSTSEC-2026-0370/0371/0372). All of
  them come through Tauri or its plugins, except `chrono`, which the app
  and the CLI use for timestamps. A yanked `async-executor` release is
  replaced. `pnpm audit`, development tooling included, reports no
  advisory.

## [2.0.0] — 2026-09-30

A summary of the fixes, grouped by area, is in [docs/releases/2.0.0.md](docs/releases/2.0.0.md).

### Added
- **More editor settings.** Settings → Editor now also sets where word
  suggestions come from (this message, every open message, or none), the
  highlighting of other occurrences of the word under the cursor,
  clickable links and sticky scroll. The manual describes the editor
  settings.
- **Share test cases as a pack.** The Test Case Library has *Export…*
  and *Import…*: the cases in view (all, or those matching the search)
  go into one `.bltests.json` file to send to a colleague or keep in
  Git, and come back with a preview that says, before anything is
  written, which cases are new, already there (skipped) or different
  from yours (keep yours, replace, or keep both). Cases keep their id,
  so re-importing a pack only brings in what changed. Before an export
  BridgeLab lists the HL7 v2 cases whose PHI fields hold data and the
  FHIR cases it cannot check field by field; with Pro the HL7 v2
  messages can be masked in the exported file only. Every edition; an
  import respects the Community limit of 10 test cases, all or
  nothing. The format is documented in
  [`docs/TEST_CASE_PACKS.md`](docs/TEST_CASE_PACKS.md).
- **CLI: four new commands and standard input.** `bridgelab-cli test`
  runs test case packs and reports JUnit for CI; `fhirpath` evaluates an
  expression on a FHIR resource; `send` delivers a message over MLLP and
  exits non-zero unless the ACK is AA/CA; `xsd` exports the schema of the
  Community set of messages. Every command that reads one message accepts
  `-` for standard input.

- **Sample messages.** *File → Sample Messages* (and a button on the
  welcome screen) opens thirteen complete, realistic HL7 v2 messages —
  ADT admission, registration, update, discharge and merge; ORU results
  with a twelve-result blood count and a metabolic panel; ORM orders;
  SIU, MDM, DFT, VXU and an ACK — in v2.3, v2.5 and v2.5.1, with a
  version filter and a preview, each opening in a new tab. Unlike the
  templates they are finished messages; every one validates clean, and
  patients and data are fictional.
- **Segment grid.** *View → Segment Grid* (Ctrl+Shift+G), or *Show all
  OBX in a table* on a segment in the tree, opens a bottom panel with
  every occurrence of one segment type as a table — one row per
  occurrence, one column per populated field, named after the message's
  HL7 version, coded values with their meaning. A row filter narrows it,
  and clicking a cell selects that field in the editor. Every edition.

### Fixed
- **Sample messages in your language.** The names, descriptions and
  categories of the sample library stayed in English in the Italian,
  French, Spanish and German interface; they are now translated (a
  sample the translations do not know keeps its English text), and the
  search matches both.
- **Anonymize and Validate no longer crash on names such as Lindström.**
  A value whose 8th byte fell inside a multi-byte character — 李小龍,
  田中太郎, 김민준, Lindström, Østergård, a city of Västerås — stopped the
  timestamp check half way through a character: the app closed and the
  CLI exited 101 (a JUnit report was left empty, a batch stopped). Such a
  value is now simply not a date.
- **BIG-5, GB 18030-2000 and KS X 1001 are decoded.** These table 0211
  names were read as Windows-1252 without a word; in Big5 a byte of a
  character can be `|`, so fields shifted and `anonymize` left the birth
  date in clear. They now decode as Big5, GB18030 and EUC-KR in the app
  and the CLI. A charset BridgeLab cannot decode (CNS 11643-1992, the
  ISO 2022 Japanese sets, UTF-16/32 without a byte-order mark) is
  reported: the app warns when opening the file, batch validation and
  batch anonymisation refuse it, and the CLI exits 1 with the reason. A
  message that declares UTF-8 but is not UTF-8 is reported too, and is
  written back as UTF-8. Latin-1 and ASCII aliases such as `cp819`,
  `iso-ir-100` and `ansi_x3.4-1968` are encoded as Latin-1 and 7-bit
  ASCII, not Windows-1252.
- **`bridgelab-cli send`**: a message with characters the wire charset
  cannot hold is refused before anything is sent (exit 1), as in the
  app; it went out with `?` in their place and exited 0. A UTF-16 file is
  sent in the charset its MSH-18 declares, else UTF-8 (it went out as a
  UTF-16 frame and the AA was not recognised), in the app too.
  `--timeout` must be 1 to 86400 (0 timed out at once) and its help names
  the send phase; a reply with no MSA is reported as not an ACK.
- **`bridgelab-cli anonymize` on a terminal** prints UTF-8, one segment
  per line: a Latin-1 file failed on a Windows console and showed U+FFFD
  on Linux. Pipes and `--output` keep the source charset.
- **CLI reports.** Control characters from a message or an ACK are shown
  as `\xNN` in text output instead of reaching the terminal; JUnit keeps
  tabs and line breaks in attributes; HL7 v2 reports carry the
  `PLUGIN-CAP` note the app shows; `test` and `batch` report a FHIR
  resource that was not fully checked as *not checked* (JUnit
  `skipped`), not as a pass; a folder argument points to `batch`, XML
  that is not FHIR says so, a file name that is not UTF-8 is matched and
  an unreadable folder in a pattern is reported; long paths in `info`
  keep their file name.
- **Plugin packs.** A pack with no rules under its key (`"rules"` for
  `"validation_rules"`) loaded as an empty pack in silence; it now shows
  a warning naming the unknown key. A pattern that does not compile keeps
  its reason ("unclosed character class"), not just "regex parse error".
  The CLI no longer creates folders or records packs in the app's plugin
  state.
- **Masked test case packs** can fail plugin rules that check a PHI
  field's format; the export option, its done message and
  TEST_CASE_PACKS.md say so.
- **Interface text.** Settings and the status bar speak of folded fields
  ("Parser & Folding"), the View menu labels the panel toggle
  "Validation", and tooltips, placeholders and errors left in English
  are translated.
- **A refunded or revoked license now ends as the refund policy says.**
  A license activated online was checked with the server only in its last
  14 days, and a revoked code kept Pro until the license expired (never,
  for a license without an expiry). The app now re-checks an online-
  activated license at start-up once a week (once a day near expiry, as
  before); when the server answers that the code was revoked, the license
  is set aside, the server's message is shown in the notice banner and
  the app runs as Community. An unreachable server, or any other answer,
  changes nothing. Offline keys are not affected.
- **Lighter and faster with many and large messages.** Every parse kept a
  full copy of the message in memory for the rest of the session (each
  auto-parse while typing, too), and every tree, grid or validation lookup
  copied the whole message; parses nobody shows are now released and the
  rest are shared. The session no longer rewrites every tab's text on each
  autosave (a large unedited file is read back from disk at restore), and a
  restored session loads only the active tab at start; the others load when
  first shown. With ten messages open, three of them 2-5 MB, the app uses
  about half the memory it did, and a restored session opens in under 3 s.
- **Each tab keeps its own undo and redo history.** Switching tabs replaced
  the editor text and wiped the history; each tab now keeps its own editor
  model, with its caret, scroll position and history, and switching back
  costs no re-highlighting.
- **FHIRPath types of choice elements.** `ofType()`, `is` and `as` on a
  choice element go by the type in its name, so
  `Observation.effective.ofType(dateTime)` finds an `effectiveDateTime`
  that holds only a day (it was taken for a date and dropped), and
  `value.ofType(string)` no longer matches a `valueDateTime`. Rules written
  this way no longer report valid resources, and SearchParameter-style
  expressions such as `Condition.onset.as(dateTime)` work.
- **FHIRPath `resolve()`.** A reference resolves only to a resource of the
  type it names (`Practitioner/123` no longer finds `Patient/123`), an
  absolute URL only to the entry with that exact fullUrl, and
  `Patient/1/_history/2` to Patient/1. `#id` finds the resource contained
  in the Bundle entry the reference sits in. A custom FHIR rule on a Bundle
  entry resolves references to the other entries, as the FHIRPath panel
  does on the whole Bundle, instead of reporting them as missing. Resolving
  every reference of a 3000-entry Bundle takes a moment instead of two
  minutes, and the FHIRPath panel no longer freezes the window while it
  evaluates.
- **FHIR XML with any spelling of the namespace.** A resource whose root
  declares `xmlns='http://hl7.org/fhir'` (single quotes) or
  `xmlns = "…"` is recognised as FHIR XML whatever its type, instead of
  being read as a broken HL7 message. FHIR JSON and XML saved as UTF-16
  (Notepad's "Unicode", PowerShell 5.1 redirects) open as FHIR, in the app
  and the CLI.
- **Stricter FHIR primitives.** Dates that do not exist (2019-02-29,
  2020-02-30T10:00:00Z) are errors, a resource id is checked as an id (at
  most 64 letters, digits, `-` and `.`), and empty strings, arrays and
  objects, which FHIR JSON does not allow, are reported instead of passing.
- **Extensions on primitive values.** FHIRPath reads a primitive's
  extensions and id from its `_name` sibling, so
  `Patient.birthDate.extension(url)` finds a birth time in JSON and in
  XML. The validator checks those siblings too: an extension without a
  url, an unknown element or a value that is not an object is reported
  instead of passing.
- **FHIRPath panel and Bundle visualizer in your language.** Their labels,
  buttons, counts and messages follow the language setting (they were
  English only), and the visualizer shows real arrows instead of a literal
  `\u2192`. The manual describes the visualizer's two panes and the
  FHIRPath panel's *Recent* chips as they are.
- **Bundle visualizer references.** A `#id` reference to a resource the
  entry contains is no longer listed as dangling (only one to an id that is
  not contained is), and `Patient/1/_history/2` or a relative reference to
  an entry whose fullUrl ends in it links to that entry.
- **An R5 package no longer changes how R4 resources are checked.**
  Installing a package with R5 definitions of the core resources made them
  the base for every resource, so valid R4 resources got R5 errors. The
  base stays the newest definition of the built-in core's release (R4, or
  R4B when installed); the R5 ones answer only when asked for by version.
  The manual now says that validation follows R4, and its *FHIR
  validation* paragraph no longer claims that declared profiles are not
  checked or that `Patient.identifier` is required.
- **Out-of-date parse results are marked.** When an edit leaves the text
  unparseable (a trailing comma, say), the tree, the status bar and the
  FHIRPath panel kept answering from the previous version without a word;
  the status bar and the FHIRPath panel now say the text does not parse and
  that what they show comes from the last version that did.
- **FHIRPath integers.** Integer `+ - * div mod` are exact, and a result
  beyond FHIRPath's 32-bit Integer (`2147483647 + 1`) is empty, as the
  specification says, instead of a number rounded through floating point
  or stuck at the largest value (which the app and the CLI also printed
  differently).
- **FHIRPath dates.** Adding years to 29 February gives 28 February
  (`@2016-02-29 + 1 year` was the impossible 2017-02-29), as adding months
  already did. A date literal that does not exist (`@2015-02-30`,
  `@2015-13`) is an error, and `'2015-02-30'.convertsToDate()` is false.
- **HL7 editing: large messages, navigation, find, insert.** The tree
  draws only the rows on screen, so a message or log with thousands of
  segments no longer freezes the window; arrow keys move through it, and
  an edit keeps what was expanded and selected (the Field Inspector shows
  the new value). A repeating field lists each repetition. Clicking a
  validation issue selects the segment or field in the editor and the
  tree; the report follows later edits, or says it is out of date. Find
  and Replace All open the folded fields that match, so no match inside a
  folded note is missed or left behind, and a chip is never rewritten.
  Blank lines between segments no longer shift Show in Editor, grid
  clicks or Show Segment in Tree, which also picks the right MSH field
  and goes down to the component. Copy Segment copies the full line, not
  the chip. Insert segment lands at its place in the standard structure
  (not after a later ROL or NTE), uses the message's own separators and
  can be undone. An edit followed quickly by a tab switch is still
  parsed, and a message with another field separator is parsed as you
  type.
- **Opening HL7 files.** Blank lines, spaces, a byte-order mark or MLLP
  framing before MSH, UTF-16 files (saved back as UTF-16) and FHS/BHS
  batch files open and parse; any other file that does not parse opens as
  text with the reason. A segment code such as `PIDX` is reported instead
  of being read as `PID`. The same file reached through a symlinked folder
  opens once.
- **Validation and tree details.** The length rule applies to each
  repetition. The tree, the grid and editor hover describe an unknown
  version like the validator does (2.7.2 as 2.7). The grid's ellipsis
  marks only values it cut. The Field Inspector shows a component's own
  definition, a segment's field count and, for rows the message lacks,
  the schema without a made-up value.
- **Save.** A save keeps the file's owner and group; a hard-linked file,
  a file whose owner cannot be kept, or a writable file in a read-only
  folder is written in place, and a symlink to a missing file creates
  that file instead of being replaced.
- **Session and memory.** Turning session restore off deletes the saved
  tabs. An open file's text is no longer held twice. The documented
  memory figure is the backend's; the whole app, web view included, uses
  about 1.2 GB on Linux with a 10 MB message open. On macOS the menus
  show ⌘ shortcuts.
- **Opening files: macOS Finder, relative paths, missing files.** On
  macOS a double-click or *Open With* in Finder now opens the file (it
  only brought the app forward). A relative path given on the command
  line, or by a second launch, is resolved in the folder it was typed
  in, not BridgeLab's; a file that does not exist is reported instead
  of being ignored. The same file reached through `..` or, on Windows,
  a different letter case no longer opens a second tab. A Recent Files
  entry whose file is gone can be removed from the message, and the
  list keeps the last 30 files.
- **Files changed by another program.** When you come back to the
  window, or open the file again, BridgeLab says which open files were
  changed or deleted on disk and offers to load the new version. Save
  asks before overwriting a newer file or recreating a deleted one. At
  launch, a restored tab without unsaved edits shows its file as it is
  now.
- **Keyboard.** App shortcuts work with the cursor in the editor (Ctrl+L
  and Ctrl+K did nothing there). The shortcut editor refuses keys
  without Ctrl or Alt and the reserved F1, captures Ctrl+F and Ctrl+G
  even when opened from the editor, and lists the editor's own keys
  read-only. Ctrl+R no longer reloads the window on Windows. The
  editor keeps each tab's cursor position across tab switches and
  restarts.
- **Edit menu and Tools menu.** Undo, Redo, Cut, Copy and Paste in the
  Edit menu act on the editor or text field you were in (Copy used to
  empty the clipboard). Export JSON / CSV asks where to save. Tools
  commands on a tab with no parsed message, or on the wrong kind of
  document, say so instead of doing nothing or showing "Message not
  found".
- **Settings.** Auto-parse on/off and its delay, smooth scrolling and
  bracket pair colours now take effect and are kept; the unused *Max
  open messages* setting is gone. Out-of-range numbers are brought into
  range on save. Escape closes Settings and About.
- **Smaller things.** About no longer says "free for non-commercial
  use" (the core is MIT, free for commercial use too). The FHIR packages
  and rules dialogs show "Close" instead of a raw key; Word Wrap,
  Render Whitespace, tab names, licence types and a few more labels are
  translated; the status bar says "1 segment", and "elements" for FHIR
  resources; Expand All no longer marks the tab modified. The Sample
  Messages buttons stay inside the dialog at the minimum window size,
  and a few light-theme colours have more contrast. The manual's
  shortcut table and Session settings location are corrected.
- **Crafted input can no longer crash the app.** FHIRPath `decode('hex')`
  on text with accented letters aborted BridgeLab, and a FHIR XML document
  nested thousands of elements deep overflowed the stack; the first now
  returns nothing and the second is refused with a clear error (more than
  128 levels, the limit FHIR JSON already had). A FHIRPath expression
  nested more than 64 levels deep (thousands of parentheses, or a sum of
  thousands of terms) is refused with an error instead of closing the app,
  in the FHIRPath panel, the CLI and custom FHIR rules; a rule pack whose
  FHIRPath does not parse, or whose pattern does not compile, is listed
  with a warning in Settings → Plugins when it loads.
- **MLLP listener: every message on a connection, nothing half-received.**
  The listener took one message per connection and hung up (and two
  messages in one packet became one); it now serves each framed message in
  turn until the sender closes or goes idle. A message over 10 MiB was cut
  and answered AA; it is now refused with AR and an error in the console,
  and a frame that is not HL7 is answered AR instead of AA.
- **MLLP: charsets, line endings and ACKs as the manual says.** The
  listener and the sender default to a new *Auto* encoding: received
  messages are decoded in the charset MSH-18 declares, else UTF-8, else
  Latin-1 (a Latin-1 message came in as "M�ller" and was answered
  AA), and a message goes out in the charset its MSH-18 declares, else
  its file's, else UTF-8 (a file saying 8859/1 was sent as UTF-8). A
  message with characters the charset cannot hold is not sent. Segments
  go on the wire ending with CR, as from the CLI, also in HL7 v2 bodies
  sent over HTTP or SOAP (LF or CR LF from the editor went out as they
  were). ACKs, the listener's and Generate ACK's, mirror the message: its
  separators, sender and receiver swapped, trigger event, processing ID,
  version and charset, and an MSH-10 of their own (they were `P`, `2.5`
  and shared one MSH-10 per second). The header is found after a
  byte-order mark or blank lines and read with any field separator, and
  the result label reads MSA-1, commit-mode codes included.
- **MLLP listener: Stop closes open connections**, which went on being
  received and acknowledged until they went idle; a message just over
  10 MiB whose end came in the same read is refused like a longer one.
- **History as documented.** Messages received by the listener are
  logged; each entry shows the target (host:port or URL), the size, and
  the full request and response (cut past 256 KB); the newest 100 are
  kept and older ones deleted, and the list shows all of them. An HTTP
  4xx/5xx answer is logged with its code instead of "FAILED". Passwords
  and API keys stored in the history by older versions are removed at
  the first start.
- **HTTP: credentials of any kind need Pro.** Any header whose name
  suggests a key, token, secret, signature or session (such as
  `Ocp-Apim-Subscription-Key` or `X-Goog-Api-Key`), an HTTP auth scheme
  in any header, and keys or tokens in the query string (`access_token`,
  `api_key`, `sig`…) now count, not just eight header names; their values
  are redacted in the history. GET and DELETE no longer send the active
  message as a body unless one is typed, a response is read in the
  charset its Content-Type declares, and a URL with user:password is no
  longer reported as redirected.
- **SOAP: templates keep WS-Security and WS-Addressing**, which a custom
  envelope template silently dropped; they go into its Header, and a
  template with no SOAP Envelope and Body is refused. The CR segment ends
  of an HL7 payload are written as `&#13;`, so XML parsing no longer
  turns them into LF.
- **More PHI is masked.** PID-2, PID-21, the merge segment's prior
  identifiers and name (MRG-1/2/3/4/7) and NTE comments join the built-in
  catalogue.
- **Cleared data is really gone.** Clear saved session, Clear history and
  deleting a connection profile left the text readable in the database
  file; deleted rows are now overwritten, the write-ahead log is emptied,
  and an existing database is compacted once. On Linux the database is
  readable by its owner only.
- **HTTP and SOAP requests stay where you send them.** Redirects are
  followed only on the same server (or from http to https); a redirect to
  another server is shown with its target instead of re-sending the message
  and its API key there, and the result names the URL that answered. The
  SOAP client follows no redirects (a 307 re-posted the WS-Security
  password). Responses over 50 MB are cut and say so.
- **Smaller hardening.** CSV export neutralises cells starting with
  `= + - @`, like the batch export. A FHIR package with a file over 64 MB, or
  more than 1 GB unpacked, is refused as soon as the archive says so, without
  holding it in memory, and installing runs off the window's thread. Only
  StructureDefinitions are parsed; one whose JSON would expand to millions of
  values, or that fixes an element to a value over 64 KB, refuses the
  package, so a small crafted package can no longer take gigabytes of
  memory during the install or at every launch after it. The manual window gets only the permissions it
  needs. The .deb names TECHEMV SRL as maintainer and ships the licence.
- **Renaming the computer no longer costs the trial or the license.** The
  hardware ID was a hash of the host name and the user name: one start under
  another name expired the trial for good, and a paid license showed
  "License expired". The ID now comes from the operating system's machine
  identifier (Windows MachineGuid, macOS IOPlatformUUID, Linux machine-id),
  hashed with SHA-256. Licenses, offline keys and trials bound to the old ID
  keep working; renewals and Deactivate use the ID the seat was taken with,
  so no second activation is used up. A trial bound to another ID keeps its
  start date instead of expiring, and a clock that was ahead on the first
  start no longer expires it. On Windows the license and trial files move
  from the roaming to the local AppData, so a roaming profile no longer
  carries one PC's license to another.
- **A license that no longer applies can be removed.** Deactivate is offered
  for an expired license, one bound to another computer or one that no
  longer verifies, and the banner says which it is (and can be closed):
  Community keeps working. The trial banner says "1 day", not "1 days".
- **Links to the e-mail address no longer blank the window on Linux.** Every
  `mailto:` and web link, in the app and in the manual, opens in the mail
  client or browser.
- **Licensing and privacy details.** A machine `policy.json` with a
  byte-order mark (as PowerShell writes it) or `"true"` as a string is now
  honoured. Activation, renewal and usage statistics trust the operating
  system's certificates too, so they work behind a company's TLS-inspecting
  proxy, and a proxy or server error page is reported as such instead of
  "no internet access". Community HTTP requests can no longer carry
  credentials in the URL or in API-key or cookie headers, and credentials
  are removed from the request history. Importing a test-case pack that only
  replaces existing cases works over the Community cap. The update check
  toggle is unticked until the first-run question is answered, and Help →
  Check for Updates makes only the one documented request. The manual,
  privacy page, README, SECURITY.md and TEST_PLAN now match the app
  (licence-server contacts, telemetry fields, edition tables, banner
  buttons).
- **FHIRPath on the wrong kind of tab.** The FHIRPath panel opens only on
  a FHIR tab (it said "Message not found: …" on an HL7 v2 message) and
  says why otherwise. `conformsTo()` says it is not implemented rather
  than that profile packages are not loaded, and the CLI README shows how
  to pass an expression that starts with `-`.
- **A custom FHIR rule's id is shown.** Findings from FHIR rule packs carry
  the rule's `rule_id` in the validation panel (instead of "FHIR") and in
  the CLI's text and JSON output (instead of an empty string), so CI can
  filter by it.
- **The FHIR rules builder keeps what it did not write.** Save keeps the
  keys it does not use (`$schema`, an owner, a comment or ticket on a rule),
  and refuses, instead of overwriting, when `user-rules.json` changed on
  disk while the builder was open. Two rules with the same id and a
  pattern that does not compile are refused before they are saved. When
  the pack is switched off in Settings → Plugins, or left out by the
  Community limit, the builder says so (Test used to say "Rule fires" while
  F6 ran nothing).
- **The FHIR rules builder no longer wipes a rule file it cannot read.**
  When `plugins/fhir/user-rules.json` had a typo or a byte-order mark, the
  first Save replaced it with the builder's rules alone: hand-written rules,
  name and id were lost. Save now refuses and leaves the file alone; a
  byte-order mark is accepted. Closing the builder with unsaved rules asks
  first, and *Test* on a Bundle lists the values it matched in the entries.
- **Plugin packs: switched off means off everywhere.** The on/off choice is
  saved in the plugins folder, so the CLI honours it too, and it belongs to
  one pack: switching off a validation pack no longer switches off a PHI
  pack that shares its id (which left those fields unmasked). Two packs in
  one folder with the same id: the second is refused, listed with the
  reason, and none of its rules run (it used to run anyway, and Settings →
  Plugins showed no pack at all), and a newly added pack no longer displaces one in use. A
  refused fourth pack shows as off, with a message naming the limit, and a
  validation report says when packs you switched on were left out by the
  cap.
- **Plugin validation rules check what they say.** A repeating field is
  checked one repetition at a time, components follow the message's own
  separator, lengths count characters, and a pattern that does not compile
  is reported on every run instead of passing silently. Patterns are
  compiled once per run and validation no longer runs on the window's
  thread: 20 rules on a 5000-OBX message took 13 s and froze the app.
- **Plugin PHI masking is exact.** A PHI field on MSH masked the next field
  and field 0 replaced the segment name; repetitions were merged into one
  value and a `$` component separator was ignored. A field named by two
  packs is masked once at the stronger level, `phi_rules` in a pack outside
  `anonymization/` are applied instead of dropped, a misspelt sensitivity
  masks fully, and long numbers keep their length.
- **Plugin loading is robust and says what it skipped.** Packs with a
  byte-order mark or a `.JSON` extension load; a named pipe or an oversized
  file in the folder is reported instead of hanging startup. Settings lists
  each pack's warnings (unknown severity or sensitivity, broken pattern,
  unmaskable field), and the CLI names on standard error the packs it did
  not load or left inactive. The CLI reads PHI sensitivities as the app does.
- **A paste right after an edit no longer shows the previous message's
  tree.** The parse of the edit, running half a second later, overwrote the
  pasted message's result, and could even land in another tab after a tab
  switch. A background parse now updates only its own tab, and only while
  the tab still holds the text it parsed.
- **Pasting into a search box or a form field no longer replaces the
  open message.** A paste anywhere outside the editor went to a
  window-level fallback that overwrote the whole tab (tree search, MLLP
  host, licence key, FHIRPath expression), with no undo. Fields now get
  their own paste; pasting outside any field fills an empty tab or opens
  a new one, never over an existing message.
- **Closing a tab with unsaved changes asks first** (Ctrl+W, ×, middle
  click, Close Others, Close All). Without session restore, closing the
  window asks too.
- **The session keeps the last edits and survives a slow start.** Closing
  the window within a second of typing lost those keystrokes; the session
  is now written when the window closes. On a slow start the autosave of
  the still-empty tab set could delete the saved session before it was
  restored.
- **Restored tabs show their own message.** After a restart the tree,
  status bar and tools of the active tab could show another tab's message.
- **A failed save no longer destroys the file.** Saving truncated the file
  and then wrote it, so a full disk left a cut-off message; files are now
  written to a temporary file and swapped in only when complete (Save,
  Save As, test-case pack export, FHIR rule packs).
- **Saving a message with a long field no longer destroys it.** The
  editor held the truncated view of a message (`{...5144 bytes}` in place
  of a base64 attachment), and Save, Save As and the saved session wrote
  that view to disk: a 5 KB report became 233 bytes. The editor now
  always holds the whole message. Long values are *folded* on screen
  instead: a base64 attachment, a long note or a JSON `data` string shows
  as a compact chip such as `⟨Base64 · 5.1 KB⟩`, separators and the other
  components still visible. Click a chip (or Alt+Enter next to it) to
  expand it, *Fold This Field* / *Fold All Long Fields* to fold again, and
  the status-bar badge expands them all. A chip moves as one unit, copying
  copies the full content, and the fold threshold in Settings → Parser now
  takes effect.
- **Saving keeps the segment terminators.** A file with CR between
  segments came back with CRLF after any edit, and lost its final CR even
  without one; the tab also showed as modified right after opening. The
  editor now gives the text back with the line ends the file had.
- **Insert segment from the tree goes where it belongs again.** Right-
  clicking a greyed standard segment and choosing *Insert* put its
  skeleton on line 1, above MSH, which broke the message; it now lands
  after the segment that precedes it in the standard structure.
- **F1 opens the manual even when the editor has focus.** Monaco took F1
  for its command palette. The palette is still there, on
  Ctrl+Shift+P (Cmd+Shift+P on macOS) and in the editor's context menu.
- **An anonymized message validates clean.** Dates were masked to
  `00000000`, which the new date check reports; they are now masked to
  1900-01-01 with the original precision.
- **ISO-8859-1 is real Latin-1.** It was handled as Windows-1252, so `€`
  and typographic quotes went out as control bytes in a message that
  declares `8859/1`; they are now written as `?`, like any character the
  charset cannot hold. Choose windows-1252 to keep them.
- **Files in ISO-8859-1, Windows-1252 and the other legacy charsets.**
  The app refused them, and the CLI read them as garbage: `anonymize`
  and `to-json` turned whole segments into `<invalid utf8>` and still
  exited 0, and `send` corrupted accented characters and reported the
  ACK as a success. A file that is not UTF-8 is now read in the charset
  its MSH-18 declares, or as Windows-1252 when MSH-18 is empty, in the
  app (open, batch validation, batch anonymisation) and in every CLI
  command. Save, `anonymize` and batch anonymisation write it back in the
  same charset; `send` without `--encoding` transmits in it. A UTF-8
  byte-order mark no longer makes the CLI reject a message. The table
  0211 charsets read are ASCII, the ISO 8859 parts, UTF-8, BIG-5,
  GB 18030-2000 and KS X 1001; see below for the ones that cannot be
  decoded.
- **Sending in a legacy charset never writes `&#NNN;` any more.** A
  character the chosen encoding cannot hold was sent as an HTML-style
  reference that corrupted the field; such a message is now not sent at
  all, in the app and in `bridgelab-cli send`, and the characters are
  named (Save still writes them as `?`). *ASCII* now means 7-bit ASCII. `bridgelab-cli send` refuses an unknown `--encoding`
  instead of silently sending UTF-8.
- **Data types are checked as the manual always said.** Only SI and an
  8-digit DT were checked, so a birth date of `19801399`, a timestamp
  of `2024-01-01 12:00` or a numeric result of `abc` validated clean.
  Numbers (NM), dates (DT), timestamps (TS/DTM) and times (TM) are now
  checked for format and against the calendar and the clock, OBX-5 as
  the type OBX-2 declares, each repetition on its own. They are warnings,
  so no valid message changes verdict. A second MSH in the same text,
  which the manual also listed, is now reported too.
- **FHIR XML behaves like the same resource in JSON.** XML primitives
  were read as strings, so a valid Patient with `<active value="true"/>`
  failed validation ("must be a boolean"), `Patient.active = true` was
  false, a Quantity value could not be compared, and the
  `Observation.value.ofType(Quantity)` example in the CLI README returned
  nothing. A single `<profile>` in `meta` was not read as the list it is,
  so the profile it named was never applied, and an XML test case could
  pass against the profile it violated. XML is now typed from the FHIR R4
  definitions the app carries: booleans, integers and decimals as in
  JSON, and every repeating element as a list — in the app, the CLI and
  test packs alike.
- **The CLI no longer passes a CI run it did not check.** A path or glob
  that matches no file is reported and exits 1 in `validate`, `info` and
  `test`, even beside files that do match (a file named with glob
  characters is read as it is, a file matched twice is read once, `-`
  twice is a usage error). `batch` matches extensions in any case and
  with or without the dot (`HL7`, `.hl7`, `hl7,txt`), follows symbolic
  links, lists files in name order, reports unreadable entries, gives each
  file's issues in `--json`, and exits 1 when no file was checked. An
  empty test pack, or an `expected_validation_result` other than
  `valid`/`invalid`, is an error instead of a pass. A `--fhir-packages`
  folder that is missing or holds no readable package is named on stderr
  and in every FHIR result; in JUnit, resources whose profiles were not
  (all) checked are `skipped` with the reason instead of passing, test
  cases are named by their full path, and control characters no longer
  break the XML. `--format` and `--strict` take only valid values
  (`--no-strict` exists), and a closed pipe (`| head`) ends the CLI
  quietly instead of a panic.
- **Expected type `ADT^A01` matches `ADT^A01^ADT_A01`.** In the Test Case
  Library and in `bridgelab-cli test` only the components the expectation
  gives are compared, so the message structure v2.3.1+ adds as MSH-9.3 no
  longer fails a case; an expected result is read in any case.
- **HL7 parsing is linear on CR-only and LF-only files.** Each segment end
  was searched separately for CR and for LF, scanning to the end of the
  file for the one it did not use: a 17 MB message took almost two minutes instead of
  a second.
- **Field lengths count characters**, not UTF-8 bytes, so accented names
  are no longer reported over the limit. A missing MSH-10 or MSH-12 is
  reported once (as the required-field error), and an MSH-12 version
  BridgeLab has no catalogue for gets an info note (MSH-005) naming the
  version it was validated against.
- **MLLP send no longer hangs on a peer that stops reading.** The response
  timeout now bounds the write too (as "no progress for that long"), in
  the app and the CLI. `bridgelab-cli send` sends a file of several
  messages as one frame per message, each acknowledged, and does not take
  an ACK whose MSA-2 names another message as an acceptance.
- **CLI output files are written atomically** (`anonymize`, `to-json`,
  `xsd -o`): a failed write keeps the existing file, the input included,
  and the error names the path. Anonymized output ends with a CR and shows
  one segment per line on a terminal.
- **JSON that is not a FHIR resource says so.** `package.json` or a FHIR
  file with a syntax error is reported as "Not a FHIR resource" or
  "Invalid JSON … at line 1 column 37" instead of "Message does not start
  with MSH", in the app and the CLI. The FHIR "version" shown for a
  resource is no longer its `meta.versionId`, and a resource whose only
  profile findings are "declared but not installed" is no longer labelled
  as checked.
- **Documentation**: the pre-commit hook in the CLI README handles commits
  without HL7/FHIR files, file names with spaces or accents, and non-FHIR
  JSON; the Linux requirements are stated as they are (the app needs glibc
  2.35+, the CLI glibc 2.34+; the site said 2.31+); `send` exits 0 on AA
  or CA, as the manual and site now say.

- **Anonymization masks every personal field of the segments it covers.**
  The catalogue missed the insured's and guarantor's dates of birth,
  the insured's address, the IN2 SSN, the next of kin's business phone and
  contact person, the patient's birth place and death date, the visit
  number and more: they stayed in the output while the dialog said
  "Anonymized", and a message whose only PHI sat there was reported as
  having none. It now has 89 fields after the HL7 v2.5 definitions of PID,
  PV1 (visit numbers), MRG, NK1, GT1, IN1 and IN2, plus NTE comments and
  free-text (TX/FT) OBX results; the dialog, Batch anonymize, the CLI and
  "Mask personal data" in a test pack export share it. An identifier keeps
  its assigning authority and type (`000000^^^HOSP^MR`), so masked v2.3
  messages no longer fail the PID-3 length check, and a date or
  timestamp with fractional seconds or a UTC offset is masked to a valid
  1900-01-01 of the same shape instead of `REDACTED`. "No PHI" now says it
  covers the fields BridgeLab checks, not free text elsewhere, and is no
  longer shown in green. Low masking counts characters, not bytes (`Zoë`
  no longer gets a stray `...`). The manual's sensitivity examples, the
  README, the site and the CLI README give the real catalogue.

- **Batch anonymize and "Save all to folder" never replace a file.** A
  file of the same name already in the output folder was overwritten
  without a word, and a symlink or hard link there let the masked copy
  land on a selected original. Both now create each file exclusively: a
  name already taken is reported on its row (Batch anonymize) or listed
  as not saved (the generator), and the file is left as it is. Batch
  anonymize shows output paths without the Windows `\\?\` prefix.
- **Test-message generator**: the visit number is in PV1-19 (it was in
  PV1-18, which gave a length warning from the tenth message on), and a
  seed that is not a whole number from 0 to 2^53−1 (`-1`, `1.5`, `1e20`)
  gets a clear message instead of a raw error.

- **macOS: Cmd+Q asks about unsaved tabs and saves the session.** The
  standard Quit item (Cmd+Q) ended the app without the window's close
  request, so unsaved tabs were dropped without asking when session
  restore was off, and the last keystrokes were lost when it was on.
  *BridgeLab → Quit BridgeLab* is now the app's own item: it closes the
  window the way its close button does (prompt, final session save) and
  quits once the window has closed. Quitting from the Dock or by logging
  out still ends the app directly; the session autosave (under a second
  behind) covers it when restore is on.

- **A read-only file is not replaced on Linux and macOS.** Since saves
  became atomic, Save, test pack export, FHIR rule packs and every CLI
  `--output` replaced a write-protected file (`chmod 444`) without a
  word, while Windows refused. Every OS now refuses with an error that
  names the file as read-only, and the file stays as it was.
- **CLI patterns ignore case.** `validate "g/*.hl7"` skipped `B.HL7` and
  `c.Hl7` and still exited 0; patterns now match names in any case on
  every OS, as the app and `batch --extension` do.

- **Windows: deleting one folder no longer restarts the Pro trial.** Both
  copies of the trial record had ended up in `%LOCALAPPDATA%\BridgeLab`;
  the second copy is now kept in `%APPDATA%\BridgeLab` (and the
  uninstaller's data purge keeps it). The old copy is still read and
  kept, so a running trial is neither restarted nor shortened by the
  upgrade.
- **Windows: the hardware ID is read through the registry API.** It came
  from the output of `reg.exe`, which the "Prevent access to registry
  editing tools" policy blocks; the licence then read as bound to another
  computer. The ID itself is the same as before.

- **macOS: shortcuts are shown with ⌘.** Settings → Shortcuts and the
  manual's shortcut table said "Ctrl+O" while the menus said ⌘O, and
  listed the editor's Replace as Ctrl+H (⌘H hides the app), Redo as
  Ctrl+Y and Go to Line as Ctrl+G (⌘G is Find Next). They now show ⌘, ⌥
  and ⇧, and the editor's real macOS keys: ⌘⌥F, ⌘⇧Z and ⌃G.

- **Anonymize, Export JSON/CSV and Copy Truncated work on the text in
  the editor.** With auto-parse off they used the last parse, so after
  replacing the message the dialog listed, and masked, the previous
  patient. The text is now parsed first; text that does not parse, or is
  no longer an HL7 message, says so, and switching tabs meanwhile cancels
  the command instead of applying it to the other tab. *Compare messages* loads restored tabs that were not shown yet (one
  side of the diff was empty), and FHIRPath on an HL7 v2 tab no longer
  talks about the Bundle Visualizer.

- **Manual: the XSD licensing note matches the files.** It said every
  generated XSD carries a header acknowledging HL7®; the files have had
  no comment header since they were aligned with the namespace-less
  layout Astraia expects. The note now says so.

- **Exports.** CSV files start with a UTF-8 byte order mark, so Excel
  shows `Müller`, not `MÃ¼ller` (Tools → Export CSV and the batch
  validation report); a negative number such as `-2.3` stays a number
  instead of getting the formula guard `'`. Export JSON and the CLI's
  `to-json` list fields in message order (MSH-2 before MSH-10). On Linux
  a file name typed without an extension in a save dialog gets it (`.json`,
  `.csv`, `.xsd`, `.bltests.json`), asking first when that file exists.
- **Templates**: MSH-7 and the other timestamps are local time with the
  UTC offset (they were UTC with no offset, hours off), MSH-10 is unique
  per message rather than per second, the SIU^S12 and MDM^T02
  templates validate without errors (SCH-6/16/20 filled, TXA-12/17 in
  their fields), and the template list shows names, descriptions and
  categories in the UI language.
- **Test Case Library**: the search also looks in the message text and
  the expectations, as the manual says; *Updated* is shown in local time
  (it was off by the UTC offset); and a hand-written pack with an empty
  category is no longer "Differs" on every re-import.

- **Smaller fixes.** Tools → Export message schema as XSD opens on a free
  message for Community users instead of an upgrade error. Dropping a
  folder on the window says it is a folder, not "File not found". App
  commands answer the main window only (the manual window could call
  them). The manual no longer calls Copy Truncated Message "safe for
  email" (it copies patient data as it is), and says that only the
  Windows `.exe` setup asks about update checks, not the `.msi`.
- **Documentation**: macOS 11 or later with Safari 16.4 is required (the
  interface needs Safari 16.4; the DMG said 10.15), the AppImage has no
  `.hl7` file association, the privacy page and FAQ say where the local
  database keeps session tabs, the communication history and test cases
  (on Windows in the roaming AppData), and the test plan covers Windows 10
  and macOS 11/12.

### Changed
- **Every package carries the Business Source License.** The installers'
  licence page (Windows NSIS and MSI) now shows the MIT licence followed
  by the BUSL 1.1 text of the `pro/` directories, with its Additional Use
  Grant; every package installs the same text as `LICENSE.txt` next to
  the app, and the `.deb` and `.rpm` also put it in
  `/usr/share/doc/bridgelab/` (`LICENSE-pro`, `LICENSE-pro-ui`). Before,
  only the MIT licence and a pointer to the source repository were
  shipped. The installer page shows it one paragraph per line, so the
  text fits the box instead of breaking every line twice. The BUSL grant
  now names the site's *Terms of Sale & EULA* instead of "Terms of
  Service".
- **`bridgelab-cli info`** reports `parsed` (read as HL7 v2 or FHIR)
  apart from `valid`, which now means no error from the built-in checks;
  `valid: true` used to mean only that the file parsed.
- **Documentation matches the product.** The privacy page and FAQ say the
  history keeps full requests and responses (latest 100, up to 256 KB
  each, listener messages included) and list the landing page's requests
  to GitHub and FastSpring and the order attribution tag. The landing page,
  ROADMAP and manual no longer describe truncated editor text, live plugin
  reload, a right-click Field Inspector, Z-segment packs for the
  inspector or a team test case library "coming soon". The XSD is
  described as the v2.xml layout without its namespace. The README's
  licence section says what the BUSL directories hold (the SOAP client)
  and that a build without them is not a Community-only build. The manual
  in all five languages names menus and settings as the interface does.
- **The CLI is documented as free.** It never read a licence, and batch
  validation, PHI masking and installed FHIR packages already worked in
  it; the docs said it "behaves as the Community edition". They now say
  what it is: free, with two Community limits kept on purpose — active
  plugin packs, and the XSD export (full catalogue in Pro).

## [1.8.1] — 2026-09-25

### Added
- **IT can force the usage statistics off for a whole machine**, like
  the update check: `BRIDGELAB_DISABLE_TELEMETRY=1`, or
  `"disable_telemetry": true` in the machine `policy.json`
  (`%ProgramData%\BridgeLab\`, `/Library/Application Support/BridgeLab/`,
  `/etc/bridgelab/`). Nothing is sent then, whatever the user ticked, and
  Settings → Privacy shows the box locked with the reason.

### Changed
- **The MLLP listener listens on this computer only by default**
  (`127.0.0.1` instead of `0.0.0.0`). Starting a listener no longer opens
  a port to the whole network; to receive a feed from another machine,
  choose *Accept connections from other machines* (or type `0.0.0.0` or
  an interface address) under *Bind*. A hint under the field says which
  of the two is in effect.

### Fixed
- **The manual opens with its content on every platform.** *Help →
  Manual* (F1) loaded the manual in its own window from a temporary
  in-memory address created by the main window; on Linux that window
  opened empty. The manual is now a page of the app itself, loaded the
  same way on Windows, macOS and Linux, with the same contents,
  shortcuts table and language.

### Security
- **A content security policy for the app window.** Until now nothing but
  the code itself kept the webview from contacting any host. The policy
  allows only the app's own scripts, styles, fonts and workers, and
  network requests only to the app's backend and `api.github.com` (the
  update check); anything else is refused by the webview. Licensing and
  the opt-in statistics run in the native backend and are unaffected.

## [1.8.0] — 2026-09-24

### Added
- **Buying a license from inside the app.** Until now the app only said
  "contact info@techemv.it" — the Pro and Enterprise cards in the
  activation dialog read *Contact us*, and the "requires a Professional
  license" prompts pointed at the activation dialog. The online store
  was reachable only from the trial banner's *Compare plans*, and that
  landed on the top of the page. Now *Help → Buy a License…*, a *See
  prices & buy* button on the Pro and Enterprise cards, a *See prices*
  button on every upgrade prompt, and *Compare plans* all open the
  pricing section of the website, where the checkout runs. Each link
  carries `utm_source=app` and the entry point as `utm_medium`, which the
  landing passes on to the order, so sales can see where a purchase
  started. E-mail stays for invoices, purchase orders and quotes.
- **New versions are announced at startup.** Once a day, a few seconds
  after launch, BridgeLab asks GitHub for the latest release and, when it
  is newer, shows a banner with *Download* (the release page), *Skip this
  version* and a close button — no dialog, nothing installed
  automatically. The request is an anonymous GET to `api.github.com`
  with nothing about the user, the machine or the files; offline it is
  skipped silently. Nothing is requested before the user decides: the
  Windows installer asks during setup, and every other install asks once
  in a banner at first start (*Yes, check* / *No*; closing it asks again
  next time). The answer lives in *Settings → Privacy → Check for new
  versions at startup*; the privacy policy and the manual describe it. *Help → Check for Updates* shares the same code.
- **Choosing about the update check before it ever runs, and turning it
  off for a whole site.** The Windows installer asks, the first time,
  whether BridgeLab may check for new versions (*Yes* is the default;
  silent installs are not interrupted); the answer becomes the Settings
  preference. Administrators turn the check off for every user of a
  machine with `BRIDGELAB_DISABLE_UPDATE_CHECK=1` or a `policy.json`
  (`{"disable_update_check": true}`) in `%ProgramData%\BridgeLab\`,
  `/Library/Application Support/BridgeLab/` or `/etc/bridgelab/`; the
  Settings checkbox then shows as locked, naming where the policy came
  from.

### Changed
- The privacy policy now states that a license activated online repeats
  its activation request in the background, at most once a day, from 14
  days before expiry, to pick up a renewal — it said only that the
  software never needs to contact the server again.

### Fixed
- **"Delete the application data" on Windows uninstall left BridgeLab's
  data behind.** The option removed only the WebView2 profile
  (`%APPDATA%\com.bridgelab.app`); the database — preferences,
  communication history with message previews, test cases, open tabs —
  plugins, FHIR packages and the installer's answer stayed in
  `%APPDATA%\BridgeLab`. The uninstaller now removes that folder too when
  the box is ticked (never during an update), keeping only
  `license.json`, so a reinstall stays licensed (free the seat of an
  online activation with *Deactivate* first if the machine is leaving),
  and the trial files, so uninstalling does not restart the trial.
- **The macOS `.app.tar.gz` updater bundles were still uploaded with
  1.7.0**, although `createUpdaterArtifacts` is off in `tauri.conf.json`.
  The release workflow now repeats the setting on the `tauri build`
  command line, tells the action not to build a `latest.json`, and no
  longer hands the updater signing key to the build — without a key no
  signed updater bundle can be produced, so a regression fails the job
  instead of quietly re-adding the assets.

## [1.7.0] — 2026-09-22

### Security
- `quick-xml` 0.36 → 0.41 (RUSTSEC-2026-0194/0195: quadratic attribute
  checking and unbounded namespace allocation on crafted XML — the FHIR
  XML parser and the SOAP client read untrusted documents), `rustls`
  0.23.38 → 0.23.45 (RUSTSEC-2026-0285), and `plist` 1.8 → 1.10 so the
  copy Tauri pulls in moves off the vulnerable `quick-xml` too. The
  `bridgelab-cli` lockfile follows. `cargo audit` reports no advisories
  on either.

### Added
- **Every coded value now says what it means.** The 394 HL7 value
  tables (about 5,000 codes) ship with the app, imported from the same
  MIT-licensed source as the message catalogue, and each version's
  catalogue records which table every coded field and component draws
  from — 16 hand-written tables before, mapped to 14 fields. The tree
  shows the meaning next to the value (`M — Male`, `ADT — ADT message`,
  `F — Final results`), including components (MSH-9.2 from the
  event-type table, PID-3.5 from the identifier-type table); hovering a
  field in the editor explains its code, and auto-completion in any
  coded field offers the whole table instead of the three fields it used
  to know. The Field Inspector lists the table for the selected field
  *or component* and now distinguishes an HL7-defined table (`ID`
  fields: a value outside it is non-standard, warned) from a
  user-defined one (`IS` fields: suggestions, never warned) — the old
  "value not in table" warning fired on user-defined tables too.
- **Field metadata for every standard segment, per version.** The
  hover, auto-completion, Field Inspector and validation used to read a
  hand-written list of 15 segments that was the same for every HL7
  version; they now read the full catalogue of the version the message
  declares, so RXA-5 has a name, PID-8 in a v2.1 message has a v2.1
  definition, and the built-in validation checks required fields and
  lengths for every segment the standard defines, not just those 15.
  Expect a few more findings on messages that were "clean" before: an
  ORU without OBX-11, a PV1-16 holding free text.
- **ACK filters with counts** on the listener console and the send
  history: AA / AE / AR / no ACK / errors (failed), each chip showing
  how many rows match, so "AE 12" out of 300 stands out before anyone
  scrolls. An MLLP send now records the ACK code the receiver answered
  with (MSA-1) and shows it as a badge on its history row — a send that
  reached the peer and got an `AE` back is "OK" at the transport level
  and a rejection at the application level, and the row now tells the
  two apart.

### Changed
- **What Community gets of plugins is now stated everywhere the same
  way.** The README, the landing page, `docs/PLUGINS.md` and the manual
  (five languages) all say it: every pack kind — HL7 v2 rules, FHIR
  rules, PHI fields — and every check type runs in every tier; the only
  cap is 3 packs active at once in Community (10 saved test cases),
  unlimited in Pro. "Plugins (limited)" and "Plugin packs (basic)" read as
  if the rules themselves were cut down. The manual's plugin chapter also
  gained the `fhir/` folder it had been missing.
- **A release now ships 12 assets instead of 19, about 450 MB instead of
  1.4 GB.** The five per-language MSIs are one `en-US` MSI — the
  installer language only affects the installer's own dialogs, the app
  is multilingual either way, and the NSIS `setup.exe` already carries a
  language selector; the MSI stays for managed deployment. The two
  macOS `.app.tar.gz` updater bundles were meant to go: nothing consumes
  them — release artifacts are not signed, there is no `latest.json`, and
  *Help → Check for updates* has always fallen back to comparing against
  the latest GitHub release, which it still does. (They still appeared on
  the 1.7.0 release; see *Unreleased*.) The AppImage no longer
  bundles GStreamer, which BridgeLab never used: 78 MB instead of 91 —
  the rest is the WebKitGTK and GTK stack it carries to run on any distro.

## [1.6.0] — 2026-09-17

### Fixed
- **A Bundle was validated as a Bundle and nothing else.** The built-in
  FHIR checks ran on the root resource only, so a message Bundle whose
  Observation had no `status` reported two notes about the Bundle itself
  and ✗ 0 ⚠ 0 — the opposite of what was true. Every entry and every
  `contained` resource is now checked as the resource it is, reported
  under its path (`entry[3].resource.status`). With a profile package
  installed, each entry is also validated against its own
  `meta.profile`, not just its base type.
- **Bundle rules the specification states are now checked**: every entry
  carries a fullUrl (a POST request excepted); a persistent fullUrl agrees
  with the resource's own type and id — while a `urn:uuid:` fullUrl is
  the resource's identity and needs no id, so a message Bundle written
  the NHS/IHE way stays clean; fullUrls are unique outside history
  bundles; and every Reference inside the Bundle resolves — to an entry's
  fullUrl, a `Type/id`, or a `#contained` — with a warning in message,
  document, transaction, batch and collection bundles and a note in a
  searchset, which may legitimately return part of a graph. A document
  may not reference outside itself.
- **`resolve()` did not follow `urn:uuid:` references.** FHIRPath's
  `resolve()` matched only `Type/id`, so in a message Bundle — where every
  reference is another entry's `urn:uuid:` fullUrl — it found nothing.
  An entry is now reachable by its fullUrl as written.
- **A missing profile hid every other FHIR finding.** When `meta.profile`
  named a profile that was not installed, the validator reported that and
  stopped — the base definition never ran, so a misspelled element in the
  same resource went unreported. The missing profile is still reported;
  the remaining checks now run alongside it.
- **A version pin in `meta.profile` was ignored.** `…/StructureDefinition/X|1.2.0`
  validated against whichever `X` was installed, and with two versions of
  a package installed the one that won was decided by load order. A pinned
  canonical now resolves to exactly that version; when it is not installed
  the report says so and names the versions that are, instead of quietly
  substituting one. An unpinned reference, and the base definition of a
  resource type, use the newest installed version.
- **Double-clicking a `.hl7` file did not open BridgeLab on Linux** —
  shipped in the 1.5.0 packages, recorded there.
- **A long FHIR path overlapped the message in the validation panel.**
  The location column was sized for `PID-5`; a Bundle finding's path
  painted over the text beside it. It now ellipsises past 280 px, with
  the full path in the tooltip. (Binaries rebuilt on the same tag.)

### Added
- **The FHIR R4 core is built into the binary.** Profile conformance
  used to need `hl7.fhir.r4.core` installed by hand before it did
  anything; the distilled index (about 200 KB compressed) now ships
  inside BridgeLab, so cardinality, element types, choice elements and
  unknown-element checks run against the base R4 definitions on a fresh
  install, offline, in every tier — nothing to download. The package
  manager lists it as built-in; a copy you install yourself replaces its
  definitions, a newer version outranks it, and implementation guides
  install on top as before (installing packages stays Pro). With the
  core always present, the hand-written Observation `status`/`code` and
  Patient `birthDate` checks were redundant with it and are gone — one
  defect, one finding; the gender value check stays, because terminology
  is the one thing the definitions do not carry.
- **Primitive values are checked for their lexical form** during profile
  conformance, with the specification's own patterns: `date`, `dateTime`
  (a time needs a time zone), `instant`, `time`, `code` (no stray
  whitespace), `id`, `oid`, `uuid`, URIs without whitespace, `positiveInt`
  and `unsignedInt` ranges. One check goes beyond the letter of the
  specification, on purpose: an endpoint — `MessageHeader.source.endpoint`,
  `destination.endpoint`, `Endpoint.address` — written without a scheme
  (`https//host`) is reported as a warning, because nothing can connect to
  it as written. It is confined to endpoints: the core package itself
  keeps bare type names in a `url`-typed extension, and those are fine.
- **`bridgelab-cli` is now the app's own validators, headless.** The old
  CLI was a separate, minimal reimplementation — structure and MSH checks
  only, nothing else — while the manual called it "the same validator".
  It is now a thin front-end over the library the desktop app is built
  on: the same version-aware HL7 v2 validation, the same FHIR checks with
  Bundle entries, references, the built-in R4 core and installed
  packages, the same plugin packs and PHI anonymiser. `validate` and
  `batch` detect HL7 v2 or FHIR per file; `--fhir-packages DIR` points at
  a provisioned package folder for CI and air-gapped sites. The CLI reads
  no licence and is built without the `pro` feature: it behaves as the
  Community edition, by construction. Binaries ship with every release as
  `bridgelab-cli-<target>`. Under the hood the library gained a `desktop`
  feature that holds everything needing a window, so the CLI compiles
  without Tauri or WebKit.
- `cargo run --example validate-fhir -- <file>` validates a resource
  headlessly the way the app does, including conformance against the
  installed packages.

### Changed
- **Activation dialog describes the tiers by what they gate.** "Basic
  MLLP/HTTP" and "full HTTP" are replaced with the actual split: MLLP send
  and HTTP GET are Community; the listener, HTTP write methods and any
  `Authorization` header need Pro. The welcome card for XSD export no longer
  carries a blanket PRO badge — four v2.5 messages export in every tier —
  and the manual's tier table gained the XSD row it was missing.

## [1.5.0] — 2026-09-12

### Added
- **FHIR profile validation against installed StructureDefinitions.**
  Until now `meta.profile` was listed and left unchecked — the official
  HL7 validator is a Java tool, and requiring a JRE would undo the point
  of an offline desktop app. BridgeLab now reads FHIR NPM packages
  directly and validates against their StructureDefinitions in Rust.
  - **Tools → FHIR profile packages…** installs a `.tgz`
    (`hl7.fhir.r4.core` for the base definitions, then national or
    site-specific implementation guides). Installing distils the package
    once — the R4 core is 4581 files — so startup reads a compact index
    rather than the archive.
  - Every FHIR validation then also checks **cardinality** (a required
    element missing, a `0..1` element repeating), **element types**,
    **choice elements** (`value[x]` must appear as exactly one of
    `valueQuantity`, `valueString`, … — a plain `value` or two forms at
    once is reported), **fixed values and patterns**, and **unknown
    elements**, which catches a typo like `genderr` or an element
    belonging to a different resource type.
  - Profiles declared in `meta.profile` are applied automatically when
    the defining package is installed; when it is not, the validator says
    so instead of quietly reporting a clean result. When profiles did
    run, the report says that too.
  - Terminology stays out of scope: a `required` binding can only be
    checked by expanding the ValueSet, so bindings are left unchecked
    rather than half-checked.
  - Verified against hl7.fhir.r4.core 4.0.1: its **4578 conformance
    resources** (definitions, value sets, code systems and search
    parameters; the package has no clinical examples) **validate with 15
    files reported, every one genuine** — 10 `SearchParameter` files that
    really do omit the required `base`, 4 ValueSets declaring a profile the
    core package does not contain, and `CodeSystem-v2-0550` whose codes
    carry a non-breaking space.
    `scripts/fetch-fhir-core-package.sh` sets the test up.
  - Installing a package requires a Professional license; packages
    already installed keep validating in every tier, so a lapsed trial
    never turns previously clean resources red.
- **Custom FHIR validation rules, with a builder.** The declarative plugin
  packs that already extend the HL7 v2 validator now cover FHIR too:
  `<config>/BridgeLab/plugins/fhir/*.json`. A rule is either a FHIRPath
  invariant that must hold (`identifier.exists()`, the way FHIR writes its
  own constraints) or a FHIRPath selector plus a check on the values it
  picks up — must be present, how many, matches a pattern, one of a list,
  contains text, length bounds. Rules run alongside the built-in checks on
  every FHIR validation, still with no code execution.
  - **Tools → FHIR validation rules…** (Pro) edits them in-app: it
    validates the FHIRPath before saving and can run a rule against the
    resource in the active tab, showing which values the selector actually
    matched. A rule scoped to a type the open resource is not says so
    rather than reporting a pass.
  - A rule scoped to `Patient` also fires for the Patients inside a
    Bundle, reported against `entry[n].resource.…`.
  - A rule whose FHIRPath fails to evaluate is reported as a finding
    instead of being silently skipped.
  - Reference pack: `examples/plugins/fhir/sample-fhir-rules.json`; schema
    in [docs/PLUGINS.md](docs/PLUGINS.md). Rules run in every tier under
    the existing plugin-pack cap — only the editor is Pro.
- **The FHIRPath evaluator now implements the FHIRPath 2.0 language.** It
  was a path walker that understood navigation, `[n]`,
  `where(field = 'value')` and a handful of functions; anything else
  failed. It is now a real tokenizer, parser and evaluator with the
  specification's full operator set and precedence, three-valued boolean
  logic, partial-precision date/time literals, quantities with unit
  conversion, `$this`/`$index`/`$total`, the `%resource` / `%ucum` /
  `%ext-…` constants, and around seventy functions — including `sort()`,
  `repeat()`, `aggregate()`, `iif()`, `ofType()`, the string and math
  libraries, `extension()`, `hasValue()` and `resolve()`, which follows a
  Reference to a contained or bundled resource.
  - Comparing values of different precision now returns the empty
    collection instead of a guess: `@2015-02-04 = @2015-02` is neither
    true nor false.
  - `trace('label')` passes its input through and shows what it captured
    under the result, so a long path can be inspected halfway along.
  - Errors name the problem — an unknown function, a missing bracket, an
    operator given a collection where it needs one value — instead of
    silently returning nothing.
  - Verified against the **official HL7 FHIRPath test suite**: 836 of the
    922 runnable cases pass. `scripts/fetch-fhirpath-suite.sh` downloads
    it and `cargo test --test fhirpath_suite` runs it. The remaining gap
    is `lowBoundary()`/`highBoundary()` (exact decimal arithmetic),
    compound units, and cases that need the StructureDefinitions loaded.
- **Three more HL7 versions in the schema catalogue: v2.1, v2.2 and
  v2.5.1.** v2.5.1 is the baseline most US interfaces are written
  against, and v2.1/v2.2 cover legacy feeds still in production. The
  catalogue now spans **10 selectable versions and 2,320 message
  structures** — XSD export, the schema-aware tree and the Field
  Inspector all read from them.

### Fixed
- **HL7 v2.7.1 exported v2.7 data under its own name.** The shipped
  v2.7.1 payload was a byte-identical copy of the v2.7 one. v2.7.1 is a
  technical-correction release of v2.7 and genuinely carries the same
  message definitions, so it is now declared an alias: it is marked
  `(= v2.7)` in the version dropdown, exports from the v2.7 catalogue,
  and no longer embeds a duplicate 2 MB payload in the binary.
- **Editor autocomplete and hover always described fields against HL7
  v2.5**, whatever version the open message declared. Both now read
  MSH-12 and look the field up in the matching catalogue, so a v2.3 or
  v2.7 message gets that version's field names, data types and lengths.
- **Double-clicking a `.hl7` file did not open BridgeLab on Linux.** The
  desktop entry claimed `application/hl7-v2`, but nothing on the system
  defined that type, so no file ever matched it. The `.deb` and `.rpm`
  now ship a shared-mime-info definition registering the type with a
  `*.hl7` glob and an `MSH|` content rule — the latter so a message saved
  without an extension is still recognised. The MIME database is rebuilt
  by the package manager on install.

### Changed
- **Windows installer artwork.** The NSIS sidebar and header images still
  carried the pre-1.0 bridge mark; they are regenerated from the unified
  About-style mark used by the app icon, the About dialog and the website.
  The app's web favicon (`static/favicon.*`) is aligned to the same mark.
- **Windows uninstaller icon.** The uninstaller window showed the generic
  NSIS icon in its title bar because no uninstaller icon was configured;
  it now uses the BridgeLab icon and the same header image as the
  installer.

## [1.4.1] — 2026-09-10

### Fixed
- **Tools → Compare messages… did nothing.** The client bundle was
  picking up Svelte's *server* lifecycle stubs for components importing
  from `svelte` (the Vite 5-era `@sveltejs/vite-plugin-svelte` 4 dropped
  the `browser` resolve condition under Vite 6), so the diff dialog threw
  on open instead of rendering. Upgraded the plugin to the Vite 6 line;
  the compare dialog now opens with the side-by-side diff of two tabs.
- **Field Inspector stuck on "Generating…" with FHIR documents.** The
  inspector kept the node selected in a previous HL7 tab (e.g. "MSH (0)")
  when switching to a FHIR tab, and waited forever for an HL7 v2 schema
  lookup that never runs for FHIR elements. The selection is now cleared
  on every tab switch, FHIR elements show their path with a clear note
  instead of a spinner, and the panel's loading label no longer borrows
  the XSD export's "Generating…" text.
- **FHIR files could not be opened from disk.** File → Open, a file
  passed on the command line / "open with", and the recent-files list all
  went through the HL7 parser, so a FHIR JSON or XML resource failed with
  "Message does not start with MSH" even though the open dialog offers a
  "FHIR Resources" filter. Files are now routed by content to the right
  parser.
- **Trial and license days rounded down.** A freshly started 14-day trial
  showed "13 days remaining" and a license expiring later today showed
  "0 days"; remaining days are now rounded up, and a license is treated
  as expired at its actual expiry instant instead of up to a day later.
- **FHIR tree nodes did not expand.** Clicking a container node of a FHIR
  resource (e.g. `name [2 items]`) asked the HL7 backend for its children
  and silently failed with "Message not found"; the tree now uses the
  FHIR command for FHIR documents.
- **FHIRPath results hidden.** In the default bottom-panel height the
  result list ended up in a 36-pixel box below the summary line, so the
  evaluated values were not visible without scrolling that box. Recent
  expressions now share the examples row, the results area keeps a
  usable minimum height and the panel scrolls as a whole.
- **Monaco JSON worker.** FHIR JSON tabs handed the generic editor worker
  to the JSON language service, which logged "undefined is not an object
  (evaluating 'require.toUrl')" and left JSON validation/formatting off.
  The JSON worker is now bundled and used for JSON models.

## [1.4.0] — 2026-09-01

### Added
- **SOAP client (Enterprise)**. New SOAP tab in the Communication panel
  for SOAP 1.1/1.2 endpoints (IHE-style middlewares, regional gateways,
  legacy hospital web services): envelope building with a default or
  custom template (`{payload}` placeholder), optional WS-Security
  UsernameToken and WS-Addressing headers, correct per-version content
  types, and response parsing with Body extraction and SOAP Fault
  decoding for both versions. Connection profiles and request history
  cover SOAP like MLLP and HTTP. WSDL import is planned as a follow-up.

### Changed
- **Dual-license layout**. The repository now carves out two directories
  (`src-tauri/src/pro/`, `src/lib/pro/`) under the Business Source
  License 1.1 for paid-tier feature implementations; everything else
  remains MIT, and all code published before this change stays MIT.
  Building with `--no-default-features` produces a Community-only binary
  without the BUSL directories.

## [1.3.1] — 2026-08-21

### Added
- **One-click license renewal pickup**. For licenses activated online, the
  License dialog gains an **Update license** button: it re-activates with
  your stored code (the seat is reused, never consumed twice) and shows the
  new expiry immediately — no more deactivate-and-re-paste. On top of that,
  within 14 days of expiry (or past it) the app silently picks a renewed
  expiry up by itself at startup, at most once a day, with every network
  failure ignored — fully offline installations notice nothing.

## [1.3.0] — 2026-08-20

### Added
- **Online activation codes**. Buy a license, receive a short code
  (`BL-PRO-XXXX-XXXX-XXXX`) by e-mail and paste it in the activation dialog:
  the app exchanges it once over HTTPS for a signed license bound to your
  machine — after that everything works offline, exactly like before.
  Offline signed keys remain available for air-gapped sites, and existing
  keys keep working untouched. *Deactivate* now also frees the seat on the
  license server (best-effort — local removal always succeeds).
- **Opt-in usage statistics (default OFF)** with a new
  **Settings → Privacy** section: a toggle, a "Show what is sent" preview of
  the exact JSON payload, and a "Send now" button. When enabled, BridgeLab
  automatically sends — at most once a day — usage counters plus app
  version, OS, license tier, a random installation ID and (for
  online-activated licenses) the activation code. The data is pseudonymous:
  no message content, file names, host names or personal data are ever
  sent, and nothing is sent at all while the toggle is off.
- **Pro trial extended to 14 days** (was 7) — a more realistic evaluation
  window for hospital integration teams. Extensions to 30 days remain
  available on request via info@techemv.it.

## [1.2.0] — 2026-08-03

### Added
- **Insert missing segments from the structure tree**. In the full standard-structure view, right-click a grayed expected-segment row → *Insert segment*: the segment's skeleton is added to the message at its standard position, with separators up to its last required field, and the message re-parses immediately.
- **Discover BridgeLab cards** on the welcome screen: four compact cards open the distinguishing features directly — test-message generator, anonymization, MLLP listener, XSD export — with PRO badges on the licensed ones.

### Fixed
- **Help → Check for updates now works**. It compares the installed version with the latest release and, with your confirmation, takes you to the download (in-app download and restart will activate automatically once release signing is enabled). The old menu entry silently did nothing — external links never opened from inside the app, which also silenced the trial banner's "Compare plans" link; both open in your browser now.

## [1.1.0] — 2026-08-03

### Added
- **Full standard-structure view**. With `View → Show standard fields` on, the Message Structure tree now also shows the segments the standard defines for the message type but that are absent from the message — grayed ghost rows at their standard position, annotated with group path, required/optional, repeating and choice status. Ghost segments expand into their complete field list, and composite fields expand into components (e.g. OBX-16 → XCN.1 ID Number, XCN.2 Family Name). Field placeholders inside present segments are now correct for every shipped HL7 version and expand into components too.
- **Open with / double-click integration**. BridgeLab registers the `.hl7` extension: double-clicking a file opens it in the running instance as a new tab (single-instance — no more second window), or starts the app with the file open. Multiple files dropped or opened land as tabs in order.
- **Native drag & drop**. Dropping files onto the window now works — anywhere, including the welcome screen. (The desktop webview never received browser-style drops; the app now listens to the native drop event with real file paths.)

### Fixed
- **File-open failures are visible**. Errors while opening a file used to be written into the active tab — from the welcome screen (no tabs) they were invisible, making a failing open look like a dead button. Failures now surface in an error dialog with the underlying reason, everywhere.
- **Bottom panels no longer stack off-screen**. Validation, Communication and FHIRPath now share one resizable container as tabs: always fully visible at any height, the Communication panel keeps its listener console when in a background tab, and opening a panel from menu/shortcut/status bar brings its tab to the front.
- **First edit after opening a file re-parses correctly** (the auto-parse mute set by file open could swallow the first user edit).

## [1.0.0] — 2026-08-02

### Added
- **Batch anonymization** (`Tools → Batch anonymize…`, Pro). Mask a whole folder of `.hl7`/`.txt`/`.dat` files in one pass with the same pipeline as the interactive dialog (built-in PHI catalogue + active plugin rules), written as copies into an output folder. Originals are never touched: the tool refuses to overwrite any selected source, and same-named inputs from different folders get numeric suffixes. Per-file masked-PHI counts and errors; same 5000-file / 10 MB caps as batch validation.
- **Bundle reference graph**. The FHIR Bundle visualizer gains a List / Graph toggle: entries become nodes colored by resource type, references become directed arrows, clicking a node drives the detail pane. Available up to 150 entries.
- **FHIR templates**. `File → New from template` includes a FHIR category: minimal Patient, blood-pressure Observation with components, and a transaction Bundle wired via `urn:uuid` references (real RFC 4122 UUIDs).
- **ACK generator**. The Communication panel builds an ACK for the current message: pick AA/AE/AR, the control ID is read from MSH-10 (honoring a custom MSH-1 separator), the result opens in a new tab. Messages without MSH-10 are refused instead of producing an uncorrelatable ACK.
- **User manual in five languages**. The in-app manual (F1) is fully translated into French, Spanish and German alongside English and Italian — previously those languages showed English content — including localized UI mockups. All five manuals document every feature through 1.0.
- **`meta.profile` awareness**. FHIR validation lists declared canonical profile URIs (all URI schemes accepted) as info findings and flags malformed declarations; profile conformance itself is intentionally not claimed.

### Changed
- Trial banner: new "Compare plans" link; dismissal now persists in the preferences profile (migrating any previous browser-storage value).

### Fixed
- Release builds compile warning-free (three Windows build warnings eliminated).
- Removed the dead single-shot MLLP receive command and 52 unused translation keys.
- Batch anonymization hardening from review: destinations are checked against all selected sources and output names are reserved globally — no scenario can silently overwrite an original or a previous result.

## [0.6.0] — 2026-08-02

### Added
- **Six more HL7 versions in the XSD export**: complete catalogues for **v2.3, 2.3.1, 2.4, 2.6, 2.7 and 2.7.1** join the existing 2.5 — **1,964 message structures** across the seven supported versions, generated from the MIT-licensed hl7-dictionary with referential-integrity validation. Pick the version in the export dialog; v2.5 remains the free tier (ADT^A01, ADT^A40, ORM^O01, ORU^R01), the other versions are Pro.

### Changed
- **Community plan limits are now enforced**: the free tier keeps up to **3 active validation/anonymization plugins** and **10 saved test cases**. Nothing is ever locked or deleted — test cases saved beyond the limit (e.g. during a trial) stay visible, editable and runnable; only *new* saves and plugin activations beyond the cap ask for an upgrade. Plugins over the limit show an explanatory badge in Settings → Plugins, and disabling one frees the slot immediately. Trial and Pro/Enterprise remain unlimited.

### Fixed
- **Licensing tiers hardened**: a valid trial could in principle pass Enterprise-only feature gates (none are used by shipped features yet, so no practical impact); trials now get exactly the Pro feature set, matching the documented tiers. The whole tier matrix is covered by regression tests.
- **About dialog version**: Help → About showed a hardcoded "Version 0.1.0" regardless of the installed release; it now displays the real application version.
- **Exported XSDs now compile under strict schema processors**: a few HL7 structures repeat a segment across an optional-only window (e.g. DFT^P03's two ROL positions), which violates XSD's Unique Particle Attribution rule and made standard compilers reject the schema. Affected sequences are now emitted as an annotated unordered choice that accepts every valid message; group names containing `/` (v2.7) are sanitized to valid XML names. All 1,964 exportable schemas verified against a strict external compiler.

## [0.5.0] — 2026-07-31

### Added
- **Full HL7 v2.5 message catalogue**. The XSD export now covers the entire v2.5 standard — **248 message structures, 149 segments, 78 composite data types** (was 4/32/49) — imported from the MIT-licensed hl7-dictionary via the new official converter in `tools/hl7-schema-importer`. Nested groups and choice blocks (e.g. ORM order detail) are fully represented. Free tier unchanged (ADT^A01, ADT^A40, ORM^O01, ORU^R01); the remaining 244 messages are the Pro tier's catalogue.
- **FHIR XML validation**. XML resources are now converted to the canonical JSON model (value attributes, repeated-element arrays, Bundle resource containers, primitive extensions, XHTML narrative handling) and validated with the same rule set as JSON — closing the "JSON only" limitation noted in v0.4.0. Bundle analysis and FHIRPath work on XML resources too.

## [0.4.0] — 2026-07-31

### Added
- **Batch validation** (`Tools → Batch validation…`, Pro). Validate a whole folder (or a picked set) of `.hl7`/`.txt`/`.dat` files in one pass: one row per file with message type, version, segment count and error/warning totals — active plugin rules included, same pipeline as interactive validation. Only-failures filter, passed/failed summary, spreadsheet-safe CSV export, click a row to open the file in the editor. Files are processed in memory; caps at 5000 files and 10 MB per file.
- **Test-message generator** (`Tools → Generate test messages…`). Creates syntactically valid ADT^A01/A08, ORU^R01, ORM^O01 (or mixed) messages with plausible synthetic patient data — names, birth dates, MRNs, addresses and lab panels with reference ranges, including a realistic share of flagged abnormal results. No real PHI. Seeded runs are reproducible; open the results in tabs or save them to a folder as numbered `.hl7` files.
- **Real FHIR validation (JSON)**. `Validate` (F6) on a FHIR JSON resource now runs the actual FHIR rule set (resourceType, id, per-resource field checks) and lists the findings in the validation panel with their JSON paths — replacing the previous "parsed successfully" stub. FHIR XML validation is planned; XML resources currently parse and display but are not rule-checked.

## [0.3.0] — 2026-07-31

### Added
- **HL7 value tables in the Field Inspector**. Selecting a coded field (PID-8 Administrative Sex, PV1-2 Patient Class, MSA-1 Acknowledgment Code, ORC-1 Order Control, OBX-11 Observation Result Status, MSH-9/11, PID-16/24/30, PV1-4, ORC-5, OBR-25, AL1-2, DG1-6) now shows the **allowed values with their meanings**, highlights the value currently in the message and warns when the current value is not in the table — non-standard codes surface at a glance before the receiving system rejects them. Deliberately partial tables (0076 Message Type) never produce false warnings.
- **Runnable test cases**. The Test Case Library gains "Expected message type" and "Expected validation" (valid/invalid) fields plus **Run check** per case and **Run all** on the filtered list: each case's content is parsed and validated for real (HL7 v2 or FHIR, auto-detected) and compared against its expectations. Pass/fail badge per row, failure detail in the case view, passed/total summary in the toolbar — the library is now a regression-test tool for interface changes, not just a snippet store.

## [0.2.5] — 2026-07-31

### Added
- **Welcome screen**: with no restored session the app now opens on an onboarding card — Open file (Ctrl+O), New from template (Ctrl+N), Test case library (Ctrl+L), User manual (F1), blank tab — with live shortcut hints and the recent-files list. Pasting an HL7 message anywhere creates the first tab.
- **Live status bar**: clickable validation summary (✖ errors / ⚠ warnings opens the panel, scoped to the active tab), modified-file dot, truncation badge click expands all truncated fields, "not parsed" hint when idle.
- **Keyboard-shortcuts cheat-sheet**: Help → Keyboard Shortcuts opens Settings directly on the Shortcuts section; the manual's shortcut table is now generated from the live bindings, so customizations show up and it can never drift again.
- **Manual (EN + IT)**: new sections for tree search, message compare, the listener console (including the 32 MB retained-content budget), character encoding; the connection-profiles section rewritten to match the shipped UI.

### Fixed
- **Editor settings now actually apply**: font size/family, word wrap (incl. "At Column"), minimap, line numbers, tab size and whitespace rendering were saved but never read — Monaco hardcoded everything. They now load at startup and apply live when Settings closes.
- **Rebinding a shortcut no longer triggers it**: pressing Ctrl+O to assign it used to also open the file picker.
- **Monaco robustness**: an initialization failure now shows an error panel with a Retry button instead of a permanently blank editor; FHIR tabs get JSON/XML syntax highlighting; the right-click menu follows language changes without a restart.
- **Validation panel**: fixed a possible crash with duplicate issues on the same rule/field, a filter dead-end when the last issue of the selected severity was fixed, and missing tooltips on long messages.
- **Dialog polish**: template picker and test-case library gained loading states, visible errors with Retry, Esc/Enter handling, autofocus, an unsaved-changes confirm on Cancel and a category auto-complete; the field inspector gained the position row, a copy button and visible errors; templates and test cases are now fully translated in all 5 languages (their translations existed but were never wired).

## [0.2.4] — 2026-06-10

### Added
- **Search inside the message** (message tree panel). New sticky search bar: case-insensitive matching on segment type (`PID`), schema field name (`Patient Name`) and field value — including fields in segments the tree hasn't expanded yet. Enter / Shift+Enter cycle matches, Esc clears, Ctrl/Cmd+F focuses the box when the tree has focus. Match-kind badges (`=` value, `Aa` schema name, `§` segment); clicking a result expands the segment, selects the field and scrolls it into view. HL7 v2 tabs only (FHIR resources live in a separate store).
- **Compare messages** (`Tools → Compare messages…`). Side-by-side read-only Monaco diff of any two open tabs with HL7 syntax highlighting: pick left/right, swap-sides button, Esc closes. Warns when fewer than two tabs are open.
- **Listener console** (Communication → MLLP). Rolling live log (newest first, 200 entries) of everything the MLLP listener receives: local time, peer address, payload bytes, ACK badge (green `AA` / red `AE`-`AR` / `—` when auto-ACK off), encoding used, first-line snippet. Click a row to re-open that message in a tab. Listener errors appear inline as red rows. New "Open received messages in a new tab" toggle (default on) lets you disable tab-spam during high-volume tests and cherry-pick from the console instead. Full message contents retained for click-to-open are capped at a 32 MiB rolling budget so unattended sessions can't exhaust renderer memory.

## [0.2.3] — 2026-05-04

### Added
- **User-selectable encoding for MLLP Send and Receive**. Both sides now expose a dropdown with the major encodings used in HL7 deployments — `UTF-8`, `ISO-8859-1` (Latin-1), `ISO-8859-2` (Central EU), `ISO-8859-15` (Latin-1 + €), `windows-1252`, `windows-1250`, `windows-1251`, `ASCII`. The listener decodes the inbound payload **and re-encodes the auto-ACK with the same charset**, so the peer doesn't see mojibake on its side. Send and Receive can be set independently. UI labels are localized in en/it/de/fr/es.

### Fixed
- **MLLP listener now accepts ISO-8859-1 payloads** (and other non-UTF-8 charsets) without the spurious `"could not unframe MLLP payload"` error that was firing whenever the upstream system used Latin-1 encoding.

## [0.2.2] — 2026-05-01

### Added
- **Persistent MLLP listener** with Start / Stop. Replaces the previous fire-and-forget single-shot `Listen for incoming` button: now binds the port and keeps accepting connections until you click Stop. Each incoming message opens in a new tab labelled `Inbox HH:MM:SS` so the message you were editing isn't overwritten. Status pill shows `Listening on {addr}:{port} · {N} received`.
- **Listener settings** (Settings collapsible): bind address (default `0.0.0.0`, switch to `127.0.0.1` to restrict to localhost), ACK code dropdown (AA / AE / AR for testing how the upstream system handles each ack class), per-connection read timeout, auto-ACK toggle.
- **📋 Incolla button** in the Activation Licenza dialog. Click reads the license key directly from the clipboard via the Clipboard API, bypassing Monaco — necessary because Monaco's global keyboard listeners intercept Ctrl+V even when the textarea is focused, so the keyboard paste landed in the active message tab instead of the dialog.

### Fixed
- **macOS-Intel build no longer hangs** on the release workflow. `runs-on: macos-13` was deprecated by GitHub on 2024-12-04 and the runner image was removed on 2025-12-01 — jobs pinned to macos-13 sat in `Queued` indefinitely. Cross-compile to `x86_64-apple-darwin` from a `macos-14` Apple Silicon runner instead. Output is still a normal x86_64 `.dmg` for Intel Macs.
- **Listener "ACK code" dropdown clipped** the localised options ("AA (accept)" rendered as "AA (accet"). Widened to fit the longest label.
- **License paste lands in the dialog regardless of editor state** (see Added — the new explicit Paste button replaces the unreliable focus-shuffling).
- **Activation modal focus** correctly steals from Monaco on mount via `blur()` + `requestAnimationFrame(focus())`, so Ctrl+V works at least when no Monaco tab is open. Clipboard button is the bullet-proof path for all other states.

### Chore
- Removed dead CSS rule `.intro kbd` in `ShortcutsEditor.svelte` — `svelte-check` warning count dropped from 20 to 19. No functional change.

## [0.2.1] — 2026-04-30

### Fixed
- **Trial-expired banner now dismissable**: when the 7-day trial elapsed and the licence transitioned to `free` (community fallback, fully usable), the red banner stayed up and could not be closed. The × button is now shown for `free` and `trial` (non-urgent) states, and the dismissal persists across restarts (scoped to the current `license_type`, so the banner reappears on real state transitions). Only `expired` (a real Pro/Enterprise licence that lapsed) and `trial` with ≤3 days remaining stay non-dismissable.
- **"Disattiva Licenza" no longer shown for Free users**: the button surfaced in the Activation modal even when the user had no licence to deactivate, doing nothing on click. Now it only appears for `professional` and `enterprise`. Free / Trial / Expired show the activation form instead.

## [0.2.0] — 2026-04-29

### Added
- **XSD schema export** (`Tools → Export message schema as XSD…`). Generates standards-compliant XSD files for HL7 v2.xml message types, ready to drop into Astraia / BizTalk / XMLSpy and other XML-based integration engines. Free tier: ADT^A01, ADT^A40, ORM^O01, ORU^R01 in v2.5. Pro tier: full message catalogue (planned for incremental shipment via the new `hl7-schema-importer` tool).
- **HL7 schema importer** (`tools/hl7-schema-importer/`): build-time tool that ingests HL7 v2.x schema definitions from external sources (hl7-dictionary today, HAPI / official v2.xml XSDs / CSV tables planned). Round-trips and validates BridgeLab JSON payloads.
- **Per-machine Windows install option**: the installer now offers Current user (no UAC, `%LOCALAPPDATA%`) or All users (UAC prompt, `%PROGRAMFILES%`). Required for shared workstations and Windows Server scenarios.
- **Branded NSIS wizard**: header banner + sidebar BMPs generated from the brand icon, regenerable via `scripts/gen_nsis_banners.py`.
- README troubleshooting section covering WebView2 install failures and the new per-user / per-machine choice.
- Contact section in the README pointing to `info@techemv.it` and `www.techemv.it`.

### Changed
- **Offline WebView2 runtime** baked into the Windows installer (~150 MB) instead of the previous online bootstrapper (~13 MB). Fixes installer aborts on Windows Server 2022 / corporate desktops behind firewalls or with IE Enhanced Security Configuration enabled (error `WININET_E_CONNECTION_RESET / 0x800072EFE`).
- Auto-updater endpoint moved from the private dev repo to `techemv-srl/BridgeLab` so updates are served from the public release feed.
- Installer copyright string now includes the contact email; bundle homepage points to `www.techemv.it` instead of the private repo URL.
- Schema-data architecture migrated from hand-coded Rust to JSON loaded via `include_str!`. Same on-the-wire output, but the importer tool can now refresh the dataset without touching Rust code.

### Fixed
- **MLLP graceful close**: `send()` and `receive_one()` now read until the MLLP terminator (FS CR) and call `shutdown()` before dropping the stream. Prevents the peer (HAPI / Mirth / similar) from logging `Connection reset by peer` immediately after sending its ACK. Includes a 1 MiB cap on response buffer growth to defend against misbehaving peers that stream without a terminator.
- **XSD export error semantics**: an unknown `message_code` now returns `Message 'X' not found` regardless of license tier, instead of the previous `UPGRADE_REQUIRED` for Free users — which masked input bugs and made client error handling license-dependent for the same invalid request.
- **`test_trial_days`**: pre-existing red test on `main` updated to assert the 7-day trial introduced in 3c6b28d (was still asserting 30 days).

### UI polish
- XSD export dialog: proper modal styling for the three footer buttons (Copia / Salva con nome… / Chiudi). Previously rendered as flat text without borders/padding.
- View menu: "Mostra campi dello standard", "Struttura Messaggio" and "Ispettore Campo" now show a ✓ glyph reflecting their on/off state.

### Documentation
- New "Schema Export (XSD)" section in the in-app manual (EN + IT) covering the generator output, free/Pro split, and licensing stance ("derivative work for interoperability"; HL7-copyrighted material is *not* redistributed).
- Landing page (`docs/site/`): new feature card for XSD export and a new "XSD export" column in the comparison table.
- ROADMAP: XSD export marked delivered in Q2 2026; follow-up items track the full v2.5 catalogue and the v2.3/2.4/2.6/2.7/2.8 expansions.
- INTERNAL.md sync block: PowerShell pre-flight as the canonical form (with bash kept as an "equivalent" for Linux/macOS dev boxes).

## [0.1.0] — 2026-04-23

Initial public-facing release on `techemv-srl/BridgeLab`.

- HL7 v2.x parser (SIMD), FHIR JSON/XML parsing.
- Smart truncation for 5-10 MB messages with base64 payloads.
- MLLP client + listener (Pro), HTTP client (GET community / mutate auth Pro).
- 21 PHI-field anonymization across PID/NK1/IN1/GT1.
- FHIR Bundle visualizer + FHIRPath evaluator (Pro).
- 5-language UI (EN, IT, FR, ES, DE).
- Ed25519-signed offline license verification + 7-day trial.
- Plugin packs (declarative JSON validation + anonymization).
- Cross-platform installers (Windows NSIS + MSI, macOS DMG, Linux .deb / .rpm / .AppImage).
- File association for `.hl7`.
