//! Scripts with a test in each layer that needs no model.

use crate::asks::asks;
use crate::common::Sample;
use crate::models::MODELS;
use crate::shell_tools::{BATS_LAYERS, shell_pins, version};

/// Three lines of code. The files after it hold 3, 2, 2, 1, 3, 1, 2 and 2.
pub const TRIM: &str = "\
trim() {
	local text=$1
	text=${text#\"${text%%[![:space:]]*}\"}
	printf '%s' \"${text%\"${text##*[![:space:]]}\"}\"
}
";
pub const UNIT: &str = "\
source lib/trim.bash

@test \"trims both ends\" {
	run trim ' a b '
	[ \"$output\" = 'a b' ]
}
";
pub const INTEGRATION: &str = "\
@test \"the program trims its argument\" {
	run bash trim.sh ' a b '
	[ \"$output\" = 'a b' ]
}
";
pub const PROGRAM: &str = "\
#!/usr/bin/env bash
source lib/trim.bash
trim \"$1\"
";
pub const END_TO_END: &str = "\
@test \"a line that is trimmed can be compared\" {
	[ \"$(bash trim.sh ' a')\" = \"$(bash trim.sh 'a ')\" ]
}
";
pub const PROPERTY: &str = "\
#!/usr/bin/env bash
# What is trimmed once has nothing left to trim.
source lib/trim.bash
once=$(trim \"$1\")
[ \"$(trim \"$once\")\" = \"$once\" ]
";
const FUZZ: &str = "\
#!/usr/bin/env bash
# Whatever comes in, the program ends with no error.
bash trim.sh \"$(tr -d '\\0')\" >/dev/null
";
const SMOKE: &str = "\
@test \"the program starts\" {
	run bash trim.sh a
	[ \"$status\" -eq 0 ]
}
";
const CONTRACT: &str = "\
@test \"the program prints what is left with no line end\" {
	bash trim.sh ' a ' >\"$BATS_TEST_TMPDIR/out\"
	[ \"$(od -An -c \"$BATS_TEST_TMPDIR/out\" | tr -d ' ')\" = a ]
}
";
/// The table's rows and the files of the tests, by their place in a sample.
pub const RULES: &str = "AGENTS.md";
pub const IN_UNIT: &str = "tests/unit/trim.bats";
pub const IN_INTEGRATION: &str = "tests/integration/trim.bats";
pub const IN_PROPERTY: &str = "tests/property/trims_once.sh";

/// Pins of the programs on this computer that judge a sample's scripts and run their tests.
pub fn pins() -> String {
    let (bats, bashcov) = (version("bats"), version("bashcov"));
    format!("{}bats {bats}\ngem:bashcov {bashcov}\n", shell_pins())
}

/// main holds a script with one test in each layer that needs no model, all of which pass, and a
/// model that waits for the merge. `on_main` adds to main's files, and the branch adds `change`.
pub fn scripts_beside(on_main: &[(&str, &str)], change: &[(&str, &str)]) -> Sample {
    let pins = pins();
    let mut main = vec![
        (".tool-versions", pins.as_str()),
        (RULES, BATS_LAYERS),
        ("lib/trim.bash", TRIM),
        ("trim.sh", PROGRAM),
        (IN_UNIT, UNIT),
        (IN_INTEGRATION, INTEGRATION),
        (IN_PROPERTY, PROPERTY),
        ("tests/e2e/trim.bats", END_TO_END),
        ("tests/fuzz/any_bytes.sh", FUZZ),
        ("tests/smoke/trim.bats", SMOKE),
        ("tests/contract/trim.bats", CONTRACT),
    ];
    main.extend_from_slice(&MODELS);
    main.extend_from_slice(on_main);
    let sample = Sample::beside(&main, change);
    asks(&sample, "- [ ] It trims a text. Test: trims both ends\n");
    sample
}
