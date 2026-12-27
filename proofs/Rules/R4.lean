import Rules.Coverage
import Rules.Join
-- No proof uses it. The cases do, and `scripts/proofs.sh` builds only what a proof imports.
import Rules.CoverageCase

/-
R4: a change passes coverage only when at least 95% of its changed lines of code ran.
Covers `share`, `is_enough` and `coverage_status` in `crates/core/src/coverage.rs`: Coverage passes
only when the changed lines are known, the pinned tool left its file, and of every hundred lines that
count at least 95 ran. With fewer the gate refuses, whatever its other rules say. No setting of a
project is an input of `coverage_status`. What counts as a line that ran is R3's.
Covers `joined_lines` and `joined_status` in `crates/core/src/join.rs` too: over several systems the
95% are of the lines that their runs have together, each counted once however many have it, and a
smaller share refuses whatever the runs say by themselves.
-/
open Judge

theorem R4 :
    (∀ (pin : Pin) (files : Option (List Covered)) (isMeasured : Bool),
      coverageStatus pin files isMeasured = Status.pass →
        pin = Pin.matches ∧ isMeasured = true ∧
          ∃ known, files = some known ∧ 95 * (share known).2 ≤ 100 * (share known).1) ∧
    (∀ (pin : Pin) (files : List Covered) (isMeasured : Bool) (others : List Status),
      100 * (share files).1 < 95 * (share files).2 →
        exitCode (coverageStatus pin (some files) isMeasured :: others) = 1) ∧
    (∀ files : List Covered,
      (share files).2 = count files Reach.ran + count files Reach.untested) ∧
    (∀ (runs : List (List (Option Status))) (own : List Status) (pin : Pin)
        (files : List (List Covered)) (isMeasured : Bool) (others : List Status),
      coverageStatus pin (some (files.map joinedLines)) isMeasured ∈ own →
        100 * (share (files.map joinedLines)).1 < 95 * (share (files.map joinedLines)).2 →
          exitCode (joinedStatus runs own :: others) = 1) ∧
    (∀ runs : List Covered, ((joinedLines runs).changed.map (·.line)).Nodup) := by
  have passes : ∀ (pin : Pin) (files : Option (List Covered)) (isMeasured : Bool),
      coverageStatus pin files isMeasured = Status.pass →
        pin = Pin.matches ∧ isMeasured = true ∧
          ∃ known, files = some known ∧ 95 * (share known).2 ≤ 100 * (share known).1 := by
    intro pin files isMeasured passed
    unfold coverageStatus at passed
    split at passed
    · contradiction
    · rename_i known
      split at passed
      · unfold ranStatus at passed
        split at passed
        · rename_i pinned
          cases isMeasured
          · simp at passed
          · refine ⟨pinned, rfl, known, rfl, ?_⟩
            cases enough : isEnough (share known)
            · simp [enough] at passed
            · have := of_decide_eq_true enough
              unfold leastPercent at this
              omega
        · contradiction
      · split at passed <;> contradiction
  have refuses : ∀ (pin : Pin) (files : List Covered) (isMeasured : Bool),
      100 * (share files).1 < 95 * (share files).2 →
        passing (coverageStatus pin (some files) isMeasured) = false := by
    intro pin files isMeasured fewer
    have refused : coverageStatus pin (some files) isMeasured ≠ Status.pass := by
      intro passed
      obtain ⟨_, _, known, same, enough⟩ := passes _ _ _ passed
      simp only [Option.some.injEq] at same
      subst same
      omega
    have applies : coverageStatus pin (some files) isMeasured ≠ Status.doesNotApply := by
      unfold coverageStatus
      split
      · decide
      · rename_i known same
        simp only [Option.some.injEq] at same
        subst same
        split
        · unfold ranStatus
          split
          · split <;> decide
          · decide
        · rename_i no_code
          -- Lines that count are code, so a share under 95% of them has some.
          exfalso
          apply no_code
          have some_counts : 0 < (share files).2 := by omega
          have code : ∃ file ∈ files, ∃ line ∈ file.changed, reach line file.hits ≠ .uncounted := by
            apply Classical.byContradiction
            intro none_counts
            have zero : ∀ which, which ≠ Reach.uncounted → count files which = 0 := by
              intro which counts
              unfold count
              rw [List.sum_eq_zero_iff_forall_eq_nat]
              intro number member
              obtain ⟨file, in_files, is⟩ := List.mem_map.mp member
              subst is
              unfold Covered.count
              rw [List.countP_eq_zero]
              intro line in_file reached
              simp only [decide_eq_true_eq] at reached
              exact none_counts ⟨file, in_files, line, in_file, by rw [reached]; exact counts⟩
            simp only [share, zero .ran (by decide), zero .untested (by decide)] at some_counts
            omega
          obtain ⟨file, in_files, line, in_file, counted⟩ := code
          refine List.any_eq_true.mpr ⟨file, in_files, ?_⟩
          unfold Covered.hasCode
          refine List.any_eq_true.mpr ⟨line, in_file, ?_⟩
          unfold Covered.holdsCode
          unfold reach at counted
          split at counted
          · rename_i found; simp [found]
          · rename_i _ found; simp [found]
          · rename_i statement; simp [statement]
          · exact absurd rfl counted
    cases status : coverageStatus pin (some files) isMeasured <;> simp_all [passing]
  refine ⟨passes, fun pin files isMeasured others fewer => ?_, fun _ => rfl,
    fun runs own pin files isMeasured others held fewer => ?_, fun runs => ?_⟩
  · simp [exitCode, done, refuses pin files isMeasured fewer]
  · have not_met : passing (joinedStatus runs own) = false := by
      cases met : passing (joinedStatus runs own)
      · rfl
      · have all := (((joined_met runs own).mp met).2.2 (.inr (List.ne_nil_of_mem held))).2 _ held
        have refused := refuses pin _ isMeasured fewer
        have never : coverageStatus pin (some (files.map joinedLines)) isMeasured ≠ .stated := by
          unfold coverageStatus ranStatus
          repeat' split
          all_goals simp
        rcases all with is | is | is
        · exact absurd is never
        · simp [is, passing] at refused
        · simp [is, passing] at refused
    simp [exitCode, done, not_met]
  · have same : (joinedLines runs).changed.map (·.line) =
        numbers ((runs.flatMap (·.changed)).map (·.line)) := by
      simp [joinedLines, joinedLine, Function.comp_def]
    rw [same]
    exact numbers_once _

/-- 94 of 100 lines are too few and 95 are enough, and 189 of 199 are not 95% of them. -/
example : isEnough (94, 100) = false ∧ isEnough (95, 100) = true ∧ isEnough (189, 199) = false ∧
    isEnough (190, 200) = true := by decide
