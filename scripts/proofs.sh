#!/bin/sh
# Runs the script of this name from the new-project skill, at the commit named here. Its tests are there.
# plan-first.sh and proofs.sh hold the same text. An update changes the three lines below in both.
set -eu
commit=92601e4daf32423010a38b1263aa12588d92fc7f
stages=6db2a2c8885778495b6b3301ffb6cacf9771adc57f0e8b4f0efd944996c77ee2
proofs=c937b3d7a149d8e2e8bbbc15d8e0ace14353d86fdc956cf7903dc39baf3cdbe8

source=https://raw.githubusercontent.com/rojcarranza/skills/$commit/skills/new-project/scripts
folder=${NEW_PROJECT_TOOLS:-${XDG_CACHE_HOME:-$HOME/.cache}/new-project}/check-$commit

stop() {
	echo "${0##*/}: $*" >&2; exit 2
}

sum() {
	if command -v sha256sum >/dev/null; then sha256sum "$1"; else shasum -a 256 "$1"; fi
}

# A pull request's proofs/setup.sh can write in the kept folder, even while the check runs. So what
# is judged and run is a copy of this run's own, and only a copy that passed is kept.
# Each step is one line, since a run must reach every line whether the file was kept or not.
take() { # name sha256
	kept=$folder/$1
	[ -f "$kept" ] || curl -fsSL --retry 2 -o "$own/$1" "$source/$1" || stop "could not download $source/$1. Connect to the network and try again"
	[ ! -f "$kept" ] || cp "$kept" "$own/$1" || stop "cannot read $kept. Delete $folder and try again"
	case "$(sum "$own/$1")" in "$2 "*) ;; *) stop "$1 from $folder or its download is not the script that is pinned here. Delete $folder and try again" ;; esac
	[ -f "$kept" ] || { mkdir -p "$folder" && cp "$own/$1" "$kept.$$" && mv "$kept.$$" "$kept"; } || stop "cannot write $kept. Make $folder a folder you can write"
}

# macOS's mktemp ignores TMPDIR unless it is given a path.
own=$(mktemp -d "${TMPDIR:-/tmp}/check.XXXXXX") || stop "cannot make a temporary folder in ${TMPDIR:-/tmp}. Set TMPDIR to one you can write"
trap 'rm -rf "$own"' EXIT
trap 'exit 2' HUP INT TERM

# proofs.sh starts the plan-first.sh beside it, so neither runs before both are what is named above.
take plan-first.sh "$stages"
take proofs.sh "$proofs"
sh "$own/${0##*/}" "$@"
