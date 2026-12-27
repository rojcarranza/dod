import Rules.Coverage

/-
A copy of the judging functions in `crates/core/src/join.rs`, on which R1, R2, R3, R4 and R6 are
proved for a project that names several systems.
Change both together. The cases in `proofs/cases/` run through both and must agree.
-/
namespace Judge

/-- The systems that the gate has to pass on: main's and the change's together, each once. -/
def namedSystems (mains change : List String) : List String := (mains ++ change).eraseDups

/-- The exit code of the gate on one system, which leaves `left` checks to the join. -/
def systemCode (results : List Status) (left named : Nat) : Nat :=
  if 0 < left ∧ named < 2 then 1 else exitCode results

/-- What the result of one system's run says that it judged. -/
structure SystemRun where
  system : String
  commit : Option String
  main : Option String
  /-- Whether this same dod judged every stage of the commit, with no change beside it. -/
  isWhole : Bool

def SystemRun.counts (run : SystemRun) (commit main : Option String) : Bool :=
  run.isWhole && (run.commit.isSome && decide (run.commit = commit)) &&
    (run.main.isSome && decide (run.main = main))

/-- Whether every named system ran the gate on this commit. -/
def systemsStatus (named : List String) (commit main : Option String) (runs : List SystemRun) :
    Status :=
  if !runs.isEmpty && runs.all (·.counts commit main) &&
      named.all (fun system => runs.any (·.system = system)) then .pass
  else .notRun

/-- The checks of a rule that one system's run judged itself. -/
def judgedOf (run : List (Option Status)) : List Status := run.filterMap id

/-- What each run says of a rule by itself, and what the join says of the checks that they left. -/
def eachStatus (runs : List (List (Option Status))) (own : List Status) : List Status :=
  (runs.filter fun run => run.isEmpty || !(judgedOf run).isEmpty).map (ruleStatus ∘ judgedOf) ++
    if runs.any (·.contains none) || !own.isEmpty then [ruleStatus own] else []

/-- The result of one rule over every system. `none` is a check that its run left to the join, and
`own` holds those that the join judged. -/
def joinedStatus (runs : List (List (Option Status))) (own : List Status) : Status :=
  let each := eachStatus runs own
  if .fail ∈ each then .fail
  else if .notRun ∈ each then .notRun
  else if .stated ∈ each then .stated
  else ruleStatus each

/-- The numbers of some lines, each once and in order. -/
def numbers (lines : List Nat) : List Nat := lines.eraseDups.mergeSort

def joinedLine (lines : List Changed) (line : Nat) : Changed :=
  let same := lines.filter (·.line = line)
  { line, statement := same.findSome? (·.statement), inMacroTest := same.any (·.inMacroTest) }

def joinedHits (hits : Hits) : Hits :=
  (numbers (hits.map (·.1))).map fun line =>
    (line, ((hits.filter (·.1 = line)).map (·.2)).foldl max 0)

/-- The changed lines of one file as every system's run together left them. -/
def joinedLines (runs : List Covered) : Covered :=
  let lines := runs.flatMap (·.changed)
  { changed := (numbers (lines.map (·.line))).map (joinedLine lines)
    hits := joinedHits (runs.flatMap (·.hits)) }

/-- A number is among them exactly when a line has it. -/
theorem in_numbers (lines : List Nat) (line : Nat) : line ∈ numbers lines ↔ line ∈ lines := by
  simp [numbers, List.mem_mergeSort]

theorem erased_once (lines : List Nat) : lines.eraseDups.Nodup := by
  match lines with
  | [] => simp
  | first :: rest =>
    rw [List.eraseDups_cons, List.nodup_cons]
    refine ⟨fun member => ?_, erased_once _⟩
    have := (List.mem_filter.mp (List.mem_eraseDups.mp member)).2
    simp at this
termination_by lines.length
decreasing_by
  have := List.length_filter_le (fun line => !line == first) rest
  simp only [List.length_cons]
  omega

