import Rules.R2
import Rules.LayerCase
import Rules.ExceptionCase
import Rules.JoinCase
/-
One case a line, answered with the result for these tracked files:
  tool <language> <pin> <own run> <main's run> <file>...  one tool under both sides' settings
  lint <language> <pin> <own findings> <main's findings> <main> <file>...  Lint, with <main> found
                                                                          on main
  format <language> <pin> <own run> <main's run> <read> <named> <file>...  Format, where <read> says
                                            whether main's run read all, and <named> what it names
  secrets <pin> <own versions> <main's versions>  the result of Secrets
  layer and late cases, as `Rules/LayerCase.lean` describes them, and exception cases, as
    `Rules/ExceptionCase.lean` does, and systems and named cases, as `Rules/JoinCase.lean` does
A tracked file is <path>, or <path>@<program> for one whose `#!` line names a program.
A named file is <text>/<made>, what the change holds and what the formatter makes of main's copy. A
list of them is split by `,`, and `-` is none. A text is itself, `_` one with nothing in it, and `?`
one that is not there.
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

def started : String → IO (Option ToolRun)
  | "not-started" => pure none
  | "clean" => pure (some .clean)
  | "findings" => pure (some .findings)
  | "unavailable" => pure (some .unavailable)
  | word => throw <| IO.userError s!"no run is named {word}"

def finding (word : String) : IO Finding :=
  match word.splitOn ":" with
  | [check, file, line] => pure { check, file, line }
  | _ => throw <| IO.userError s!"no finding reads {word}"

/-- `?` is a side whose findings are not known, and `-` one with none. -/
def findings : String → IO (Option (List Finding))
  | "?" => pure none
  | "-" => pure (some [])
  | word => return some (← (word.splitOn ",").mapM finding)

def text : String → Option (List UInt8)
  | "?" => none
  | "_" => some []
  | word => some word.toUTF8.toList

def named : String → IO (List WouldChange)
  | "-" => pure []
  | word => (word.splitOn ",").mapM fun file => do
    let [change, made] := file.splitOn "/" | throw <| IO.userError s!"no file reads {file}"
    let some change := text change | throw <| IO.userError s!"no text of a change reads {file}"
    return { change, made := text made }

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
  | "tool" :: code :: state :: own :: mains :: tracked =>
    return name (toolStatus (← language code) (← tracked.mapM file) (← pin state)
      (stricter (← started own) (← started mains)))
  | "format" :: code :: state :: own :: mains :: read :: files :: tracked =>
    let some mains ← started mains | throw <| IO.userError s!"no run of main's reads {line}"
    return name (toolStatus (← language code) (← tracked.mapM file) (← pin state)
      (stricter (← started own) (some (mainsFormat mains (read == "all") (← named files)))))
  | "lint" :: code :: state :: own :: mains :: main :: tracked =>
    return name (lintStatus (← language code) (← tracked.mapM file) (← pin state)
      (← findings own) (← findings mains) (← findings main))
  | words =>
    if let some answer ← ExceptionCase.answer words then return answer
    if let some answer ← JoinCase.answer words then return answer
    let some answer ← LayerCase.answer words | throw <| IO.userError s!"no case reads {line}"
    return answer

partial def main : IO Unit := do
  let line ← (← IO.getStdin).getLine
  if line.isEmpty then return
  IO.println (← answer line.trimAscii.toString)
  main
