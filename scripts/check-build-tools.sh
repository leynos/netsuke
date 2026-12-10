#!/usr/bin/env bash
# Fast capability check for the repository's build standard.
#
# Runs before every build target so a missing tool produces an actionable
# installation hint rather than an opaque linker failure deep inside a Cargo
# invocation. Exits non-zero when a required component is absent, unusable, or
# does not match its pin.

set -euo pipefail

script_dir=$(cd -- "$(dirname -- "${BASH_SOURCE[0]}")" && pwd)
# shellcheck source=scripts/build-tools-common.sh
. "$script_dir/build-tools-common.sh"

# Report on the linker half of the prerequisites. Returns non-zero when mold is
# required but missing, unusable, or a different version from the pin. Only a
# non-Linux host is tolerated, with a note explaining what is used instead.
check_mold() {
  local pinned=$1 installed resolved
  if ! is_linux; then
    note "mold is Linux-only; falling back to the default $(uname -s) linker"
    return 0
  fi
  if ! resolved=$(command -v mold 2>/dev/null); then
    note "mold not found on PATH (pinned $pinned)"
    note 'install it with: make install-build-tools'
    return 1
  fi
  # A mold that cannot report its version is broken — a truncated download or
  # an unresolved shared library — so treat it as a failure rather than letting
  # the empty string surface as a confusing version-drift warning.
  if ! installed=$(installed_mold_version) || [ -z "$installed" ]; then
    note "mold at $resolved is on PATH but cannot report its version"
    note 'reinstall it with: make install-build-tools'
    return 1
  fi
  # Report the resolved path, not just the version: `-fuse-ld=mold` selects by
  # PATH order, so naming the winner makes an unexpected pick obvious.
  #
  # A drift from the pin fails rather than warns. An advisory pin is not a pin:
  # tolerating it means the linker actually used, and so the benchmark figures
  # and any linker-specific behaviour, silently stop matching what the
  # repository claims. `make install-build-tools` puts the pinned release ahead of
  # a distribution one on PATH, so the remedy is a single command.
  if [ "$installed" != "$pinned" ]; then
    note "mold $installed at $resolved does not match the pin $pinned"
    note 'run make install-build-tools to match'
    return 1
  fi
  note "mold $installed at $resolved"
}

# Report on the toolchain half of the prerequisites: rustup itself, the pinned
# nightly, and the active selection. Any absence or mismatch is fatal: the
# standard's parallel frontend is a nightly-only flag, and the tree
# borrow-checks only under that pin's Polonius.
#
# "Installed" is not enough. A stale directory override, an inherited
# `RUSTUP_TOOLCHAIN`, or a restored `RUSTUP_HOME` can leave a different
# compiler active while the pin sits installed beside it; the gate then reports
# success one line before Cargo rejects the nightly-only flags. Ask rustup what
# it will actually select, from the repository root so the file it discovers is
# this repository's.
check_toolchain() {
  local toolchain=$1 active
  if ! command -v rustup >/dev/null 2>&1; then
    note 'rustup not found on PATH; it is required to select the pinned nightly'
    note 'install it from https://rustup.rs'
    return 1
  fi
  if ! rustup toolchain list | grep -q "^$toolchain"; then
    note "toolchain $toolchain is not installed"
    note 'install it with: make install-build-tools'
    return 1
  fi
  # `RUSTUP_AUTO_INSTALL=0` stops the query from installing a missing channel,
  # which would turn this check into the very side effect it audits.
  if ! active=$(
    cd -- "$BUILD_TOOLS_REPO_ROOT" &&
      RUSTUP_AUTO_INSTALL=0 rustup show active-toolchain
  ); then
    note "rustup could not report the active toolchain for $toolchain"
    note 'check for a stale override with: rustup override list'
    note 'and for an inherited RUSTUP_TOOLCHAIN environment variable'
    return 1
  fi
  # The first line is the selection: `nightly-<date>-<host-triple>` followed by
  # the reason, such as `(directory override for '/repo')`. Keep the whole line
  # in the diagnostic so the override source travels with the mismatch.
  active=${active%%$'\n'*}
  local active_channel=${active%% *} host=''
  # Rustup may append the host triple to the channel. That suffix is not an
  # arbitrary label: a linked custom toolchain named with a host-shaped suffix
  # must not pass as the pin. Ask rustup for the default host and accept only
  # the exact pin or the pin qualified by that host.
  host=$(
    cd -- "$BUILD_TOOLS_REPO_ROOT" &&
      RUSTUP_AUTO_INSTALL=0 rustup show 2>/dev/null
  ) || host=''
  host=$(printf '%s\n' "$host" |
    sed -n '/^Default host: /{s/^Default host: //p;q;}') || true
  host=${host%$'\r'}
  if [ "$active_channel" = "$toolchain" ]; then
    :
  elif [ -n "$host" ] && [ "$active_channel" = "$toolchain-$host" ]; then
    :
  else
    note "active toolchain does not match the pin: expected $toolchain, found $active"
    note 'check for a stale override with: rustup override list'
    note 'and for an inherited RUSTUP_TOOLCHAIN environment variable'
    return 1
  fi
  note "toolchain $toolchain active"
}

# Run both checks unconditionally so a developer sees every missing piece in one
# pass rather than fixing them one failed run at a time.
main() {
  local status=0 mold_pin toolchain_pin
  # Resolve the pins into variables first. `fail` exits, but inside a command
  # substitution that exit kills only the subshell, so passing `$(mold_version)`
  # straight into a check would continue with an empty pin and report a
  # nonsensical drift. An assignment propagates the status, so this stops.
  mold_pin=$(mold_version) || return 1
  toolchain_pin=$(pinned_toolchain) || return 1
  check_mold "$mold_pin" || status=1
  check_toolchain "$toolchain_pin" || status=1
  [ "$status" -eq 0 ] || note 'capability check failed; see the messages above'
  return "$status"
}

main "$@"
