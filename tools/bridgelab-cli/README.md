# BridgeLab CLI

The BridgeLab validators from the command line — for CI pipelines, batch
screening and scripts.

It is a thin front-end over the desktop app's library: the **same** HL7 v2
parser and validator (version-aware, from MSH-12), the **same** FHIR checks
and profile engine (the built-in FHIR R4 core, plus any package you install),
the **same** plugin packs, PHI anonymiser and HL7 v2 to FHIR R4 converter.
What the app reports, the CLI reports.

**Licence.** The CLI is free and reads no licence: batch validation, PHI
masking, FHIRPath, installed FHIR packages and HL7 v2 to FHIR R4 conversion
(`convert`) all work without one. Two
limits mirror the Community edition: the cap on active plugin packs, and
the XSD export, which offers the four common v2.5 messages — the full
catalogue is part of BridgeLab Pro. It is built without the `pro` feature.

**Plugin packs.** The CLI reads the app's plugins folder and the on/off
choices made in the app's Settings → Plugins. A pack that does not load, a
pack left inactive by the cap (at most 3 run, the ones that appeared first)
and a pack with warnings (a pack with no rules under its key, such as
`"rules"` instead of `"validation_rules"`, a rule on a malformed segment
name or on field or component 0, a rule with an empty id or name, or a
pattern too large or too slow to compile) are each named on standard
error, so a pack missing from a CI run is never silent; HL7 v2 and FHIR
reports also carry the app's `PLUGIN-CAP` info note when packs with rules
for them are over the cap. A pack that holds no rules takes no slot. The
CLI only reads that folder: it creates no folder and records nothing in
the app's plugin state. Packs the app has not seen yet (all of them, on a
machine without the app) are ordered by when their files appeared in the
folder, so a pack added later never displaces one in use. If the app's
on/off choices (`.state.json`) cannot be read, standard error says so and
each pack runs as its own `"enabled"` says.

**Standard input.** Every command that reads one message accepts `-` as the
file name: `cat message.hl7 | bridgelab-cli validate -` (once per command:
standard input can be read only once).

**Paths and patterns.** `validate`, `info`, `test` and `convert` take files
and glob patterns. A path that exists is read as it is, even when its name holds
glob characters (`msg[1].hl7`), and so is a named pipe or a process
substitution (`validate <(zcat msg.hl7.gz)`); a file matched by two
patterns is read once. Patterns ignore case on every OS, folder names
included: `"*.hl7"` also finds `ADT.HL7`, `"g2/sub/*.hl7"` finds
`G2/Sub/x.hl7`, and on Linux a file or folder whose name is not valid
UTF-8 is matched too, at any depth `"**/*.hl7"` or `"*/*.hl7"` reaches.
Hidden files and folders (names starting with a dot, such as the
`._name.hl7` files macOS leaves on shared drives, or `.git`) match only a
pattern that spells the dot (`".*.hl7"`, `".cache/*.hl7"`). A path or
pattern that matches no file is never skipped: it is reported on standard
error and in the output (a `NOT FOUND` entry, a JSON row with
`parse_error`, a JUnit failure) and the command exits 1. So is a folder
given where a file is expected (use `batch` for a folder) and a folder a
pattern runs through that cannot be read (`INPUT ERROR`).

**Quoting.** Put patterns and arguments holding `^` in double quotes:
`"*.hl7"`, `"ORU^R01"`. Windows `cmd.exe` strips an unquoted `^` and keeps
single quotes as part of the argument, so `'*.hl7'` matches nothing there.

**Reports and output files.** Write reports and messages to a file with
`--output` (`validate`, `test`, `batch`, `anonymize`, `to-json`, `xsd`,
`convert`)
rather than with `>`. Windows PowerShell 5.1 re-encodes what a program
writes: `>` saves it as UTF-16, so a JUnit report that declares UTF-8 or a
JSON report cannot be read by CI tools, and a message piped into the CLI
(`Get-Content x.hl7 | bridgelab-cli anonymize -`) loses its accented
letters before the CLI sees it. Give file names instead of pipes there;
`cmd.exe`, PowerShell 7.4 and later, and Unix shells pass the bytes
unchanged. `--output` writes exactly the bytes the command produces, in
UTF-8 for reports, atomically (see `anonymize`).

