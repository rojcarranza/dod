#!/usr/bin/env bash
# Has the change's own build of dod and dod's last release each judge a change to dod over every
# system, and fails unless both pass it. So no build of dod is the only judge of itself.
#
# scripts/two-judges.sh <comment> <whole> <new dod> <its results> <last release> <its dod> <its results>
#
# <last release> is a tag, or "none" once GitHub said that there is none yet. <comment> gets the
# comment for the pull request, and <whole> the reports for the page of the run.
set -u

comment=$1 whole=$2 new=$3 of_new=$4 release=$5 last=$6 of_last=$7
kept=$(mktemp -d)
trap 'rm -rf "$kept"' EXIT

judge() { # name, dod, results, the part of its report that is for the reader, where its comment goes
	# Of its own, so that a judge with no report never shows the other one's.
	local cache code=0
	cache=$(mktemp -d "$kept/cache.XXXXXX")
	XDG_CACHE_HOME=$cache "$2" join "$3" >/dev/null || code=1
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
	printf '<!-- dod -->\n### ⏳ Not finished: %s\n\n' "$1"
	printf 'The gate refuses a change to dod until both of its judges passed it.\n\n'
	# shellcheck disable=SC2016 # The marks are Markdown's.
	printf '**Next step:** open the log of the check `gate`, and run it again.\n'
}

# What a comment says there is to fix.
asks() {
	sed -n '2p; /^[0-9]/p' "$1"
}

# The last release's comment without its heading, under its name.
under_its_name() {
	printf "\n#### dod's last release, %s\n\n" "$release"
	sed '1,3d' "$kept/last"
}

: >"$whole"
judge "The change's own build of dod" "$new" "$of_new" all "$kept/new"
new_refuses=$?
last_refuses=0
case $release in
v*)
	# What it only notes stays out: it would ask for its own words of the standard's block, and the
	# change's own build for the new ones, so an agent that heeds both never ends.
	judge "dod's last release, $release" "$last" "$of_last" handover "$kept/last"
	last_refuses=$?
	;;
none)
	echo "dod has no release yet, so only the change's own build judged it." | tee -a "$whole"
	;;
*)
	echo "Nothing says which release of dod is the last, so the change is refused." | tee -a "$whole"
	no_answer "nothing says which release of dod is the last" >"$kept/last"
	last_refuses=1
	;;
esac

if [ "$last_refuses" = 0 ]; then
	cat "$kept/new"
elif [ "$new_refuses" != 0 ]; then
	cat "$kept/new"
	# Two judges that ask for the same are read as one.
	[ "$(asks "$kept/new")" = "$(asks "$kept/last")" ] || under_its_name
elif [ "${release#v}" = "$release" ]; then
	cat "$kept/last"
else
	sed -n '1,3p' "$kept/last"
	echo "The change's own build of dod passes it, and dod's last release, $release, does not. A merge needs both."
	under_its_name
fi >"$comment"
exit $((new_refuses | last_refuses))
