import Rules.R1
import Rules.Exceptions
import Rules.Join
-- No proof uses these. The cases do, and `scripts/proofs.sh` builds only what a proof imports.
import Rules.ExceptionCase
import Rules.JoinCase

/-
R2: a change is never judged more loosely than main's settings or its own would judge it. One
exception: where a file is exactly what the pinned formatter makes of main's under the change's
settings, those settings alone judge its layout.
Covers `stricter`, `is_relaid`, `format_run`, `lint_run`, `lint_status`, `secret_run`, `secret_status`, `tool_status`,
`left_out` and `layer_status` in `crates/core/src/lib.rs`, `applies` in `crates/core/src/kinds.rs`,
`waits` and `source` in `crates/core/src/after_merge.rs`, and `exception_states` and
`exceptions_status` in `crates/core/src/exceptions.rs`. Secrets, and for each language each
check of Format and Lint, run under the change's settings and under main's, and the gate lets the
pair through exactly when it would let each through alone. For Format main's side is asked of each
file by itself, and only one whose bytes are those that the formatter made is not asked: that dod
runs it on main's copy is shown by `int_another_layout.rs` beside the samples below. A test layer reads as pass only when it
would with main's command left out of account, and when each test that main's command finds on the
change is one the change's commands run, a property or fuzz test in its own layer, and one that main
runs in the gate in a layer of the gate. A package that main lets a registry take still needs its
smoke test, and its contract test where it has a library, when the change's manifest keeps it from
the registry. main's newest run after a merge counts only where main names the same workflow for
that layer. The proof takes the runs and the tests found as given: that dod runs the tool under
main's settings, and asks for the tests of main's command, is shown by the samples in
`crates/dod/tests/e2e_lint.rs` for Rust, `e2e_shell.rs` for Shell, `e2e_files.rs` for Secrets,
`e2e_layers.rs` for the layers, `e2e_kinds.rs` for the fuzz, smoke and contract tests and
`e2e_after_merge.rs` for those that may wait for the merge. Files reads no setting.
The mark above a skip or a silenced check is a setting that a change can write itself. So one passes
only under a whole mark, or where main has as many under the very same mark, and what main holds
frees none that would pass beside an empty main from being judged.
Covers `named_systems` in `crates/core/src/join.rs` too: the runs read as pass only when each system
that main names has one, and each that the change names.
-/
open Judge

