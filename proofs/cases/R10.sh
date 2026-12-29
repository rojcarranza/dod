#!/bin/sh
# Replays the order that R10.broken.cfg finds on the shipped program, against recorded answers, and
# that of R10.alone.cfg on the script that has two builds of dod judge a change to it.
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
replay e2e_host replay_r10_a_pass_from_before_main_moved_on_does_not_count
replay int_two_judges replay_r10_a_pass_from_the_changes_own_build_alone_does_not_count
