#!/usr/bin/env bash
# Has every cargo of this account keep what it compiles in one store, and take it from there the
# next time. For a computer that is thrown away after the gate, since the setting stays.
#
# dod takes the variables of cargo and rustc out of what it starts, so only cargo's own file reaches
# the builds of dod's samples.
set -eu

home=${CARGO_HOME:-$HOME/.cargo}
mkdir -p "$home"

# sccache looks a build up by each variable that starts with CARGO_ too. Those of cargo-llvm-cov name
# the folder that one sample builds in, so no other sample would find what it compiled. sccache
# keeps a macro package only on request, since it does not look at the system's libraries that one is
# linked with. Those stay the same here, as the store never leaves this computer.
cat >"$home/rustc-from-store" <<END
#!/bin/sh
unset CARGO_LLVM_COV_TARGET_DIR CARGO_LLVM_COV_BUILD_DIR
export SCCACHE_CACHE_PROC_MACROS=1
exec "$(command -v sccache)" "\$@"
END
chmod +x "$home/rustc-from-store"
printf '[build]\nrustc-wrapper = "%s"\n' "$home/rustc-from-store" >>"$home/config.toml"

# The first build would else start the server, and hand it that build's variables. It ends by itself
# after ten quiet minutes, unless told otherwise. Only with a base folder does it also leave the
# folder of a build out of where that build's scripts wrote.
SCCACHE_IDLE_TIMEOUT=0 SCCACHE_BASEDIRS=${TMPDIR:-/tmp} sccache --start-server
