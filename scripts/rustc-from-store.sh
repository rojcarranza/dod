#!/usr/bin/env bash
# Stands between cargo and rustc, and compiles each package of a registry once: a later build of any
# project gets copies of what the first one wrote.
#
# Such a package never changes. What comes out is shaped by the call, where cargo names the version,
# the features and all that the package is built against, and by the few variables that rustc reads
# itself. So two calls that differ in the folder they build in alone write the same.
set -eu

folder='' name='' id='' source='' last=''
for argument; do
	case $argument in
	extra-filename=*) name=${argument#*=} ;;
	metadata=*) id=${argument#*=} ;;
	*/registry/src/*.rs) source=$argument ;;
	esac
	[ "$last" != --out-dir ] || folder=$argument
	last=$argument
done
if [ -z "$source" ] || [ -z "$folder" ] || [ -z "$id" ]; then
	exec "$@"
fi

root=${folder%/debug/*}
call="$* ${RUSTC_BOOTSTRAP-} ${SDKROOT-} ${MACOSX_DEPLOYMENT_TARGET-}"
call=${call//"$root"/@root@}
sum=$(cksum <<<"$call")
kept=${source%%/registry/src/*}/compiled/$id-${sum%% *}

if [ ! -d "$kept" ]; then
	code=0
	printed=$("$@" 2>&1) || code=$?
	if [ "$code" -ne 0 ]; then
		printf '%s\n' "$printed" >&2
		exit "$code"
	fi
	mkdir -p "$kept.$$/files"
	# The program of a build script has no such name, and a folder of its own.
	cp "$folder"/*"$name"* "$kept.$$/files"
	for list in "$kept.$$"/files/*.d; do
		files=$(<"$list")
		printf '%s\n' "${files//"$root"/@root@}" >"$list"
	done
	printf '%s\n' "${printed//"$root"/@root@}" >"$kept.$$/printed"
	printf '%s\n' "$call" >"$kept.$$/call"
	# Of two builds at once the first to get here is kept, and the other one takes its files too. A
	# package may hold the folder it was built in, and rustc refuses one that was built against
	# another copy of a package than the one it finds.
	ln -sn "$kept.$$" "$kept" 2>/dev/null || true
fi

[ "$(<"$kept/call")" = "$call" ] || exec "$@"
cp "$kept"/files/* "$folder"
for list in "$folder"/*"$name.d"; do
	files=$(<"$list")
	printf '%s\n' "${files//@root@/$root}" >"$list"
done
printed=$(<"$kept/printed")
[ -z "$printed" ] || printf '%s\n' "${printed//@root@/$root}" >&2
