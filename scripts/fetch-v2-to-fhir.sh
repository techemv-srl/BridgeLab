#!/usr/bin/env bash
#
# Fetch the HL7 v2-to-FHIR implementation guide's mapping tables for
# tools/v2-fhir-importer.
#
# The CSV files are the source the converter's data is compiled from. Like
# the FHIR core package they are not vendored: this downloads the guide's
# repository at the pinned commit (tag 1.0.0) into a gitignored folder,
# keeps mappings/ and the repository's LICENSE, and checks their content
# against the digest below, so the importer reads exactly what the shipped
# data was built from. The digest covers the files, not the archive, which
# GitHub may compress differently over time.
#
#     ./scripts/fetch-v2-to-fhir.sh             # → .v2-to-fhir/
#     ./scripts/refresh-v2-to-fhir-maps.sh      # runs the importer
#
# V2_TO_FHIR_TARBALL=<file> uses an archive already downloaded instead.
#
set -euo pipefail

COMMIT="${1:-873b331b3890c8bc5d62ef9b4dabb41801aac70d}"
DEST="${2:-.v2-to-fhir}"
URL="https://codeload.github.com/HL7/v2-to-fhir/tar.gz/$COMMIT"
# SHA-256 of `sha256sum` over mappings/** and LICENSE, sorted by path, at
# the pinned commit. Another commit is fetched unchecked, with a warning.
PINNED_COMMIT="873b331b3890c8bc5d62ef9b4dabb41801aac70d"
PINNED_DIGEST="f6c9d630dc607d1e9c4421a49c5a4ece210ce89580c57a848a216388ccab860d"

# GNU coreutils, or the macOS equivalent; the output format is the same.
if command -v sha256sum >/dev/null 2>&1; then
    SHA256=(sha256sum)
else
    SHA256=(shasum -a 256)
fi

work="$(mktemp -d)"
trap 'rm -rf "$work"' EXIT

if [ -n "${V2_TO_FHIR_TARBALL:-}" ]; then
    echo "Using $V2_TO_FHIR_TARBALL…"
    cp "$V2_TO_FHIR_TARBALL" "$work/source.tgz"
else
    echo "Fetching HL7/v2-to-fhir at $COMMIT…"
    curl -fsSL "$URL" -o "$work/source.tgz"
fi

mkdir "$work/source"
tar xzf "$work/source.tgz" -C "$work/source" --strip-components=1
if [ ! -d "$work/source/mappings" ] || [ ! -f "$work/source/LICENSE" ]; then
    echo "error: the archive has no mappings/ folder or LICENSE" >&2
    exit 1
fi

digest="$(cd "$work/source" && find mappings LICENSE -type f -print0 | LC_ALL=C sort -z | xargs -0 "${SHA256[@]}" | "${SHA256[@]}" | cut -d' ' -f1)"
if [ "$COMMIT" = "$PINNED_COMMIT" ]; then
    if [ "$digest" != "$PINNED_DIGEST" ]; then
        echo "error: the mapping files differ from the pinned ones" >&2
        echo "  expected $PINNED_DIGEST" >&2
        echo "  got      $digest" >&2
        exit 1
    fi
else
    echo "warning: $COMMIT is not the pinned commit; content digest $digest (not checked)" >&2
fi

rm -rf "$DEST"
mkdir -p "$DEST"
cp -R "$work/source/mappings" "$work/source/LICENSE" "$DEST/"
echo "$COMMIT" > "$DEST/COMMIT"

count=$(find "$DEST/mappings" -name '*.csv' | wc -l | tr -d ' ')
echo
echo "Mappings: $DEST/mappings ($count CSV files, commit $COMMIT)"
echo
echo "Compile them with:"
echo "  ./scripts/refresh-v2-to-fhir-maps.sh"