theorem R2 :
    (∀ (language : Language) (tracked : List File) (pin : Pin) (own mains : Option ToolRun),
      done [toolStatus language tracked pin (stricter own mains)] = true ↔
        done [toolStatus language tracked pin own] = true ∧ done [toolStatus language tracked pin mains] = true) ∧
    (∀ (language : Language) (tracked : List File) (pin : Pin) (own : Option ToolRun)
        (files : List Layout),
      done [toolStatus language tracked pin (formatRun own files)] = true ↔
        done [toolStatus language tracked pin own] = true ∧
          ∀ file ∈ files, file.isRelaid = true ∨
            done [toolStatus language tracked pin file.mains] = true) ∧
    (∀ (change : List UInt8) (made : Option (List UInt8)),
      isRelaid change made = true ↔ made = some change) ∧
    (∀ (language : Language) (tracked : List File) (pin : Pin) (own mains main : Option (List Finding)),
      done [lintStatus language tracked pin own mains main] = true ↔
        done [lintStatus language tracked pin own own main] = true ∧
          done [lintStatus language tracked pin mains mains main] = true) ∧
    (∀ (pin : Pin) (own mains : Option (List Version)),
      done [secretStatus pin own mains] = true ↔
        done [secretStatus pin own own] = true ∧ done [secretStatus pin mains mains] = true) ∧
    (∀ (project : Tracked) (facts : LayerFacts), layerStatus project facts = Status.pass →
      layerStatus project { facts with mains := some [] } = Status.pass ∧
        ∃ mains, facts.mains = some mains ∧ ∀ test ∈ mains, ∃ chosen ∈ facts.change,
          chosen.test = test ∧
            (facts.layer = Layer.property ∨ facts.layer = Layer.fuzz → chosen.layer = facts.layer) ∧
              (chosen.waits = true → facts.waits = true)) ∧
    (∀ (project : Tracked) (facts : LayerFacts), layerStatus project facts = Status.pass →
      (facts.runs = Runs.gate ∨ facts.mainsRuns ≠ some facts.runs) →
        testsRun facts.layer facts.tests = some ToolRun.clean) ∧
    (∀ (project : Tracked) (packages : List Package), project.packages = some packages →
      true ∈ project.code → ∀ package ∈ packages, package.isPublishedOnMain = true →
        applies .smoke project = some true ∧
          (package.hasLibrary = true → applies .libraryContract project = some true)) ∧
    (∀ (change main : List Exception) (mainDay : Nat),
      exceptionsStatus (some (exceptionStates mainDay change main)) = Status.pass →
        ∀ one : Exception, change.count one ≤ main.count one ∨
          one.isBare = false ∧ one.terms.issue.isSome = true ∧ ∃ ends, one.terms.ends = some ends ∧
            mainDay ≤ ends ∧ ends ≤ mainDay + mostDays) ∧
    (∀ (change main : List Exception) (mainDay : Nat),
      exceptionsStatus (some (exceptionStates mainDay change [])) = Status.pass →
        exceptionsStatus (some (exceptionStates mainDay change main)) = Status.pass) ∧
    (∀ (mains change : List String) (commit main : Option String) (runs : List SystemRun),
      systemsStatus (namedSystems mains change) commit main runs = Status.pass →
        systemsStatus mains commit main runs = Status.pass ∧
          systemsStatus change commit main runs = Status.pass) := by
  have fine : ∀ states : List ExceptionState, exceptionsStatus (some states) = Status.pass ↔
      ∀ state ∈ states, state.isRefused = false := by
    intro states
    simp only [exceptionsStatus]
    split
    · rename_i some
      obtain ⟨state, member, refused⟩ := List.any_eq_true.mp some
      simp only [reduceCtorEq, false_iff]
      intro all
      rw [all state member] at refused
      contradiction
    · rename_i none
      simp only [true_iff]
      intro state member
      cases is : state.isRefused
      · rfl
      · exact absurd (List.any_eq_true.mpr ⟨state, member, is⟩) none
  have ran_both : ∀ (pin : Pin) (own mains : Option ToolRun),
      done [ranStatus pin (stricter own mains)] = true ↔
        done [ranStatus pin own] = true ∧ done [ranStatus pin mains] = true := by
    intro pin own mains
    cases pin <;> rcases own with _ | own <;> rcases mains with _ | mains <;>
      (try cases own) <;> (try cases mains) <;> decide
  have both : ∀ (language : Language) (tracked : List File) (pin : Pin) (own mains : Option ToolRun),
      done [toolStatus language tracked pin (stricter own mains)] = true ↔
        done [toolStatus language tracked pin own] = true ∧ done [toolStatus language tracked pin mains] = true := by
    intro language tracked pin own mains
    unfold toolStatus ranStatus
    split
    · exact ran_both pin own mains
    · simp [done, passing]
  have same : ∀ run : Option ToolRun, stricter run run = run := by
    intro run
    rcases run with _ | run <;> (try cases run) <;> rfl
  refine ⟨both, fun language tracked pin own files => ?_, fun change made => by simp [isRelaid],
    fun language tracked pin own mains main => ?_, fun pin own mains => ?_, ?_, ?_, ?_,
    fun change main mainDay passed one => ?_, fun change main mainDay passed => ?_,
    fun mains change commit main runs passed => ?_⟩
  · unfold formatRun
    induction files generalizing own with
    | nil => simp
    | cons file files each =>
      cases relaid : file.isRelaid
      · simp only [List.filter_cons, relaid, Bool.not_false, if_true, List.foldl_cons,
          List.mem_cons, forall_eq_or_imp, Bool.false_eq_true, false_or]
        rw [each, both, and_assoc]
      · simp only [List.filter_cons, relaid, Bool.not_true, Bool.false_eq_true, if_false,
          List.mem_cons, forall_eq_or_imp, true_or, true_and]
        exact each own
  · unfold lintStatus
    rw [same, same]
    exact both language tracked pin (lintRun own main) (lintRun mains main)
  · unfold secretStatus
    rw [same, same]
    exact ran_both pin (secretRun own) (secretRun mains)
  · intro project facts passed
    obtain ⟨_, named, pinned, own, mains⟩ := layer_clean project facts passed
    constructor
    · unfold layerStatus at passed ⊢
      split at passed
      · contradiction
      · contradiction
      · rename_i needed
        have some_named : (runner facts.layer facts.command).isNone = false := by
          cases has : runner facts.layer facts.command
          · rw [has] at named; contradiction
          · rfl
        have none_left : keptRun { facts with mains := some [] } = some ToolRun.clean := rfl
        have same_run : ownRun { facts with mains := some [] } = ownRun facts := rfl
        rw [none_left, same_run, own]
        simp [needed, some_named, pinned, stricter, ranStatus]
    · rcases known : facts.mains with _ | found
      · simp [keptRun, known] at mains
      · refine ⟨found, rfl, fun test member => ?_⟩
        simp only [keptRun, known, Option.map_some, Option.some.injEq] at mains
        split at mains
        · rename_i none_left
          have kept : isRun facts.layer facts.waits facts.change test = true := by
            cases has : isRun facts.layer facts.waits facts.change test
            · have left : test ∈ leftOut facts.layer facts.waits found facts.change :=
                List.mem_filter.mpr ⟨member, by simp [has]⟩
              rw [List.isEmpty_iff.mp none_left] at left
              contradiction
            · rfl
          obtain ⟨chosen, inside, same⟩ := List.any_eq_true.mp kept
          simp only [Bool.and_eq_true, Bool.or_eq_true, decide_eq_true_eq,
            Bool.not_eq_true'] at same
          refine ⟨chosen, inside, same.1.1,
            fun is => same.1.2.resolve_left (by rcases is with is | is <;> simp [isGenerated, is]), fun late => ?_⟩
          rcases same.2 with waiting | here
          · exact waiting
          · rw [late] at here
            contradiction
        · contradiction
  · intro project facts passed here
    obtain ⟨_, _, _, own, _⟩ := layer_clean project facts passed
    rcases own_clean facts own with ⟨_, ran⟩ | ⟨⟨waiting, _⟩, _⟩
    · exact ran
    · obtain ⟨_, workflow, runs, mains⟩ := waits_named _ _ _ waiting
      rcases here with gate | other
      · rw [runs] at gate
        contradiction
      · rw [runs, mains] at other
        exact absurd rfl other
  · intro project packages known code package member shipped
    refine ⟨(applies_needs _ _).mpr ⟨code, .inr ⟨packages, known, package, member, ?_⟩⟩,
      fun library => (applies_needs _ _).mpr ⟨code, packages, known, package, member, library, ?_⟩⟩
    · exact .inr (.inr shipped)
    · exact .inr shipped
  · by_cases old : change.count one ≤ main.count one
    · exact .inl old
    refine .inr ?_
    have held := (fine _).mp passed _ (new_state mainDay change main one (by omega))
    unfold exceptionState newState at held
    rcases one with ⟨finding, ⟨issue, ends⟩, isBare⟩
    cases ends with
    | none => cases isBare <;> simp [ExceptionState.isRefused] at held
    | some ends =>
      by_cases past : ends < mainDay <;> cases isBare <;> cases issue <;>
        by_cases near : ends ≤ mainDay + mostDays <;>
          simp [past, near, ExceptionState.isRefused] at held ⊢
      omega
  · refine (fine _).mpr fun state member => ?_
    obtain ⟨one, inside, isOld, is⟩ := state_of mainDay change main state member
    have alone := (fine _).mp passed _ (new_state mainDay change [] one (by
      have := List.count_pos_iff.mpr inside
      simpa using this))
    subst is
    unfold exceptionState at alone ⊢
    cases isOld
    · exact alone
    · split <;> simp_all [ExceptionState.isRefused]
  · have fewer : ∀ some : List String, (∀ system ∈ some, system ∈ namedSystems mains change) →
        systemsStatus some commit main runs = Status.pass := by
      intro some within
      unfold systemsStatus at passed ⊢
      split at passed
      · rename_i all
        rw [Bool.and_eq_true, List.all_eq_true] at all
        rw [ite_eq_left]
        rw [Bool.and_eq_true, List.all_eq_true]
        exact ⟨all.1, fun system member => all.2 system (within system member)⟩
      · contradiction
    exact ⟨fewer mains fun system member => by simp [namedSystems, member],
      fewer change fun system member => by simp [namedSystems, member]⟩
