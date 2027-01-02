------------------------------ MODULE Systems ------------------------------
\* R11: the one required check of a project that names more than one system. Each
\* system runs the gate in a job of its own. A job may pass, fail, be skipped or be
\* cancelled, may run again, and may report late, after a newer commit was pushed.
\* The joining job reads the results and answers for the commit at the head. The required
\* check is a job of its own, which reads how the joining job ended and nothing else.
\* A newer push, or a person, may cancel a run at any time, and with it each of its jobs
\* that has not ended. The host counts a check that it skipped as a pass.
\* A system in Own has no job. A computer outside the host sends its result to a place
\* named after a commit: never, late, more than once, and perhaps to another commit's
\* place. The host tells nobody of that, so an answer that was given stays. What it sends
\* is what dod found there: a result that somebody wrote by hand is outside this check.
\* A commit may touch documents alone. One exception: such a commit needs no result of a
\* system in Own, which in dod's own gate is the owner's Mac. Every job still has to pass it.
\* Which files count as documents is outside this spec: scripts/documents-alone.sh decides it.
EXTENDS Naturals

CONSTANTS
  Systems,    \* the systems the project names
  Own,        \* those of them whose result comes from outside the host
  Commits,    \* how many commits are pushed: the size of this check
  AskEach,    \* TRUE is the design; FALSE passes whenever no result says it failed
  AskCommit,  \* TRUE is the design; FALSE takes what is sent for whichever commit it is of
  AlwaysRuns, \* TRUE is the design; FALSE has the host skip the check in a cancelled run
  AskPassed,  \* TRUE is the design; FALSE passes the check unless the joining job failed
  AskAlone    \* TRUE is the design; FALSE leaves Own out for any change, not for documents alone

Results == {"none", "passed", "failed", "skipped", "cancelled"}

Jobs == Systems \ Own

VARIABLES
  head, result,
  documents,  \* whether each commit touches documents alone
  joined,     \* how the joining job ended, for each commit
  cancelled,  \* whether the run of each commit was cancelled
  check,      \* the required check of each commit
  sent,       \* what lies in the place of each commit: a verdict, and the commit it is of
  ran         \* where dod ran outside the host and passed
vars == <<head, documents, result, joined, cancelled, check, sent, ran>>

Init == /\ head = 1
        /\ documents \in [1..Commits -> BOOLEAN]
        /\ result = [c \in 1..Commits, s \in Jobs |-> "none"]
        /\ joined = [c \in 1..Commits |-> "none"]
        /\ cancelled = [c \in 1..Commits |-> FALSE]
        /\ check = [c \in 1..Commits |-> "none"]
        /\ sent = [c \in 1..Commits, s \in Own |-> [of |-> 0, verdict |-> "none"]]
        /\ ran = [c \in 1..Commits, s \in Own |-> FALSE]

Push == /\ head < Commits
        /\ head' = head + 1
        /\ UNCHANGED <<documents, result, joined, cancelled, check, sent, ran>>

\* Any pushed commit's job may report, so an old one can arrive late. A rerun replaces
\* a result, and the joining job and the check then have to answer again.
Report(c, s, r) == /\ c <= head
                   /\ result[c, s] # r
                   /\ result' = [result EXCEPT ![c, s] = r]
                   /\ joined' = [joined EXCEPT ![c] = "none"]
                   /\ cancelled' = [cancelled EXCEPT ![c] = FALSE]
                   /\ check' = [check EXCEPT ![c] = "none"]
                   /\ UNCHANGED <<head, documents, sent, ran>>

Send(c, s, of, verdict) ==
  /\ c <= head /\ of <= head
  /\ sent' = [sent EXCEPT ![c, s] = [of |-> of, verdict |-> verdict]]
  /\ ran' = [ran EXCEPT ![of, s] = @ \/ verdict = "passed"]
  /\ UNCHANGED <<head, documents, result, joined, cancelled, check>>

\* A result of another commit counts as none.
Taken(c, s) == IF s \in Jobs THEN result[c, s]
               ELSE IF AskCommit /\ sent[c, s].of # c THEN "none"
               ELSE sent[c, s].verdict

\* The systems that the commit needs no result of.
LeftOut(c) == IF ~AskAlone \/ documents[c] THEN Own ELSE {}

Judge(c) == IF AskEach THEN \A s \in Systems \ LeftOut(c) : Taken(c, s) = "passed"
            ELSE \A s \in Systems \ LeftOut(c) : Taken(c, s) # "failed"

\* Also in a cancelled run: in the gate that a project copies, the joining job is the check
\* itself, and the host lets it run on.
Join == /\ joined' = [joined EXCEPT ![head] = IF Judge(head) THEN "passed" ELSE "failed"]
        /\ check' = [check EXCEPT ![head] = "none"]
        /\ UNCHANGED <<head, documents, result, cancelled, sent, ran>>

\* A job that ended keeps its result.
Stopped(r) == IF r = "none" THEN "cancelled" ELSE r

Cancel(c) == /\ c <= head /\ check[c] = "none" /\ ~cancelled[c]
             /\ cancelled' = [cancelled EXCEPT ![c] = TRUE]
             /\ result' = [d \in 1..Commits, s \in Jobs |->
                            IF d = c THEN Stopped(result[d, s]) ELSE result[d, s]]
             /\ joined' = [joined EXCEPT ![c] = Stopped(@)]
             /\ UNCHANGED <<head, documents, check, sent, ran>>

Passes(c) == IF AskPassed THEN joined[c] = "passed" ELSE joined[c] # "failed"

Check(c) == /\ joined[c] # "none" /\ check[c] = "none"
            /\ check' = [check EXCEPT ![c] =
                          IF cancelled[c] /\ ~AlwaysRuns THEN "skipped"
                          ELSE IF Passes(c) THEN "passed" ELSE "failed"]
            /\ UNCHANGED <<head, documents, result, joined, cancelled, sent, ran>>

Next == \/ Push \/ Join
        \/ \E c \in 1..Commits : Cancel(c) \/ Check(c)
        \/ \E c \in 1..Commits, s \in Jobs, r \in Results \ {"none"} : Report(c, s, r)
        \/ \E c, of \in 1..Commits, s \in Own, v \in {"passed", "failed"} : Send(c, s, of, v)
Spec == Init /\ [][Next]_vars

\* What the host takes for a pass of the required check.
Counts(c) == check[c] \in {"passed", "skipped"}

R11 == \A c \in 1..Commits :
         Counts(c) => /\ \A s \in Jobs : result[c, s] = "passed"
                      /\ \A s \in Own : ran[c, s] \/ documents[c]
=============================================================================
