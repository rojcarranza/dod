#!/bin/sh
# A case script reads this in before it calls cargo. Cargo then puts the program that it starts in a
# folder of this run alone, which goes when the script ends.
#
# The proof check runs the rules side by side. On macOS each call of cargo puts a new copy of its
# program in the place of the last one, also with nothing to build. A rule that was starting that one
# was killed, found no file or never came to its first line, and was refused although its proof held.
# What cargo compiles stays in the shared folder, so no rule compiles it again.
set -eu
mkdir -p target
own=$(mktemp -d target/cases.XXXXXX)
trap 'rm -rf "$own"' EXIT
trap 'exit 2' HUP INT TERM
export CARGO_BUILD_BUILD_DIR=target CARGO_TARGET_DIR="$own"
