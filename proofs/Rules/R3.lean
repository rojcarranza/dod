import Rules.Coverage
import Rules.Join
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
given: that dod reads those rightly is shown by the samples in `crates/dod/tests/e2e_coverage.rs`
and `crates/dod/tests/e2e_shell_coverage.rs`.
Covers `count_once` there too, for a command of Shell over several lines, of which one release of
Bash names the first and another the last: the same lines count whichever it names, one of the
command's own lines does however many it has, and none counts but in a command that ran.
Covers `counted` there too: a run of the last stage, which holds the end-to-end, fuzz, smoke and
contract tests, counts for no line of the product, and a line of a test that neither it nor a stage
before it reached is untested. Which files hold tests alone is given:
`crates/dod/src/test_files.rs` tells them apart, and the samples show it.
Covers `joined_lines` in `crates/core/src/join.rs` too, for the runs of several systems on one
commit: each line that any of them has is judged, one that no run of any system reached is untested,
and one counts as run only by a hit that a system's own run gave it.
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

theorem most_none (times : List Nat) (least : Nat) (none : ∀ one ∈ times, one = 0) :
    times.foldl max least = least := by
  induction times generalizing least with
  | nil => rfl
  | cons first rest ih =>
    have zero := none first (List.mem_cons_self ..)
    subst zero
    simpa using ih least (fun one member => none one (List.mem_cons_of_mem _ member))

/-- The line is the command's, and no first line that another command ends on. -/
def Says (command : Command) (line : Nat) : Prop :=
  command.first ≤ line ∧ line ≤ command.last ∧
    ¬(command.sharesFirst = true ∧ line = command.first)

theorem told_says (command : Command) (line : Nat) (told : command.isTold line = true) :
    Says command line := by
  unfold Command.isTold Command.isWithin at told
  simp only [Bool.and_eq_true, decide_eq_true_eq, Bool.not_eq_true', Bool.and_eq_false_iff,
    decide_eq_false_iff_not] at told
  obtain ⟨⟨first, last⟩, alone⟩ := told
  refine ⟨first, last, ?_⟩
  intro ⟨shares, same⟩
  rcases alone with alone | alone
  · simp [shares] at alone
  · exact alone same

/-- A command counts as run only by a hit that says so. -/
theorem told_of_times (command : Command) (hits : Hits) (ran : command.times hits ≠ 0) :
    ∃ hit ∈ hits, Says command hit.1 ∧ 0 < hit.2 := by
  apply Classical.byContradiction
  intro nothing
  apply ran
  apply most_none
  intro one member
  obtain ⟨hit, held, is⟩ := List.mem_map.mp member
  obtain ⟨in_hits, told⟩ := List.mem_filter.mp held
  subst is
  exact Nat.eq_zero_of_not_pos (fun positive =>
    nothing ⟨hit, in_hits, told_says _ _ told, positive⟩)

theorem of_filter (hits : Hits) (keep : Nat → Bool) (line times : Nat)
    (found : Hits.of (hits.filter (fun hit => keep hit.1)) line = some times) :
    hits.of line = some times ∧ keep line = true := by
  refine ⟨?_, (List.mem_filter.mp (hit_held _ _ _ found)).2⟩
  have kept_line : keep line = true := (List.mem_filter.mp (hit_held _ _ _ found)).2
  unfold Hits.of at *
  induction hits with
  | nil => simp at found
  | cons hit rest ih =>
    obtain ⟨at_line, at_times⟩ := hit
    rw [List.lookup_cons]
    cases same : line == at_line
    · by_cases kept : keep at_line <;>
        simp only [List.filter_cons, kept, ite_eq_left, List.lookup_cons, same] at found
      · exact ih found
      · exact ih (by simpa using found)
    · simp only [beq_iff_eq] at same
      subst same
      simpa [List.filter_cons, kept_line, List.lookup_cons] using found

