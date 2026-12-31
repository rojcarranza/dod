#!/bin/sh
# Replays the order that R10.broken.cfg finds on the shipped program, against recorded answers.
# Then the same order for a project on another host.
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
replay e2e_host replay_r10_a_pass_from_before_main_moved_on_does_not_count
replay e2e_bitbucket replay_r10_a_branch_behind_main_refuses_on_another_host_too
