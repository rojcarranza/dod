#!/bin/sh
# Answers the cases of R4 with the shipped functions.
. proofs/cases/own-program.sh
cargo run --quiet --package dod-core --example cases -- R4
