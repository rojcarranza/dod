import Rules.Judge

/-
A copy of the judging functions in `crates/core/src/exceptions.rs`, on which R2, R7, R9 and R15 are
proved. Change both together. The cases in `proofs/cases/` run through both and must agree.
-/
namespace Judge

/-- An end date may lie this many days after the day of main's commit, and no more. -/
def mostDays : Nat := 180

/-- The number of the first of January of 1970, from which Git counts its seconds. -/
def epoch : Nat := 719163

def isLeap (year : Nat) : Bool := year % 4 == 0 && (year % 100 != 0 || year % 400 == 0)

def monthDays (year month : Nat) : Nat :=
  match month with
  | 2 => if isLeap year then 29 else 28
  | 4 | 6 | 9 | 11 => 30
  | 1 | 3 | 5 | 7 | 8 | 10 | 12 => 31
  | _ => 0

/-- The days of a year before its month, which the program adds up month by month. -/
def daysBefore (year : Nat) : Nat → Nat
  | 0 => 0
  | 1 => 0
  | month + 2 => daysBefore year (month + 1) + monthDays year (month + 1)

def yearsBefore (year : Nat) : Nat :=
  365 * (year - 1) + (year - 1) / 4 - (year - 1) / 100 + (year - 1) / 400

/-- Day 1 is the first of January of the year 1. -/
def dayNumber (year month day : Nat) : Option Nat :=
  if year = 0 ∨ day = 0 ∨ monthDays year month < day then none
  else some (yearsBefore year + daysBefore year month + day)

/-- The day of a commit in UTC, by the seconds that Git gives. -/
def commitDay (seconds : Nat) : Nat := epoch + seconds / 86400

def digits (chars : List Char) : Option Nat :=
  chars.foldl (fun number char => number.bind fun number =>
    if char.isDigit then some (10 * number + (char.toNat - '0'.toNat)) else none) (some 0)

/-- Reads `2027-03-01`, and no other way to write a day. -/
def date (word : String) : Option Nat :=
  match word.toList with
  | [a, b, c, d, '-', e, f, '-', g, h] => do
    dayNumber (← digits [a, b, c, d]) (← digits [e, f]) (← digits [g, h])
  | _ => none

/-- A number as an issue has it. No host counts its issues from 0. -/
def isNumber : List Char → Bool
  | first :: rest => first.isDigit && first != '0' && rest.all Char.isDigit
  | [] => false

/-- Reads `ABC-123`, the key of an issue in a tracker such as Jira. -/
def isKey (word : List Char) : Bool :=
  let name := word.takeWhile (· != '-')
  let number := (word.dropWhile (· != '-')).drop 1
  decide (1 < name.length) && (name.head?.any Char.isUpper) &&
    name.all (fun one => one.isUpper || one.isDigit || one == '_') && isNumber number

/-- Reads `#123`, and a key too in a project that is not on GitHub. -/
def issue (site : Site) (word : String) : Option String :=
  match word.toList with
  | '#' :: digits => if isNumber digits then some word else none
  | key => if site = .elsewhere ∧ isKey key = true then some word else none

/-- What the mark above an exception names. -/
structure Terms where
  issue : Option String
  ends : Option Nat
  deriving DecidableEq

def Language.sign : Language → String
  | .rust => "//"
  | .shell => "#"
  | .python => "#"
  | .java => "//"

/-- `words` is the whole line above the exception. -/
def terms (site : Site) (language : Language) (words : List String) : Terms :=
  match words with
  | [first, mark, number, till, day] =>
    if first = language.sign ∧ mark = "dod:" ∧ till = "until" then
      { issue := issue site number, ends := date day }
    else { issue := none, ends := none }
  | [first, mark, till, day] =>
    if first = language.sign ∧ mark = "dod:" ∧ till = "until" then
      { issue := none, ends := date day }
    else { issue := none, ends := none }
  | [first, mark, number] =>
    if first = language.sign ∧ mark = "dod:" then { issue := issue site number, ends := none }
    else { issue := none, ends := none }
  | _ => { issue := none, ends := none }

/-- A skip, or a place where a check is silenced. -/
structure Exception where
  finding : Finding
  terms : Terms
  /-- A skip that lacks a condition or a reason. -/
  isBare : Bool
  deriving DecidableEq

inductive ExceptionState where
  | holds
  | older
  | ended
  | bare
  | unnamed
  | tooFar
  deriving DecidableEq

def ExceptionState.isRefused : ExceptionState → Bool
  | .holds | .older => false
  | _ => true

/-- How an exception that main lacks stands. -/
def newState (one : Exception) (mainDay : Nat) : ExceptionState :=
  match one.terms.issue, one.terms.ends with
  | issue, some ends =>
    if ends < mainDay then .ended
    else if one.isBare then .bare
    else if issue.isNone then .unnamed
    else if ends ≤ mainDay + mostDays then .holds
    else .tooFar
  | _, none => if one.isBare then .bare else .unnamed

