#!/usr/bin/env bash
# Has the change's own build of dod and dod's last release each judge a change to dod over every
# system, and fails unless both pass it. So no build of dod is the only judge of itself.
#
# scripts/two-judges.sh <comment> <whole> <new dod> <its results> <last release> <its dod> <its results>
#     [<the system whose result comes from an own computer, and from no job>]
#
# <last release> is a tag, or "none" once GitHub said that there is none yet. <comment> gets the
# comment for the pull request, and <whole> the reports for the page of the run.
set -u

comment=$1 whole=$2 new=$3 of_new=$4 release=$5 last=$6 of_last=$7 by_hand=${8-}
kept=$(mktemp -d)
trap 'rm -rf "$kept"' EXIT

judge() { # name, dod, results, the part of its report that is for the reader, where its comment goes
	# Of its own, so that a judge with no report never shows the other one's.
	local cache code=0
	cache=$(mktemp -d "$kept/cache.XXXXXX")
	XDG_CACHE_HOME=$cache "$2" join ${by_hand:+--own "$by_hand"} "$3" >/dev/null || code=1
	echo "$1:"
	{ XDG_CACHE_HOME=$cache "$2" show "$4" || echo "No report. The log of this job says why."; } |
		tee "$kept/shown"
	# GitHub would take a bare `<` for the start of a tag, and show no word of it.
	{
		printf '#### %s\n<pre>\n' "$1"
		sed 's/&/\&amp;/g; s/</\&lt;/g' "$kept/shown" |
			# GitHub shows no summary over 1 MiB, and this one holds two of these.
			awk '{ size += length($0) + 1 } size <= 120000; size > 120000 && !cut++ { print "..." }'
		printf '</pre>\n\n'
	} >>"$whole"
	XDG_CACHE_HOME=$cache "$2" show comment >"$5" || no_answer "dod could not judge this change" >"$5"
	return "$code"
}

no_answer() { # why
	cat <<-END
		<!-- dod -->
		### ⏳ Not finished: $1

		The gate refuses a change to dod until both of its judges passed it.

		**Next step:** open the log of the check \`verdict over every system\`, and run it again.
	END
}

# What a comment says there is to fix. The score stays out: a change that adds a rule is scored out of
# more rules by its own build alone.
asks() {
	sed -n '2p; /^[0-9]*\. /p; /^[0-9]* more stand/p' "$1"
}

finds_a_fault() {
	sed -n 2p "$1" | grep -q '❌'
}

part() { # whose, its comment, of which this takes all but the heading
	printf '\n#### %s\n\n' "$1"
	sed '1,3d' "$2"
}

own="The change's own build of dod" older="dod's last release, $release" unknown=
: >"$whole"
judge "$own" "$new" "$of_new" all "$kept/new"
new_refuses=$?
last_refuses=0
case $release in
v*)
	# What it only notes stays out: it would ask for its own words of the standard's block, and the
	# change's own build for the new ones, so an agent that heeds both never ends.
	judge "$older" "$last" "$of_last" handover "$kept/last"
	last_refuses=$?
	;;
none)
	echo "dod has no release yet, so only the change's own build judged it." | tee -a "$whole"
	;;
*)
	unknown="Nothing says which release of dod is the last, so the change is refused."
	echo "$unknown" | tee -a "$whole"
	last_refuses=1
	;;
esac

if [ "$last_refuses" = 0 ]; then
	cat "$kept/new"
elif [ -n "$unknown" ] && [ "$new_refuses" = 0 ]; then
	no_answer "nothing says which release of dod is the last"
elif [ -n "$unknown" ]; then
	cat "$kept/new"
	printf '\n%s\n' "$unknown"
elif [ "$new_refuses" = 0 ]; then
	sed -n '1,3p' "$kept/last"
	echo "$own passes it, and $older, does not. A merge needs both."
	part "$older" "$kept/last"
elif finds_a_fault "$kept/last" && ! finds_a_fault "$kept/new"; then
	# What there is to fix leads, since the other judge may only wait for a computer.
	sed -n '1,3p' "$kept/last"
	echo "$older, asks for this. $own did not finish. A merge needs both."
	part "$older" "$kept/last"
	part "$own" "$kept/new"
else
	cat "$kept/new"
	# Two judges that ask for the same are read as one.
	[ "$(asks "$kept/new")" = "$(asks "$kept/last")" ] || part "$older" "$kept/last"
fi >"$comment"
exit $((new_refuses | last_refuses))
