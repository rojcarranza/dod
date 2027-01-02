#!/usr/bin/env bash
# Judges a commit of dod on this Mac, as GitHub's Mac did before, and sends what dod found as the
# branch mac-result/<commit>. The gate of the commit's pull request takes it from there.
#
# scripts/mac-check.sh <commit>
#
# It ends with 0 where dod passed the commit and 1 where it refused it, and either result is sent.
# With 2 nothing was sent.
#
# The commit's code runs under your account, in a scratch home and with none of your variables, but
# in no sandbox. So this takes a commit from a branch of dod itself, and never one of a fork.
set -euo pipefail

project=rojcarranza/dod
# How many jobs each build of cargo starts, so that the Mac keeps room for other work. As many tests
# run at once, by .config/nextest.toml, and each of them may start such a build.
jobs=4
# The one that the gate installs on GitHub's computers.
mise=2026.12.22

cannot() {
	echo "mac-check: $1" >&2
	exit 2
}

scratch='' sent=''
# Any step can end the script with a code of its own, and 1 would say that a result was sent.
leave() {
	local code=$?
	[ -z "$scratch" ] || rm -rf "$scratch"
	[ -z "$sent" ] || exit "$code"
	[ "$code" = 2 ] || echo "mac-check: a step failed, so nothing was sent" >&2
	exit 2
}
trap leave EXIT
trap 'exit 2' INT TERM HUP

[ "$(uname -s)" = Darwin ] || cannot "this is not a Mac"
[ $# = 1 ] || cannot "name one commit"
# bashcov needs 4.3, macOS has 3.2, and before 4.4 an empty array counts as unset.
((BASH_VERSINFO[0] * 100 + BASH_VERSINFO[1] >= 404)) ||
	cannot "this is Bash $BASH_VERSION. Put 4.4 or later first on the search path"
rustup=$(type -P rustup) || rustup=${CARGO_HOME:-$HOME/.cargo}/bin/rustup
[ -x "$rustup" ] || cannot "rustup is not on the search path"
case $(uname -m) in
arm64) build=arm64 sum=5c0511fd41caaf74e774a1dc87d6058ea179b0e1002a361902c54a3d9acec7d1 ;;
x86_64) build=x64 sum=9017264b433617d345d56618fee7c6b1200076326e0fd903026e88a6e8685da8 ;;
*) cannot "mise has no build for $(uname -m)" ;;
esac

origin=$(git config --get remote.origin.url) || cannot "this is no clone with an origin"
origin=${origin%.git}
[[ $origin = *[:/]"$project" ]] || cannot "origin is $origin, and not $project"

scratch=$(mktemp -d)
# Of its real path, since macOS keeps this folder behind a link and cargo names files by the real one.
scratch=$(cd "$scratch" && pwd -P)
mkdir "$scratch"/{bin,home,tmp,cargo,rustup,results}
ln -s "$BASH" "$scratch/bin/bash"
# rustup takes the tool to start from the name it is called by.
for tool in rustup cargo cargo-clippy cargo-fmt clippy-driver rustc rustdoc rustfmt; do
	ln -s "$rustup" "$scratch/bin/$tool"
done

# A repository of its own, so that the commit's code can leave no hook or setting in this one, whose
# next push has your sign-in. Its branches come from the project's address, and those of this clone
# decide nothing: a clone may fetch the pull requests of strangers into refs/remotes/origin. Neither
# do the settings of your account: they can fetch the same here, or name a hook that the commit holds.
start=$PWD
judged() {
	GIT_CONFIG_GLOBAL=/dev/null GIT_CONFIG_SYSTEM=/dev/null git -C "$scratch/dod" "$@"
}
mkdir "$scratch/dod"
address=https://github.com/$project.git
judged init --quiet --template=
judged remote add origin "$address"
judged fetch --quiet --tags origin || cannot "$address does not answer"
commit=$(git rev-parse --verify --quiet "$1^{commit}") ||
	commit=$(judged rev-parse --verify --quiet "$1^{commit}") ||
	cannot "there is no commit $1"
[ -n "$(judged for-each-ref --contains "$commit" refs/remotes/origin 2>/dev/null)" ] ||
	cannot "$commit is on no branch of $project. Push it first. A fork's commit is never run here"
judged merge-base --is-ancestor origin/main "$commit" ||
	cannot "$commit lacks main's newest commit, so the gate refuses it whatever this Mac finds"
