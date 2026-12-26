import Rules.R13
import Rules.LayerCase
/-
One case a line, as `Rules/LayerCase.lean` describes them:
  layer <layer> <code> <pin> <tests> <main's> <change's> <command>...  the layer's result, and the
    exit code of a gate that holds it alone
  stage <status>...  the tests of the static layer
  late <layer> <code> <pin> <runs> <main's runs> <newest> <tests> <found> <main's> <change's>
      <command>...  the same for a layer that may wait for the merge, and where its result comes from
  prop <held>  the test that `dod prop` makes of its runs
  model <declared> <gave> <states>  the test that a config of a model makes
-/

partial def main : IO Unit := do
  let line ← (← IO.getStdin).getLine
  if line.isEmpty then return
  let line := line.trimAscii.toString
  let some answer ← LayerCase.answer ((line.splitOn " ").filter (· ≠ ""))
    | throw <| IO.userError s!"no case reads {line}"
  IO.println answer
  main
