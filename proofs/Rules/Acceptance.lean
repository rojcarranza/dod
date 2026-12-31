import Rules.Judge

/-
A copy of the judging functions in `crates/core/src/acceptance.rs`, on which R9 and R14 are proved.
Change both together. The cases in `proofs/cases/` run through both and must agree.
-/
namespace Judge

structure RanTest where
  layer : Layer
  name : String
  test : Test

/-- What parts a test's own name, and that name: all after the first space, or a whole path. -/
def ownName (test : List Char) : List Char × List Char :=
  match test.dropWhile (· != ' ') with
  | _ :: own => ([':', ':'], own)
  | [] => (['/'], test)

def isNamed (test name : String) : Bool :=
  let (separator, own) := ownName test.toList
  let last := separator ++ name.toList
  test == name || own == name.toList ||
    (last.isSuffixOf own && !(own.take (own.length - last.length)).contains ' ')

inductive Named where
  | passed
  | failed
  | missing
  deriving DecidableEq

def named (name : String) (ran : List RanTest) : Named :=
  let tests := ran.filter (fun test => isNamed test.name name)
  if tests.isEmpty then .missing
  else if tests.all (fun ran => isSound ran.layer ran.test) then .passed
  else .failed

def lineStatus (line : Option String) (ran : List RanTest) (isWhole : Bool) : Status :=
  match line.map (fun name => named name ran) with
  | some .passed => .pass
  | some .missing => if isWhole then .fail else .notRun
  | some .failed => .fail
  | none => .fail

/-- The acceptance lines of an issue, each by the test it names, where it names one. -/
abbrev Lines := List (Option String)

def issueStatus (lines : Option Lines) (ran : List RanTest) (isWhole : Bool) : Status :=
  match lines with
  | none => .notRun
  | some lines =>
    if lines.isEmpty then .fail
    else ruleStatus (lines.map (fun line => lineStatus line ran isWhole))

def issuesStatus (issues : Option (List (Option Lines))) (ran : List RanTest) (isWhole : Bool) :
    Status :=
  match issues with
  | none => .notRun
  | some issues =>
    if issues.isEmpty then .fail
    else ruleStatus (issues.map (fun lines => issueStatus lines ran isWhole))

/-- dod reads the issues of a project on GitHub alone. -/
def askedStatus (site : Site) (issues : Option (List (Option Lines))) (ran : List RanTest)
    (isWhole : Bool) : Status :=
  match site with
  | .github => issuesStatus issues ran isWhole
  | .elsewhere => .notRun

end Judge
