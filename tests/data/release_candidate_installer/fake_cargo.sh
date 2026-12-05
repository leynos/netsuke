#!/usr/bin/env bash
# Stand in for Cargo, resolving its output directory as Cargo does:
# `--target-dir` wins over `CARGO_TARGET_DIR`, which wins over `target`, and a
# `CARGO_BUILD_TARGET` triple adds a directory level.
set -euo pipefail

if [[ "${NETSUKE_PLATFORM_LINKER:-}" != "1" ]]; then
  echo 'candidate build must explicitly opt out of the development linker' >&2
  exit 1
fi

printf '%s\n' "$*" > "${NETSUKE_CARGO_ARGS}"
printf '%s\n' "${RUSTFLAGS-<unset>}" > "${NETSUKE_CARGO_RUSTFLAGS}"

target_dir="${CARGO_TARGET_DIR:-target}"
while (($#)); do
  if [[ "$1" == "--target-dir" ]]; then
    target_dir="$2"
    shift
  fi
  shift
done

output_dir="${target_dir}/${CARGO_BUILD_TARGET:+${CARGO_BUILD_TARGET}/}release"
mkdir -p "${output_dir}"

# A test may fail the build after Cargo has started writing its target
# directory, as a real compile error does, but before any binary exists.
if [[ -n "${NETSUKE_FAKE_CARGO_STATUS:-}" ]]; then
  echo 'fake cargo: simulated build failure' >&2
  exit "${NETSUKE_FAKE_CARGO_STATUS}"
fi

cat > "${output_dir}/${NETSUKE_FAKE_BINARY_NAME}" <<'BINARY'
#!/usr/bin/env bash
printf 'netsuke %s\n' "${NETSUKE_FAKE_VERSION}"
BINARY
chmod +x "${output_dir}/${NETSUKE_FAKE_BINARY_NAME}"
