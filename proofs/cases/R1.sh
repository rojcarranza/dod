#!/bin/sh
# Answers the cases of R1 with the shipped functions.
. proofs/cases/own-program.sh
cargo run --quiet --package dod-core --example cases -- R1
