#!/usr/bin/env bash
#
# Regenerate the HL7 v2 to FHIR R4 mapping data the binary carries.
#
# Fetches the guide's mapping tables at the pinned commit if they are not
# there yet (scripts/fetch-v2-to-fhir.sh), then runs tools/v2-fhir-importer,
# which writes src-tauri/resources/v2-to-fhir/ (the JSON and its NOTICE)
# and tools/v2-fhir-importer/REPORT.md. Commit the three together with any
# change to tools/v2-fhir-importer/overrides/.
#
#     ./scripts/refresh-v2-to-fhir-maps.sh            # regenerate
#     ./scripts/refresh-v2-to-fhir-maps.sh --check    # fail if out of date
#
set -euo pipefail

cd "$(dirname "$0")/.."

DEST=".v2-to-fhir"

if [ ! -f "$DEST/COMMIT" ]; then
    ./scripts/fetch-v2-to-fhir.sh
fi

cargo run --quiet --release --manifest-path tools/v2-fhir-importer/Cargo.toml -- \
    --source "$DEST" "$@"
