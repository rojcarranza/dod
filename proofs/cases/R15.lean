import Rules.R15
import Rules.ExceptionCase
/-
One case a line, as `Rules/ExceptionCase.lean` describes them.
-/

partial def main : IO Unit := do
  let line ← (← IO.getStdin).getLine
  if line.isEmpty then return
  let line := line.trimAscii.toString
  let some answer ← ExceptionCase.answer ((line.splitOn " ").filter (· ≠ ""))
    | throw <| IO.userError s!"no case reads {line}"
  IO.println answer
  main
