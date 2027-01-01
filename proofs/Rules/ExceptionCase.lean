import Rules.Exceptions
import Rules.LayerCase

/-
Reads the cases about skips, silenced checks and their marks, which R2, R7, R9 and R15 share. No
proof rests on it.
  date <word>               the number of a day such as 2027-03-01, or `none`
  commit <seconds>          the number of the day of a commit, by Git's seconds
  mark <site> <language> <word>... what the line above an exception names, as <issue>:<day>, with `-` for
    what it does not name
  exceptions <day> <change> <main>  how each exception of the change stands, and then the result of
    Exceptions
  honest <code> <markers> <day> <change> <main>  the result of Honest tests
  fixes <touched>           the result of Fixes bring tests
    <site> is `github` or `elsewhere`
    <day> is the number of the day of main's commit
    <change> and <main> are `-` for none, or exceptions split by `,`: <check>:<file>:<line>:<issue>:
      <day>, with `-` for what a mark does not name, and `!` at the end for a bare skip. `?` in
      <main> is a main that nobody knows
    <code> and <touched> have one letter for each file: `c` for code and `n` for none, or `-` for no
      file. `?` in <touched> is a change that nobody knows
    <markers> is how many focus markers and retry settings there are, or `?` where nobody knows
-/
namespace ExceptionCase
open Judge

def number (word : String) : IO Nat :=
  match word.toNat? with
  | some number => pure number
  | none => throw <| IO.userError s!"no number reads {word}"

def exception (word : String) : IO Exception := do
  let isBare := word.endsWith "!"
  let word := if isBare then (word.dropEnd 1).toString else word
  let [check, file, line, issue, ends] := word.splitOn ":"
    | throw <| IO.userError s!"no exception reads {word}"
  let issue := if issue = "-" then none else some issue
  let ends ← if ends = "-" then pure none else some <$> number ends
  return { finding := { check, file, line }, terms := { issue, ends }, isBare }

def states (day change main : String) : IO (Option (List ExceptionState)) := do
  if main = "?" then return none
  return some (exceptionStates (← number day) (← LayerCase.list change exception)
    (← LayerCase.list main exception))

def stateName : ExceptionState → String
  | .holds => "holds"
  | .older => "older"
  | .ended => "ended"
  | .bare => "bare"
  | .unnamed => "unnamed"
  | .tooFar => "too-far"

/-- The answer to a case that starts with one of the six words above. -/
def answer : List String → IO (Option String)
  | ["date", word] => return some ((date word).elim "none" toString)
  | ["commit", seconds] => return some (toString (commitDay (← number seconds)))
  | "mark" :: site :: language :: words => do
    let language ← match language with
      | "rust" => pure Language.rust
      | "shell" => pure Language.shell
      | "python" => pure Language.python
      | "java" => pure Language.java
      | word => throw <| IO.userError s!"no language is named {word}"
    let found := terms (← LayerCase.site site) language words
    return some s!"{found.issue.getD "-"}:{found.ends.elim "-" toString}"
  | ["exceptions", day, change, main] => do
    let states ← states day change main
    let names := (states.getD []).map stateName
    let names := if names.isEmpty then "-" else ",".intercalate names
    return some s!"{names} {LayerCase.name (exceptionsStatus states)}"
  | ["honest", code, markers, day, change, main] => do
    let markers ← if markers = "?" then pure none else some <$> number markers
    return some (LayerCase.name
      (honestTestsStatus (LayerCase.code code) markers (← states day change main)))
  | ["fixes", touched] =>
    let files := if touched = "?" then none else some (LayerCase.code touched)
    return some (LayerCase.name (fixesStatus files))
  | _ => return none

end ExceptionCase
