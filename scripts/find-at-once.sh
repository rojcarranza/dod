#!/usr/bin/env bash
# Runs a command that finds the programs which the gate starts most in the first folder it searches.
#
# macOS starts and ends a process for each folder searched before the one that holds the program.
# On GitHub's computers about fifteen folders stand before a script's Bash, and fifty before cc.
set -eu

first=$(mktemp -d)
trap 'rm -rf "$first"' EXIT
for name in bash cc git; do
	ln -s "$(command -v "$name")" "$first/$name"
done
PATH=$first:$PATH "$@"
