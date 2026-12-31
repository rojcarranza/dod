import Rules.Acceptance
import Rules.LayerCase

/-
Reads the cases about what was asked for, which R9 and R14 share. No proof rests on it.
  named <test> <name>   whether the words of an acceptance line name the test
  asked <site> <layers> <ran> <issue>...   the result, and the exit code of a gate that holds it alone
    A name has `+` for each space.
    <site> is `github` or `elsewhere`
    <layers> is `all` where every layer that dod runs did, and `some` where one waits
    <ran> is `-` for no test, or <layer>=<name>=<test> split by `,`, with <test> as
      `Rules/LayerCase.lean` writes it
    <issue> is `?` for one that could not be read, `-` for one with no acceptance line, or the names
      of its lines split by `,`, with `!` for a line that names no test. `unknown` alone is a change
      whose issues nobody knows
-/
namespace AcceptanceCase
open Judge

def spaced (word : String) : String := word.replace "+" " "

def ran (word : String) : IO RanTest := do
  let [layer, name, test] := word.splitOn "=" | throw <| IO.userError s!"no test reads {word}"
  return { layer := ← LayerCase.layer layer, name := spaced name, test := ← LayerCase.test test }

def line (word : String) : IO (Option String) :=
  pure (if word = "!" then none else some (spaced word))

/-- The answer to a case that starts with one of the two words above. -/
def answer : List String → IO (Option String)
  | ["named", test, name] => return some (if isNamed (spaced test) (spaced name) then "yes" else "no")
  | "asked" :: site :: layers :: tests :: issues => do
    let issues ← if issues = ["unknown"] then pure none
      else some <$> issues.mapM (LayerCase.known · line)
    let result := askedStatus (← LayerCase.site site) issues (← LayerCase.list tests ran) (layers = "all")
    return some s!"{LayerCase.name result} {exitCode [result]}"
  | _ => return none

end AcceptanceCase
