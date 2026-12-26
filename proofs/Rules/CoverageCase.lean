import Rules.Coverage
import Rules.LayerCase

/-
Reads the cases about coverage, which R3, R4 and R9 share. No proof rests on it.
  reach <line> <hits>            what the tests did with one changed line
  enough <ran> <of>              whether so many of the lines that count are enough
  coverage <pin> <measured> <file>...   the result, the exit code of a gate that holds it alone, and
    the lines that ran out of those that count
    <line> is <number>:<statement>:<macro>, where <statement> is <first>-<last>, or `-` for a line
      dod reads no code in, and <macro> is `m` in a test that a macro wrote anew, and `-` elsewhere
    <hits> is `-` for a file that holds no line, or <line>:<times> split by `,`
    <measured> is `file` where the tests left a coverage file, and `none` where they did not
    <file> is <line>,<line>.../<hits>, with `-` for no changed line, or `?` alone for a change that
      nobody knows
-/
namespace CoverageCase
open Judge

def number (word : String) : IO Nat :=
  match word.toNat? with
  | some number => pure number
  | none => throw <| IO.userError s!"no number reads {word}"

def hits (word : String) : IO Hits :=
  LayerCase.list word fun hit => do
    let [line, times] := hit.splitOn ":" | throw <| IO.userError s!"no hit reads {hit}"
    return (← number line, ← number times)

def statement (word : String) : IO (Option (Nat × Nat)) := do
  if word = "-" then return none
  let [first, last] := word.splitOn "-" | throw <| IO.userError s!"no statement reads {word}"
  return some (← number first, ← number last)

def changed (word : String) : IO Changed := do
  let [line, around, macroTest] := word.splitOn ":" | throw <| IO.userError s!"no line reads {word}"
  return { line := ← number line, statement := ← statement around, inMacroTest := macroTest = "m" }

def file (word : String) : IO Covered := do
  let [lines, held] := word.splitOn "/" | throw <| IO.userError s!"no file reads {word}"
  return { changed := ← LayerCase.list lines changed, hits := ← hits held }

def reachName : Reach → String
  | .ran => "ran"
  | .untested => "untested"
  | .uncounted => "uncounted"

/-- The answer to a case that starts with one of the three words above. -/
def answer : List String → IO (Option String)
  | ["reach", line, held] => return some (reachName (reach (← changed line) (← hits held)))
  | ["enough", ran, of] =>
    return some (if isEnough (← number ran, ← number of) then "enough" else "too-few")
  | "coverage" :: pin :: measured :: files => do
    let known ← if files = ["?"] then pure none else some <$> files.mapM file
    let result := coverageStatus (← LayerCase.pin pin) known (measured = "file")
    let (ran, of) := share (known.getD [])
    return some s!"{LayerCase.name result} {exitCode [result]} {ran}/{of}"
  | _ => return none

end CoverageCase