/-- No number is twice among them. -/
theorem numbers_once (lines : List Nat) : (numbers lines).Nodup :=
  (List.mergeSort_perm _ _).nodup_iff.mpr (erased_once lines)

theorem most_held (times : List Nat) (least : Nat) :
    times.foldl max least = least ∨ times.foldl max least ∈ times := by
  induction times generalizing least with
  | nil => exact .inl rfl
  | cons first rest ih =>
    rw [List.foldl_cons]
    rcases ih (max least first) with same | later
    · rw [same]
      rcases Nat.le_total least first with below | above
      · exact .inr (by simp [Nat.max_eq_right below])
      · exact .inl (Nat.max_eq_left above)
    · exact .inr (List.mem_cons_of_mem _ later)

/-- What the joined file says of a line that ran is what one system's run says of it. -/
theorem joined_hit (hits : Hits) (hit : Nat × Nat) (member : hit ∈ joinedHits hits)
    (ran : hit.2 ≠ 0) : hit ∈ hits := by
  obtain ⟨line, _, is⟩ := List.mem_map.mp member
  subst is
  rcases most_held ((hits.filter (·.1 = line)).map (·.2)) 0 with none_ran | held
  · exact absurd none_ran ran
  · obtain ⟨one, kept, times⟩ := List.mem_map.mp held
    obtain ⟨in_hits, same⟩ := List.mem_filter.mp kept
    have same : one.1 = line := by simpa using same
    have whole : one = (line, one.2) := by rw [← same]
    rw [← times, ← whole]
    exact in_hits

/-- A line that a run's coverage file holds is in the joined one. -/
theorem held_joined (hits : Hits) (hit : Nat × Nat) (member : hit ∈ hits) :
    ∃ times, (hit.1, times) ∈ joinedHits hits :=
  ⟨_, List.mem_map.mpr ⟨hit.1, (in_numbers _ _).mpr (List.mem_map_of_mem member), rfl⟩⟩

/-- What the joined file says of a line comes from a run that has it. -/
theorem joined_from (lines : List Changed) (joined : Changed)
    (member : joined ∈ (numbers (lines.map (·.line))).map (joinedLine lines)) :
    (∃ one ∈ lines, one.line = joined.line) ∧
      (∀ around, joined.statement = some around →
        ∃ one ∈ lines, one.line = joined.line ∧ one.statement = some around) ∧
      (joined.inMacroTest = true →
        ∃ one ∈ lines, one.line = joined.line ∧ one.inMacroTest = true) := by
  obtain ⟨line, listed, is⟩ := List.mem_map.mp member
  subst is
  refine ⟨?_, fun around known => ?_, fun inside => ?_⟩
  · obtain ⟨one, held, same⟩ := List.mem_map.mp ((in_numbers _ _).mp listed)
    exact ⟨one, held, same⟩
  · obtain ⟨one, kept, statement⟩ := List.exists_of_findSome?_eq_some known
    obtain ⟨held, same⟩ := List.mem_filter.mp kept
    exact ⟨one, held, of_decide_eq_true same, statement⟩
  · obtain ⟨one, kept, is⟩ := List.any_eq_true.mp inside
    obtain ⟨held, same⟩ := List.mem_filter.mp kept
    exact ⟨one, held, of_decide_eq_true same, is⟩

/-- A line that any system's run changed is in the joined file. -/
theorem joined_line (lines : List Changed) (changed : Changed) (member : changed ∈ lines) :
    ∃ joined ∈ (numbers (lines.map (·.line))).map (joinedLine lines),
      joined.line = changed.line ∧ (changed.statement.isSome → joined.statement.isSome) := by
  refine ⟨joinedLine lines changed.line, List.mem_map_of_mem ((in_numbers _ _).mpr
    (List.mem_map_of_mem member)), rfl, fun has => ?_⟩
  simp only [joinedLine, List.findSome?_isSome_iff]
  exact ⟨changed, List.mem_filter.mpr ⟨member, by simp⟩, has⟩

