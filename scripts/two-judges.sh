#!/usr/bin/env bash
# Has the change's own build of dod and dod's last release each judge a change to dod over every
# system, and fails unless both pass it. So no build of dod is the only judge of itself.
#
# scripts/two-judges.sh <report> <new dod> <its results> <last release> <its dod> <its results>
#
# <last release> is a tag, or "none" once GitHub said that there is none yet. <report> gets what a
# comment on the pull request shows.
set -u

report=$1 new=$2 of_new=$3 release=$4 last=$5 of_last=$6
refused=0

# GitHub takes 65,536 characters in a comment, which holds four of these.
text() {
	{ "$@" || echo "No report. The log of this job says why."; } |
		sed 's/&/\&amp;/g; s/</\&lt;/g' |
		awk '{ size += length($0) + 1 } size <= 15000; size > 15000 && !cut++ { print "..." }'
}

# A comment on GitHub has room for about 105 letters, and cuts off what a line has more.
wrap() {
	awk '{
		while (length($0) > 100 && match(substr($0, 1, 100), / [^ ]*$/) > 12) {
			print substr($0, 1, RSTART - 1)
			$0 = "           " substr($0, RSTART + 1)
		}
		print
	}'
}

judge() { # name, dod, results, the part of its report that is for the reader, what that part is
	# Of its own, so that a judge with no report never shows the other one's.
	XDG_CACHE_HOME=$(mktemp -d)
	export XDG_CACHE_HOME
	"$2" join "$3" >/dev/null || refused=1
	echo "$1:"
	"$2" show "$4"
	{
		printf '%s:\n<pre>\n' "$1"
		text "$2" show | wrap
		printf '</pre>\n<details><summary>%s</summary><pre>\n' "$5"
		text "$2" show "$4"
		printf '</pre></details>\n\n'
	} >>"$report"
}

echo "<!-- dod -->" >"$report"
judge "The change's own build of dod" "$new" "$of_new" all "The whole report"
case $release in
v*)
	# What it only notes stays out: it would ask for its own words of the standard's block, and the
	# change's own build for the new ones, so an agent that heeds both never ends.
	judge "dod's last release, $release" "$last" "$of_last" handover "What it asks to fix"
	;;
none)
	echo "dod has no release yet, so only the change's own build judged it." | tee -a "$report"
	;;
*)
	echo "Nothing says which release of dod is the last, so the change is refused." | tee -a "$report"
	refused=1
	;;
esac
exit "$refused"
