------------------------------ MODULE Systems ------------------------------
\* R11: the one required check of a project that names more than one system. Each
\* system runs the gate in a job of its own. A job may pass, fail, be skipped or be
\* cancelled, may run again, and may report late, after a newer commit was pushed.
\* The joining job reads the results and answers for the commit at the head.
\* A system in Own has no job. A computer outside the host sends its result to a place
\* named after a commit: never, late, more than once, and perhaps to another commit's
\* place. The host tells nobody of that, so an answer that was given stays. What it sends
\* is what dod found there: a result that somebody wrote by hand is outside this check.
EXTENDS Naturals

CONSTANTS
  Systems,    \* the systems the project names
  Own,        \* those of them whose result comes from outside the host
  Commits,    \* how many commits are pushed: the size of this check
  AskEach,    \* TRUE is the design; FALSE passes whenever no result says it failed
  AskCommit   \* TRUE is the design; FALSE takes what is sent for whichever commit it is of

Results == {"none", "passed", "failed", "skipped", "cancelled"}

Jobs == Systems \ Own

VARIABLES
  head, result, check,
  sent,       \* what lies in the place of each commit: a verdict, and the commit it is of
  ran         \* where dod ran outside the host and passed
vars == <<head, result, check, sent, ran>>

Init == /\ head = 1
        /\ result = [c \in 1..Commits, s \in Jobs |-> "none"]
        /\ check = [c \in 1..Commits |-> "none"]
        /\ sent = [c \in 1..Commits, s \in Own |-> [of |-> 0, verdict |-> "none"]]
        /\ ran = [c \in 1..Commits, s \in Own |-> FALSE]

Push == head < Commits /\ head' = head + 1 /\ UNCHANGED <<result, check, sent, ran>>

\* Any pushed commit's job may report, so an old one can arrive late. A rerun replaces
\* a result, and the joining job then has to answer again.
Report(c, s, r) == /\ c <= head
                   /\ result[c, s] # r
                   /\ result' = [result EXCEPT ![c, s] = r]
                   /\ check' = [check EXCEPT ![c] = "none"]
                   /\ UNCHANGED <<head, sent, ran>>

Send(c, s, of, verdict) ==
  /\ c <= head /\ of <= head
  /\ sent' = [sent EXCEPT ![c, s] = [of |-> of, verdict |-> verdict]]
  /\ ran' = [ran EXCEPT ![of, s] = @ \/ verdict = "passed"]
  /\ UNCHANGED <<head, result, check>>

\* A result of another commit counts as none.
Taken(c, s) == IF s \in Jobs THEN result[c, s]
               ELSE IF AskCommit /\ sent[c, s].of # c THEN "none"
               ELSE sent[c, s].verdict

Judge(c) == IF AskEach THEN \A s \in Systems : Taken(c, s) = "passed"
            ELSE \A s \in Systems : Taken(c, s) # "failed"

Join == /\ check' = [check EXCEPT ![head] = IF Judge(head) THEN "passed" ELSE "failed"]
        /\ UNCHANGED <<head, result, sent, ran>>

Next == \/ Push \/ Join
        \/ \E c \in 1..Commits, s \in Jobs, r \in Results \ {"none"} : Report(c, s, r)
        \/ \E c, of \in 1..Commits, s \in Own, v \in {"passed", "failed"} : Send(c, s, of, v)
Spec == Init /\ [][Next]_vars

R11 == \A c \in 1..Commits :
         check[c] = "passed" => /\ \A s \in Jobs : result[c, s] = "passed"
                                /\ \A s \in Own : ran[c, s]
=============================================================================
