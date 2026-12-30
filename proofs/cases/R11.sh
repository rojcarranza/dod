#!/bin/sh
# Replays the orders that R11.broken.cfg, R11.absent.cfg and R11.older.cfg find on the shipped program.
set -eu
. proofs/cases/own-program.sh
stop() {
	echo "$1"
	exit 1
}
for test in replay_r11_a_system_with_no_passing_result_for_the_commit_refuses \
	replay_r11_a_result_from_an_own_computer_counts_for_its_own_commit_alone; do
	out=$(cargo test --quiet --locked --package dod --test e2e_join -- --exact "$test" 2>&1) || stop "$out"
	# A name that matches no test succeeds too.
	case $out in
	*"1 passed"*) ;;
	*) stop "no test replays the order: $test" ;;
	esac
done
