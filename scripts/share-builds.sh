#!/usr/bin/env bash
# Has every cargo of this account compile a package of a registry once, and leave out what only a
# person at work needs of a build. For a computer that is thrown away after the gate, since the
# setting stays.
#
# scripts/share-builds.sh [<how many jobs a build may run at once>]
#
# dod takes the variables of cargo and rustc out of what it starts, so only cargo's own file reaches
# the builds of dod's samples.
set -eu

scripts() {
	cd "${0%/*}"
	pwd
}

home=${CARGO_HOME:-$HOME/.cargo}
mkdir -p "$home"
jobs=${1:+jobs = $1}
cat >>"$home/config.toml" <<END
[build]
$jobs
rustc-wrapper = "$(scripts)/rustc-from-store.sh"
incremental = false

[profile.dev]
debug = false
END
