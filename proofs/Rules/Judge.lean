/-
A copy of the judging functions in `crates/core/src/lib.rs`, on which R1, R2, R5, R6, R8,
R9 and R13 are proved.
Change both together. The cases in `proofs/cases/` run through both and must agree.
-/
namespace Judge

inductive Status where
  | pass
  | fail
  | doesNotApply
  | notRun
  | stated
  deriving DecidableEq

inductive ToolRun where
  | clean
  | findings
  | unavailable
  deriving DecidableEq

inductive Pin where
  | matches
  | differs
  | absent
  deriving DecidableEq

def pinState (sources : List (List String)) (found : Option String) : Pin :=
  if sources.isEmpty then .absent
  else if sources.all (fun source => found.any (fun f => source.contains f)) then .matches
  else .differs

/-- The state of a tool that comes with more than one pin. -/
def allPins (pins : List Pin) : Pin :=
  if pins.isEmpty || pins.contains .absent then .absent
  else if pins.contains .differs then .differs
  else .matches

inductive Language where
  | rust
  | shell
  | python
  deriving DecidableEq

structure File where
  path : String
  /-- The program that a `#!` first line names. -/
  program : Option String
  deriving DecidableEq

def isRust (path : String) : Bool := path.endsWith ".rs"

def isShell (file : File) : Bool :=
  [".sh", ".bash", ".bats", ".ksh"].any (file.path.endsWith ·) ||
    file.program.any (["sh", "ash", "bash", "bats", "dash", "ksh"].contains ·)

/-- An ending counts whatever its capitals are. -/
def isPython (file : File) : Bool :=
  [".py", ".pyi"].any (file.path.map Char.toLower |>.endsWith ·) || file.program == some "python"

def Language.holds : Language → File → Bool
  | .rust, file => isRust file.path
  | .shell, file => isShell file
  | .python, file => isPython file

/-- What a tool's run says for a rule that applies. -/
def ranStatus (pin : Pin) (run : Option ToolRun) : Status :=
  if pin = .matches then
    match run with
    | some .clean => .pass
    | some .findings => .fail
    | some .unavailable => .notRun
    | none => .notRun
  else .notRun

def toolStatus (language : Language) (tracked : List File) (pin : Pin) (run : Option ToolRun) :
    Status :=
  if tracked.any language.holds then ranStatus pin run else .doesNotApply

/-- One tool's run under the change's own settings and under main's. -/
def stricter (own mains : Option ToolRun) : Option ToolRun :=
  match own, mains with
  | some .findings, _ => some .findings
  | _, some .findings => some .findings
  | some .clean, run => run
  | run, _ => run

/-- Whether a file of the change holds only main's code laid out anew. -/
def isRelaid (change : List UInt8) (made : Option (List UInt8)) : Bool :=
  decide (made = some change)

/-- A file that the formatter would change under main's settings. -/
structure WouldChange where
  /-- What it holds in the change. -/
  change : List UInt8
  /-- What the formatter makes of main's copy under the change's settings. -/
  made : Option (List UInt8)

/-- A formatter's run under main's settings, given whether it read every file and each file that it
would change is in `named`. -/
def mainsFormat (run : ToolRun) (isComplete : Bool) (named : List WouldChange) : ToolRun :=
  if run = .findings && isComplete && !named.isEmpty &&
      named.all (fun file => isRelaid file.change file.made) then .clean
  else run

structure Finding where
  check : String
  file : String
  line : String
  deriving DecidableEq

def newFindings : List Finding → List Finding → List Finding
  | [], _ => []
  | finding :: rest, main =>
    if finding ∈ main then newFindings rest (main.erase finding)
    else finding :: newFindings rest main

def lintRun (change main : Option (List Finding)) : Option ToolRun :=
  match change, main with
  | some change, some main =>
    if (newFindings change main).isEmpty then some .clean else some .findings
  | _, _ => none

def lintStatus (language : Language) (tracked : List File) (pin : Pin)
    (own mains main : Option (List Finding)) : Status :=
  toolStatus language tracked pin (stricter (lintRun own main) (lintRun mains main))

/-- The result of a rule that several checks judge. -/
def ruleStatus (checks : List Status) : Status :=
  if .fail ∈ checks then .fail
  else if .notRun ∈ checks then .notRun
  else if .pass ∈ checks then .pass
  else if .doesNotApply ∈ checks then .doesNotApply
  else if .stated ∈ checks then .stated
  else .notRun

def blockStart : String := "<!-- dod:standard start -->"
def blockEnd : String := "<!-- dod:standard end -->"

inductive Mark where
  | start
  | stop
  | broken
  deriving DecidableEq

def mark (line : String) : Option Mark :=
  if line = blockStart then some .start
  else if line = blockEnd then some .stop
  else if line.toLower.contains "dod:standard" then some .broken
  else none

