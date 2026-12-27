import Rules.Join
import Rules.LayerCase

/-
Reads the cases about the runs of several systems, which R1, R2 and R6 share. No proof rests on it.
  joined <rule>...   the result of each rule over every system
    <rule> is <run>/<run>...=<own>: the checks of each run, and those that the join judged. Checks
      are split by `,`, with `left` for one that its run left to the join, and `-` is none. `none`
      stands for no run at all
  systems <commit> <main> <system>,<system>... <run>...   whether every named system ran the gate
    <run> is <system>:<commit>:<main>:<whole>, where <whole> is `w` for a whole run by this dod and
      `p` for any other. `?` is a commit that is not known, and `-` no named system
  system <left> <named> <status>...   the exit code on one system that leaves so many checks to the
    join, in a project that names so many
  named <main's> <change's>   the systems that the gate has to pass on
-/
namespace JoinCase
open Judge

def check (word : String) : IO (Option Status) :=
  if word = "left" then pure none else some <$> LayerCase.status word

def rule (word : String) : IO Status := do
  let [runs, own] := word.splitOn "=" | throw <| IO.userError s!"no rule reads {word}"
  let runs ← if runs = "none" then pure []
    else (runs.splitOn "/").mapM fun run => LayerCase.list run check
  return joinedStatus runs (← LayerCase.list own LayerCase.status)

def rules (words : List String) : IO (List Status) := words.mapM rule

def commit (word : String) : Option String := if word = "?" then none else some word

def run (word : String) : IO SystemRun := do
  let [system, judged, main, whole] := word.splitOn ":"
    | throw <| IO.userError s!"no run reads {word}"
  return { system, commit := commit judged, main := commit main, isWhole := whole = "w" }

def number (word : String) : IO Nat :=
  match word.toNat? with
  | some number => pure number
  | none => throw <| IO.userError s!"no number reads {word}"

/-- The answer to a case that starts with one of the words above. -/
def answer : List String → IO (Option String)
  | "joined" :: words => do
    let results ← rules words
    return some (" ".intercalate (toString (exitCode results) :: results.map LayerCase.name))
  | "systems" :: judged :: main :: named :: runs => do
    let named ← LayerCase.list named pure
    let runs ← runs.mapM run
    return some (LayerCase.name (systemsStatus named (commit judged) (commit main) runs))
  | "system" :: left :: named :: words => do
    let results ← words.mapM LayerCase.status
    return some (toString (systemCode results (← number left) (← number named)))
  | ["named", mains, change] => do
    let named := namedSystems (← LayerCase.list mains pure) (← LayerCase.list change pure)
    return some (if named.isEmpty then "-" else ",".intercalate named)
  | _ => return none

end JoinCase