/-- What stands at a line once a command counts once. -/
theorem once_holds (command : Command) (changed : List Changed) (hits : Hits) (line times : Nat)
    (found : (countOnce command changed hits).of line = some times) :
    (hits.of line = some times ∧ (command.times hits = 0 ∨ command.isWithin line = false)) ∨
    (command.times hits ≠ 0 ∧ (line = command.place changed ∨
      command.sharesLast = true ∧ line = command.last)) := by
  unfold countOnce at found
  split at found
  · rename_i none_ran
    exact .inl ⟨found, .inl none_ran⟩
  · rename_i ran
    have member := hit_held _ _ _ found
    unfold Hits.of at found
    rw [List.lookup_cons] at found
    cases place : line == command.place changed
    · cases shared : command.sharesLast
      · simp only [place, shared, Bool.false_eq_true, ite_false, List.nil_append] at found
        have kept := of_filter hits (fun line => !command.isWithin line) line times found
        exact .inl ⟨kept.1, .inr (by simpa using kept.2)⟩
      · simp only [place, shared, ite_true, List.cons_append, List.nil_append] at found
        rw [List.lookup_cons] at found
        cases last : line == command.last
        · simp only [last] at found
          have kept := of_filter hits (fun line => !command.isWithin line) line times found
          exact .inl ⟨kept.1, .inr (by simpa using kept.2)⟩
        · exact .inr ⟨ran, .inr ⟨rfl, by simpa using last⟩⟩
    · exact .inr ⟨ran, .inl (by simpa using place)⟩

theorem ran_held (changed : Changed) (hits : Hits) (ran : reach changed hits = Reach.ran) :
    ∃ times, hits.of changed.line = some times ∧ times ≠ 0 := by
  unfold reach at ran
  split at ran
  · contradiction
  · rename_i times positive found
    exact ⟨times, found, positive⟩
  · split at ran <;> contradiction
  · contradiction

theorem held_ran (changed : Changed) (hits : Hits) (times : Nat)
    (found : hits.of changed.line = some times) (positive : times ≠ 0) :
    reach changed hits = Reach.ran := by
  unfold reach
  split
  · rename_i zero
    rw [found] at zero
    simp only [Option.some.injEq] at zero
    exact absurd zero positive
  · rfl
  · rename_i lacking _; simp [found] at lacking
  · rename_i lacking _; simp [found] at lacking

/-- The lines that dod reads as the command's own stand between its first and its last. -/
def Stands (command : Command) (changed : List Changed) : Prop :=
  command.first ≤ command.last ∧ ∀ line ∈ changed,
    line.statement = some (command.first, command.last) →
      command.first ≤ line.line ∧ line.line ≤ command.last

theorem place_within (command : Command) (changed : List Changed)
    (stands : Stands command changed) :
    command.isWithin (command.place changed) = true := by
  have within : command.first ≤ command.place changed ∧
      command.place changed ≤ command.last := by
    unfold Command.place
    split
    · exact ⟨Nat.le_refl _, stands.1⟩
    · split
      · rename_i line found
        exact stands.2 line (List.mem_of_find?_eq_some found) (by simpa using List.find?_some found)
      · exact ⟨Nat.le_refl _, stands.1⟩
  simp [Command.isWithin, within.1, within.2]

/-- A line counts as run for a command alone when it stands in one that ran. -/
theorem once_only_what_ran (command : Command) (changed : List Changed) (hits : Hits)
    (line : Changed) (stands : Stands command changed)
    (ran : reach line (countOnce command changed hits) = Reach.ran) :
    reach line hits = Reach.ran ∨ (command.isWithin line.line = true ∧
      ∃ hit ∈ hits, Says command hit.1 ∧ 0 < hit.2) := by
  obtain ⟨times, found, positive⟩ := ran_held _ _ ran
  rcases once_holds _ _ _ _ _ found with ⟨held, _⟩ | ⟨told, place | ⟨_, last⟩⟩
  · exact .inl (held_ran _ _ _ held positive)
  · refine .inr ⟨?_, told_of_times _ _ told⟩
    rw [place]
    exact place_within _ _ stands
  · refine .inr ⟨?_, told_of_times _ _ told⟩
    simp [Command.isWithin, last, stands.1]

