#!/bin/sh
# Replays the order that R11.broken.cfg finds on the shipped program.
set -eu
. proofs/cases/own-program.sh
stop() {
	echo "$1"
	exit 1
}
out=$(cargo test --quiet --locked --package dod --test e2e_join -- --exact \
	replay_r11_a_system_with_no_passing_result_for_the_commit_refuses 2>&1) || stop "$out"
# A name that matches no test succeeds too.
case $out in
*"1 passed"*) ;;
*) stop "no test replays the order" ;;
esac
