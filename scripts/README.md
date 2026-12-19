# Scripts

Utility scripts for BridgeLab development and QA.

## `gen-license-bundle.mjs`

Regenerates `src-tauri/LICENSE-bundle.txt` — the root `LICENSE` followed by
the Business Source License 1.1 of `src-tauri/src/pro/` and `src/lib/pro/` —
which every package ships, and `src-tauri/LICENSE-installer.txt`, the same
words with one line per paragraph for the installers' licence page (which
wraps lines itself). Run it after changing any of those licences; `--check`
only reports whether the committed files are up to date (the release
workflow runs it, and `src-tauri/tests/license_bundle.rs` fails on a stale
file).

```bash
node scripts/gen-license-bundle.mjs
```

## `fetch-v2-to-fhir.sh` and `refresh-v2-to-fhir-maps.sh`

The HL7 v2 to FHIR R4 converter's data is compiled from the mapping tables
of the HL7 v2-to-FHIR implementation guide by `tools/v2-fhir-importer`.
`fetch-v2-to-fhir.sh` downloads the guide's repository at the pinned commit
into the gitignored `.v2-to-fhir/` and checks the content of its mapping
files; `refresh-v2-to-fhir-maps.sh` fetches them if needed and runs the
importer, which rewrites `src-tauri/resources/v2-to-fhir/` and
`tools/v2-fhir-importer/REPORT.md`. With `--check` it only reports whether
those are up to date.

```bash
./scripts/refresh-v2-to-fhir-maps.sh
./scripts/refresh-v2-to-fhir-maps.sh --check
```

## `make-message-log.mjs`

Writes a synthetic file of many HL7 v2 messages in the layouts interface
engines produce, for trying the message list on large files without real
logs (which must not go into the repository): plain files with CR, LF or
CR LF, an MLLP capture, an FHS/BHS batch, messages with different
delimiters, and logs in the style of Mirth Connect, Rhapsody, Cloverleaf
and Iguana. The content is made up and fixed by `--seed`. Node 18 or
later, no dependencies.

```bash
# 50,000 messages, about 64 MB
node scripts/make-message-log.mjs --mode cr --count 50000 --out /tmp/big.hl7
# a log with the message after a time stamp, up to 20 MB
node scripts/make-message-log.mjs --mode mirth --size 20M --out /tmp/mirth.log
node scripts/make-message-log.mjs --help    # every mode, and what it rests on
```

The Mirth layout follows the log4j pattern Mirth Connect documents; the
Rhapsody and Iguana ones are assumptions, the Cloverleaf one is its
newline-separated file protocol. Write the files outside the repository.

## `test_plan_to_excel.py`

Export the TEST_PLAN.md file to a formatted Excel workbook.

### Installation

```bash
pip install openpyxl
```

### Usage

```bash
# Default: reads TEST_PLAN.md, writes TEST_PLAN.xlsx
python scripts/test_plan_to_excel.py

# Custom input/output
python scripts/test_plan_to_excel.py -i docs/TEST_PLAN.md -o build/tests.xlsx
```

### Output structure

- **Index sheet**: overview of all test sections with counts
- **One sheet per section**: test cases with full formatting
- **Metadata sheet**: generation info, totals

### Features

- Priority cells colored (P0 red, P1 yellow, P2 green, P3 blue)
- Status cells colored (pass green, fail red, partial yellow)
- Frozen header row for easy scrolling
- Additional columns added for tracking: Tested By, Tested At, Notes
- Column widths tuned per column type
- Unicode status symbols recognized (\u2705 \u274c \u26a0 \u23f8 \u2753)

### Workflow

1. Update `TEST_PLAN.md` when new features are added
2. Run this script to regenerate `TEST_PLAN.xlsx`
3. Share `.xlsx` with the QA team
4. Testers fill Status and Notes columns
5. Optional: copy notable results back to markdown for history

The `.xlsx` file is git-ignored to avoid merge conflicts on binary file.