inductive Block where
  | marked
  | absent
  | broken
  deriving DecidableEq

def blockState (lines : List String) : Block :=
  match lines.filterMap mark with
  | [] => .absent
  | [.start, .stop] => .marked
  | _ => .broken

def ruleFileStatus : Option Block → Status
  | some .marked => .pass
  | some .absent => .pass
  | some .broken => .notRun
  | none => .notRun

/-- What the scanner found in one version of the change's files, and in the same files on main. -/
structure Version where
  found : List Finding
  main : List Finding

def isOld (version : Version) : Bool := (newFindings version.found version.main).isEmpty

def secretRun (versions : Option (List Version)) : Option ToolRun :=
  versions.map fun versions => if versions.all isOld then .clean else .findings

def secretStatus (pin : Pin) (own mains : Option (List Version)) : Status :=
  ranStatus pin (stricter (secretRun own) (secretRun mains))

def listedLines : Nat := 500
def mostLines : Nat := 1000

/-- What the Files rule reads of one tracked file. -/
structure Held where
  codeLines : Option Nat
  isBuilt : Bool

def isLong (file : Held) : Bool := file.codeLines.any (fun lines => decide (mostLines < lines))

inductive FileState where
  | fine
  | listed
  | older
  | refused
  deriving DecidableEq

def fileState (change : Held) (main : Option Held) : FileState :=
  if (isLong change && !main.any isLong) || (change.isBuilt && !main.any Held.isBuilt) then .refused
  else if isLong change || change.isBuilt then .older
  else if change.codeLines.any (fun lines => decide (listedLines ≤ lines)) then .listed
  else .fine

def filesStatus : Option (List (Held × Option Held)) → Status
  | none => .notRun
  | some files => if files.any (fun file => fileState file.1 file.2 = .refused) then .fail else .pass

def isVersionFile (path : String) : Bool :=
  let name := (path.splitOn "/").getLastD path
  ["Cargo.toml", "VERSION", "pyproject.toml"].contains name

/-- Whether a version is a development release of Python, such as `1.2.0.dev1`. -/
def isDevelopment (version : String) : Bool :=
  let version := (version.splitOn "+").headD ""
  match ((version.splitOn ".").getLastD "").toList with
  | 'd' :: 'e' :: 'v' :: number => !version.toList.contains '-' && number.all Char.isDigit
  | _ => false

/-- Rust reads a number into 64 bits, and one that does not fit is no number. -/
def number (word : String) : Option Nat :=
  let digits := word.toList
  let value := digits.foldl (fun value digit => value * 10 + (digit.toNat - '0'.toNat)) 0
  if digits ≠ [] ∧ digits.all Char.isDigit ∧ value < 2 ^ 64 then some value else none

/-- The numbers of a version, and whether it is a pre-release. -/
def parse (version : String) : Option (List Nat × Bool) :=
  let parts := ((version.splitOn "+").headD "").splitOn "-"
  return (← ((parts.headD "").splitOn ".").mapM number, 1 < parts.length)

/-- One number after the other, where a number that is not there counts as zero. -/
def less : List Nat → List Nat → Bool
  | _, [] => false
  | [], high :: rest => 0 < high || less [] rest
  | low :: lows, high :: highs => low < high || low == high && less lows highs

def isLower (version than : String) : Bool :=
  match parse version, parse than with
  | some (low, early), some (high, highEarly) =>
    less low high || !less high low && early && !highEarly
  | _, _ => false

structure Given where
  place : String
  version : String
  deriving DecidableEq

inductive Part where
  | there
  | missing
  | unread
  deriving DecidableEq

structure Release where
  given : Given
  parts : List Part

def isRaised (new : Given) (main : List Given) : Bool :=
  let same := main.filter (·.place == new.place)
  let beside := if same.isEmpty then main else same
  !isDevelopment new.version && !beside.isEmpty &&
    beside.all (fun old => old.version != new.version && !isLower new.version old.version)

def raised (change : List Release) (main : List Given) : List Release :=
  change.filter (fun release => isRaised release.given main)

def partsStatus (parts : List Part) : Status :=
  if .missing ∈ parts then .fail
  else if .unread ∈ parts ∨ parts = [] then .notRun
  else .pass

def releaseStatus (tracked : List String) (mains : Option (List String))
    (change : Option (List Release)) (main : List Given) : Status :=
  match mains with
  | none => .notRun
  | some mains =>
    if (tracked ++ mains).any isVersionFile then
      match change with
      | none => .notRun
      | some change =>
        let releases := (raised change main).map (fun release => partsStatus release.parts)
        if releases.isEmpty then .pass else ruleStatus releases
    else .doesNotApply

inductive Age where
  | newest
  | older
  | unknown
  deriving DecidableEq