/-- A rule was met by these checks: one says more than that it is stated, and none refuses. -/
def Met (checks : List Status) : Prop :=
  (∃ status ∈ checks, status ≠ .stated) ∧
    ∀ status ∈ checks, status = .stated ∨ status = .pass ∨ status = .doesNotApply

theorem rule_met (checks : List Status) :
    passing (ruleStatus checks) = true ↔ Met checks := by
  unfold Met
  by_cases failed : Status.fail ∈ checks
  · refine ⟨fun met => by simp [ruleStatus, failed, passing] at met, fun ⟨_, all⟩ => ?_⟩
    simpa using all _ failed
  by_cases missed : Status.notRun ∈ checks
  · refine ⟨fun met => by simp [ruleStatus, failed, missed, passing] at met, fun ⟨_, all⟩ => ?_⟩
    simpa using all _ missed
  have rest : ∀ status ∈ checks, status = Status.stated ∨ status = Status.pass ∨
      status = Status.doesNotApply := by
    intro status held
    cases status <;> simp_all
  by_cases passed : Status.pass ∈ checks
  · exact ⟨fun _ => ⟨⟨_, passed, by simp⟩, rest⟩, fun _ => by
      simp [ruleStatus, failed, missed, passed, passing]⟩
  by_cases aside : Status.doesNotApply ∈ checks
  · exact ⟨fun _ => ⟨⟨_, aside, by simp⟩, rest⟩, fun _ => by
      simp [ruleStatus, failed, missed, passed, aside, passing]⟩
  · refine ⟨fun met => ?_, fun ⟨⟨status, held, other⟩, _⟩ => ?_⟩
    · by_cases stated : Status.stated ∈ checks <;>
        simp [ruleStatus, failed, missed, passed, aside, stated, passing] at met
    · cases status <;> contradiction

/-- The join takes a rule as met only when there is a result and each one is met by itself. -/
theorem each_met (runs : List (List (Option Status))) (own : List Status) :
    passing (joinedStatus runs own) = true ↔
      eachStatus runs own ≠ [] ∧ ∀ status ∈ eachStatus runs own, passing status = true := by
  unfold joinedStatus
  generalize eachStatus runs own = each
  by_cases failed : Status.fail ∈ each
  · simp only [failed, ite_true]
    exact ⟨fun met => by simp [passing] at met, fun ⟨_, all⟩ => by simpa [passing] using all _ failed⟩
  by_cases missed : Status.notRun ∈ each
  · simp only [failed, missed, ite_true, ite_false]
    exact ⟨fun met => by simp [passing] at met, fun ⟨_, all⟩ => by simpa [passing] using all _ missed⟩
  by_cases stated : Status.stated ∈ each
  · simp only [failed, missed, stated, ite_true, ite_false]
    exact ⟨fun met => by simp [passing] at met, fun ⟨_, all⟩ => by simpa [passing] using all _ stated⟩
  · simp only [failed, missed, stated, ite_false, rule_met, Met]
    constructor
    · rintro ⟨⟨status, held, _⟩, all⟩
      refine ⟨List.ne_nil_of_mem held, fun one member => ?_⟩
      rcases all one member with is | is | is
      · subst is; exact absurd member stated
      · subst is; rfl
      · subst is; rfl
    · rintro ⟨some, all⟩
      obtain ⟨first, held⟩ := List.exists_mem_of_ne_nil _ some
      refine ⟨⟨first, held, ?_⟩, fun one member => ?_⟩
      · intro is; subst is; exact stated held
      · have ok := all one member
        cases one <;> simp_all [passing]