/-- `isOld` says whether main has the same exception under the same mark. -/
def exceptionState (one : Exception) (isOld : Bool) (mainDay : Nat) : ExceptionState :=
  match newState one mainDay with
  | .ended => .ended
  | .holds => .holds
  | lacks => if isOld then .older else lacks

/-- How each exception of the change stands. Each of main's makes one of the change's old at most. -/
def exceptionStates (mainDay : Nat) : List Exception → List Exception → List ExceptionState
  | [], _ => []
  | one :: rest, main =>
    exceptionState one (decide (one ∈ main)) mainDay ::
      exceptionStates mainDay rest (main.erase one)

/-- `none` is a change whose own code or whose main is not known. -/
def exceptionsStatus (silenced : Option (List ExceptionState)) : Status :=
  match silenced with
  | none => .notRun
  | some states => if states.any ExceptionState.isRefused then .fail else .pass

/-- `code` says of each tracked file whether it is code, and `markers` counts the focus markers and
the retry settings. -/
def honestTestsStatus (code : List Bool) (markers : Option Nat)
    (skips : Option (List ExceptionState)) : Status :=
  if code.any id then
    match markers with
    | none => .notRun
    | some 0 => exceptionsStatus skips
    | some _ => .fail
  else .doesNotApply

/-- `touched` says of each file that the change touches whether it is code. -/
def fixesStatus (touched : Option (List Bool)) : Status :=
  match touched with
  | none => .notRun
  | some files => if files.any id then .pass else .doesNotApply

/-- An exception that the change holds more often than main counts at least once as a new one. -/
theorem new_state (mainDay : Nat) (change main : List Exception) (one : Exception)
    (more : main.count one < change.count one) :
    exceptionState one false mainDay ∈ exceptionStates mainDay change main := by
  induction change generalizing main with
  | nil => simp at more
  | cons head rest ih =>
    unfold exceptionStates
    by_cases same : head = one
    · subst same
      by_cases old : head ∈ main
      · refine List.mem_cons_of_mem _ (ih (main.erase head) ?_)
        have some := List.count_pos_iff.mpr old
        rw [List.count_erase_self]
        rw [List.count_cons_self] at more
        omega
      · simp [old]
    · refine List.mem_cons_of_mem _ (ih (main.erase head) ?_)
      rw [List.count_erase_of_ne (fun is => same is.symm)]
      rwa [List.count_cons_of_ne same] at more

/-- Each exception of the change has a state, whichever of main's it pairs with. -/
theorem some_state (mainDay : Nat) (change main : List Exception) (one : Exception)
    (member : one ∈ change) :
    ∃ isOld, exceptionState one isOld mainDay ∈ exceptionStates mainDay change main := by
  induction change generalizing main with
  | nil => contradiction
  | cons head rest ih =>
    unfold exceptionStates
    rcases List.mem_cons.mp member with is | inside
    · subst is
      exact ⟨_, List.mem_cons_self⟩
    · obtain ⟨isOld, found⟩ := ih (main.erase head) inside
      exact ⟨isOld, List.mem_cons_of_mem _ found⟩

/-- Every state is that of one of the change's exceptions. -/
theorem state_of (mainDay : Nat) (change main : List Exception) (state : ExceptionState)
    (member : state ∈ exceptionStates mainDay change main) :
    ∃ one ∈ change, ∃ isOld, exceptionState one isOld mainDay = state := by
  induction change generalizing main with
  | nil => simp [exceptionStates] at member
  | cons head rest ih =>
    unfold exceptionStates at member
    rcases List.mem_cons.mp member with is | inside
    · exact ⟨head, List.mem_cons_self, _, is.symm⟩
    · obtain ⟨one, found, isOld, same⟩ := ih (main.erase head) inside
      exact ⟨one, List.mem_cons_of_mem _ found, isOld, same⟩

/-- One refused exception refuses both rules that judge them. -/
theorem refuses (states : List ExceptionState) (state : ExceptionState) (member : state ∈ states)
    (refused : state.isRefused = true) :
    exceptionsStatus (some states) = Status.fail ∧
      ∀ code : List Bool, true ∈ code →
        ∀ markers : Nat, honestTestsStatus code (some markers) (some states) = Status.fail := by
  have failed : exceptionsStatus (some states) = Status.fail := by
    simp only [exceptionsStatus]
    rw [ite_eq_left (List.any_eq_true.mpr ⟨state, member, refused⟩)]
  refine ⟨failed, fun code applies markers => ?_⟩
  unfold honestTestsStatus
  rw [ite_eq_left (List.any_eq_true.mpr ⟨true, applies, rfl⟩)]
  cases markers
  · exact failed
  · rfl

end Judge