def tagVersion (tag : String) : Option (Nat × Nat × Nat) :=
  let numbers := if tag.startsWith "v" then (tag.drop 1).toString else tag
  match numbers.splitOn "." with
  | [major, minor, patch] =>
    match number major, number minor, number patch with
    | some major, some minor, some patch => some (major, minor, patch)
    | _, _, _ => none
  | _ => none

/-- Whether the first version is the higher one. -/
def newer (one other : Nat × Nat × Nat) : Bool :=
  one.1 > other.1 ||
    (one.1 = other.1 && (one.2.1 > other.2.1 ||
      (one.2.1 = other.2.1 && one.2.2 > other.2.2)))

def age (own : String) (released : Option (List String)) : Age :=
  match tagVersion own, released with
  | some own, some released =>
    if (released.filterMap tagVersion).any (newer · own) then .older
    else if released.any (tagVersion · = none) then .unknown
    else .newest
  | _, _ => .unknown

/-- Where the project's remote is: on GitHub, or on any other host. -/
inductive Site where
  | github
  | elsewhere
  deriving DecidableEq

def provenMergeStatus : Site → Age → Option Bool → Status
  | _, .older, _ => .notRun
  | _, _, some false => .fail
  | .github, .newest, some true => .pass
  | _, _, _ => .notRun

def passing : Status → Bool
  | .pass => true
  | .doesNotApply => true
  | .fail => false
  | .notRun => false
  | .stated => false

def done (results : List Status) : Bool := results.all passing

/-- The rules met, out of the rules that apply. -/
def score (results : List Status) : Nat × Nat :=
  (results.countP (· == .pass), results.countP (· != .doesNotApply))

def exitCode (results : List Status) : Nat :=
  if done results then 0 else 1

inductive Layer where
  | static
  | unit
  | integration
  | property
  | endToEnd
  | model
  | fuzz
  | smoke
  | libraryContract
  | programContract
  deriving DecidableEq

inductive Runner where
  | static
  | nextest
  | bats
  | pytest
  | tlc
  | prop
  | semverChecks
  deriving DecidableEq

def runner (layer : Layer) (command : List String) : Option Runner :=
  if layer = .static then
    if command = ["dod", "check", "--static"] then some .static else none
  else if layer = .model then
    if command.head? = some "tlc" then some .tlc else none
  else if layer = .libraryContract then
    if command = ["cargo", "semver-checks"] then some .semverChecks else none
  else if layer = .fuzz then
    match command with
    | "cargo" :: "nextest" :: "run" :: _ => some .nextest
    | "pytest" :: _ => some .pytest
    | "dod" :: "prop" :: "--bytes" :: _ => some .prop
    | _ => none
  else
    match command with
    | "cargo" :: "nextest" :: "run" :: _ => some .nextest
    | "bats" :: _ => some .bats
    | "pytest" :: _ => some .pytest
    | "dod" :: "prop" :: "--bytes" :: _ => none
    | "dod" :: "prop" :: _ => some .prop
    | _ => none

/-- One package of the change, with whether a registry may take it, and whether main's of that name
may go there. -/
structure Package where
  hasProgram : Bool
  hasLibrary : Bool
  isPublished : Bool
  isPublishedOnMain : Bool
  deriving DecidableEq

def Package.ships (package : Package) : Bool := package.isPublished || package.isPublishedOnMain

/-- What the tracked files show: of each whether it is code and whether it runs or is taken in as it
stands, as a script that starts with `#!` and any file of Python do, and the packages, which are not
known when a manifest could not be read. -/
structure Tracked where
  code : List Bool
  scripts : List Bool
  packages : Option (List Package)

/-- Whether the project needs the layer, or `none` when nobody can tell. -/
def applies (layer : Layer) (project : Tracked) : Option Bool :=
  if project.code.contains true then
    let hasScript := project.scripts.contains true
    match layer with
    | .smoke =>
      if hasScript then some true
      else project.packages.map fun all => all.any fun package =>
        package.hasProgram || package.ships
    | .programContract =>
      if hasScript then some true
      else project.packages.map fun all => all.any Package.hasProgram
    | .libraryContract =>
      project.packages.map fun all => all.any fun package => package.hasLibrary && package.ships
    | _ => some true
  else some false

/-- One test, as its runner reported it, with the generated inputs it held for or the states that a
model checker looked at, and whether it is a config of a model that has to break a promise. -/
structure Test where
  passed : Bool
  cases : Nat
  mustFail : Bool := false
  deriving DecidableEq

/-- One test of `dod prop`, by whether it held for each generated input that it ran on. -/
def propTest (held : List Bool) : Test where
  passed := !held.isEmpty && held.all id
  cases := held.countP id

/-- What a model checker says of one config. -/
inductive Verdict where
  | holds
  | breaks (name : String)
  deriving DecidableEq

