#!/usr/bin/env bash
# Stands between cargo and rustc, and compiles each package of a registry once: a later build of any
# project gets copies of what the first one wrote.
#
# Such a package never changes, and cargo names in the call all that shapes what comes out. So two
# calls that differ in the folder they build in alone write the same.
set -eu

folder='' id='' source='' last=''
for argument; do
	case $argument in
	extra-filename=*) id=${argument#*=} ;;
	*/registry/src/*.rs) source=$argument ;;
	esac
	[ "$last" != --out-dir ] || folder=$argument
	last=$argument
done
if [ -z "$source" ] || [ -z "$folder" ] || [ -z "$id" ]; then
	exec "$@"
fi

root=${folder%/debug/*}
call="$*"
call=${call//"$root"/@root@}
sum=$(cksum <<<"$call")
kept=${source%%/registry/src/*}/compiled/${id#-}-${sum%% *}

# The call is written last, so nobody takes what is still being copied.
if [ -f "$kept/call" ] && [ "$(<"$kept/call")" = "$call" ]; then
	cp "$kept"/files/* "$folder"
	printed=$(<"$kept/printed")
	for list in "$folder"/*"$id.d"; do
		files=$(<"$list")
		printf '%s\n' "${files//@root@/$root}" >"$list"
	done
	[ -z "$printed" ] || printf '%s\n' "${printed//@root@/$root}" >&2
	exit 0
fi

code=0
printed=$("$@" 2>&1) || code=$?
[ -z "$printed" ] || printf '%s\n' "$printed" >&2
[ "$code" -eq 0 ] || exit "$code"
mkdir -p "${kept%/*}"
if mkdir "$kept" 2>/dev/null; then
	mkdir "$kept/files"
	cp "$folder"/*"$id"* "$kept/files"
	for list in "$kept"/files/*.d; do
		files=$(<"$list")
		printf '%s\n' "${files//"$root"/@root@}" >"$list"
	done
	printf '%s\n' "${printed//"$root"/@root@}" >"$kept/printed"
	printf '%s\n' "$call" >"$kept/call"
fi