/-- A rule is met over every system exactly when some result is there, every run has a check of it
and is met by those that it judged, and what the runs left was judged and met by the join. -/
theorem joined_met (runs : List (List (Option Status))) (own : List Status) :
    passing (joinedStatus runs own) = true ↔
      (runs ≠ [] ∨ own ≠ []) ∧
        (∀ run ∈ runs, run ≠ [] ∧ (judgedOf run ≠ [] → Met (judgedOf run))) ∧
          ((∃ run ∈ runs, none ∈ run) ∨ own ≠ [] → Met own) := by
  have waits : (runs.any (·.contains none) || !own.isEmpty) = true ↔
      (∃ run ∈ runs, none ∈ run) ∨ own ≠ [] := by
    simp [List.any_eq_true]
  have no_check : ¬Met [] := fun ⟨⟨_, held, _⟩, _⟩ => by simp at held
  have all_left : ∀ run : List (Option Status), run ≠ [] → judgedOf run = [] → none ∈ run := by
    intro run filled nothing
    obtain ⟨first, held⟩ := List.exists_mem_of_ne_nil _ filled
    cases first with
    | none => exact held
    | some status =>
      have : status ∈ judgedOf run := List.mem_filterMap.mpr ⟨_, held, rfl⟩
      simp [nothing] at this
  have in_each : ∀ status, status ∈ eachStatus runs own ↔
      (∃ run ∈ runs, (run = [] ∨ judgedOf run ≠ []) ∧ ruleStatus (judgedOf run) = status) ∨
        (((∃ run ∈ runs, none ∈ run) ∨ own ≠ []) ∧ ruleStatus own = status) := by
    intro status
    unfold eachStatus
    rw [List.mem_append]
    refine or_congr ?_ ?_
    · simp [List.mem_map, List.mem_filter, and_assoc]
    · by_cases left : (runs.any (·.contains none) || !own.isEmpty) = true
      · simp only [left, ite_true, List.mem_singleton, waits.mp left, true_and]
        exact eq_comm
      · rw [ite_eq_right left]
        simp only [List.not_mem_nil, false_iff, not_and]
        exact fun is => absurd (waits.mpr is) left
  rw [each_met]
  constructor
  · rintro ⟨some, all⟩
    refine ⟨?_, fun run member => ⟨fun empty => ?_, fun judged => ?_⟩, fun left => ?_⟩
    · obtain ⟨status, held⟩ := List.exists_mem_of_ne_nil _ some
      rcases (in_each status).mp held with ⟨run, member, _⟩ | ⟨⟨run, member, _⟩ | filled, _⟩
      · exact .inl (List.ne_nil_of_mem member)
      · exact .inl (List.ne_nil_of_mem member)
      · exact .inr filled
    · have met := all _ ((in_each _).mpr (.inl ⟨run, member, .inl empty, rfl⟩))
      subst empty
      exact no_check ((rule_met []).mp met)
    · exact (rule_met _).mp (all _ ((in_each _).mpr (.inl ⟨run, member, .inr judged, rfl⟩)))
    · exact (rule_met _).mp (all _ ((in_each _).mpr (.inr ⟨left, rfl⟩)))
  · rintro ⟨some, each, left⟩
    constructor
    · rcases some with some | filled
      · obtain ⟨run, member⟩ := List.exists_mem_of_ne_nil _ some
        by_cases judged : judgedOf run = []
        · have waiting := all_left run (each run member).1 judged
          exact List.ne_nil_of_mem ((in_each _).mpr (.inr ⟨.inl ⟨run, member, waiting⟩, rfl⟩))
        · exact List.ne_nil_of_mem ((in_each _).mpr (.inl ⟨run, member, .inr judged, rfl⟩))
      · exact List.ne_nil_of_mem ((in_each _).mpr (.inr ⟨.inr filled, rfl⟩))
    · intro status held
      rcases (in_each status).mp held with ⟨run, member, which, is⟩ | ⟨waiting, is⟩
      · subst is
        obtain ⟨filled, met⟩ := each run member
        exact (rule_met _).mpr (met (which.resolve_left filled))
      · subst is
        exact (rule_met _).mpr (left waiting)

end Judge
