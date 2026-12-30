#!/bin/sh
# Answers the cases of R5 with the shipped functions.
. proofs/cases/own-program.sh
cargo run --quiet --package dod-core --example cases -- R5
