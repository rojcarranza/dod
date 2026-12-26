import Rules.R14
import Rules.AcceptanceCase
/-
One case a line, as `Rules/AcceptanceCase.lean` describes them.
-/

partial def main : IO Unit := do
  let line ← (← IO.getStdin).getLine
  if line.isEmpty then return
  let line := line.trimAscii.toString
  let some answer ← AcceptanceCase.answer ((line.splitOn " ").filter (· ≠ ""))
    | throw <| IO.userError s!"no case reads {line}"
  IO.println answer
  main
