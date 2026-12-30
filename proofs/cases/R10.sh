#!/bin/sh
# Replays the order that R10.broken.cfg finds on the shipped program, against recorded answers.
set -eu
. proofs/cases/own-program.sh
stop() {
	echo "$1"
	exit 1
}
out=$(cargo test --quiet --locked --package dod --test e2e_host -- --exact \
	replay_r10_a_pass_from_before_main_moved_on_does_not_count 2>&1) || stop "$out"
# A name that matches no test succeeds too.
case $out in
*"1 passed"*) ;;
*) stop "no test replays the order" ;;
esac
