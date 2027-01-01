import Rules.R1
import Rules.LayerCase
import Rules.JoinCase
/-
One case a line:
  gate <status>...      the exit code for these results
  rules <checks>...     the exit code for rules with these checks, split by `,` within a rule
  tool <language> <pin> <run> <file>...  the result of one tool's check for these tracked files
  lint <language> <pin> <own findings> <main's findings> <main> <file>...  the same, for Lint
  pin <found> <sources>  how the version found stands against the pin files
  release <own> <tags>   how a dod of this version stands against its releases
  merge <release> <holds>  the result of Proven merge
  secrets <pin> <own versions> <main's versions>  the result of Secrets
  files <beside>...  the result of Files, and how each file stands
  layer, late, pins and stage cases, as `Rules/LayerCase.lean` describes them
  joined, systems and system cases, as `Rules/JoinCase.lean` does
A tracked file is <path>, or <path>@<program> for one whose `#!` line names a program.
A finding is <check>:<file>:<line text>, and a list of them is split by `,`.
A version is <found>/<main>, and a list of them is split by `;`.
A <beside> is <change>/<main>, or `?` alone for a main that is not known.
-/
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

/-- The checks of one rule. `-` is a rule with none. -/
def checks (word : String) : IO (List Status) :=
  if word = "-" then pure [] else (word.splitOn ",").mapM status

def language : String → IO Language
  | "rust" => pure .rust
  | "shell" => pure .shell
  | "python" => pure .python
  | "java" => pure .java
  | word => throw <| IO.userError s!"no language is named {word}"

def file (word : String) : IO File :=
  match word.splitOn "@" with
  | [path] => pure { path, program := none }
  | [path, program] => pure { path, program := some program }
  | _ => throw <| IO.userError s!"no file reads {word}"

def started : String → IO (Option ToolRun)
  | "not-started" => pure none
  | "clean" => pure (some .clean)
  | "findings" => pure (some .findings)
  | "unavailable" => pure (some .unavailable)
  | word => throw <| IO.userError s!"no run is named {word}"

def pin : String → IO Pin
  | "matches" => pure .matches
  | "differs" => pure .differs
  | "absent" => pure .absent
  | word => throw <| IO.userError s!"no pin state is named {word}"

def finding (word : String) : IO Finding :=
  match word.splitOn ":" with
  | [check, file, line] => pure { check, file, line }
  | _ => throw <| IO.userError s!"no finding reads {word}"

/-- `?` is a side whose findings are not known, and `-` one with none. -/
def findings : String → IO (Option (List Finding))
  | "?" => pure none
  | "-" => pure (some [])
  | word => return some (← (word.splitOn ",").mapM finding)

/-- `-` is no version. -/
def found (word : String) : Option String := if word = "-" then none else some word

/-- `-` is no pin file. Files are split by `,` and the versions of one file by `|`. -/
def sources (word : String) : List (List String) :=
  if word = "-" then [] else (word.splitOn ",").map (·.splitOn "|")

def pinName : Pin → String
  | .matches => "matches"
  | .differs => "differs"
  | .absent => "absent"

/-- `?` is releases that could not be read, and `-` is none yet. -/
def released (word : String) : Option (List String) :=
  if word = "?" then none else if word = "-" then some [] else some (word.splitOn ",")

def releaseName : Age → String
  | .newest => "newest"
  | .older => "older"
  | .unknown => "unknown"

def release : String → IO Age
  | "newest" => pure .newest
  | "older" => pure .older
  | "unknown" => pure .unknown
  | word => throw <| IO.userError s!"no release state is named {word}"

/-- `?` is a branch that could not be held against main. -/
def holds : String → IO (Option Bool)
  | "yes" => pure (some true)
  | "no" => pure (some false)
  | "?" => pure none
  | word => throw <| IO.userError s!"no branch reads {word}"

/-- `?` is a run that did not finish. Versions are split by `;`, each `<found>/<main>`. -/
def versions (word : String) : IO (Option (List Version)) := do
  if word = "?" then return none
  let version (word : String) : IO Version := do
    let [found, main] := word.splitOn "/" | throw <| IO.userError s!"no version reads {word}"
    let (some found, some main) := (← findings found, ← findings main)
      | throw <| IO.userError s!"no version reads {word}"
    return { found, main }
  return some (← (word.splitOn ";").mapM version)

/-- The code lines of a file, or `-` for one that is no code, and `b` after them for a built one. -/
def held (word : String) : IO Held := do
  let isBuilt := word.endsWith "b"
  let lines := (word.splitOn "b").headD ""
  if lines = "-" then return { codeLines := none, isBuilt }
  let some lines := lines.toNat? | throw <| IO.userError s!"no file reads {word}"
  return { codeLines := some lines, isBuilt }

def beside (word : String) : IO (Held × Option Held) := do
  let [change, main] := word.splitOn "/" | throw <| IO.userError s!"no file reads {word}"
  if main = "none" then return (← held change, none)
  return (← held change, some (← held main))

def stateName : FileState → String
  | .fine => "fine"
  | .listed => "listed"
  | .older => "older"
  | .refused => "refused"

def answer (line : String) : IO String := do
  match (line.splitOn " ").filter (· ≠ "") with
  | ["secrets", state, own, mains] =>
    return name (secretStatus (← pin state) (← versions own) (← versions mains))
  | ["files", "?"] => return name (filesStatus none)
  | "files" :: files =>
    let files ← files.mapM beside
    let states := files.map fun file => stateName (fileState file.1 file.2)
    return " ".intercalate (name (filesStatus (some files)) :: states)
  | "gate" :: words => return toString (exitCode (← words.mapM status))
  | "rules" :: words => return toString (exitCode ((← words.mapM checks).map ruleStatus))
  | "lint" :: code :: state :: own :: mains :: main :: tracked =>
    return name (lintStatus (← language code) (← tracked.mapM file) (← pin state)
      (← findings own) (← findings mains) (← findings main))
  | "tool" :: code :: state :: run :: tracked =>
    return name (toolStatus (← language code) (← tracked.mapM file) (← pin state) (← started run))
  | ["pin", version, pins] => return pinName (pinState (sources pins) (found version))
  | ["release", own, tags] => return releaseName (age own (released tags))
  | ["merge", site, state, held] =>
    return name (provenMergeStatus (← LayerCase.site site) (← release state) (← holds held))
  | words =>
    if let some answer ← JoinCase.answer words then return answer
    let some answer ← LayerCase.answer words | throw <| IO.userError s!"no case reads {line}"
    return answer

partial def main : IO Unit := do
  let line ← (← IO.getStdin).getLine
  if line.isEmpty then return
  IO.println (← answer line.trimAscii.toString)
  main
