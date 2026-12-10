#!/usr/bin/env bash
# Read the application Rust toolchain channel from `rust-toolchain.toml`.
#
# This is the repository's single reader for the application toolchain. The
# resolver action, `pinned_toolchain` in `build-tools-common.sh`, and the
# doc-coverage recipe all invoke it, so every consumer accepts and rejects the
# same document in the same way on Linux and on Windows Git Bash.
#
# The reader deliberately models a small, flat subset of TOML rather than
# accepting anything a general parser would: exactly one `[toolchain]` table
# and exactly one double-quoted dated-nightly `channel` key. Other keys,
# arrays, and channel keys in other tables are ignored, but anything the
# subset does not recognise is refused rather than skipped. A misread pin is
# worse than a refusal because it selects a compiler nobody chose.
#
# It uses Bash built-ins only, so it runs under Git Bash on Windows without
# coreutils. Trailing carriage returns are stripped, so a CRLF checkout reads
# as the same document as its LF twin.
#
# Usage: read-toolchain-channel.sh [path-to-rust-toolchain.toml]
#
# Prints the channel on success. Every diagnostic is prefixed `toolchain:` and
# names the file; the Polonius minimum-date policy belongs to the tests, not
# here, because this reader answers only "what channel does the file declare?".

set -euo pipefail

