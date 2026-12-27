import Rules.Coverage
import Rules.Join
import Rules.LayerCase

/-
Reads the cases about coverage, which R3, R4 and R9 share. No proof rests on it.
  reach <line> <hits>            what the tests did with one changed line
  once <command> <line>,<line>... <hits>   the hits once the command counts at the same lines
    whichever line Bash named
  counted <whose> <line> <hits> <hits>   what the tests did with a changed line, where the hits are
    those before the last stage ran and those after it, and <whose> is `test` in a file of tests
    alone and `product` in any other
  enough <ran> <of>              whether so many of the lines that count are enough
  coverage <pin> <measured> <file>...   the result, the exit code of a gate that holds it alone, and
    the lines that ran out of those that count
    <line> is <number>:<statement>:<macro>, where <statement> is <first>-<last>, or `-` for a line
      dod reads no code in, and <macro> is `m` in a test that a macro wrote anew, and `-` elsewhere
    <hits> is `-` for a file that holds no line, or <line>:<times> split by `,`
    <command> is <first>-<last>:<shared>, where <shared> holds `f` when the first line is shared with
      another statement and `l` when the last one is, or is `-`
  joined <runs>                  what the runs of several systems did with each line of one file,
    and the hits that they have together
  join <pin> <measured> <runs>...   what `coverage` answers, for files that several systems ran
    <runs> is a <file> for each system, split by `+`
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

def runs (word : String) : IO Covered := joinedLines <$> (word.splitOn "+").mapM file

def command (word : String) : IO Command := do
  let [span, shared] := word.splitOn ":" | throw <| IO.userError s!"no command reads {word}"
  let some (first, last) ← statement span | throw <| IO.userError s!"no command reads {word}"
  return { first, last, sharesFirst := shared.contains 'f', sharesLast := shared.contains 'l' }

/-- The hits in the order of their lines, with the one that counts for each. -/
def hitsWord (hits : Hits) : String :=
  let most := (hits.map (·.1)).foldl max 0
  let held := (List.range (most + 1)).filterMap fun line =>
    (hits.of line).map fun times => s!"{line}:{times}"
  if held.isEmpty then "-" else ",".intercalate held

def reachName : Reach → String
  | .ran => "ran"
  | .untested => "untested"
  | .uncounted => "uncounted"

def covered (pin : Pin) (files : Option (List Covered)) (isMeasured : Bool) : String :=
  let result := coverageStatus pin files isMeasured
  let (ran, of) := share (files.getD [])
  s!"{LayerCase.name result} {exitCode [result]} {ran}/{of}"

/-- The answer to a case that starts with one of the words above. -/
def answer : List String → IO (Option String)
  | ["reach", line, held] => return some (reachName (reach (← changed line) (← hits held)))
  | ["once", over, lines, held] => do
    let lines ← LayerCase.list lines changed
    return some (hitsWord (countOnce (← command over) lines (← hits held)))
  | ["counted", whose, line, before, after] => do
    let held := counted (whose = "test") (← hits before) (← hits after)
    return some (reachName (reach (← changed line) held))
  | ["enough", ran, of] =>
    return some (if isEnough (← number ran, ← number of) then "enough" else "too-few")
  | "coverage" :: pin :: measured :: files => do
    let known ← if files = ["?"] then pure none else some <$> files.mapM file
    return some (covered (← LayerCase.pin pin) known (measured = "file"))
  | ["joined", word] => do
    let file ← runs word
    let lines := file.changed.map fun line => s!"{line.line}:{reachName (reach line file.hits)}"
    return some s!"{if lines.isEmpty then "-" else ",".intercalate lines} {hitsWord file.hits}"
  | "join" :: pin :: measured :: files => do
    return some (covered (← LayerCase.pin pin) (some (← files.mapM runs)) (measured = "file"))
  | _ => return none

end CoverageCase
