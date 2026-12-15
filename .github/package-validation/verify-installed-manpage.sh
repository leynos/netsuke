#!/bin/sh
# Require the manual page installed by this package and resolve it with man.
# Usage: verify-installed-manpage.sh PACKAGE PREFIX
set -eu
if [ "$#" -ne 2 ]; then
    printf 'usage: %s PACKAGE PREFIX\n' "$0" >&2
    exit 2
fi
package_name=$1
prefix=$2
manual=$prefix/share/man/man1/$package_name.1
if [ ! -s "$manual" ] && [ ! -s "$manual.gz" ]; then
    printf 'FAIL: package %s is missing manual page %s[.gz]\n' "$package_name" "$manual" >&2
    exit 1
fi
if ! resolved=$(MANPATH="$prefix/share/man" man -w "$package_name"); then
    printf 'FAIL: package %s installed manual page cannot be resolved\n' "$package_name" >&2
    exit 1
fi
case "$resolved" in
    "$manual"|"$manual.gz") ;;
    *)
        printf 'FAIL: package %s manual page resolved outside its payload: %s\n' "$package_name" "$resolved" >&2
        exit 1
        ;;
esac
printf 'PASS: package %s manual page resolves to %s\n' "$package_name" "$resolved"
