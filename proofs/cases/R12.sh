#!/bin/sh
# Replays the order that R12.broken.cfg finds on the shipped program, against recorded answers.
set -eu
. proofs/cases/own-program.sh
stop() {
	echo "$1"
	exit 1
}
out=$(cargo test --quiet --locked --package dod --test e2e_host -- --exact \
	replay_r12_only_the_newest_dod_asks_for_a_block 2>&1) || stop "$out"
# A name that matches no test succeeds too.
case $out in
*"1 passed"*) ;;
*) stop "no test replays the order" ;;
esac
