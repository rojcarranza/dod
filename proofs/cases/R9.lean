import Rules.R9
import Rules.AcceptanceCase
import Rules.CoverageCase
import Rules.LayerCase
import Rules.ExceptionCase
/-
One case a line:
  tool <language> <pin> <run> <file>...  the result of one tool's check for these tracked files
  lint <language> <pin> <own findings> <main's findings> <main> <file>...  the same, for Lint
  rule <checks>          the result of a rule with these checks, split by `,`
  secrets <pin> <own versions> <main's versions>  the result of Secrets
  files <beside>...  the result of Files, and how each file stands
  release <tracked> <main's tracked> <releases> <main's versions>   the result of Release
  layer and late cases, as `Rules/LayerCase.lean` describes them, coverage cases, as
    `Rules/CoverageCase.lean` does, cases about what was asked for, as
    `Rules/AcceptanceCase.lean` does, and exception cases, as `Rules/ExceptionCase.lean` does
A tracked file is <path>, or <path>@<program> for one whose `#!` line names a program.
A finding is <check>:<file>:<line text>, and a list of them is split by `,`.
A version of the files is <found>/<main>, and a list of them is split by `;`.
A <beside> is <change>/<main>, or `?` alone for a main that is not known.
A version of the project is <place>=<version>, and a release has its parts after a second `=`, one
letter each: `t` there, `m` missing, `u` unread.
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

def answer (line : String) : IO String := do
  match (line.splitOn " ").filter (· ≠ "") with
  | ["secrets", state, own, mains] =>
    return name (secretStatus (← pin state) (← versions own) (← versions mains))
  | ["files", "?"] => return name (filesStatus none)
  | "files" :: files =>
    let files ← files.mapM beside
    let states := files.map fun file => stateName (fileState file.1 file.2)
    return " ".intercalate (name (filesStatus (some files)) :: states)
  | "lint" :: code :: state :: own :: mains :: main :: tracked =>
    return name (lintStatus (← language code) (← tracked.mapM file) (← pin state)
      (← findings own) (← findings mains) (← findings main))
  | "tool" :: code :: state :: run :: tracked =>
    return name (toolStatus (← language code) (← tracked.mapM file) (← pin state) (← started run))
  | ["release", tracked, mains, change, main] =>
    let change ← (list change).mapM (·.mapM release)
    let main ← ((list main).getD []).mapM version
    return name (releaseStatus ((list tracked).getD []) (list mains) change main)
  | ["rule", word] => return name (ruleStatus (← checks word))
  | words =>
    if let some answer ← CoverageCase.answer words then return answer
    if let some answer ← AcceptanceCase.answer words then return answer
    if let some answer ← ExceptionCase.answer words then return answer
    let some answer ← LayerCase.answer words | throw <| IO.userError s!"no case reads {line}"
    return answer

partial def main : IO Unit := do
  let line ← (← IO.getStdin).getLine
  if line.isEmpty then return
  IO.println (← answer line.trimAscii.toString)
  main