/-- One config as a test, by the verdict it declares and the one it gave after some states. -/
def modelTest (declared gave : Option Verdict) (states : Nat) : Test where
  passed := match declared with
    | some .holds => gave = declared && 0 < states
    | some (.breaks _) => gave = declared
    | none => false
  cases := states
  mustFail := match declared with
    | some (.breaks _) => true
    | _ => false

/-- Whether the layer's tests count by the generated inputs that they ran on. -/
def isGenerated (layer : Layer) : Bool := layer = .property || layer = .fuzz

/-- The fewest generated inputs that a test of the layer counts by. -/
def fewestInputs : Layer → Nat
  | .property => 256
  | .fuzz => 1
  | _ => 0

def isSound (layer : Layer) (test : Test) : Bool :=
  test.passed && fewestInputs layer ≤ test.cases

/-- A model shows that it can fail only by a config that has to break a promise. -/
def canFail (layer : Layer) (tests : List Test) : Bool :=
  layer ≠ .model || tests.any Test.mustFail

/-- What a change still holds of a layer that main's run stands for: the tests that its own command
finds, each by whether it has to break a promise. None of them ran here. -/
def testsFound (layer : Layer) (found : Option (List Bool)) : Option ToolRun :=
  found.map fun found =>
    if !found.isEmpty && (layer ≠ .model || found.contains true) then .clean else .findings

def testsRun (layer : Layer) (tests : Option (List Test)) : Option ToolRun :=
  tests.map fun tests =>
    if !tests.isEmpty && tests.all (isSound layer) && canFail layer tests then .clean
    else .findings

def stageTest : Status → Option Test
  | .pass => some { passed := true, cases := 0 }
  | .fail => some { passed := false, cases := 0 }
  | .doesNotApply => none
  | .notRun => none
  | .stated => none

/-- The static layer's tests are the checks of the first stage. -/
def stageTests (results : List Status) : Option (List Test) :=
  if done results || results.contains .fail then some (results.filterMap stageTest) else none

/-- The Runs column of a layer. -/
inductive Runs where
  | gate
  | afterMerge (workflow : String)
  deriving DecidableEq

/-- Main's run of the workflow that runs a layer. -/
inductive Newest where
  | unknown
  | missing
  | finished (passed : Bool) (tests : List Test)

inductive Source where
  | gate
  | main
  | unknown
  deriving DecidableEq

/-- Main and the change have to name one workflow, for a layer that may wait. -/
def waits (layer : Layer) (own : Runs) (mains : Option Runs) : Bool :=
  (layer = .endToEnd || layer = .model) && own ≠ .gate && mains = some own

def source (waits : Bool) (newest : Newest) : Source :=
  if waits then
    match newest with
    | .unknown => .unknown
    | .missing => .gate
    | .finished passed tests =>
      if passed && !tests.isEmpty && tests.all Test.passed then .main else .gate
  else .gate

/-- A test that one of the change's commands runs. -/
structure Chosen where
  layer : Layer
  waits : Bool
  test : String

def isRun (layer : Layer) (waits : Bool) (change : List Chosen) (test : String) : Bool :=
  change.any fun chosen =>
    chosen.test = test && (!isGenerated layer || chosen.layer = layer) &&
      (waits || !chosen.waits)

/-- The tests that main's command for a layer finds on the change and that the change leaves out. -/
def leftOut (layer : Layer) (waits : Bool) (mains : List String) (change : List Chosen) :
    List String :=
  mains.filter fun test => !isRun layer waits change test

structure LayerFacts where
  layer : Layer
  command : List String
  pin : Pin
  /-- The change's Runs column, and main's. -/
  runs : Runs
  mainsRuns : Option Runs
  newest : Newest
  /-- What the gate's own run gave. -/
  tests : Option (List Test)
  /-- What the change's command finds, where main's run stands for the layer. -/
  found : Option (List Bool)
  mains : Option (List String)
  change : List Chosen

def LayerFacts.waits (facts : LayerFacts) : Bool :=
  Judge.waits facts.layer facts.runs facts.mainsRuns

def LayerFacts.source (facts : LayerFacts) : Source := Judge.source facts.waits facts.newest

def ownRun (facts : LayerFacts) : Option ToolRun :=
  match facts.source with
  | .gate => testsRun facts.layer facts.tests
  | .main => testsFound facts.layer facts.found
  | .unknown => none

def keptRun (facts : LayerFacts) : Option ToolRun :=
  facts.mains.map fun mains =>
    if (leftOut facts.layer facts.waits mains facts.change).isEmpty then .clean else .findings

def layerStatus (project : Tracked) (facts : LayerFacts) : Status :=
  match applies facts.layer project with
  | none => .notRun
  | some false => .doesNotApply
  | some true =>
    if (runner facts.layer facts.command).isNone then .fail
    else ranStatus facts.pin (stricter (ownRun facts) (keptRun facts))

end Judge