/-- Whichever line of a command Bash names, the same lines count. -/
theorem once_whichever (command : Command) (changed : List Changed) (hits named : Hits)
    (ran : command.times hits ≠ 0) (same : command.times hits = command.times named)
    (others : hits.filter (fun hit => !command.isWithin hit.1) =
      named.filter (fun hit => !command.isWithin hit.1)) :
    countOnce command changed hits = countOnce command changed named := by
  have named_ran : command.times named ≠ 0 := by rw [← same]; exact ran
  unfold countOnce
  simp only [named_ran, same, others, ite_false]

/-- Of the lines that are a command's own, one counts, however many it stands on. -/
theorem once_one (command : Command) (changed : List Changed) (hits : Hits) (one other : Changed)
    (told : command.times hits ≠ 0)
    (own : ∀ line : Changed, line = one ∨ line = other → command.isWithin line.line = true ∧
      ¬(command.sharesLast = true ∧ line.line = command.last))
    (one_ran : reach one (countOnce command changed hits) = Reach.ran)
    (other_ran : reach other (countOnce command changed hits) = Reach.ran) :
    one.line = other.line := by
  have placed : ∀ line : Changed, line = one ∨ line = other →
      reach line (countOnce command changed hits) = Reach.ran →
        line.line = command.place changed := by
    intro line which ran
    obtain ⟨times, found, _⟩ := ran_held _ _ ran
    obtain ⟨within, alone⟩ := own line which
    rcases once_holds _ _ _ _ _ found with ⟨_, none_ran | outside⟩ | ⟨_, place | last⟩
    · exact absurd none_ran told
    · simp [within] at outside
    · exact place
    · exact absurd last alone
  rw [placed one (.inl rfl) one_ran, placed other (.inr rfl) other_ran]

/-- And that one does count, where the first line is the command's own. -/
theorem once_counts (command : Command) (changed : List Changed) (hits : Hits) (line : Changed)
    (told : command.times hits ≠ 0) (alone : command.sharesFirst = false)
    (member : line ∈ changed) (own : line.statement = some (command.first, command.last)) :
    ∃ counted ∈ changed, counted.statement = some (command.first, command.last) ∧
      reach counted (countOnce command changed hits) = Reach.ran := by
  have some_found : (changed.find? (fun line =>
      line.statement = some (command.first, command.last))).isSome := by
    rw [List.find?_isSome]
    exact ⟨line, member, by simpa using own⟩
  obtain ⟨counted, found⟩ := Option.isSome_iff_exists.mp some_found
  refine ⟨counted, List.mem_of_find?_eq_some found, by simpa using List.find?_some found, ?_⟩
  apply held_ran _ _ (command.times hits) _ told
  have place : command.place changed = counted.line := by
    unfold Command.place
    simp [alone, found]
  unfold countOnce Hits.of
  rw [ite_eq_right told, List.lookup_cons, place]
  simp

