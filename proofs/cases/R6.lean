import Rules.R6
import Rules.JoinCase
/-
One case a line:
  verdict <status>...   done or not-done, then the rules met and the rules that applied
  rules <checks>...     the same for rules with these checks, split by `,` within a rule
  joined <rule>...   the same for the rules of several systems, as `Rules/JoinCase.lean` writes them
  lower <version> <than>   whether the first is plainly lower than the second
  release <tracked> <main's tracked> <releases> <main's versions>   the result of Release
A list is split by `,`. A version is <place>=<version>, and a release has its parts after a second
`=`, one letter each: `t` there, `m` missing, `u` unread.
-/
open Judge

def status : String → IO Status
  | "pass" => pure .pass
  | "fail" => pure .fail
  | "does-not-apply" => pure .doesNotApply
  | "not-run" => pure .notRun
  | "stated" => pure .stated
  | word => throw <| IO.userError s!"no status is named {word}"

/-- The checks of one rule. `-` is a rule with none. -/
def checks (word : String) : IO (List Status) :=
  if word = "-" then pure [] else (word.splitOn ",").mapM status

def name : Status → String
  | .pass => "pass"
  | .fail => "fail"
  | .doesNotApply => "does-not-apply"
  | .notRun => "not-run"
  | .stated => "stated"

/-- `?` is a list that is not known, and `-` one with nothing in it. -/
def list (word : String) : Option (List String) :=
  if word = "?" then none else if word = "-" then some [] else some (word.splitOn ",")

def part : Char → IO Part
  | 't' => pure .there
  | 'm' => pure .missing
  | 'u' => pure .unread
  | letter => throw <| IO.userError s!"no part is named {letter}"

def version (word : String) : IO Given :=
  match word.splitOn "=" with
  | [place, version] => pure { place, version }
  | _ => throw <| IO.userError s!"no version reads {word}"

def release (word : String) : IO Release :=
  match word.splitOn "=" with
  | [place, version, parts] =>
    return { given := { place, version }, parts := ← parts.toList.mapM part }
  | _ => throw <| IO.userError s!"no release reads {word}"

def verdict (results : List Status) : String :=
  let (met, of) := score results
  s!"{if done results then "done" else "not-done"} {met} {of}"

def answer (line : String) : IO String := do
  match (line.splitOn " ").filter (· ≠ "") with
  | "verdict" :: words => return verdict (← words.mapM status)
  | "rules" :: words => return verdict ((← words.mapM checks).map ruleStatus)
  | "joined" :: words => return verdict (← JoinCase.rules words)
  | ["lower", version, than] => return if isLower version than then "lower" else "not-lower"
  | ["release", tracked, mains, change, main] =>
    let change ← (list change).mapM (·.mapM release)
    let main ← ((list main).getD []).mapM version
    return name (releaseStatus ((list tracked).getD []) (list mains) change main)
  | _ => throw <| IO.userError s!"no case reads {line}"

partial def main : IO Unit := do
  let line ← (← IO.getStdin).getLine
  if line.isEmpty then return
  IO.println (← answer line.trimAscii.toString)
  main
