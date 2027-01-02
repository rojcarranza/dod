#!/bin/sh
# Replays the orders that the settings of R11 which break it find: R11.broken.cfg, R11.absent.cfg and
# R11.older.cfg on the shipped program, R11.skipped.cfg, R11.cancelled.cfg and R11.documents.cfg on
# dod's own gate.
set -eu
. proofs/cases/own-program.sh
stop() {
	echo "$1"
	exit 1
}
for test in e2e_join::replay_r11_a_system_with_no_passing_result_for_the_commit_refuses \
	e2e_join::replay_r11_a_result_from_an_own_computer_counts_for_its_own_commit_alone \
	int_gate_run::replay_r11_the_required_check_passes_only_when_every_job_before_it_passed \
	int_mac_check::replay_r11_a_change_with_another_file_gets_no_pass_without_the_own_mac; do
	out=$(cargo test --quiet --locked --package dod --test "${test%%::*}" -- --exact "${test#*::}" 2>&1) || stop "$out"
	# A name that matches no test succeeds too.
	case $out in
	*"1 passed"*) ;;
	*) stop "no test replays the order: $test" ;;
	esac
done