/-- What a line of the joined file reads as when no run of any system reached it. -/
theorem joined_no_run (runs : List Covered) (joined : Changed)
    (member : joined ∈ (joinedLines runs).changed)
    (none_ran : ∀ run ∈ runs, ∀ one ∈ run.changed, one.line = joined.line →
      ∀ any ∈ runs, NoRun one any.hits) :
    NoRun joined (joinedLines runs).hits := by
  obtain ⟨⟨one, held, same⟩, around, inside⟩ := joined_from _ _ member
  have quiet : ∀ one ∈ runs.flatMap (·.changed), one.line = joined.line →
      ∀ any ∈ runs, NoRun one any.hits := by
    intro one held same
    obtain ⟨run, in_runs, in_run⟩ := List.mem_flatMap.mp held
    exact none_ran run in_runs one in_run same
  have hit_of : ∀ hit ∈ (joinedLines runs).hits, hit.2 ≠ 0 → ∃ run ∈ runs, hit ∈ run.hits :=
    fun hit in_joined ran => List.mem_flatMap.mp (joined_hit _ hit in_joined ran)
  refine ⟨fun times in_joined => ?_, fun first last statement hit in_joined low high => ?_, ?_⟩
  · apply Classical.byContradiction
    intro ran
    obtain ⟨run, in_runs, hit⟩ := hit_of _ in_joined ran
    exact ran ((quiet one held same run in_runs).1 times (same ▸ hit))
  · apply Classical.byContradiction
    intro ran
    obtain ⟨run, in_runs, hit_in⟩ := hit_of _ in_joined ran
    obtain ⟨other, held, same, is⟩ := around _ statement
    exact ran ((quiet other held same run in_runs).2.1 first last is hit hit_in low high)
  · cases marked : joined.inMacroTest
    · rfl
    · obtain ⟨other, held, same, is⟩ := inside marked
      obtain ⟨run, in_runs, _⟩ := List.mem_flatMap.mp held
      have := (quiet other held same run in_runs).2.2
      rw [is] at this
      contradiction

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
        (share files).1 < (share files).2) ∧
    (∀ (command : Command) (changed : List Changed) (hits : Hits), command.times hits = 0 →
      countOnce command changed hits = hits) ∧
    (∀ (command : Command) (changed : List Changed) (hits : Hits) (line : Changed),
      Stands command changed → reach line (countOnce command changed hits) = Reach.ran →
        reach line hits = Reach.ran ∨ (command.isWithin line.line = true ∧
          ∃ hit ∈ hits, Says command hit.1 ∧ 0 < hit.2)) ∧
    (∀ (command : Command) (changed : List Changed) (hits named : Hits),
      command.times hits ≠ 0 → command.times hits = command.times named →
        hits.filter (fun hit => !command.isWithin hit.1) =
          named.filter (fun hit => !command.isWithin hit.1) →
        countOnce command changed hits = countOnce command changed named) ∧
    (∀ (command : Command) (changed : List Changed) (hits : Hits) (one other : Changed),
      command.times hits ≠ 0 →
        (∀ line : Changed, line = one ∨ line = other → command.isWithin line.line = true ∧
          ¬(command.sharesLast = true ∧ line.line = command.last)) →
        reach one (countOnce command changed hits) = Reach.ran →
          reach other (countOnce command changed hits) = Reach.ran → one.line = other.line) ∧
    (∀ (command : Command) (changed : List Changed) (hits : Hits) (line : Changed),
      command.times hits ≠ 0 → command.sharesFirst = false → line ∈ changed →
        line.statement = some (command.first, command.last) →
          ∃ counted ∈ changed, counted.statement = some (command.first, command.last) ∧
            reach counted (countOnce command changed hits) = Reach.ran) ∧
    (∀ (changed : Changed) (before after : Hits),
      reach changed (counted false before after) = Reach.ran →
        ∃ times, (changed.line, times) ∈ before ∧ 0 < times) ∧
    (∀ (changed : Changed) (isTest : Bool) (before after : Hits),
      IsCode changed (counted isTest before after) → NoRun changed before → NoRun changed after →
        reach changed (counted isTest before after) = Reach.untested) ∧
    (∀ (runs : List Covered) (run : Covered) (changed : Changed), run ∈ runs →
      changed ∈ run.changed →
        ∃ joined ∈ (joinedLines runs).changed, joined.line = changed.line ∧
          (IsCode changed run.hits → IsCode joined (joinedLines runs).hits) ∧
            (IsCode changed run.hits →
              (∀ other ∈ runs, ∀ one ∈ other.changed, one.line = changed.line →
                ∀ any ∈ runs, NoRun one any.hits) →
              reach joined (joinedLines runs).hits = Reach.untested)) ∧
    (∀ (runs : List Covered) (joined : Changed),
      reach joined (joinedLines runs).hits = Reach.ran →
        ∃ run ∈ runs, ∃ times, (joined.line, times) ∈ run.hits ∧ 0 < times) := by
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
  have only_hits : ∀ (changed : Changed) (hits : Hits), reach changed hits = Reach.ran →
      ∃ times, (changed.line, times) ∈ hits ∧ 0 < times := by
    intro changed hits ran
    unfold reach at ran
    split at ran
    · contradiction
    · rename_i times positive found
      exact ⟨times, hit_held _ _ _ found, Nat.pos_of_ne_zero positive⟩
    · split at ran <;> contradiction
    · contradiction
  refine ⟨untested, only_hits, ?_, ?_, fun command changed hits none_ran => ite_eq_left none_ran,
    once_only_what_ran, once_whichever, once_one, once_counts,
    fun changed before _ ran => only_hits changed before ran, ?_,
    fun runs run changed in_runs in_run => ?_, fun runs joined ran => ?_⟩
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
  · intro changed isTest before after code none_before none_after
    cases isTest
    · exact untested changed before code none_before
    · exact untested changed after code none_after
  · obtain ⟨joined, held, same, statement⟩ :=
      joined_line (runs.flatMap (·.changed)) changed (List.mem_flatMap.mpr ⟨run, in_runs, in_run⟩)
    have code : IsCode changed run.hits → IsCode joined (joinedLines runs).hits := by
      rintro (known | ⟨times, hit⟩)
      · exact .inl (statement known)
      · obtain ⟨most, hit⟩ := held_joined (runs.flatMap (·.hits)) (changed.line, times)
          (List.mem_flatMap.mpr ⟨run, in_runs, hit⟩)
        exact .inr ⟨most, same ▸ hit⟩
    exact ⟨joined, held, same, code, fun is none_ran =>
      untested _ _ (code is) (joined_no_run runs joined held (same ▸ none_ran))⟩
  · obtain ⟨times, hit, positive⟩ := only_hits _ _ ran
    obtain ⟨run, in_runs, in_run⟩ :=
      List.mem_flatMap.mp (joined_hit _ _ hit (Nat.pos_iff_ne_zero.mp positive))
    exact ⟨run, in_runs, times, in_run, positive⟩