judged checkout --quiet --detach "$commit"

# Everyone can read the branch that a result goes to.
names=$(id -un && hostname -s && scutil --get ComputerName && scutil --get LocalHostName)
# Prints each line of these files that names this computer, your account or a home folder.
named() {
	grep -Fiw -e "$names" -e "$HOME" "$@" || grep -E '/Users/' "$@"
}
# A result names files, so a path that holds such a word would cost the whole run and send nothing.
judged ls-tree -r -z --name-only "$commit" | tr '\0' '\n' >"$scratch/paths"
if named "$scratch/paths"; then
	cannot "the paths above name this computer, your account or a home folder, so nothing was judged or sent"
fi
cd "$scratch/dod"

clean() {
	env -i CI=true LANG=en_US.UTF-8 HOME="$scratch/home" TMPDIR="$scratch/tmp" \
		CARGO_HOME="$scratch/cargo" RUSTUP_HOME="$scratch/rustup" \
		MISE_YES=1 MISE_TRUSTED_CONFIG_PATHS="$scratch/dod" \
		PATH="$scratch/bin:/usr/bin:/bin:/usr/sbin:/sbin" "$@"
}

fetch() { # address, file
	curl --proto '=https' --retry 3 -fsSL -o "$2" "$1" || cannot "$1 cannot be read"
}

releases=https://github.com/$project/releases
judges=(new)
# dod's last release judges each change too, from the first one on. With none, GitHub leads to the list.
latest=$(curl --proto '=https' --retry 3 -fsSL -o /dev/null -w '%{url_effective}' "$releases/latest") ||
	cannot "GitHub does not say which release of dod is the last"
case $latest in
*/releases/tag/v*)
	mkdir "$scratch/last"
	fetch "$releases/download/${latest##*/}/dod-Darwin-$(uname -m).tar.gz" "$scratch/last.tar.gz"
	tar -xzf "$scratch/last.tar.gz" -C "$scratch/last" dod
	judges+=(last)
	;;
*/releases) ;;
*) cannot "GitHub does not say which release of dod is the last" ;;
esac

fetch "https://github.com/jdx/mise/releases/download/v$mise/mise-v$mise-macos-$build" "$scratch/bin/mise"
echo "$sum  $scratch/bin/mise" | shasum -a 256 -c - >/dev/null ||
	cannot "the mise that was downloaded has another checksum"
chmod +x "$scratch/bin/mise"

clean rustup toolchain install || cannot "the pinned Rust cannot be installed"
clean mise install || cannot "the pinned tools cannot be installed"
clean scripts/share-builds.sh "$jobs"
clean mise exec -- cargo build --quiet --locked -p dod || cannot "dod does not build at $commit"

refuses=0
for judge in "${judges[@]}"; do
	program=target/debug/dod
	[ "$judge" = new ] || program=$scratch/last/dod
	code=0
	clean mise exec -- "$program" check --json "$scratch/results/$judge.json" || code=$?
	[ "$code" -le 1 ] || cannot "dod could not judge $commit"
	refuses=$((refuses | code))
done

if named "$scratch"/results/*.json; then
	cannot "the lines above name this computer, your account or a home folder, so nothing was sent"
fi

cd "$start"
branch=mac-result/$commit
for judge in "${judges[@]}"; do
	file=$(git hash-object -w --stdin <"$scratch/results/$judge.json")
	printf '100644 blob %s\t%s.json\n' "$file" "$judge"
done >"$scratch/files"
tree=$(git mktree <"$scratch/files")
# A second run for one commit adds to the branch, so that no push has to be forced.
held=$(git ls-remote origin "refs/heads/$branch") || cannot "origin does not answer"
before=()
if [ -n "$held" ]; then
	git fetch --quiet --no-tags origin "refs/heads/$branch" || cannot "origin does not answer"
	before=(-p "${held%%[[:space:]]*}")
fi
result=$(git commit-tree "${before[@]}" -m "What dod found on a Mac at $commit" "$tree")
git push --quiet origin "$result:refs/heads/$branch" || cannot "the result could not be sent"
sent=yes
if [ "$refuses" = 0 ]; then
	echo "dod passed $commit on this Mac. Its result is the branch $branch."
else
	echo "dod refused $commit on this Mac. Its result is the branch $branch."
fi
# Which is also what the script ends with.
[ "$refuses" = 0 ]
