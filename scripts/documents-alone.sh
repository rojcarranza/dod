#!/usr/bin/env bash
# Whether a change to dod passes with no result of the owner's Mac: it touches documents alone, as
# docs/decisions/0017-documents-alone.md names them, and both judges passed it on Linux (rule R11).
#
# scripts/documents-alone.sh <commit> <results> <last release> <comment>
#
# <results> holds the folders `new` and `last`, each with what the jobs of that judge kept.
# <last release> is a tag, or "none" once GitHub said that there is none yet.
#
# It ends with 0 once it wrote <comment> for the pull request. With 1 it says why and writes nothing,
# and the change waits for the Mac like any other.
set -eu

commit=$1 results=$2 release=$3 comment=$4

waits() {
	echo "This change waits for the own Mac: $1."
	exit 1
}

kept=$(mktemp -d)
trap 'rm -rf "$kept"' EXIT

head=$(git ls-remote origin refs/heads/main) || waits "GitHub does not say which commit of main is the newest"
main=${head%%[[:space:]]*}
git merge-base --is-ancestor "$main" "$commit" 2>/dev/null || waits "it does not hold main's newest commit"
# Of the plumbing, which no setting of Git or of the change leads to leave a file out. With no renames,
# a file that moved stands under its old name and under its new one.
git diff-tree -r -z --no-renames --ignore-submodules=none "$main" "$commit" >"$kept/changed" ||
	waits "it cannot be compared with main"
[ -s "$kept/changed" ] || waits "it changes no file"
while IFS= read -r -d '' sides && IFS= read -r -d '' path; do
	read -r before after _ <<<"${sides#:}"
	# 000000 is the side on which there is no file. A link or a program has another mode.
	for mode in "$before" "$after"; do
		[[ $mode = 000000 || $mode = 100644 ]] || waits "$path is no plain file"
	done
	case $path in
	README.md | CHANGELOG.md | VISION.md | SECURITY.md | docs/*.md) ;;
	*) waits "$path is no document" ;;
	esac
done <"$kept/changed"

case $release in
v*) judges="new last" passed="Both of dod's judges passed it on Linux." ;;
none) judges=new passed="The change's own build of dod passed it on Linux, and dod has no release yet." ;;
*) waits "nothing says which release of dod is the last" ;;
esac
for judge in $judges; do
	found=$(find "$results/$judge" -name '*.json') || found=
	[ -f "$found" ] || waits "there is not one result of the $judge dod"
	# What `dod join` asks of a result, and with no line left for it to judge.
	jq -e --arg commit "$commit" --arg main "$main" '
		.commit == $commit and .main == $main and .uncommitted == false and .stages == "all" and
		(.system | startswith("linux-")) and .verdict == "done" and all(.checks[]; .lines == null)
	' "$found" >/dev/null || waits "the result of the $judge dod is no whole pass of this commit on Linux"
done

cat >"$comment" <<END
<!-- dod -->
### ✅ Passed on Linux: the change touches documents alone

$passed No Mac judged it, since every file that it changes is a document (\`docs/decisions/0017-documents-alone.md\`). GitHub's Mac runs every test on main after the merge.
END
