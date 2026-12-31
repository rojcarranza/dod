import Rules.Judge

/-
Reads the cases about test layers, which R1, R2, R9 and R13 share. No proof rests on it.
  layer <layer> <code> <pin> <tests> <main's> <change's> <command>...   a layer of the gate
    <code> has one letter for each tracked file: `s` for a script that starts with `#!`, `c` for
      other code and `n` for none, or `-` for no file. `/` and the packages may follow, `?` where
      nobody could read one, or split by `,`: `p` where one has a program, `l` where it has a
      library, `r` where a registry may take it, `m` where main's may go there, or `-` for none
    <tests> is `?` for no report, `-` for a report of none, or tests split by `,`: `p` or `f`, then
      the inputs tried, and then `!` for a config of a model that has to break a promise
    <main's> is `?` for not known, `-` for none, or names split by `,`
    <change's> is `-` for none, or <layer>:<name> split by `,`, or <layer>+:<name> for a test of a
      layer that waits for the merge
  late <layer> <code> <pin> <runs> <main's runs> <newest> <tests> <found> <main's> <change's>
      <command>...   a layer that may wait for the merge
    <runs> is `gate`, or the name of the workflow that runs the layer after the merge, and
    <main's runs> is `?` where main's table says nothing
    <newest> is `?` for no answer, `none` for no run, or `passed` or `failed`, `:` and its tests
    <found> is what the change's own command finds: `?` for not known, `-` for none, or tests split
      by `,`: `t`, or `t!` for a config of a model that has to break a promise
  stage <status>...   the tests of the static layer, written as above
  prop <held>   the test that `dod prop` makes of its runs, written as above. <held> has one letter
    for each generated input: `h` for one it held for and `f` for one it failed on, or `-` for none
  model <declared> <gave> <states>   the test that a config of a model makes, written as above. A
    verdict is `holds`, the name of what breaks, or `?` for none
  pins <pin>...   the state of a tool that comes with these pins
-/
namespace LayerCase
open Judge

def status : String → IO Status
  | "pass" => pure .pass
  | "fail" => pure .fail
  | "does-not-apply" => pure .doesNotApply
  | "not-run" => pure .notRun
  | "stated" => pure .stated
  | word => throw <| IO.userError s!"no status is named {word}"

def name : Status → String
  | .pass => "pass"
  | .fail => "fail"
  | .doesNotApply => "does-not-apply"
  | .notRun => "not-run"
  | .stated => "stated"

/-- Where a project's remote is. -/
def site : String → IO Site
  | "github" => pure .github
  | "elsewhere" => pure .elsewhere
  | word => throw <| IO.userError s!"no host is named {word}"

def pin : String → IO Pin
  | "matches" => pure .matches
  | "differs" => pure .differs
  | "absent" => pure .absent
  | word => throw <| IO.userError s!"no pin state is named {word}"

def layer : String → IO Layer
  | "static" => pure .static
  | "unit" => pure .unit
  | "integration" => pure .integration
  | "property" => pure .property
  | "end-to-end" => pure .endToEnd
  | "model" => pure .model
  | "fuzz" => pure .fuzz
  | "smoke" => pure .smoke
  | "library-contract" => pure .libraryContract
  | "program-contract" => pure .programContract
  | word => throw <| IO.userError s!"no layer is named {word}"

/-- `-` is an empty list, and the others are split by `,`. -/
def list (word : String) (read : String → IO α) : IO (List α) :=
  if word = "-" then pure [] else (word.splitOn ",").mapM read

/-- `?` is what nobody knows. -/
def known (word : String) (read : String → IO α) : IO (Option (List α)) :=
  if word = "?" then pure none else some <$> list word read

def test (word : String) : IO Test := do
  let mustFail := word.endsWith "!"
  let number := ((word.splitOn "!").headD "").drop 1
  let some cases := number.toNat? | throw <| IO.userError s!"no test reads {word}"
  if word.startsWith "p" then return { passed := true, cases, mustFail }
  if word.startsWith "f" then return { passed := false, cases, mustFail }
  throw <| IO.userError s!"no test reads {word}"

