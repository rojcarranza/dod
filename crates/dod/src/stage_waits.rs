//! Why a stage of the tests did not start, and what starts it.

use crate::github::Gap;
use crate::report::Fix;

/// Why nothing of the later stages runs under `--static`.
pub fn only_static() -> Fix {
    Fix {
        saw: "`--static` asks for the first stage alone".into(),
        cause: "the tests run in the stages after it".into(),
        write: "run `dod check`, which is the gate".into(),
    }
}

/// Why nothing of the later stages runs where GitHub refused. With no network they do run, since
/// what they find is worth having there and no time is known at which to try again (RUN-4).
pub fn unanswered(gap: &Gap) -> Fix {
    Fix {
        saw: format!(
            "GitHub refused an answer that the verdict needs: {}",
            gap.why
        ),
        cause: "no change passes without that answer, and the tests take the longest".into(),
        write: gap.write(),
    }
}

/// Why a stage waits where `left` says what did not pass.
pub fn waits_for(left: &str) -> Fix {
    Fix {
        saw: format!("a stage before this one did not pass: {left}"),
        cause: "the cheapest checks run first, and a stage starts once the ones before it passed"
            .into(),
        write: "mend what those say, then run dod check again".into(),
    }
}