**Terminal output.** Text output never passes control characters to the
terminal, on standard output or standard error, whether they come from a
message, an ACK, a plugin pack, a file name or an argument: they are shown
as `\xNN` (an escape sequence in a field could otherwise clear the screen
or draw a fake result). JSON output escapes them as `\uNNNN`, DEL and
U+0080 to U+009F included, and JUnit output writes DEL and U+0080 to
U+009F as character references (`&#155;`); the other control characters,
which XML cannot hold, become U+FFFD. Text output also shows as
`\u{NNNN}` the characters that show nothing but reorder or hide the text
around them: the bidirectional overrides and isolates, the zero-width
space, the word joiner, the byte-order mark and the line and paragraph
separators. A line break inside a value (a FHIR string quoted in a
finding, a file name, a FHIRPath result) is shown as `\x0A`, so every line
of a report is one line of the CLI's own and the input cannot add one at
the left edge; only a message or an acknowledgement the command prints
(`anonymize`, `send`) keeps its lines.

## Installation

Prebuilt binaries are attached to every
[release](https://github.com/techemv-srl/BridgeLab/releases) as
`bridgelab-cli-<target>` (macOS Intel and Apple Silicon, Linux) and
`bridgelab-cli-<target>.exe` (Windows).
The Linux binary (`x86_64-unknown-linux-gnu`, built on Ubuntu 22.04) needs
glibc 2.34 or newer — Ubuntu 22.04, Debian 12, RHEL/Rocky/Alma 9 or later;
on an older system build it from source. Only the two most recent releases
keep their assets, so download from `latest` rather than pinning an old
version's URL.

**macOS.** The CLI binary is not signed or notarized. A copy downloaded
with a browser carries the quarantine attribute, and macOS refuses to run
it ("cannot be opened because the developer cannot be verified" or "Apple
could not verify…"). Make it executable and remove the attribute once:

```bash
chmod +x bridgelab-cli-aarch64-apple-darwin
xattr -d com.apple.quarantine bridgelab-cli-aarch64-apple-darwin
```

(`x86_64-apple-darwin` on an Intel Mac.) Alternatively run it once, then
choose *Allow Anyway* in System Settings → Privacy & Security. A copy
fetched with `curl`, as in a CI job, has no quarantine attribute and runs
as it is.

`bridgelab-cli --version` prints the version and the build code
(`bridgelab-cli 2.1.0 (build 20261120.1ea84f3)`, the date and the source
revision), the same code the app's About shows, so a CI log says exactly
which build ran.

From source (needs Rust; no Tauri or WebKit — the desktop shell is not
compiled):

```bash
cd tools/bridgelab-cli
cargo build --release          # → target/release/bridgelab-cli
```

### Docker

Every release is also published as a container image,
`ghcr.io/techemv-srl/bridgelab-cli`, tagged with its version and `latest`
(Linux x86-64). The command and its options follow the image name; mount
the files to check on `/work`, the image's working directory:

```bash
docker run --rm -v "$PWD:/work" ghcr.io/techemv-srl/bridgelab-cli validate "messages/*.hl7"
docker run --rm -v "$PWD:/work" ghcr.io/techemv-srl/bridgelab-cli validate "**/*.hl7" --format junit > results.xml
docker run --rm -i ghcr.io/techemv-srl/bridgelab-cli anonymize - < message.hl7 > message-safe.hl7
```

The image keeps the licence, the third-party notices and the licence texts
they refer to in `/usr/share/doc/bridgelab-cli/` (`LICENSE`,
`THIRD-PARTY-NOTICES.md`, `LICENSES/`); `licenses` prints the same texts.

The CLI runs as an unprivileged user (uid 10001). Results written to
standard output, as above, land on the host as usual; to write a file
inside the mount with `--output`, run as your own user:
`docker run --rm --user "$(id -u):$(id -g)" -v "$PWD:/work" …`.

Plugin packs and FHIR packages are not in the image. The CLI reads plugin
packs from `/config/BridgeLab/plugins` (its configuration folder in the
image), so mount your plugins folder there, the one with `validation/`,
`fhir/` and `anonymization/` inside; FHIR packages are a directory you pass
with `--fhir-packages`:

```bash
docker run --rm -v "$PWD:/work" \
  -v "$PWD/plugins:/config/BridgeLab/plugins:ro" \
  -v "$PWD/fhir-packages:/packages:ro" \
  ghcr.io/techemv-srl/bridgelab-cli validate "fixtures/**/*" --fhir-packages /packages
```

To build the image yourself, from the repository root (the build context
holds no Git history, so the build code `--version` prints is passed in;
without it the image says `build unknown`):

```bash
docker build -f tools/bridgelab-cli/Dockerfile \
  --build-arg BRIDGELAB_BUILD="$(git log -1 --format=%cd --date=format:%Y%m%d).$(git rev-parse --short=7 HEAD)" \
  -t bridgelab-cli .
```

## Commands

`bridgelab-cli --help` lists the commands; `bridgelab-cli <command> --help`
shows a command's options and ends with examples like the ones below.

Input files may be UTF-8 (with or without a byte-order mark), UTF-16 with a
byte-order mark, or a legacy charset: a file that is not UTF-8 is read in
the charset its MSH-18 declares, or as Windows-1252 when MSH-18 is empty,
exactly as the app opens it. The table 0211 charsets read are ASCII, the
ISO 8859 parts (`8859/1` … `8859/9`, `8859/15`), `UNICODE UTF-8`, `BIG-5`,
`GB 18030-2000` and `KS X 1001` (as EUC-KR). A message that declares one
BridgeLab cannot decode (`CNS 11643-1992`, `ISO IR14`, `ISO IR87`,
`ISO IR159`, or UTF-16/UTF-32 without a byte-order mark) is refused with
the reason by `validate`, `info`, `batch`, `to-json`, `anonymize`,
`convert` and `send` (exit 1): in a multi-byte charset a byte of a character can equal a
delimiter, so its fields cannot be trusted. A message that declares UTF-8
but is not valid UTF-8 is read as Windows-1252 with a `CHARSET` warning
(`validate`) or a note on standard error.

An HL7 v2 file is read from its first header, found as the app's message
list finds it: the text before it (the first lines of an engine log, or
the log prefix on the line of its first MSH, `… Received: MSH|^~\&|…`)
belongs to no message. `validate`, `info`, `batch` and `to-json` read the
file from there. `anonymize` keeps that text ahead of the masked messages
and masks the PHI of any segment in it: a log rotated, or a capture
started, in the middle of a message starts with the end of one whose MSH
is not in the file. `send` puts the file on the wire as it is, so it still
refuses text before the first MSH (exit 1, nothing sent).

### `validate` — HL7 v2 or FHIR, detected per file

```bash
bridgelab-cli validate message.hl7
bridgelab-cli validate "./messages/*.hl7" bundle.json
bridgelab-cli validate message.hl7 --format json
bridgelab-cli validate "**/*.hl7" --format junit --output results.xml
```

- HL7 v2: structure (a second MSH in one text is reported, STRUCT-004),
  MSH, required fields, lengths (in characters) and data types against the
  catalogue of the version in MSH-12, plus any active plugin rules. An
  MSH-12 version BridgeLab has no catalogue for (a future v2.8, a typo) is
  validated against the catalogue of its major.minor version, or v2.5, and
  an info note (MSH-005) names the one used.
- FHIR (JSON or XML): the built-in checks on the root **and every Bundle
  entry and contained resource**; Bundle rules (fullUrl, identity,
  references that must resolve); conformance against the built-in R4 core
  and installed packages, including each resource's own `meta.profile`;
  primitive formats; the JSON array shape (an element that can repeat is
  an array even with one item, `"name": [{…}]`, and one that cannot is
  never an array, `"gender": "male"`; new in 2.1, so a file that passed
  2.0 can now fail); plugin FHIRPath rules, under the budget described
  in [docs/PLUGINS.md](../../docs/PLUGINS.md). A resource type no package
  defines is reported as *not checked* (info, `PROFILE-NOT-CHECKED`), a
  declared profile that is not installed as `PROFILE-NOT-INSTALLED`
  (warning) — never as clean. JSON input that is not a FHIR resource
  (`package.json`, a JSON array) or does not parse is reported as such
  ("Not a FHIR resource…", "Invalid JSON … at line 3"), not as a broken
  HL7 message. A text that starts with `{` or `[` is read as HL7 v2 only
  when it holds a message header outside JSON's quoted strings: an engine
  log whose lines start with a time stamp in brackets
  (`[2026/03/02 08:00:07] …`) or in braces is; a resource that holds a
  message pasted into a string, its backslash or its line breaks not
  escaped, is not, and is reported as "Invalid JSON".

Options: `--fhir-packages DIR` reads distilled packages (`.json`, in any
case) from `DIR` instead of the app's config directory (the R4 core is
always included). A `DIR` that cannot be read, or holds no readable
package, is named on standard error and added to every FHIR result as a
`FHIR-PACKAGES` warning; each other file in it (a `.tgz` package as
downloaded, which the app installs and distils, any file that is not a
distilled package, or one past the limits the app keeps a package to:
32 MB, 50,000 definitions, 500,000 items, no URL, name, path or code
over 4 KB, no fixed value or pattern over 64 KB) is named on standard
error. `--no-plugins`
ignores plugin packs; `--format text|json|junit` (any other value is a usage
error); `--output FILE` writes the report to `FILE` instead of standard
output; `--strict` (default) exits 1 on errors, `--no-strict` (or
`--strict=false`) exits 0 anyway.

JUnit: one test case per file, named by its path as given (tabs and line
breaks in names and messages are written as character references). A file with
errors is a `<failure>` (the first error as its message, all of them in its
text); a file that parsed clean but was not fully checked — a
`PROFILE-NOT-CHECKED`, `PROFILE-NOT-INSTALLED` or `FHIR-PACKAGES` note — is
`<skipped>` with the reason, so CI shows it apart from a pass without
failing the build; a file that does not parse or a path that matches nothing
is a `<failure>` of class `PARSE` or `INPUT`.

Exit codes: 0 = clean, 1 = errors found, a file failed to read or parse, or
a path matched no file, 2 = usage (unknown option or value, `-` given twice).

### `info` — message metadata

```bash
bridgelab-cli info "./*.hl7" bundle.json
bridgelab-cli info message.hl7 --json
```

Kind (hl7/fhir), message type or resource type, version (MSH-12 for HL7;
for FHIR the `fhirVersion` a conformance resource declares, empty for other
resources — `meta.versionId` is not a FHIR version), segment or entry count,
size, and whether the built-in checks found errors (`CHECKS` in the table).
In `--json`, `parsed` says the file was read as HL7 v2 or FHIR and `valid`
that the built-in checks found no error; plugin packs and FHIR profiles
are applied by `validate`, which is the command to gate on. Long paths are
shortened from the start, so the file name stays visible. Exit 1 when a
path matches no file, 0 otherwise.

### `anonymize` — mask PHI fields (HL7 v2)

```bash
bridgelab-cli anonymize patient.hl7
bridgelab-cli anonymize patient.hl7 --output patient-safe.hl7
```

The app's 89 built-in PHI fields across PID/PV1/MRG/NK1/GT1/IN1/IN2, NTE
comments and free-text (TX/FT) OBX results, plus the extra
fields of active plugin packs (`--no-plugins` to ignore them). A file of
several messages (a log, a batch file) is masked message by message, each
read with the delimiters its own MSH declares; log text before and between
messages is kept as it is, and the PHI of a segment in it is masked too.
Structure is
preserved, so the output still parses and validates. Every segment ends
with CR, the last one included. `--output` and a pipe get the message in
the input's own charset, so MSH-18 stays true; on a terminal the text is
shown as UTF-8, one segment per line, whatever the charset (a Windows
console and a Linux terminal both expect it). A message in a charset
BridgeLab cannot decode is not anonymized (exit 1): its fields could be
split wrongly and leave a value such as the birth date in clear. A FHIR
resource is refused with a message that names it (exit 1).

`--output` (also for `to-json`, `xsd`, `convert` and its `--output-dir` and
`--report` files, and the reports of `validate`, `test` and `batch`) is
written atomically: the new
content goes to a temporary file that replaces the target only once it is
complete, so a failed write (a full disk) leaves an existing file — even
the input itself — untouched, and the error names the path. A read-only
target is refused on every OS (exit 1), never replaced. The temporary file
is readable by its owner only, and the replaced file keeps its
permissions, ACL and extended attributes.

### `to-json` — HL7 v2 to a structured JSON document

```bash
bridgelab-cli to-json message.hl7 --output message.json
```

A file that holds several messages (each MSH starts one) becomes a JSON
array with one document per message, each with the type and version of
its own MSH, and a note on standard error; a single message is one
document. A FHIR resource is refused with a message that names it.

### `convert` — HL7 v2 to FHIR R4

```bash
bridgelab-cli convert message.hl7 --output message.fhir.json
bridgelab-cli convert "inbox/*.hl7" --output-dir fhir --report report.json
bridgelab-cli convert batch.hl7 --ndjson --output bundles.ndjson
cat message.hl7 | bridgelab-cli convert - --timezone +01:00
bridgelab-cli convert --list
```

Each HL7 v2 message becomes one FHIR R4 (4.0.1) `Bundle`, made by the
desktop app's converter with the mappings of the HL7 Version 2 to FHIR
implementation guide (`hl7.fhir.uv.v2mappings` 1.0.0), which are built into
the binary. It covers ADT — the structures A01, A02, A05, A06, A09, A11 and
A17 and the events that use them (A04, A08, A13, A14, A28, A31, A07, A10),
and A03, which the guide has no map for, converted with the A01 map and a
note — and ORU^R01; `--list` names them. Any other message is not converted
(exit 1, naming its type). The output is base R4 as the guide maps it, not
a national profile. Free, like every command.

**Messages.** A file may hold several messages, found as the app's message
list finds them: each MSH starts one, and batch envelopes (FHS, BHS, BTS,
FTS), log text before or between messages and MLLP frame bytes belong to
none. Message *n* here is message *n* in the app's list. A message whose
header cannot be read is reported and fails the run; the others are still
converted. A FHIR resource, a CDA or other XML document, or text with no
MSH is refused with the reason (exit 1).

**Output.** One Bundle goes to standard output, indented (`--compact` for
one line), or to `--output FILE`. Several Bundles need `--ndjson` (one
Bundle per line, to standard output or `--output`) or `--output-dir DIR`
(one file per message: `<name>.fhir.json`, or `<name>-<n>.fhir.json` for
message *n* of a file that holds several; standard input is `stdin`; the
folder is created if missing). Without one of them, more than one Bundle is
a usage error (exit 2) and nothing is written; so are two inputs that would
write the same file (`a/x.hl7` and `b/x.hl7`), and two of the files a run
writes that are one file — `--output` and `--report`, or `--report` and a
Bundle's file (`-d out --report out/x.fhir.json`) — however the paths are
spelled: relative or absolute, with `.` or `..`, with a separator after the
folder, through a symbolic link or a hard link (on Windows a symbolic link
only), and on Windows and macOS in another letter case. An input that a Bundle's file would replace (an
earlier run's Bundle that a pattern matches) is refused the same way.
`--output` and `--report` files that an input pattern matches are not read
as inputs. A run that converts nothing leaves an existing `--output` file
as it was.

**Options.**

| Option | Effect |
|---|---|
| `--bundle-type message\|collection\|transaction` | `Bundle.type`. `message` (default) starts with the MessageHeader; in a `transaction` every entry is a `POST`. |
| `--timezone ZONE` | The time zone of a v2 time that has none, when MSH-7 has none either: `local` (default, this computer's), or an offset such as `+01:00`, `-0500`, `Z`. A time's own offset, then MSH-7's, always come first. When the local zone was used, standard error says so: set `--timezone` in CI, so the Bundles do not depend on the machine. |
| `--random-ids` | Random resource ids (UUID v4). By default the ids are derived from the message: the same message gives the same Bundle, alone, in a batch or in a log, so results can be compared and stored. |
| `--option KEY=VALUE` | A conversion policy; repeat it or separate them with commas (`--option service-request=on,dg1-context=encounter`). `provenance=on\|off` (default on): the Provenance resources the guide maps MSH and EVN to. `service-request=on\|off` (default off): for ORU, a ServiceRequest carrying the ordering provider (ORC-12, OBR-16). `dg1-context=patient\|encounter\|episode-of-care` (default patient): what a DG1 diagnosis belongs to. `sft-is-source=on\|off` (default off): SFT describes the sending system. `embed-source=on\|off` (default off): the original message, base64, in the Provenance — all of its personal data, and twice the size. |
| `--no-validate`, `--strict` / `--no-strict` | Each Bundle is validated as `validate` validates a FHIR file (the built-in R4 core, `--fhir-packages DIR`, plugin FHIR rules unless `--no-plugins`); validation errors exit 1 unless `--no-strict` (or `--strict=false`); `--no-validate` skips it. The validator checks structure, not terminology. |
| `--fail-on-unmapped` | Exit 1 when a message has values its Bundle does not hold (the *fields not converted* below). |

**Standard error** has one line per message, its text made safe for the
terminal:

```text
adt.hl7: Converted ADT^A04 (ADT_A01): 12 resources, 3 fields not converted, 0 errors
batch.hl7 #2: Converted ORU^R01 (ORU_R01): 11 resources, 1 field not converted, 0 errors
Error: batch.hl7 #3: not converted: the HL7 v2-to-FHIR mappings have no map for DFT^P03 (…)
```

*Fields not converted* counts each valued field, component or repetition
of the message that its Bundle does not hold, the delimiters (MSH-1, MSH-2)
and Set IDs aside: a Z segment, a field the guide does not map, a code with
no translation, a date that does not exist, an HL7 null (`""`).

**Report.** `--report FILE` writes JSON: the CLI version; the mappings
(`package`, `version`, `commit`, `license`, `modified_by`); the options; a
`summary` (messages, converted, failed, resources, values not converted,
validation errors and warnings, exit code); and for each input and message
the Bundle's file, the message type, the map used, the v2 version, the
error if there is no Bundle, the resources by type, the conversion `notes`
(a code such as `timezone_assumed`, `map_fallback`, `required_fallback`,
`resource_dropped`, a severity and a position), the values `not_converted`
(each with its position — `"at": "PID-18"` and the segment, field,
repetition, component and subcomponent — the field's name, whether it is
technical, and a `reason`: `segment_not_in_map`, `field_not_mapped_by_ig`,
`ig_extension_undefined`, `dropped_by_quality`, `condition_false`,
`narrative_policy_off`, `vocab_miss`, `invalid_value`, `required_missing`,
`hl7_null` or `single_value_taken`), and the validation findings (severity,
path in the Bundle, rule id, message).

**The report holds no value from the messages unless you pass
`--report-values`**, so it can go into CI logs and artifacts: a value not
converted is given by its position, name and reason, without the value or
the detail text (which can quote it); a note that may quote the message (a
code, a coding system, an escape sequence) keeps its code and position
only; a validation finding keeps its message only when what it quotes is a
FHIR name. With `--report-values` the report holds the values and their
details: personal data, to be handled like the messages. The Bundles hold
the patients' data in any case.

Exit codes: 0 = every message converted, with no validation errors (or
`--no-strict`, `--no-validate`); 1 = a file could not be read or is not HL7
v2, its charset cannot be decoded, a message is not covered or its header
cannot be read, a path matched no file, a Bundle has validation errors,
values were not converted with `--fail-on-unmapped`, or a file could not be
written; 2 = usage (more than one Bundle for one JSON document, `--output`
with `--output-dir`, `--ndjson` with `--output-dir`, two inputs for the
same file, two of `--output`, `--report` and the Bundles' files naming one
file, an input a Bundle's file would replace, `-` given twice,
`--report-values` without `--report`, an unknown option or value). A usage
error writes nothing.

The mappings come from the HL7 Version 2 to FHIR implementation guide
(`hl7.fhir.uv.v2mappings` 1.0.0), HL7 International,
<https://github.com/HL7/v2-to-fhir>, commit `873b331`: the guide's content
is CC0-1.0, the repository Apache-2.0. TECHEMV SRL converted them to JSON,
normalised and corrected them; every change is listed in
[`tools/v2-fhir-importer/REPORT.md`](../v2-fhir-importer/REPORT.md) and
[`tools/v2-fhir-importer/overrides/`](../v2-fhir-importer/overrides/).
`convert --help` cites them and `convert --list` prints the full notice;
see also [`THIRD-PARTY-NOTICES.md`](../../THIRD-PARTY-NOTICES.md) and
[`LICENSES/Apache-2.0.txt`](../../LICENSES/Apache-2.0.txt), which
`bridgelab-cli licenses` prints.

### `batch` — a directory of messages

```bash
bridgelab-cli batch ./messages --extension hl7,txt,dat
bridgelab-cli batch ./fhir --extension json --json --output batch-report.json
```

Walks the directory and its subdirectories, following symbolic links, in
file-name order; hidden files and folders inside it (`._name.hl7`, `.git`)
are passed over. `--output FILE` writes the summary to `FILE`.
`-e`/`--extension` takes one or more comma-separated
extensions, any case, with or without the dot (`HL7`, `.hl7`); the default
is `hl7` only. `--json` gives each file's issues as `validate --format json`
does. `--fhir-packages DIR` and `--no-plugins` work as for `validate`. A
file or folder that cannot be read is a failed entry. A file with no errors
that was not fully checked (the notes `validate` shows as JUnit `skipped`)
counts as valid and is listed as *not checked* with the reason
(`not_checked` and `not_checked_files` in JSON). Exit 1 if any file has
errors, or if no file matched the extension (nothing checked is not a
pass); 2 if the directory does not exist.

The app's folder batch (Tools → Batch validation…) counts differently on the
same folder: it reads one folder only (no subdirectories), takes `.hl7`,
`.txt` and `.dat` files by default, checks HL7 v2 only (a FHIR file there
fails to parse) and counts an empty file as a parse error with no error
count, where the CLI counts it as one error. Pass `--extension
hl7,txt,dat` to scan the same files.

### `test` — run test case packs

```bash
bridgelab-cli test regression.bltests.json
bridgelab-cli test "packs/*.bltests.json" --format junit --output tests.xml
```

Runs the packs exported from the Test Case Library (*Export…*, see
[`docs/TEST_CASE_PACKS.md`](../../docs/TEST_CASE_PACKS.md)): each case is
parsed and validated with the same engines as `validate`, then compared
with its expectations — the message type (only the components given are
compared: `ADT` matches any ADT event, `ADT^A01` matches `ADT^A01` and
`ADT^A01^ADT_A01` but not `ADT^A04`) and valid/invalid, a message that does not parse
counting as invalid. `expected_validation_result` is `valid` or `invalid`
(any case); any other value makes the pack unreadable. A failed case shows
its first errors, and why a FHIR resource was not fully checked. A case
that meets its expectations but whose FHIR resource was not fully checked
(as `validate` reports it) is *not checked* — `~` in text, `skipped` in
JSON and JUnit — never a pass. Output `text` (grouped by pack), `json` or
`junit` (one test suite per pack), to standard output or to `--output
FILE`; `--fhir-packages` and `--no-plugins` as
for `validate`. Exit 1 if a case fails, or a pack cannot be read, matches
no file or has no test cases; not-checked cases alone exit 0.

### `fhirpath` — evaluate an expression

```bash
bridgelab-cli fhirpath "Patient.name.family" patient.json
cat bundle.json | bridgelab-cli fhirpath "Bundle.entry.count()"
bridgelab-cli fhirpath "Observation.value.ofType(Quantity)" obs.xml --json
```

The app's FHIRPath 2.0 engine, on a FHIR resource in JSON or XML (the
input defaults to standard input). Prints one value per line (a line
break inside a value shown as `\x0A`), or with
`--json` the whole result (values, count, `trace()` output). Exit 1 on a
syntax or evaluation error. One evaluation nests at most 64 levels, builds
at most 16 MB per string and about 512 MB in all, and does at most 50
million steps in 60 seconds; past a limit it ends with an error that names
it ("The expression takes too long to evaluate…"), exit 1. An expression
that starts with `-` would be
read as an option: put `--` before it (`bridgelab-cli fhirpath -- "-5 mod 3"
patient.json`).

### `send` — MLLP

```bash
bridgelab-cli send message.hl7 --host 10.0.0.5 --port 2575
cat message.hl7 | bridgelab-cli send - --host 10.0.0.5 --port 2575 --json
```

Frames the message (LF or CRLF line endings are converted to the CR HL7
uses), waits for the acknowledgement and prints it. A file holding several
messages is sent as one MLLP frame per message (each MSH starts one), each
acknowledged in turn; sending stops at the first message not accepted.
Batch envelope segments (FHS/BHS/BTS/FTS) are not sent, with a note. Input
that is not HL7 v2 (plain text, a FHIR resource, a part before an MSH that
does not parse) is refused before anything is sent (exit 1): it has no
MSH-10 an ACK could be matched to. With
`--json` the result is that of the last message sent, with every message's
in `results`. An ACK whose MSA-2 names another message than the MSH-10
sent is not an acceptance, and a reply without an MSA acknowledgement
code is reported as not an acknowledgement. `--timeout` (seconds, 1 to
86400, default 10) covers connect, sending (a peer that stops reading for
that long ends the send) and response. `--encoding` sets the wire charset
(e.g. `ISO-8859-1`, `windows-1252`, `ASCII`); without it a UTF-8 file goes
out as UTF-8, a legacy one in its own charset, and a UTF-16 one in the
charset its MSH-18 declares, else UTF-8. A message with characters the
wire charset cannot hold is not sent: the characters are named and the
command exits 1 before anything goes out (as in the app). An unknown
`--encoding` is refused (exit 2). Exit 0 only when the ACK code is `AA` or
`CA`; an `AE`/`AR`, no ACK or a connection error exits 1 — so a script can
tell "delivered and accepted" from everything else. The line after a send
shows the ACK code as it is only when it is one of `AA`, `AE`, `AR`, `CA`,
`CE` and `CR`; any other MSA-1 is shown in quotes, with every character
outside printable ASCII escaped, as `"\u{410}\u{410}" (not an HL7
acknowledgment code)`, so lookalike letters cannot read as `ACK AA`, and
a `Not accepted:` line (the `error` field with `--json`) names it as no
acknowledgement code, as the app does. That line goes to standard error
and the acknowledgement to standard output, one segment per line. On a terminal each line of the
acknowledgement starts with `< `, so a peer cannot add a line that reads
like the CLI's own (a second `Sent to … — ACK AA`); piped or redirected,
standard output is the acknowledgement alone.

### `xsd` — schema of a message structure

```bash
bridgelab-cli xsd ADT_A01 --output ADT_A01.xsd
bridgelab-cli xsd "ORU^R01" --hl7-version 2.5 --output ORU_R01.xsd
```

The message is a structure (`ADT_A01`), a type (`ADT^A01`) or a whole
MSH-9: `ADT^A04^ADT_A01` exports its structure, `ADT_A01`.
The Community set: `ADT_A01`, `ADT_A40`, `ORM_O01`, `ORU_R01` in v2.5.
Other messages and versions of the catalogue exit 1 with a note — the full
catalogue (every structure of v2.1 to v2.7.1) is exported from the app with
Pro. A message structure or version that does not exist exits 2.

### `licenses` — licence and third-party notices

```bash
bridgelab-cli licenses
```

Prints BridgeLab's `LICENSE`, then
[`THIRD-PARTY-NOTICES.md`](../../THIRD-PARTY-NOTICES.md) and the licence
texts it refers to ([`LICENSES/`](../../LICENSES/)), each under a
`==> name <==` line. The CLI carries data from other projects, built in:
the HL7 v2 catalogue and value tables (hl7-dictionary, MIT), the HL7 v2 to
FHIR mappings (the HL7 Version 2 to FHIR implementation guide; content
CC0-1.0, repository Apache-2.0, modified by TECHEMV SRL) and the FHIR R4
core (CC0-1.0). The notices are the same file as the desktop app's, so
they also cover what only the app builds in (the Monaco Editor and its
Codicons, Mozilla's root certificates), with those licence texts too. The
texts are built into the binary, so a copy of it on
its own still carries them; the container image also has them as files in
`/usr/share/doc/bridgelab-cli/`.

## CI/CD integration

### GitHub Actions

```yaml
- name: Validate HL7 and FHIR fixtures
  run: |
    curl -fsSL -o bridgelab-cli https://github.com/techemv-srl/BridgeLab/releases/latest/download/bridgelab-cli-x86_64-unknown-linux-gnu
    chmod +x bridgelab-cli
    ./bridgelab-cli validate "test/fixtures/**/*.hl7" "test/fixtures/**/*.json" --format junit --output junit.xml

- uses: mikepenz/action-junit-report@v4
  if: always()
  with:
    report_paths: junit.xml
```

### GitLab CI (container image)

The image's entry point is the CLI, so a job that runs shell commands in
it sets an empty one:

```yaml
validate-hl7:
  image:
    name: ghcr.io/techemv-srl/bridgelab-cli:latest
    entrypoint: [""]
  script:
    - bridgelab-cli validate "fixtures/**/*.hl7" --format junit --output junit.xml
  artifacts:
    when: always
    reports:
      junit: junit.xml
```

### Pre-commit hook

```bash
#!/bin/sh
# Validate the HL7 and FHIR files as they are staged: the content the
# commit will hold, not the working-tree copy, which may differ (a file
# staged, then edited). Commits without any such file pass.
# NUL-separated names: spaces, quotes and non-ASCII names are safe.
staged=$(mktemp -d) || exit 1
trap 'rm -rf "$staged"' EXIT
git diff --cached --name-only --diff-filter=ACM -z -- \
    ':(icase)*.hl7' ':(icase)*.fhir.json' ':(icase)*.fhir.xml' |
  git checkout-index -z --stdin --prefix="$staged/"
cd "$staged" || exit 1
find . -type f -print0 | xargs -0 -r bridgelab-cli validate --no-plugins --
```

`git checkout-index` writes the staged copy of each file into a temporary
folder, under its own path, and the report names them by that path
(`./msgs/adt.hl7`).

Name your FHIR resources `*.fhir.json` / `*.fhir.xml` (or list your own
folders as pathspecs, e.g. `':(icase)fixtures/fhir/*.json'`; `:(icase)`
makes Git match `C.Hl7` as well, since pathspecs are case-sensitive) so `package.json` and
other JSON never reach the validator — if one does, it is reported as "Not a
FHIR resource", not as a broken HL7 message. `xargs -r` (GNU and BSD) runs
nothing when no file matches; any invalid file makes the hook exit non-zero
and blocks the commit.

### Air-gapped sites

Copy the distilled packages the app produced (`<config>/BridgeLab/fhir-packages/`)
next to your fixtures and point the CLI at them with `--fhir-packages`. Nothing
is ever downloaded.

## What the CLI does not do

The MLLP listener, the HTTP and SOAP clients, licence activation,
templates and every interactive feature stay in the desktop app.
