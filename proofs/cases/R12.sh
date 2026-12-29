#!/bin/sh
# Replays the order that R12.broken.cfg finds on the shipped program, against recorded answers, and
# that of R12.both.cfg on the script that has two builds of dod judge a change to it.
set -eu
stop() {
	echo "$1"
	exit 1
}
replay() { # test file, test
	out=$(cargo test --quiet --locked --package dod --test "$1" -- --exact "$2" 2>&1) || stop "$out"
	# A name that matches no test succeeds too.
	case $out in
	*"1 passed"*) ;;
	*) stop "no test replays the order: $2" ;;
	esac
}
replay e2e_host replay_r12_only_the_newest_dod_asks_for_a_block
replay int_two_judges replay_r12_the_last_release_asks_a_change_to_dod_for_no_block
