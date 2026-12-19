# Third-party notices

BridgeLab, the desktop app and `bridgelab-cli`, carries data and code
from the projects below. Each entry says which of the two programs it is
built into, what BridgeLab uses it for, where it comes from, its
copyright notice and licence, and what TECHEMV SRL changed.

This file, and the licence texts too long to repeat here in the
`LICENSES/` folder, come with every download: in the app's installation
folder (`Contents/Resources` in the macOS app, `/usr/lib/bridgelab` in
the Linux packages, and also `/usr/share/doc/bridgelab/` in the .deb and
.rpm), in
`/usr/share/doc/bridgelab-cli/` in the CLI's container image, and inside
the CLI itself: `bridgelab-cli licenses` prints BridgeLab's licence, this
file and the texts in `LICENSES/`. BridgeLab's own licence is the
`LICENSE` file; the `LICENSE.txt` in the app's installation folder holds
it followed by the licences of the parts under `pro/`. The
source of BridgeLab, with the tools and files named below, is at
<https://github.com/techemv-srl/BridgeLab>.

## HL7 Version 2 to FHIR implementation guide

- **Built into:** both programs.
- **Used for:** the conversion from HL7 v2 to FHIR R4 (in the app and in
  `bridgelab-cli convert`). The guide's mapping tables are compiled into
  `src-tauri/resources/v2-to-fhir/hl7.fhir.uv.v2mappings-1.0.0.json`.
- **Source:** HL7 Version 2 to FHIR (`hl7.fhir.uv.v2mappings` 1.0.0), HL7
  International / Orders and Observations,
  <https://github.com/HL7/v2-to-fhir> at commit
  `873b331b3890c8bc5d62ef9b4dabb41801aac70d` (tag 1.0.0); the published
  guide is <https://hl7.org/fhir/uv/v2mappings/STU1/>.
- **Copyright:** "IG © 2020+ HL7 International / Orders and Observations",
  as the published guide states it. The repository's `LICENSE` names no
  copyright holder, and the repository has no NOTICE file.