def mustFail : String → IO Bool
  | "t" => pure false
  | "t!" => pure true
  | word => throw <| IO.userError s!"no test found reads {word}"

def entry (word : String) : IO Chosen := do
  let [inLayer, test] := word.splitOn ":" | throw <| IO.userError s!"no entry reads {word}"
  let named := (inLayer.splitOn "+").headD ""
  return { layer := ← layer named, waits := inLayer.endsWith "+", test }

def runs (word : String) : Runs := if word = "gate" then .gate else .afterMerge word

def newest (word : String) : IO Newest := do
  match word.splitOn ":" with
  | ["?"] => return .unknown
  | ["none"] => return .missing
  | ["passed", tests] => return .finished true (← list tests test)
  | ["failed", tests] => return .finished false (← list tests test)
  | _ => throw <| IO.userError s!"no run reads {word}"

def verdict : String → Option Verdict
  | "?" => none
  | "holds" => some .holds
  | word => some (.breaks word)

def pinName : Pin → String
  | .matches => "matches"
  | .differs => "differs"
  | .absent => "absent"

def package (word : String) : Package where
  hasProgram := word.contains 'p'
  hasLibrary := word.contains 'l'
  isPublished := word.contains 'r'
  isPublishedOnMain := word.contains 'm'

def letters (word : String) : List Char := if word = "-" then [] else word.toList

def code (word : String) : List Bool := (letters word).map (· != 'n')

def project (word : String) : IO Tracked := do
  let [files, packages] := (word.splitOn "/") ++ (if word.contains '/' then [] else ["-"])
    | throw <| IO.userError s!"no project reads {word}"
  return { code := code files, scripts := (letters files).map (· == 's'),
           packages := ← known packages (pure ∘ package) }

def tests : Option (List Test) → String
  | none => "?"
  | some [] => "-"
  | some tests =>
    ",".intercalate (tests.map fun test =>
      s!"{if test.passed then "p" else "f"}{test.cases}{if test.mustFail then "!" else ""}")

/-- The answer to a case that starts with one of the words above. -/
def answer : List String → IO (Option String)
  | "layer" :: inLayer :: files :: state :: ran :: mains :: change :: command => do
    let facts : LayerFacts := {
      layer := ← layer inLayer, command, pin := ← pin state, runs := .gate,
      mainsRuns := some .gate, newest := .unknown, tests := ← known ran test, found := none,
      mains := ← known mains pure, change := ← list change entry }
    let result := layerStatus (← project files) facts
    return some s!"{name result} {exitCode [result]}"
  | "late" :: inLayer :: files :: state :: own :: other :: last :: ran :: found :: mains ::
      change :: command => do
    let facts : LayerFacts := {
      layer := ← layer inLayer, command, pin := ← pin state, runs := runs own,
      mainsRuns := if other = "?" then none else some (runs other), newest := ← newest last,
      tests := ← known ran test, found := ← known found mustFail, mains := ← known mains pure,
      change := ← list change entry }
    let result := layerStatus (← project files) facts
    let place := match facts.source with
      | .gate => "gate"
      | .main => "main"
      | .unknown => "unknown"
    return some s!"{name result} {exitCode [result]} {place}"
  | ["model", declared, gave, states] => do
    let some states := states.toNat? | throw <| IO.userError s!"no number reads {states}"
    return some (tests (some [modelTest (verdict declared) (verdict gave) states]))
  | "pins" :: states => return some (pinName (allPins (← states.mapM pin)))
  | ["prop", held] =>
    let held := if held = "-" then [] else held.toList.map (· == 'h')
    return some (tests (some [propTest held]))
  | "stage" :: results => return some (tests (stageTests (← results.mapM status)))
  | _ => return none

end LayerCase
