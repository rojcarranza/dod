import Rules.R3
import Rules.CoverageCase
/-
One case a line, as `Rules/CoverageCase.lean` describes them.
-/

partial def main : IO Unit := do
  let line ← (← IO.getStdin).getLine
  if line.isEmpty then return
  let line := line.trimAscii.toString
  let some answer ← CoverageCase.answer ((line.splitOn " ").filter (· ≠ ""))
    | throw <| IO.userError s!"no case reads {line}"
  IO.println answer
  main
