#!/usr/bin/env bash
# Run from the repository root after make build. Only setup needs the network.
set -euo pipefail
engine=${CONTAINER_ENGINE:-docker}
suite="$PWD/tests/repository_examples"
fixtures=$(mktemp -d)
trap 'rm -rf "$fixtures"' EXIT
test -x target/debug/netsuke

# CC0 originals from raw.pixls.us, verified against the repository's SHA-256.
fetch_raw() {
    local destination="$fixtures/$1.CR2"
    curl --fail --silent --show-error --location --proto '=https' --proto-redir '=https' \
        --max-time 120 --max-filesize 12000000 --output "$destination" \
        "https://raw.pixls.us/getfile.php/$2"
    printf '%s  %s\n' "$3" "$destination" | sha256sum --check
    chmod 644 "$destination"
}

fetch_raw first '1185/nice/Canon%20-%20EOS%20Kiss%20Digital%20N%20-%20RAW%20(3:2).CR2' \
    49c78e5c36255cdd3f9fd219e86e3325bfa67be4d8d1ab5e21c21c3fd53c294e
fetch_raw second '1230/nice/Canon%20-%20EOS%20Digital%20Rebel%20XT%20-%20RAW%20(3:2).CR2' \
    4b47ba27c0090efa091aaf99babc76d9a3e6f6f121b443d6c58c3ce7275cd770

image=$("$engine" build --quiet -f "$suite/Containerfile" "$suite")
"$engine" run --rm --network none --user 1000:1000 --cpus=2 -e OMP_NUM_THREADS=2 \
    -v "$PWD/target/debug/netsuke:/usr/local/bin/netsuke:ro" \
    -v "$PWD/examples:/examples:ro" \
    -v "$fixtures/first.CR2:/first.CR2:ro" \
    -v "$fixtures/second.CR2:/second.CR2:ro" \
    -v "$suite/build.sh:/suite.sh:ro" "$image" timeout -k 15s 10m xvfb-run -a bash /suite.sh
