#!/bin/sh
set -u
log=@LOG@
real=@REAL@

record_invocation() {
  index=0
  while [ -e "$log/invocation-$index.argv" ]; do
    index=$((index + 1))
  done
  prefix="$log/invocation-$index"
  printf '%s\000' "$@" > "$prefix.argv"
  printf '%s\n' "$PWD" > "$prefix.cwd"
  printf '%s' "${SHALLOW_END_WITNESS-}" > "$prefix.witness"

  # Parse Netsuke's argument shape: `[-j N] -f BUILD_FILE [-- targets...]`.
  # The first pass only reads the build file; the function's positional
  # parameters stay intact for the second pass, which shifts past the options
  # and `--` so the remaining `"$@"` holds each target as its own word.
  build_file=""
  expect_build_file=0
  seen_separator=0
  for argument in "$@"; do
    if [ "$seen_separator" -eq 1 ]; then
      break
    fi
    if [ "$expect_build_file" -eq 1 ]; then
      build_file=$argument
      expect_build_file=0
      continue
    fi
    case "$argument" in
      -f) expect_build_file=1 ;;
      --) seen_separator=1 ;;
      *) ;;
    esac
  done

  if [ -n "$build_file" ] && [ -f "$build_file" ]; then
    /bin/cp "$build_file" "$prefix.build"
    # Ask the real Ninja for the command plan it would run. Both streams go to
    # the log: Netsuke parses Ninja's standard output, so the shim must not add
    # anything to it. Targets stay positional parameters so spaces and glob
    # characters are never re-split by the shell.
    expect_build_file=0
    while [ "$#" -gt 0 ]; do
      argument=$1
      if [ "$expect_build_file" -eq 1 ]; then
        expect_build_file=0
        shift
        continue
      fi
      case "$argument" in
        -f)
          expect_build_file=1
          shift
          ;;
        --)
          shift
          break
          ;;
        *)
          shift
          ;;
      esac
    done
    if [ "$#" -gt 0 ]; then
      if "$real" -f "$build_file" -t commands "$@" > "$prefix.plan" 2>> "$prefix.plan.err"; then :; else
        /bin/rm -f "$prefix.plan"
      fi
    else
      if "$real" -f "$build_file" -t commands > "$prefix.plan" 2>> "$prefix.plan.err"; then :; else
        /bin/rm -f "$prefix.plan"
      fi
    fi
  else
    : > "$prefix.build"
  fi
}

# A function call gets its own positional parameters, so parsing targets here
# never consumes the original argument vector forwarded to the real Ninja.
record_invocation "$@"
exec "$real" "$@"
