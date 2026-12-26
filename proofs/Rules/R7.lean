import Rules.Exceptions
-- No proof uses it. The cases do, and `scripts/proofs.sh` builds only what a proof imports.
import Rules.ExceptionCase

/-
R7: a skip or silenced check refuses once its end date is before the date of the main commit judged
against, whatever day dod runs.
Covers `day_number`, `commit_day`, `exception_state`, `exception_states`, `exceptions_status` and
`honest_tests_status` in `crates/core/src/exceptions.rs`. An exception with such a date refuses,
whether main has it or not and whatever else its mark names. One reads as ended only then, so the
last day itself still holds. Days compare as the calendar does, and a commit's day is that of its
second in UTC. None of these functions is given today's date, so no answer can rest on it. That dod
reads the commit's own time, and no clock, is shown by the samples in
`crates/dod/tests/e2e_exceptions.rs`, whose main commits lie years before and after today.
-/
open Judge

/-- An earlier day in the calendar: by the year, then the month, then the day. -/
def Earlier (a b : Nat × Nat × Nat) : Prop :=
  a.1 < b.1 ∨ a.1 = b.1 ∧ (a.2.1 < b.2.1 ∨ a.2.1 = b.2.1 ∧ a.2.2 < b.2.2)

theorem R7 :
    (∀ (change main : List Exception) (mainDay ends : Nat) (one : Exception), one ∈ change →
      one.terms.ends = some ends → ends < mainDay →
        exceptionsStatus (some (exceptionStates mainDay change main)) = Status.fail ∧
          ∀ code : List Bool, true ∈ code → ∀ markers : Nat,
            honestTestsStatus code (some markers) (some (exceptionStates mainDay change main)) =
              Status.fail) ∧
    (∀ (one : Exception) (isOld : Bool) (mainDay : Nat),
      exceptionState one isOld mainDay = ExceptionState.ended ↔
        ∃ ends, one.terms.ends = some ends ∧ ends < mainDay) ∧
    (∀ (a b : Nat × Nat × Nat) (first second : Nat), dayNumber a.1 a.2.1 a.2.2 = some first →
      dayNumber b.1 b.2.1 b.2.2 = some second → (first < second ↔ Earlier a b)) ∧
    (dayNumber 1970 1 1 = some (commitDay 0) ∧ ∀ day second : Nat, second < 86400 →
      commitDay (86400 * day + second) = commitDay 0 + day) := by
  have ended : ∀ (one : Exception) (isOld : Bool) (mainDay : Nat),
      exceptionState one isOld mainDay = ExceptionState.ended ↔
        ∃ ends, one.terms.ends = some ends ∧ ends < mainDay := by
    intro one isOld mainDay
    unfold exceptionState newState
    cases has : one.terms.ends with
    | none => cases one.isBare <;> cases isOld <;> simp
    | some ends =>
      by_cases past : ends < mainDay
      · simp [past]
      · cases one.isBare <;> cases one.terms.issue <;> cases isOld <;>
          by_cases near : ends ≤ mainDay + mostDays <;> simp [past, near]
  have next_year : ∀ year : Nat, 0 < year →
      yearsBefore year + (if isLeap year then 366 else 365) = yearsBefore (year + 1) := by
    intro year some
    obtain ⟨past, rfl⟩ : ∃ past, year = past + 1 := ⟨year - 1, by omega⟩
    have four : (past + 1) / 4 = past / 4 + if (past + 1) % 4 = 0 then 1 else 0 := by
      split <;> omega
    have hundred : (past + 1) / 100 = past / 100 + if (past + 1) % 100 = 0 then 1 else 0 := by
      split <;> omega
    have fourth : (past + 1) / 400 = past / 400 + if (past + 1) % 400 = 0 then 1 else 0 := by
      split <;> omega
    have less : past / 100 ≤ 365 * past := by omega
    unfold yearsBefore isLeap
    simp only [Bool.and_eq_true, Bool.or_eq_true, beq_iff_eq, bne_iff_ne, Nat.add_sub_cancel]
    rw [four, hundred, fourth]
    generalize past / 4 = a, past / 100 = b, past / 400 = c at *
    by_cases by4 : (past + 1) % 4 = 0 <;> by_cases by100 : (past + 1) % 100 = 0 <;>
      by_cases by400 : (past + 1) % 400 = 0 <;> simp [by4, by100, by400] <;> omega
  have year_grows : ∀ first second : Nat, 0 < first → first < second →
      yearsBefore first + (if isLeap first then 366 else 365) ≤ yearsBefore second := by
    intro first second some less
    induction second with
    | zero => omega
    | succ last ih =>
      have step := next_year last (by omega)
      by_cases same : first = last
      · subst same; omega
      · have := ih (by omega); split at step <;> omega
  have in_year : ∀ year month day : Nat, day ≤ monthDays year month → 0 < day →
      daysBefore year month + day ≤ (if isLeap year then 366 else 365) := by
    intro year month day held some
    match month with
    | 0 => simp [monthDays] at held; omega
    | 1 | 2 | 3 | 4 | 5 | 6 | 7 | 8 | 9 | 10 | 11 | 12 =>
      simp only [daysBefore, monthDays] at held ⊢
      split <;> simp_all <;> omega
    | _ + 13 => simp [monthDays] at held; omega
  have month_grows : ∀ year first second : Nat, 0 < first → first < second →
      daysBefore year first + monthDays year first ≤ daysBefore year second := by
    intro year first second some less
    induction second with
    | zero => omega
    | succ last ih =>
      have step : daysBefore year (last + 1) = daysBefore year last + monthDays year last := by
        cases last with
        | zero => omega
        | succ before => rfl
      by_cases same : first = last
      · subst same; omega
      · have := ih (by omega); omega
  have earlier : ∀ (a b : Nat × Nat × Nat) (first second : Nat),
      dayNumber a.1 a.2.1 a.2.2 = some first → dayNumber b.1 b.2.1 b.2.2 = some second →
        Earlier a b → first < second := by
    intro ⟨year, month, day⟩ ⟨year', month', day'⟩ first second is is' before
    simp only [dayNumber] at is is'
    split at is
    · contradiction
    split at is'
    · contradiction
    rename_i held held'
    simp only [Option.some.injEq] at is is'
    have own := in_year year month day (by omega) (by omega)
    have months : 0 < month := by
      rcases Nat.eq_zero_or_pos month with none | some
      · subst none; simp [monthDays] at held
      · exact some
    rcases before with less | ⟨same, less | ⟨same', less⟩⟩
    · have := year_grows year year' (by omega) less
      omega
    · simp only at same less
      subst same
      have := month_grows year month month' months less
      omega
    · simp only at same same' less
      subst same same'
      omega
  refine ⟨fun change main mainDay ends one member is past => ?_, ended, ?_, ?_⟩
  · obtain ⟨isOld, found⟩ := some_state mainDay change main one member
    rw [(ended one isOld mainDay).mpr ⟨ends, is, past⟩] at found
    exact refuses _ _ found rfl
  · intro a b first second is is'
    refine ⟨fun less => ?_, earlier a b first second is is'⟩
    rcases Nat.lt_trichotomy a.1 b.1 with y | y | y
    · exact .inl y
    · rcases Nat.lt_trichotomy a.2.1 b.2.1 with m | m | m
      · exact .inr ⟨y, .inl m⟩
      · rcases Nat.lt_trichotomy a.2.2 b.2.2 with d | d | d
        · exact .inr ⟨y, .inr ⟨m, d⟩⟩
        · rw [y, m, d, is'] at is
          simp only [Option.some.injEq] at is
          omega
        · have := earlier b a second first is' is (.inr ⟨y.symm, .inr ⟨m.symm, d⟩⟩)
          omega
      · have := earlier b a second first is' is (.inr ⟨y.symm, .inl m⟩)
        omega
    · have := earlier b a second first is' is (.inl y)
      omega
  · refine ⟨by decide, fun day second within => ?_⟩
    unfold commitDay
    omega