/-- The rule says something: a line behind a `cfg` that is off is untested beside one that ran, and
the last line of a chain that ran is not. -/
example : reach ⟨7, some (7, 8), false⟩ [(3, 1), (4, 1)] = Reach.untested ∧
    reach ⟨5, some (3, 5), false⟩ [(3, 1), (4, 1)] = Reach.uncounted ∧
    reach ⟨4, some (3, 5), false⟩ [(3, 1), (4, 1)] = Reach.ran := by decide

/-- A command on the lines 5 to 7 counts on its first changed line, also where Bash names its last,
and on the line where the next one starts. -/
example :
    let command : Command := ⟨5, 7, false, true⟩
    let changed : List Changed := [⟨6, some (5, 7), false⟩, ⟨7, some (7, 7), false⟩]
    countOnce command changed [(5, 1)] = [(6, 1), (7, 1)] ∧
      countOnce command changed [(7, 1)] = [(6, 1), (7, 1)] ∧
      countOnce command changed [(4, 1)] = [(4, 1)] := by decide

/-- A line that the last stage alone ran counts in a test, and not in the product. -/
example : reach ⟨2, some (2, 2), false⟩ (counted true [] [(2, 1)]) = Reach.ran ∧
    reach ⟨2, some (2, 2), false⟩ (counted false [] [(2, 1)]) = Reach.untested := by decide
