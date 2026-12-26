import Rules.Judge

/-
A copy of the judging functions in `crates/core/src/coverage.rs`, on which R3, R4 and R9 are proved.
Change both together. The cases in `proofs/cases/` run through both and must agree.
-/
namespace Judge

def leastPercent : Nat := 95

/-- How often the tests ran each line that the coverage file holds. -/
abbrev Hits := List (Nat × Nat)

def Hits.of (hits : Hits) (line : Nat) : Option Nat := hits.lookup line

/-- Whether a line from the first to the last ran. -/
def Hits.ran (hits : Hits) (first last : Nat) : Bool :=
  hits.any (fun hit => decide (first ≤ hit.1) && decide (hit.1 ≤ last) && decide (0 < hit.2))

structure Changed where
  line : Nat
  /-- The first and the last line of the smallest statement around it. -/
  statement : Option (Nat × Nat)
  inMacroTest : Bool

inductive Reach where
  | ran
  | untested
  | uncounted
  deriving DecidableEq

def reach (changed : Changed) (hits : Hits) : Reach :=
  match hits.of changed.line, changed.statement with
  | some 0, _ => .untested
  | some _, _ => .ran
  | none, some (first, last) =>
    if !changed.inMacroTest && !hits.ran first last then .untested else .uncounted
  | none, none => .uncounted

/-- A command of Shell that stands on more than one line, of which Bash names one. -/
structure Command where
  first : Nat
  last : Nat
  sharesFirst : Bool
  sharesLast : Bool

def Command.isWithin (command : Command) (line : Nat) : Bool :=
  decide (command.first ≤ line) && decide (line ≤ command.last)

/-- Whether a hit on the line says that the command ran. -/
def Command.isTold (command : Command) (line : Nat) : Bool :=
  command.isWithin line && !(command.sharesFirst && decide (line = command.first))

def Command.times (command : Command) (hits : Hits) : Nat :=
  ((hits.filter (fun hit => command.isTold hit.1)).map (·.2)).foldl max 0

/-- The first changed line that is the command's own, or its first line. -/
def Command.place (command : Command) (changed : List Changed) : Nat :=
  if command.sharesFirst then command.first
  else match changed.find? (fun line => line.statement = some (command.first, command.last)) with
    | some line => line.line
    | none => command.first

def countOnce (command : Command) (changed : List Changed) (hits : Hits) : Hits :=
  if command.times hits = 0 then hits
  else
    (command.place changed, command.times hits) ::
      ((if command.sharesLast then [(command.last, command.times hits)] else []) ++
        hits.filter (fun hit => !command.isWithin hit.1))

/-- The hits that count for a file: those before the end-to-end layer ran, or for a file of tests
alone those after it. -/
def counted (isTest : Bool) (before after : Hits) : Hits := if isTest then after else before

structure Covered where
  changed : List Changed
  hits : Hits

def Covered.holdsCode (file : Covered) (line : Changed) : Bool :=
  line.statement.isSome || (file.hits.of line.line).isSome

def Covered.hasCode (file : Covered) : Bool := file.changed.any file.holdsCode

def Covered.count (file : Covered) (which : Reach) : Nat :=
  file.changed.countP (fun line => reach line file.hits = which)

def count (files : List Covered) (which : Reach) : Nat :=
  (files.map (fun file => file.count which)).sum

/-- The changed lines that ran, and those that count. -/
def share (files : List Covered) : Nat × Nat :=
  (count files .ran, count files .ran + count files .untested)

def isEnough (share : Nat × Nat) : Bool := decide (share.2 * leastPercent ≤ share.1 * 100)

def coverageStatus (pin : Pin) (files : Option (List Covered)) (isMeasured : Bool) : Status :=
  match files with
  | none => .notRun
  | some files =>
    if files.any Covered.hasCode then
      ranStatus pin
        (if isMeasured then some (if isEnough (share files) then .clean else .findings) else none)
    else if (decide (pin = .matches) && isMeasured) || files.all (fun file => file.changed.isEmpty) then
      .doesNotApply
    else .notRun

end Judge
