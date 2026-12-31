import Rules.Join
-- No proof uses it. The cases do, and `scripts/proofs.sh` builds only what a proof imports.
import Rules.JoinCase

/-
R6: the report says done exactly when every rule that applies was met by a check that ran, and
never by a stated line alone.
Covers `done`, `score`, `rule_status`, `tool_status`, `release_status`, `parts_status`, `raised`,
`is_lower` and `is_development` in `crates/core/src/lib.rs`: the verdict is done exactly when every result is a pass or a
rule set aside, so never with a stated one; the score is full exactly then; where a rule has several
checks, a stated one changes nothing and is never enough; a tool's check reads as pass only after
a clean run; the release rule only when main and the versions of the change are known and each
version that the change raises has every part; and of two different versions, at least one way from
the one to the other is a raise, so no order of versions hides both. A development release of Python
is no release, so raising to one is none, and only then may neither way be.
Covers `joined_status` in `crates/core/src/join.rs` too: over several systems a rule is met only
when each run met it by itself, or left it whole to the join and the join met it, so one that a
system only states is not met by what another system ran.
-/
open Judge

theorem R6 :
    (∀ results : List Status,
      done results = true ↔ ∀ status ∈ results, status = Status.pass ∨ status = Status.doesNotApply) ∧
    (∀ results : List Status, done results = true → Status.stated ∉ results) ∧
    (∀ results : List Status, done results = true ↔ (score results).1 = (score results).2) ∧
    (∀ (language : Language) (tracked : List File) (pin : Pin) (run : Option ToolRun),
      toolStatus language tracked pin run = Status.pass → run = some ToolRun.clean) ∧
    (∀ rules : List (List Status), done (rules.map ruleStatus) = true ↔
      ∀ checks ∈ rules, (∃ status ∈ checks, status ≠ Status.stated) ∧
        ∀ status ∈ checks, status = Status.stated ∨ status = Status.pass ∨
          status = Status.doesNotApply) ∧
    (∀ (tracked : List String) (mains : Option (List String)) (change : Option (List Release))
        (main : List Given),
      releaseStatus tracked mains change main = Status.pass →
        mains ≠ none ∧ ∃ releases, change = some releases ∧
          ∀ release ∈ raised releases main,
            release.parts ≠ [] ∧ ∀ part ∈ release.parts, part = Part.there) ∧
    (∀ (place version : String) (main : List Given), isDevelopment version = true →
      isRaised ⟨place, version⟩ main = false) ∧
    (∀ (place one other : String), one ≠ other →
      isDevelopment one = false → isDevelopment other = false →
      isRaised ⟨place, one⟩ [⟨place, other⟩] = true ∨
        isRaised ⟨place, other⟩ [⟨place, one⟩] = true) ∧
    (∀ rules : List (List (List (Option Status)) × List Status),
      done (rules.map fun rule => joinedStatus rule.1 rule.2) = true ↔
        ∀ rule ∈ rules, (rule.1 ≠ [] ∨ rule.2 ≠ []) ∧
          (∀ run ∈ rule.1, run ≠ [] ∧ (judgedOf run ≠ [] → Met (judgedOf run))) ∧
            ((∃ run ∈ rule.1, none ∈ run) ∨ rule.2 ≠ [] → Met rule.2)) := by
  have exact : ∀ results : List Status,
      done results = true ↔ ∀ status ∈ results, status = Status.pass ∨ status = Status.doesNotApply := by
    intro results
    unfold done
    rw [List.all_eq_true]
    constructor
    · intro all status member
      have ok := all status member
      cases status <;> simp_all [passing]
    · intro all status member
      cases all status member <;> simp [*, passing]
  have le : ∀ results : List Status, (score results).1 ≤ (score results).2 := by
    intro results
    induction results with
    | nil => simp [score]
    | cons head tail ih =>
      simp only [score, List.countP_cons] at ih ⊢
      cases head <;> simp <;> omega
  have full : ∀ results : List Status, done results = true ↔ (score results).1 = (score results).2 := by
    intro results
    induction results with
    | nil => simp [done, score]
    | cons head tail ih =>
      have bound := le tail
      unfold done at ih ⊢
      simp only [score, List.countP_cons, List.all_cons] at ih bound ⊢
      cases head <;> simp [passing, ih] <;> omega
  have one_rule : ∀ checks : List Status,
      (ruleStatus checks = Status.pass ∨ ruleStatus checks = Status.doesNotApply) ↔
        (∃ status ∈ checks, status ≠ Status.stated) ∧
          ∀ status ∈ checks, status = Status.stated ∨ status = Status.pass ∨
            status = Status.doesNotApply := by
    intro checks
    have met := rule_met checks
    unfold Met at met
    rw [← met]
    cases ruleStatus checks <;> simp [passing]
  have parts : ∀ parts : List Part, partsStatus parts = Status.pass →
      parts ≠ [] ∧ ∀ part ∈ parts, part = Part.there := by
    intro parts passed
    by_cases missing : Part.missing ∈ parts
    · simp [partsStatus, missing] at passed
    by_cases unread : Part.unread ∈ parts ∨ parts = []
    · simp [partsStatus, missing, unread] at passed
    · refine ⟨fun none => unread (.inr none), fun part held => ?_⟩
      cases part <;> simp_all
  have never_both : ∀ low high : List Nat, less low high = true → less high low = false := by
    intro low
    induction low with
    | nil =>
      intro high _
      cases high <;> simp [less]
    | cons first rest ih =>
      intro high lower
      cases high with
      | nil => simp [less] at lower
      | cons other others =>
        simp only [less, Bool.or_eq_true, decide_eq_true_eq, Bool.and_eq_true, beq_iff_eq] at lower
        rcases lower with below | ⟨same, below⟩
        · simp [less]; omega
        · subst same
          simp [less, ih _ below]
  have asymmetric : ∀ one other : String, isLower one other = true → isLower other one = false := by
    intro one other
    unfold isLower
    split
    · rename_i low early high highEarly _ _
      simp only [*]
      intro lower
      cases below : less low high
      · cases above : less high low <;> simp_all
      · simp [never_both _ _ below]
    · intro lower
      contradiction
  refine ⟨exact, ?_, full, ?_, ?_, ?_, ?_, ?_, ?_⟩
  · intro results finished member
    have met := (exact results).mp finished _ member
    simp at met
  · intro language tracked pin run passed
    unfold toolStatus ranStatus at passed
    split at passed
    · split at passed
      · split at passed <;> first | rfl | contradiction
      · contradiction
    · contradiction
  · intro rules
    simp only [exact, List.mem_map, forall_exists_index, and_imp, forall_apply_eq_imp_iff₂, one_rule]
  · intro tracked mains change main passed
    unfold releaseStatus at passed
    split at passed
    · contradiction
    · refine ⟨by simp, ?_⟩
      split at passed
      · split at passed
        · contradiction
        · rename_i releases
          refine ⟨releases, rfl, fun release member => parts _ ?_⟩
          have held : partsStatus release.parts ∈
              (raised releases main).map (fun release => partsStatus release.parts) :=
            List.mem_map_of_mem member
          have met : ruleStatus ((raised releases main).map
              (fun release => partsStatus release.parts)) = Status.pass := by
            dsimp only at passed
            split at passed
            · rename_i none
              rw [List.isEmpty_iff.mp none] at held
              contradiction
            · exact passed
          have ok := ((one_rule _).mp (.inl met)).2 _ held
          have never : partsStatus release.parts ≠ Status.stated ∧
              partsStatus release.parts ≠ Status.doesNotApply := by
            unfold partsStatus
            split
            · simp
            · split <;> simp
          simpa [never] using ok
      · contradiction
  · intro place version main development
    simp [isRaised, development]
  · intro place one other differ released otherReleased
    cases lower : isLower one other
    · exact .inl (by simp [isRaised, released, lower, Ne.symm differ])
    · exact .inr (by simp [isRaised, otherReleased, asymmetric _ _ lower, differ])
  · intro rules
    simp only [done, List.all_eq_true, List.mem_map, forall_exists_index, and_imp,
      forall_apply_eq_imp_iff₂, joined_met]
