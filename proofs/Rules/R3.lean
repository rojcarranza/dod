import Rules.Coverage
-- No proof uses it. The cases do, and `scripts/proofs.sh` builds only what a proof imports.
import Rules.CoverageCase

/-
R3: a changed line of code that no run reached counts as untested, even when it is marked or left
out of the build.
Covers `reach`, `share` and `coverage_status` in `crates/core/src/coverage.rs`. A line is code where
dod reads a statement in the source, or where the coverage file holds the line. No run reached it
when the file holds no hit for it nor for any other line of its statement, and the runner reports no
passing test that a macro wrote anew around it. The mark of the coverage tool and the `cfg` that
leaves a line out are no input of `reach`: all they can do is keep the line out of the file.
Beyond that, a line counts as run only by a hit of its own, and each untested line is in the number
that the share is taken of. The proof takes the changed lines, their statements and the hits as
given: that dod reads those rightly is shown by the samples in `crates/dod/tests/e2e_coverage.rs`.
-/
open Judge

/-- No run reached the line, nor any other line of its statement. -/
def NoRun (changed : Changed) (hits : Hits) : Prop :=
  (∀ times, (changed.line, times) ∈ hits → times = 0) ∧
  (∀ first last, changed.statement = some (first, last) →
    ∀ hit ∈ hits, first ≤ hit.1 → hit.1 ≤ last → hit.2 = 0) ∧
  changed.inMacroTest = false

/-- dod reads a statement there, or the coverage file holds the line. -/
def IsCode (changed : Changed) (hits : Hits) : Prop :=
  changed.statement.isSome ∨ ∃ times, (changed.line, times) ∈ hits

theorem hit_held (hits : Hits) (line times : Nat) (found : hits.of line = some times) :
    (line, times) ∈ hits := by
  unfold Hits.of at found
  induction hits with
  | nil => simp at found
  | cons hit rest ih =>
    obtain ⟨at_line, at_times⟩ := hit
    rw [List.lookup_cons] at found
    split at found
    · rename_i same
      simp only [beq_iff_eq] at same
      simp only [Option.some.injEq] at found
      simp [same, found]
    · exact List.mem_cons_of_mem _ (ih found)

theorem hit_lacks (hits : Hits) (line : Nat) (found : hits.of line = none) (times : Nat) :
    (line, times) ∉ hits := by
  intro member
  unfold Hits.of at found
  have := List.lookup_eq_none_iff.mp found _ member
  simp at this

theorem in_sum (numbers : List Nat) (one : Nat) (member : one ∈ numbers) : one ≤ numbers.sum := by
  induction numbers with
  | nil => simp at member
  | cons first rest ih =>
    rw [List.sum_cons]
    rcases List.mem_cons.mp member with same | later
    · omega
    · have := ih later
      omega

theorem untested_counts (files : List Covered) (file : Covered) (line : Changed)
    (in_files : file ∈ files) (in_file : line ∈ file.changed)
    (untested : reach line file.hits = Reach.untested) :
    (share files).1 < (share files).2 := by
  have one : 0 < file.count .untested :=
    List.countP_pos_iff.mpr ⟨line, in_file, by simp [untested]⟩
  have all : file.count .untested ≤ count files .untested :=
    in_sum _ _ (List.mem_map.mpr ⟨file, in_files, rfl⟩)
  simp only [share]
  omega

theorem R3 :
    (∀ (changed : Changed) (hits : Hits), IsCode changed hits → NoRun changed hits →
      reach changed hits = Reach.untested) ∧
    (∀ (changed : Changed) (hits : Hits), reach changed hits = Reach.ran →
      ∃ times, (changed.line, times) ∈ hits ∧ 0 < times) ∧
    (∀ (changed : Changed) (hits : Hits), IsCode changed hits →
      reach changed hits = Reach.uncounted →
        changed.inMacroTest = true ∨ ∃ first last, changed.statement = some (first, last) ∧
          ∃ hit ∈ hits, first ≤ hit.1 ∧ hit.1 ≤ last ∧ 0 < hit.2) ∧
    (∀ (files : List Covered) (file : Covered) (line : Changed), file ∈ files →
      line ∈ file.changed → IsCode line file.hits → NoRun line file.hits →
        (share files).1 < (share files).2) := by
  have untested : ∀ (changed : Changed) (hits : Hits), IsCode changed hits → NoRun changed hits →
      reach changed hits = Reach.untested := by
    intro changed hits code ⟨own, around, plain⟩
    unfold reach
    split
    · rfl
    · rename_i times positive found
      exact absurd (own _ (hit_held _ _ _ found)) positive
    · rename_i first last _ statement
      have none_ran : hits.ran first last = false := by
        unfold Hits.ran
        rw [List.any_eq_false]
        intro hit member
        simp only [Bool.and_eq_true, decide_eq_true_eq, not_and, Nat.not_lt, Nat.le_zero, and_imp]
        exact around first last statement hit member
      simp [plain, none_ran]
    · rename_i lacking statement
      rcases code with code | ⟨times, member⟩
      · simp [statement] at code
      · exact absurd member (hit_lacks _ _ lacking _)
  refine ⟨untested, ?_, ?_, ?_⟩
  · intro changed hits ran
    unfold reach at ran
    split at ran
    · contradiction
    · rename_i times positive found
      exact ⟨times, hit_held _ _ _ found, Nat.pos_of_ne_zero positive⟩
    · split at ran <;> contradiction
    · contradiction
  · intro changed hits code uncounted
    unfold reach at uncounted
    split at uncounted
    · contradiction
    · contradiction
    · rename_i first last _ statement
      split at uncounted
      · contradiction
      · rename_i either
        cases inside : changed.inMacroTest
        · right
          refine ⟨first, last, statement, ?_⟩
          simp only [inside, Bool.not_false, Bool.true_and, Bool.not_eq_true', Bool.not_eq_false]
            at either
          unfold Hits.ran at either
          obtain ⟨hit, member, ran⟩ := List.any_eq_true.mp either
          simp only [Bool.and_eq_true, decide_eq_true_eq] at ran
          exact ⟨hit, member, ran.1.1, ran.1.2, ran.2⟩
        · exact .inl rfl
    · rename_i lacking statement
      rcases code with code | ⟨times, member⟩
      · simp [statement] at code
      · exact absurd member (hit_lacks _ _ lacking _)
  · intro files file line in_files in_file code no_run
    exact untested_counts files file line in_files in_file (untested line file.hits code no_run)

/-- The rule says something: a line behind a `cfg` that is off is untested beside one that ran, and
the last line of a chain that ran is not. -/
example : reach ⟨7, some (7, 8), false⟩ [(3, 1), (4, 1)] = Reach.untested ∧
    reach ⟨5, some (3, 5), false⟩ [(3, 1), (4, 1)] = Reach.uncounted ∧
    reach ⟨4, some (3, 5), false⟩ [(3, 1), (4, 1)] = Reach.ran := by decide
