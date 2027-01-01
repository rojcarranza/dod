import Rules.R5
/-
One case a line:
  new <change> <main>   the change's findings that main lacks
  lint <language> <pin> <own findings> <main's findings> <main> <file>...  the result of Lint
  secrets <pin> <own versions> <main's versions>  the result of Secrets
A tracked file is <path>, or <path>@<program> for one whose `#!` line names a program.
A finding is <check>:<file>:<line text>, and a list of them is split by `,`.
A version is <found>/<main>, and a list of them is split by `;`.
-/
open Judge

def name : Status → String
  | .pass => "pass"
  | .fail => "fail"
  | .doesNotApply => "does-not-apply"
  | .notRun => "not-run"
  | .stated => "stated"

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

def words (found : List Finding) : String :=
  if found.isEmpty then "-"
  else ",".intercalate (found.map fun f => s!"{f.check}:{f.file}:{f.line}")

/-- `?` is a run that did not finish. Versions are split by `;`, each `<found>/<main>`. -/
def versions (word : String) : IO (Option (List Version)) := do
  if word = "?" then return none
  let version (word : String) : IO Version := do
    let [found, main] := word.splitOn "/" | throw <| IO.userError s!"no version reads {word}"
    let (some found, some main) := (← findings found, ← findings main)
      | throw <| IO.userError s!"no version reads {word}"
    return { found, main }
  return some (← (word.splitOn ";").mapM version)

def answer (line : String) : IO String := do
  match (line.splitOn " ").filter (· ≠ "") with
  | ["secrets", state, own, mains] =>
    return name (secretStatus (← pin state) (← versions own) (← versions mains))
  | ["new", change, main] =>
    let (some change, some main) := (← findings change, ← findings main)
      | throw <| IO.userError s!"no case reads {line}"
    return words (newFindings change main)
  | "lint" :: code :: state :: own :: mains :: main :: tracked =>
    return name (lintStatus (← language code) (← tracked.mapM file) (← pin state)
      (← findings own) (← findings mains) (← findings main))
  | _ => throw <| IO.userError s!"no case reads {line}"

partial def main : IO Unit := do
  let line ← (← IO.getStdin).getLine
  if line.isEmpty then return
  IO.println (← answer line.trimAscii.toString)
  main
