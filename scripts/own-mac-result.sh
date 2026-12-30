#!/usr/bin/env bash
# Waits for what an own Mac found on a commit, which scripts/mac-check.sh sends as a branch, and puts
# it where `dod join` reads it.
#
# scripts/own-mac-result.sh <commit> <folder> <minutes>
#
# It judges nothing, and ends with 0 when no result came too: `dod join` then lacks a system, refuses
# and says so.
set -eu

commit=$1 folder=$2 minutes=$3
branch=refs/heads/mac-result/$commit
last=$((SECONDS + minutes * 60))
echo "Waiting up to $minutes minutes for the branch ${branch#refs/heads/}."
while :; do
	# With no answer from GitHub, the next round asks again.
	refs=$(git ls-remote origin refs/heads/main "$branch") || refs=
	if [[ $refs = *"$branch"* ]]; then
		break
	fi
	# git calls a commit of main that this clone lacks an error, which means the same here.
	if [ -n "$refs" ] && ! git merge-base --is-ancestor "${refs%%[[:space:]]*}" "$commit" 2>/dev/null; then
		echo "main moved on, so the commit needs a push that holds it, and no result can pass before."
		exit
	fi
	if [ "$SECONDS" -ge "$last" ]; then
		echo "No result came from the own Mac."
		exit
	fi
	sleep "${OWN_MAC_ASK_SECONDS:-60}"
done

# With a depth, git would cut the history of the whole clone, and dod could not see that main moved on.
git fetch --quiet origin "$branch"
result=$(git rev-parse FETCH_HEAD)
for judge in new last; do
	# By its name alone, so that nothing else on the branch reaches this computer.
	if git cat-file -e "$result:$judge.json" 2>/dev/null; then
		mkdir -p "$folder/$judge/own-mac"
		git show "$result:$judge.json" >"$folder/$judge/own-mac/result.json"
		echo "The own Mac gave a result of the $judge dod."
	fi
done
