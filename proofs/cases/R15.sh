#!/bin/sh
# Answers the cases of R15 with the shipped functions.
exec cargo run --quiet --package dod-core --example cases -- R15
