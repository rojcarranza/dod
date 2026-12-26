import Rules.Exceptions
-- No proof uses it. The cases do, and `scripts/proofs.sh` builds only what a proof imports.
import Rules.ExceptionCase

/-
R15: a skip or silenced check that main lacks refuses when it names no issue or no end date.
Covers `terms`, `issue`, `date`, `exception_state`, `exception_states`, `exceptions_status` and
`honest_tests_status` in `crates/core/src/exceptions.rs`. Main lacks an exception when the change
holds it more often than main does, under the same mark: so a second copy of an old one is new, and
so is an old one whose mark the change cuts. Only a whole line of five words names both an issue and
an end date, and each has to read as one.
-/
open Judge

theorem R15 :
    (∀ (change main : List Exception) (mainDay : Nat) (one : Exception),
      main.count one < change.count one →
        one.terms.issue = none ∨ one.terms.ends = none →
          exceptionsStatus (some (exceptionStates mainDay change main)) = Status.fail ∧
            ∀ code : List Bool, true ∈ code → ∀ markers : Nat,
              honestTestsStatus code (some markers) (some (exceptionStates mainDay change main)) =
                Status.fail) ∧
    (∀ (language : Language) (words : List String) (number : String) (ends : Nat),
      terms language words = { issue := some number, ends := some ends } ↔
        ∃ first last, words = [language.sign, "dod:", first, "until", last] ∧
          issue first = some number ∧ date last = some ends) := by
  refine ⟨fun change main mainDay one more lacks => ?_, fun language words number ends => ?_⟩
  · refine refuses _ _ (new_state mainDay change main one more) ?_
    unfold exceptionState newState
    rcases lacks with none | none
    · rw [none]
      cases one.terms.ends with
      | none => cases one.isBare <;> simp [ExceptionState.isRefused]
      | some ends =>
        by_cases past : ends < mainDay <;> cases one.isBare <;>
          simp [past, ExceptionState.isRefused]
    · rw [none]
      cases one.isBare <;> simp [ExceptionState.isRefused]
  · constructor
    · intro is
      unfold terms at is
      split at is
      · split at is
        · rename_i first mark number' till day marked
          obtain ⟨rfl, rfl, rfl⟩ := marked
          simp only [Terms.mk.injEq] at is
          exact ⟨number', day, rfl, is.1, is.2⟩
        · simp at is
      · split at is <;> simp at is
      · split at is <;> simp at is
      · simp at is
    · rintro ⟨first, last, rfl, isIssue, isDate⟩
      simp [terms, isIssue, isDate]
