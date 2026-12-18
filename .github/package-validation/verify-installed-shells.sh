#!/bin/sh
# Load the installed Bash, Zsh, and Fish completions in clean shell processes.
# Usage: verify-installed-shells.sh PACKAGE PREFIX ZSH-DIRECTORY
set -eu

if [ "$#" -ne 3 ]; then
    printf 'usage: %s PACKAGE PREFIX ZSH-DIRECTORY\n' "$0" >&2
    exit 2
fi
package_name=$1
prefix=$2
zsh_directory=$3
share=$prefix/share

for completion in \
    "$share/bash-completion/completions/$package_name" \
    "$share/zsh/$zsh_directory/_$package_name" \
    "$share/fish/vendor_completions.d/$package_name.fish"
do
    if [ ! -s "$completion" ]; then
        printf 'FAIL: package %s is missing completion %s\n' "$package_name" "$completion" >&2
        exit 1
    fi
done

# Only private test prefixes need a Netsuke-specific search path. The
# macOS installer targets the system Zsh prefix even on Apple Silicon.
framework=
zsh_path=$PATH
discovery=${NETSUKE_VERIFY_FISH_DISCOVERY:-0}
case "$prefix" in
    /usr) framework=/usr/share/bash-completion/bash_completion ;;
    /usr/local)
        framework_root=$(brew --prefix bash-completion@2)
        framework=$framework_root/share/bash-completion/bash_completion
        zsh_path=/bin:$PATH
        discovery=1
        ;;
esac

# Positional arguments keep paths out of executable shell text. No profile can
# register a stale completion and make the package appear usable.
if ! bash --noprofile --norc -c '
    if [[ -n $2 ]]; then
        source "$2" || exit
        if declare -F _comp_load >/dev/null; then
            _comp_load netsuke || exit
        else
            _completion_loader netsuke
            [[ $? == 124 ]] || exit 1
        fi
    else
        source "$1" || exit
    fi
    complete -p netsuke || exit
    COMP_WORDS=(netsuke --he)
    COMP_CWORD=1
    COMP_LINE="netsuke --he"
    COMP_POINT=${#COMP_LINE}
    _netsuke "${COMP_WORDS[0]}" "${COMP_WORDS[COMP_CWORD]}" "${COMP_WORDS[COMP_CWORD-1]}" || exit
    [[ " ${COMPREPLY[*]} " == *" --help "* ]]
' sh "$share/bash-completion/completions/$package_name" "$framework"; then
    printf 'FAIL: package %s Bash completion did not complete --help\n' "$package_name" >&2
    exit 1
fi
printf 'PASS: package %s Bash completion returns --help\n' "$package_name"

if ! PATH="$zsh_path" zsh -f -c '
    [[ -n $2 ]] || fpath=("$1" $fpath)
    autoload -Uz compinit
    compinit -D -i || exit
    [[ ${_comps[netsuke]} == _netsuke ]] || exit 1
    autoload +X _netsuke || exit
    [[ ${functions_source[_netsuke]} == "$1/_netsuke" ]] || exit 1
    # Completion functions require an active ZLE completion context. A private
    # pseudo-terminal supplies that context and observes the expanded word.
    zmodload zsh/zpty || exit
    zpty -b probe zsh -f || exit
    trap "zpty -d probe" EXIT
    # The terminal echoes input before executing it. Only the child can
    # produce the contiguous marker by expanding the parameter expression.
    setup="PS1=;"
    [[ -n $2 ]] || setup+=" fpath=(${(q)1} \$fpath);"
    setup+=" autoload -Uz compinit"
    setup+="; compinit -D -i && bindkey \"^I\" expand-or-complete || exit 1"
    setup+="; print -r -- NETSUKE_\${:-READY}"
    zpty -w probe "$setup" || exit
    output=""
    # Under emulation compinit scans hundreds of files before ZLE can start.
    deadline=$(( SECONDS + 180 ))
    while (( SECONDS < deadline )); do
        while zpty -r probe piece; do output+=$piece; done
        [[ $output == *NETSUKE_READY* ]] && break
        zpty -t probe || break
        sleep 0.05
    done
    if [[ $output != *NETSUKE_READY* ]]; then
        print -ru2 -- "Zsh completion initialization failed: $output"
        exit 1
    fi
    deadline=$(( SECONDS + 30 ))
    zpty -w -n probe "netsuke --he$(printf "\\t")" || exit
    output=""
    while (( SECONDS < deadline )); do
        while zpty -r probe piece; do output+=$piece; done
        [[ $output == *--help* ]] && exit 0
        sleep 0.05
    done
    print -ru2 -- "No Zsh --help completion: $output"
    exit 1
' sh "$share/zsh/$zsh_directory" "$framework"; then
    printf 'FAIL: package %s Zsh completion did not load or complete --help from %s\n' "$package_name" "$share/zsh/$zsh_directory" >&2
    exit 1
fi
printf 'PASS: package %s Zsh loads its installed completion and returns --help\n' "$package_name"

# PRoot cannot reliably autoload even Fish's own vendor functions. The
# Podman install on every Linux target independently requires discovery.
set -- --no-config
if [ "$discovery" = 1 ]; then
    set --
fi
if ! fish "$@" /dev/stdin "$share/fish/vendor_completions.d/$package_name.fish" "$discovery" <<'FISH'
    if test "$argv[2]" != 1
        set -g fish_complete_path
        source "$argv[1]"; or exit
    end
    complete -C "netsuke --he" | string match -qr "^--help(\\t|\$)"; or exit 1
    complete -c netsuke | string match -q "*netsuke*"
FISH
then
    printf 'FAIL: package %s Fish completion did not complete --help\n' "$package_name" >&2
    exit 1
fi
printf 'PASS: package %s Fish completion returns --help\n' "$package_name"