- **Licence:** the guide's content is dedicated to the public domain under
  CC0-1.0 (<https://creativecommons.org/publicdomain/zero/1.0/>;
  `license: CC0-1.0` in the guide's `sushi-config.yaml`). The repository
  it is taken from is licensed under the Apache License, Version 2.0:
  `LICENSES/Apache-2.0.txt` is a copy of the repository's `LICENSE`.
- **Modified by TECHEMV SRL:** the CSV mapping tables were converted to
  JSON; names, headers, conditions, paths and assignments were normalised
  and compiled; rows that cannot be executed were removed; some rows were
  corrected or added and some translations added; BridgeLab's own tables
  of coding systems and of event fallbacks were added. Every change is
  listed in `tools/v2-fhir-importer/REPORT.md` and
  `tools/v2-fhir-importer/overrides/`. The compiled data carries the same
  statement: `source` in the JSON, and the `NOTICE` file beside it, which
  `bridgelab-cli convert --list` prints.

## hl7-dictionary

- **Built into:** both programs.
- **Used for:** the HL7 v2 catalogue (v2.1 to v2.7.1: messages, segments,
  fields and data types) and the HL7 value tables, converted into
  `src-tauri/resources/hl7/` by `tools/hl7-schema-importer`.
- **Source:** the npm package `hl7-dictionary` 1.0.1 by Fernando Serrano,
  <https://www.npmjs.com/package/hl7-dictionary>, from
  <https://github.com/fernandojsg/hl7-dictionary>.
- **Copyright:** "Copyright (c) 2015 Fernando Serrano", as the project's
  `LICENSE.md` states it.
- **Licence:** MIT (`"license": "MIT"` in the package's `package.json`).
  The text below is the project's `LICENSE.md`.
- **Modified by TECHEMV SRL:** converted from the package's JavaScript
  modules into BridgeLab's JSON format, leaving out message structures
  that name a segment the package does not define; a coded component that
  an older version leaves without a table takes the table of the same
  component in the newest version that defines it; a data type that
  segments name but the package does not define is kept as a primitive;
  the descriptions of table 0104 (Version ID) corrected and completed up
  to 2.7.1 (`tools/hl7-schema-importer/scripts/convert-hl7-dictionary.mjs`).

```text
The MIT License (MIT)
Copyright (c) 2015 Fernando Serrano

Permission is hereby granted, free of charge, to any person obtaining a copy
of this software and associated documentation files (the "Software"), to deal
in the Software without restriction, including without limitation the rights
to use, copy, modify, merge, publish, distribute, sublicense, and/or sell
copies of the Software, and to permit persons to whom the Software is
furnished to do so, subject to the following conditions:

The above copyright notice and this permission notice shall be included in all
copies or substantial portions of the Software.

THE SOFTWARE IS PROVIDED "AS IS", WITHOUT WARRANTY OF ANY KIND,
EXPRESS OR IMPLIED, INCLUDING BUT NOT LIMITED TO THE WARRANTIES OF
MERCHANTABILITY, FITNESS FOR A PARTICULAR PURPOSE AND NONINFRINGEMENT.
IN NO EVENT SHALL THE AUTHORS OR COPYRIGHT HOLDERS BE LIABLE FOR ANY CLAIM,
DAMAGES OR OTHER LIABILITY, WHETHER IN AN ACTION OF CONTRACT, TORT OR
OTHERWISE, ARISING FROM, OUT OF OR IN CONNECTION WITH THE SOFTWARE OR THE USE
OR OTHER DEALINGS IN THE SOFTWARE.
```

## FHIR R4 core

- **Built into:** both programs.
- **Used for:** FHIR validation against the base R4 definitions (in the
  app and in `bridgelab-cli`), and the checks and element order of the
  HL7 v2 to FHIR mappings. The StructureDefinitions of the core package
  are distilled into
  `src-tauri/resources/fhir/hl7.fhir.r4.core-4.0.1.json.gz`.
- **Source:** `hl7.fhir.r4.core` 4.0.1, HL7 International,
  <https://hl7.org/fhir/R4/>; the package as published at
  <https://packages2.fhir.org/packages/hl7.fhir.r4.core/4.0.1>.
- **Copyright:** "Copyright © 2011+ HL7."
  (<https://hl7.org/fhir/R4/license.html>).
- **Licence:** the FHIR specification is published under CC0-1.0
  (`"license": "CC0-1.0"` in the package's `package.json`), which asks for
  no notice; it is credited here as a courtesy.
- **Modified by TECHEMV SRL:** the StructureDefinitions distilled to what
  validation needs and reshaped, by `scripts/refresh-bundled-fhir-core.sh`.
  The result is derived from the FHIR R4 specification and is not the
  specification itself.

## Monaco Editor

- **Built into:** the desktop app; `bridgelab-cli` has no editor.
- **Used for:** the app's text editor and its diff view: highlighting,
  folding, search, and the JSON support used for FHIR resources.
- **Source:** the npm package `monaco-editor` 0.52.2 by Microsoft
  Corporation, <https://www.npmjs.com/package/monaco-editor>, from
  <https://github.com/microsoft/monaco-editor>; it is built from Visual
  Studio Code at commit `a7d9e2c32d573e29e68975838196722ae9bb0f15`
  (`vscodeRef` in the package's `package.json`).
- **Copyright:** "Copyright (c) 2016 - present Microsoft Corporation", as
  the package's `LICENSE` states it.
- **Licence:** MIT (`"license": "MIT"` in the package's `package.json`).
  The text below is the package's `LICENSE`. Monaco Editor carries parts
  of other projects, among them the Markdown renderer marked and the path
  library of Node.js; their notices and licences are the package's
  `ThirdPartyNotices.txt`, of which
  `LICENSES/monaco-editor-ThirdPartyNotices.txt` is a copy.
- **Modified by TECHEMV SRL:** not modified; bundled with the app's own
  code by Vite, which minifies it and splits it into files.

```text
The MIT License (MIT)

Copyright (c) 2016 - present Microsoft Corporation

Permission is hereby granted, free of charge, to any person obtaining a copy
of this software and associated documentation files (the "Software"), to deal
in the Software without restriction, including without limitation the rights
to use, copy, modify, merge, publish, distribute, sublicense, and/or sell
copies of the Software, and to permit persons to whom the Software is
furnished to do so, subject to the following conditions:

The above copyright notice and this permission notice shall be included in all
copies or substantial portions of the Software.

THE SOFTWARE IS PROVIDED "AS IS", WITHOUT WARRANTY OF ANY KIND, EXPRESS OR
IMPLIED, INCLUDING BUT NOT LIMITED TO THE WARRANTIES OF MERCHANTABILITY,
FITNESS FOR A PARTICULAR PURPOSE AND NONINFRINGEMENT. IN NO EVENT SHALL THE
AUTHORS OR COPYRIGHT HOLDERS BE LIABLE FOR ANY CLAIM, DAMAGES OR OTHER
LIABILITY, WHETHER IN AN ACTION OF CONTRACT, TORT OR OTHERWISE, ARISING FROM,
OUT OF OR IN CONNECTION WITH THE SOFTWARE OR THE USE OR OTHER DEALINGS IN THE
SOFTWARE.
```

## Codicons

- **Built into:** the desktop app.
- **Used for:** the icons of the editor (its search box, folding marks,
  and the lists of suggestions), drawn from the font `codicon.ttf` that
  comes with Monaco Editor.
- **Source:** Codicons by Microsoft Corporation,
  <https://github.com/microsoft/vscode-codicons> (the npm package
  `@vscode/codicons`), as included in `monaco-editor` 0.52.2.
- **Copyright:** Microsoft Corporation and the project's contributors
  ("Copyright (c) Microsoft Corporation." in the project's
  `LICENSE-CODE`).
- **Licence:** the icons are licensed under the Creative Commons
  Attribution 4.0 International Public License (CC-BY-4.0,
  <https://creativecommons.org/licenses/by/4.0/legalcode>;
  `"license": "CC-BY-4.0"` in the package's `package.json`).
  `LICENSES/CC-BY-4.0.txt` is a copy of the project's `LICENSE`, which
  includes its disclaimer of warranties. Monaco Editor, which carries the
  font, is under its MIT licence above.
- **Modified by TECHEMV SRL:** not modified; the font is copied into the
  app as Monaco Editor ships it.

## Mozilla root certificates

- **Built into:** the desktop app. `bridgelab-cli` makes no HTTPS
  connection, and its binary does not contain them.
- **Used for:** the certificate authorities the app trusts for HTTPS
  (online activation and licence renewal, telemetry, the HTTP and SOAP
  tools), together with those the operating system trusts.
- **Source:** the Rust crate `webpki-roots` 1.0.12,
  <https://crates.io/crates/webpki-roots>, from
  <https://github.com/rustls/webpki-roots>, which compiles in the root
  certificates Mozilla includes in its root store, as the Common CA
  Database (CCADB, <https://www.ccadb.org/>) publishes them.
- **Copyright:** the crate names no copyright holder. It is a derived
  work of the CCADB data, used under the CCADB Data Usage Terms
  (<https://www.ccadb.org/rootstores/usage#ccadb-data-usage-terms>).
- **Licence:** Community Data License Agreement - Permissive, Version 2.0
  (CDLA-Permissive-2.0; `license = "CDLA-Permissive-2.0"` in the crate's
  `Cargo.toml`). Its section 2.1 asks that the text of the agreement come
  with the data: `LICENSES/CDLA-Permissive-2.0.txt` is a copy of the
  crate's `LICENSE`.
- **Modified by TECHEMV SRL:** not modified; compiled into the app as the
  crate provides it.

## Trademarks

HL7® and FHIR® are the registered trademarks of Health Level Seven
International and their use does not constitute endorsement by HL7.
BridgeLab uses them only to name the standards it works with.
