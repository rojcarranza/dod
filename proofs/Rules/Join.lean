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

/-- A line that any system's run changed is in the joined file. -/
theorem joined_line (lines : List Changed) (changed : Changed) (member : changed ∈ lines) :
    ∃ joined ∈ (numbers (lines.map (·.line))).map (joinedLine lines),
      joined.line = changed.line ∧ (changed.statement.isSome → joined.statement.isSome) := by
  refine ⟨joinedLine lines changed.line, List.mem_map_of_mem ((in_numbers _ _).mpr
    (List.mem_map_of_mem member)), rfl, fun has => ?_⟩
  simp only [joinedLine, List.findSome?_isSome_iff]
  exact ⟨changed, List.mem_filter.mpr ⟨member, by simp⟩, has⟩

end Judge