# Resolve this script's directory with parameter expansion rather than an
# external `dirname`, so the reader needs no utility beyond Bash itself.
script_path=${BASH_SOURCE[0]}
case $script_path in
  */*)
    script_dir=${script_path%/*}
    [ -n "$script_dir" ] || script_dir=/
    ;;
  *)
    script_dir=.
    ;;
esac
script_dir=$(cd -- "$script_dir" && pwd)
default_file="$script_dir/../rust-toolchain.toml"
file=${1:-$default_file}

fail() {
  printf 'toolchain: %s\n' "$*" >&2
  exit 1
}

# Remove a TOML inline comment while respecting quoted strings, so a `#` in a
# value survives and one outside a string ends the line. A backslash in a
# double-quoted string escapes the next character.
strip_comment() {
  local text=$1 char in_string='' escaped=0 result=''
  local index
  for ((index = 0; index < ${#text}; index++)); do
    char=${text:index:1}
    if [ "$escaped" -eq 1 ]; then
      result+=$char
      escaped=0
      continue
    fi
    if [ -n "$in_string" ]; then
      result+=$char
      if [ "$in_string" = '"' ] && [ "$char" = "\\" ]; then
        escaped=1
        continue
      fi
      [ "$char" != "$in_string" ] || in_string=''
      continue
    fi
    case $char in
      '"' | "'")
        in_string=$char
        result+=$char
        ;;
      '#') break ;;
      *) result+=$char ;;
    esac
  done
  printf '%s' "$result"
}

# Return the net change in bracket depth on one line, counting only brackets
# outside quoted strings. A TOML array may contain a string such as "["; that
# bracket is data and must not keep the array open.
bracket_delta() {
  local text=$1 char in_string='' escaped=0 delta=0
  local index
  for ((index = 0; index < ${#text}; index++)); do
    char=${text:index:1}
    if [ "$escaped" -eq 1 ]; then
      escaped=0
      continue
    fi
    if [ -n "$in_string" ]; then
      if [ "$in_string" = '"' ] && [ "$char" = "\\" ]; then
        escaped=1
        continue
      fi
      [ "$char" != "$in_string" ] || in_string=''
      continue
    fi
    case $char in
      '"' | "'") in_string=$char ;;
      '[') delta=$((delta + 1)) ;;
      ']') delta=$((delta - 1)) ;;
    esac
  done
  printf '%s' "$delta"
}

# Detect a triple-quote delimiter outside ordinary quoted strings. A single-line
# value such as `"'''"` is data, not a multiline string, and must not be
# rejected; a delimiter outside quotes starts a string the subset cannot model.
has_multiline_delimiter() {
  local text=$1 char quote='' escaped=0 index
  for ((index = 0; index < ${#text}; index++)); do
    char=${text:index:1}
    if [ "$escaped" -eq 1 ]; then
      escaped=0
      continue
    fi
    if [ -n "$quote" ]; then
      if [ "$quote" = '"' ] && [ "$char" = "\\" ]; then
        escaped=1
        continue
      fi
      [ "$char" != "$quote" ] || quote=''
      continue
    fi
    case $char in
      '"' | "'")
        if [ "${text:index:3}" = "$char$char$char" ]; then
          return 0
        fi
        quote=$char
        ;;
    esac
  done
  return 1
}

# `-f` also rejects a directory or a device, which a reader pretending to parse
# TOML must not accept.
[ -f "$file" ] || fail "cannot read toolchain file: $file"
[ -r "$file" ] || fail "cannot read toolchain file: $file"

section=''
seen_table=0
seen_channel=0
channel=''
array_depth=0
line_number=0

while IFS= read -r line || [ -n "$line" ]; do
  line_number=$((line_number + 1))
  # A CRLF checkout must read as its LF twin.
  line=${line%$'\r'}
  content=$(strip_comment "$line")

  # A multiline string can contain declarations and comment-looking text.
  # The subset has no multiline strings, so refuse a delimiter outside ordinary
  # quotes before the array branch can treat a continuation line as ignorable
  # data rather than tracking string state across lines.
  if has_multiline_delimiter "$content"; then
    fail "multiline strings are not supported in $file"
  fi

  # While an array is open, continuation lines are data for a key the reader
  # ignores. Track only bracket depth; the strings inside are not inspected.
  if (( array_depth > 0 )); then
    array_depth=$((array_depth + $(bracket_delta "$content")))
    (( array_depth >= 0 )) || fail "malformed array on line $line_number of $file"
    continue
  fi

  # Trim both ends; trailing whitespace is insignificant on a header or value.
  content=${content#"${content%%[![:space:]]*}"}
  content=${content%"${content##*[![:space:]]}"}
  [ -n "$content" ] || continue

  if [[ $content == \[* ]]; then
    # A dotted table name such as `[toolchain.something]` is outside the
    # subset; so is a missing closing bracket. Both are refused rather than
    # treated as ordinary text, which would silently skip the table.
    [[ $content =~ ^\[([A-Za-z0-9_-]+)\]$ ]] ||
      fail "malformed section header on line $line_number of $file"
    section=${BASH_REMATCH[1]}
    if [ "$section" = toolchain ]; then
      seen_table=$((seen_table + 1))
      [ "$seen_table" -eq 1 ] || fail "duplicate [toolchain] table in $file"
    fi
    continue
  fi

  if [[ $content =~ ^([A-Za-z0-9_-]+)[[:space:]]*=(.*)$ ]]; then
    key=${BASH_REMATCH[1]}
    value_text=${BASH_REMATCH[2]}
  elif [[ $content =~ ^([^=[:space:]]+)[[:space:]]*= ]]; then
    # A dotted key is how a general TOML reader could spell
    # `toolchain.channel`; this reader has no notion of dotted paths, so it
    # refuses rather than answering from a partial reading.
    fail "dotted key ${BASH_REMATCH[1]} is not supported in $file"
  else
    fail "unrecognized line $line_number in $file"
  fi

  # Open or close a value array, or refuse a stray closing bracket. An array
  # value for the channel is refused before the array is skipped, so a second
  # `channel = [` cannot hide behind the duplicate check.
  depth=$(bracket_delta "$value_text")
  if (( depth > 0 )); then
    if [ "$section" = toolchain ] && [ "$key" = channel ]; then
      fail "channel must be a double-quoted string in $file"
    fi
    array_depth=$depth
    continue
  fi
  (( depth == 0 )) || fail "malformed array on line $line_number of $file"

  [ "$section" = toolchain ] || continue
  [ "$key" = channel ] || continue

  [ "$seen_channel" -eq 0 ] || fail "duplicate channel in $file"
  seen_channel=1

  [[ $value_text =~ ^[[:space:]]*\"([^\"]*)\"[[:space:]]*$ ]] ||
    fail "channel must be a double-quoted string in $file"
  channel=${BASH_REMATCH[1]}

  [ -n "$channel" ] || fail "channel is empty in $file"
  [[ $channel =~ ^nightly-([0-9]{4})-([0-9]{2})-([0-9]{2})$ ]] ||
    fail "invalid channel \"$channel\" in $file; expected a dated nightly such as \"nightly-2030-01-02\""
  month=${BASH_REMATCH[2]}
  day=${BASH_REMATCH[3]}
  # `10#` forces base ten: without it 08 and 09 are invalid octal literals.
  (( 10#$month >= 1 && 10#$month <= 12 )) ||
    fail "invalid channel \"$channel\" in $file; the month must be 01-12"
  (( 10#$day >= 1 && 10#$day <= 31 )) ||
    fail "invalid channel \"$channel\" in $file; the day must be 01-31"
done <"$file"

(( array_depth == 0 )) || fail "unterminated array in $file"
[ "$seen_table" -eq 1 ] || fail "missing [toolchain] table in $file"
[ "$seen_channel" -eq 1 ] || fail "missing channel in $file"

printf '%s\n' "$channel"