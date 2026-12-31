#!/bin/sh
# Replays the order that R12.broken.cfg finds on the shipped program, against recorded answers.
# Then the end that R12.elsewhere.cfg reaches, for a project on another host.
set -eu
. proofs/cases/own-program.sh
stop() {
	echo "$1"
	exit 1
}
replay() {
	out=$(cargo test --quiet --locked --package dod --test "$1" -- --exact "$2" 2>&1) || stop "$out"
	# A name that matches no test succeeds too.
	case $out in
	*"1 passed"*) ;;
	*) stop "no test replays the order in $1" ;;
	esac
}
replay e2e_host replay_r12_only_the_newest_dod_asks_for_a_block
replay e2e_bitbucket replay_r12_the_hand_over_asks_for_nothing_that_no_one_can_mend_there
