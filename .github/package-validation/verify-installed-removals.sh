#!/bin/sh
# Exercise the installed files only on disposable package-validation hosts.
# Usage: verify-installed-removals.sh PREFIX ZSH-DIRECTORY
set -eu
prefix=$1
zsh_directory=$2
case "$zsh_directory" in
    site-functions|vendor-completions) ;;
    *) exit 2 ;;
esac
helpers=$(dirname "$0")
suffix=
case "$0" in *.sh) suffix=.sh ;; esac

move_payload() {
    if [ "$prefix" = /usr/local ]; then
        sudo /bin/mv "$1" "$2"
    else
        mv "$1" "$2"
    fi
}

# Keep the backup on the same filesystem and restore it even if the
# verifier accepts a broken installation or emits the wrong diagnostic.
reject_removal() (
    file=$1
    diagnostic=$2
    shift 2
    backup=$file.netsuke-check-$$
    test -s "$file" && test ! -e "$backup" || exit 1
    trap 'if [ -f "$backup" ]; then move_payload "$backup" "$file" || exit 1; fi' EXIT
    trap 'exit 1' HUP INT TERM
    move_payload "$file" "$backup"
    if output=$("$@" 2>&1); then
        printf 'FAIL: package netsuke accepted removal of %s\n' "$file" >&2
        exit 1
    fi
    case "$output" in
        *"FAIL: package netsuke is missing $diagnostic"*) ;;
        *)
            printf 'FAIL: unexpected diagnostic for %s: %s\n' "$file" "$output" >&2
            exit 1 ;;
    esac
    printf 'PASS: package netsuke rejected removal of %s\n' "$file"
)

manual=$prefix/share/man/man1/netsuke.1
file=$manual
if [ -s "$manual.gz" ]; then file=$manual.gz; fi
reject_removal "$file" "manual page $manual" \
    sh "$helpers/verify-installed-manpage$suffix" netsuke "$prefix"
for file in \
    "$prefix/share/bash-completion/completions/netsuke" \
    "$prefix/share/zsh/$zsh_directory/_netsuke" \
    "$prefix/share/fish/vendor_completions.d/netsuke.fish"
do
    reject_removal "$file" "completion $file" \
        sh "$helpers/verify-installed-shells$suffix" netsuke "$prefix" "$zsh_directory"
done
