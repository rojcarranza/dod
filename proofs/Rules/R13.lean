import Rules.R1

/-
R13: a test layer with no command, or in which no test ran and passed, always fails.
Covers `runner`, `prop_test`, `tests_run`, `stage_tests` and `layer_status` in
`crates/core/src/lib.rs`, `applies` in `crates/core/src/kinds.rs`, `model_test` in
`crates/core/src/model.rs`, and `source` and `tests_found` in `crates/core/src/after_merge.rs`, in a
project that needs the layer. A project with code needs every layer but the smoke and contract
tests. It needs a smoke test when a script starts with `#!`, or when a package has a program or may
go to a registry, and a contract test when a package that may go there has a library, or when there
is a program or such a script. A layer whose command is missing, or starts a program that reports no
tests, reads as fail whatever else is known. So does one that the gate runs and whose pinned runner
reports no test that passed, a property layer with a test that tried fewer than 256 inputs, a fuzz
layer with one that tried none, and a model layer with a config that gave another verdict than it
declares or with none that has to break a promise. A test of `dod prop` that ran on no input, or
that failed on one, makes any such layer fail. A layer that waits for the merge counts by main's run only when a test of it passed there and
none failed. The gate runs it when that run is missing, did not pass, or kept no test or one that
failed. It fails even so when the change holds no test of it, or a model in which none has to break
a promise. A layer whose runner left no report, or whose run on main nobody could read, never
passes, nor does one that nobody can tell whether the project needs, and the gate refuses that too.
The proof takes the runner's report as given: that dod reads it rightly is shown by the samples in
`crates/dod/tests/e2e_layers.rs` and `int_runner_settings.rs` for cargo-nextest, and beside them in
`e2e_shell_layers.rs` for bats and `dod prop`, in `e2e_python_layers.rs` for pytest, in
`e2e_kinds.rs` for bolero and cargo-semver-checks, and in `e2e_after_merge.rs` for the model checker and for main's run.
-/
open Judge

/-- Whether a test ran on as many generated inputs as its layer asks of one. -/
def Tried (layer : Layer) (test : Test) : Prop :=
  (layer = Layer.property → 256 ≤ test.cases) ∧ (layer = Layer.fuzz → 0 < test.cases)

theorem tried_iff (layer : Layer) (test : Test) :
    fewestInputs layer ≤ test.cases ↔ Tried layer test := by
  cases layer <;> simp [fewestInputs, Tried, Nat.succ_le_iff]

/-- What a layer has when its tests count as clean. -/
theorem tests_clean (layer : Layer) (tests : Option (List Test))
    (ran : testsRun layer tests = some ToolRun.clean) :
    ∃ known, tests = some known ∧ known ≠ [] ∧
      (∀ test ∈ known, test.passed = true ∧ Tried layer test) ∧
        (layer = Layer.model → ∃ test ∈ known, test.mustFail = true) := by
  rcases tests with _ | known
  · simp [testsRun] at ran
  · refine ⟨known, rfl, ?_⟩
    simp only [testsRun, Option.map_some, Option.some.injEq] at ran
    split at ran
    · rename_i sound
      simp only [Bool.and_eq_true, Bool.not_eq_true', List.isEmpty_eq_false_iff] at sound
      refine ⟨sound.1.1, fun test member => ?_, fun is => ?_⟩
      · have ok := List.all_eq_true.mp sound.1.2 test member
        simp only [isSound, Bool.and_eq_true, decide_eq_true_eq] at ok
        exact ⟨ok.1, (tried_iff layer test).mp ok.2⟩
      · have ok := sound.2
        simp only [canFail, Bool.or_eq_true, decide_eq_true_eq] at ok
        exact List.any_eq_true.mp (ok.resolve_left (fun other => other is))
    · contradiction

/-- Findings of its own make a layer fail, whatever main's command says. -/
theorem own_fails (project : Tracked) (facts : LayerFacts) (needed : Needs facts.layer project)
    (pinned : facts.pin = Pin.matches) (ran : ownRun facts = some ToolRun.findings) :
    layerStatus project facts = Status.fail := by
  unfold layerStatus
  simp only [(applies_needs _ _).mpr needed]
  split
  · rfl
  · simp [ranStatus, pinned, ran, stricter]

/-- Tests that count as findings make a layer that the gate runs fail. -/
theorem tests_fail (project : Tracked) (facts : LayerFacts) (needed : Needs facts.layer project)
    (pinned : facts.pin = Pin.matches) (here : facts.source = Source.gate)
    (ran : testsRun facts.layer facts.tests = some ToolRun.findings) :
    layerStatus project facts = Status.fail :=
  own_fails project facts needed pinned (by simp [ownRun, here, ran])

/-- A test of `dod prop` passed only when it ran, and held for every input that it ran on. -/
theorem prop_held (held : List Bool) (passed : (propTest held).passed = true) :
    held ≠ [] ∧ ∀ input ∈ held, input = true := by
  simp only [propTest, Bool.and_eq_true, Bool.not_eq_true', List.isEmpty_eq_false_iff] at passed
  exact ⟨passed.1, fun input member => List.all_eq_true.mp passed.2 input member⟩

/-- A config passed only when it gave the verdict it declares, and one that declares that every
promise holds only when the checker looked at a state. -/
theorem model_gave (declared gave : Option Verdict) (states : Nat)
    (passed : (modelTest declared gave states).passed = true) :
    ∃ verdict, declared = some verdict ∧ gave = some verdict ∧
      (verdict = Verdict.holds → 0 < states) := by
  rcases declared with _ | _ | broken
  · simp [modelTest] at passed
  · simp only [modelTest, Bool.and_eq_true, decide_eq_true_eq] at passed
    exact ⟨.holds, rfl, passed.1, fun _ => passed.2⟩
  · simp only [modelTest, decide_eq_true_eq] at passed
    exact ⟨.breaks broken, rfl, passed, fun other => by contradiction⟩

/-- A config counts as one that can fail only when it declares that it breaks a promise. -/
theorem model_breaks (declared gave : Option Verdict) (states : Nat)
    (must : (modelTest declared gave states).mustFail = true) :
    ∃ name, declared = some (Verdict.breaks name) := by
  rcases declared with _ | _ | name
  · simp [modelTest] at must
  · simp [modelTest] at must
  · exact ⟨name, rfl⟩

/-- What a run on main has when it does not stand for a layer that waits. -/
theorem gate_runs (newest : Newest)
    (bad : newest = Newest.missing ∨ ∃ passed tests, newest = Newest.finished passed tests ∧
      (passed = false ∨ tests = [] ∨ ∃ test ∈ tests, test.passed = false)) :
    source true newest = Source.gate := by
  rcases bad with rfl | ⟨passed, tests, rfl, why⟩
  · rfl
  · rcases why with rfl | rfl | ⟨test, member, failed⟩
    · simp [source]
    · simp [source]
    · have broken : tests.all Test.passed = false := by
        cases every : tests.all Test.passed
        · rfl
        · rw [List.all_eq_true.mp every test member] at failed
          contradiction
      simp [source, broken]

theorem R13 :
    (∀ (project : Tracked) (facts : LayerFacts), Needs facts.layer project → facts.command = [] →
      layerStatus project facts = Status.fail) ∧
    (∀ (project : Tracked) (facts : LayerFacts), Needs facts.layer project →
      runner facts.layer facts.command = none → layerStatus project facts = Status.fail) ∧
    (∀ (project : Tracked) (facts : LayerFacts) (tests : List Test), Needs facts.layer project →
      facts.pin = Pin.matches → facts.source = Source.gate → facts.tests = some tests →
        (∀ test ∈ tests, test.passed = false) → layerStatus project facts = Status.fail) ∧
    (∀ (project : Tracked) (facts : LayerFacts) (tests : List Test), Needs facts.layer project →
      facts.pin = Pin.matches → facts.tests = some tests →
        (∃ test ∈ tests, facts.layer = Layer.property ∧ test.cases < 256 ∨
          facts.layer = Layer.fuzz ∧ test.cases = 0) →
            layerStatus project facts = Status.fail) ∧
    (∀ (project : Tracked) (facts : LayerFacts) (configs : List (Option Verdict × Option Verdict × Nat)),
      Needs facts.layer project → facts.pin = Pin.matches → facts.source = Source.gate →
        facts.layer = Layer.model →
          facts.tests = some (configs.map fun one => modelTest one.1 one.2.1 one.2.2) →
            ((∃ one ∈ configs, one.1 = none ∨ one.1 ≠ one.2.1) ∨
              ∀ one ∈ configs, ∀ name, one.1 ≠ some (Verdict.breaks name)) →
                layerStatus project facts = Status.fail) ∧
    (∀ (project : Tracked) (facts : LayerFacts) (runs : List (List Bool)), Needs facts.layer project →
      facts.pin = Pin.matches → facts.source = Source.gate → facts.tests = some (runs.map propTest) →
        (∃ held ∈ runs, held = [] ∨ false ∈ held) → layerStatus project facts = Status.fail) ∧
    (∀ held : List Bool, (propTest held).passed = true → (propTest held).cases = held.length) ∧
    (∀ (project : Tracked) (facts : LayerFacts) (found : List Bool), Needs facts.layer project →
      facts.pin = Pin.matches → facts.source = Source.main → facts.found = some found →
        (found = [] ∨ facts.layer = Layer.model ∧ true ∉ found) →
          layerStatus project facts = Status.fail) ∧
    (∀ facts : LayerFacts, facts.waits = true →
      (facts.newest = Newest.missing ∨
        ∃ passed tests, facts.newest = Newest.finished passed tests ∧
          (passed = false ∨ tests = [] ∨ ∃ test ∈ tests, test.passed = false)) →
            facts.source = Source.gate) ∧
    (∀ (project : Tracked) (facts : LayerFacts), layerStatus project facts = Status.pass →
      facts.command ≠ [] ∧ ∃ tests, (∃ test ∈ tests, test.passed = true) ∧
        (∀ test ∈ tests, test.passed = true) ∧
          (facts.source = Source.main ∧ facts.newest = Newest.finished true tests ∧
              (∃ found, facts.found = some found ∧ found ≠ [] ∧
                (facts.layer = Layer.model → true ∈ found)) ∨
            facts.source = Source.gate ∧ facts.tests = some tests ∧
              (∀ test ∈ tests, Tried facts.layer test) ∧
                (facts.layer = Layer.model → ∃ test ∈ tests, test.mustFail = true))) ∧
    (∀ (project : Tracked) (facts : LayerFacts) (others : List Status),
      applies facts.layer project ≠ some false →
      (facts.command = [] ∨
        ∀ tests, (facts.tests = some tests ∨ ∃ passed, facts.newest = Newest.finished passed tests) →
          ∀ test ∈ tests, test.passed = false) →
          exitCode (layerStatus project facts :: others) = 1) := by
  have none_named : ∀ facts : LayerFacts, facts.command = [] →
      runner facts.layer facts.command = none := by
    intro facts empty
    rw [empty]
    unfold runner
    split <;> simp
  have unknown : ∀ (project : Tracked) (facts : LayerFacts), Needs facts.layer project →
      runner facts.layer facts.command = none → layerStatus project facts = Status.fail := by
    intro project facts needed none
    unfold layerStatus
    simp only [(applies_needs _ _).mpr needed]
    rw [ite_eq_left (by simp [none])]
  have some_passed : ∀ (project : Tracked) (facts : LayerFacts),
      layerStatus project facts = Status.pass →
        facts.command ≠ [] ∧ ∃ tests, (∃ test ∈ tests, test.passed = true) ∧
          (∀ test ∈ tests, test.passed = true) ∧
            (facts.source = Source.main ∧ facts.newest = Newest.finished true tests ∧
                (∃ found, facts.found = some found ∧ found ≠ [] ∧
                  (facts.layer = Layer.model → true ∈ found)) ∨
              facts.source = Source.gate ∧ facts.tests = some tests ∧
                (∀ test ∈ tests, Tried facts.layer test) ∧
                  (facts.layer = Layer.model → ∃ test ∈ tests, test.mustFail = true)) := by
    intro project facts passed
    obtain ⟨_, named, _, own, _⟩ := layer_clean project facts passed
    refine ⟨fun empty => ?_, ?_⟩
    · rw [none_named facts empty] at named
      contradiction
    · unfold ownRun at own
      split at own
      · rename_i here
        obtain ⟨tests, known, filled, all, breaks⟩ := tests_clean _ _ own
        obtain ⟨test, member⟩ := List.exists_mem_of_ne_nil tests filled
        exact ⟨tests, ⟨test, member, (all test member).1⟩, fun test member => (all test member).1,
          .inr ⟨here, known, fun test member => (all test member).2, breaks⟩⟩
      · rename_i there
        obtain ⟨_, tests, newest, filled, all⟩ := main_ran _ _ there
        obtain ⟨test, member⟩ := List.exists_mem_of_ne_nil tests filled
        exact ⟨tests, ⟨test, member, all test member⟩, all,
          .inl ⟨there, newest, found_clean _ _ own⟩⟩
      · contradiction
  have here_for : ∀ facts : LayerFacts,
      (facts.layer = Layer.property ∨ facts.layer = Layer.fuzz) → facts.source = Source.gate := by
    intro facts generated
    have never : facts.waits = false := by
      rcases generated with is | is <;> simp [LayerFacts.waits, waits, is]
    simp [LayerFacts.source, source, never]
  refine ⟨fun project facts needed empty => unknown project facts needed (none_named facts empty),
    unknown, ?_, ?_, ?_, ?_, ?_, ?_, ?_, some_passed, ?_⟩
  · intro project facts tests needed pinned here known none_passed
    refine tests_fail project facts needed pinned here ?_
    rw [known]
    rcases tests with _ | ⟨test, rest⟩
    · simp [testsRun]
    · simp [testsRun, isSound, none_passed test (by simp)]
  · intro project facts tests needed pinned known ⟨test, member, few⟩
    have generated : facts.layer = Layer.property ∨ facts.layer = Layer.fuzz :=
      few.imp And.left And.left
    refine tests_fail project facts needed pinned (here_for facts generated) ?_
    have unsound : isSound facts.layer test = false := by
      rcases few with ⟨is, few⟩ | ⟨is, none⟩
      · simp [isSound, fewestInputs, is, Nat.not_le.mpr few]
      · simp [isSound, fewestInputs, is, none]
    simp only [known, testsRun, Option.map_some]
    rw [ite_eq_right]
    intro sound
    simp only [Bool.and_eq_true] at sound
    rw [List.all_eq_true.mp sound.1.2 test member] at unsound
    contradiction
  · intro project facts configs needed pinned here model known broken
    refine tests_fail project facts needed pinned here ?_
    simp only [known, testsRun, Option.map_some]
    rw [ite_eq_right]
    intro sound
    simp only [Bool.and_eq_true] at sound
    rcases broken with ⟨one, member, why⟩ | none_breaks
    · have ok := List.all_eq_true.mp sound.1.2 _ (List.mem_map_of_mem member)
      simp only [isSound, Bool.and_eq_true] at ok
      obtain ⟨verdict, declared, gave, _⟩ := model_gave _ _ _ ok.1
      rcases why with none | other
      · rw [none] at declared
        contradiction
      · exact other (declared.trans gave.symm)
    · have ok := sound.2
      simp only [canFail, model, ne_eq, not_true_eq_false, decide_false, Bool.false_or,
        List.any_map, List.any_eq_true] at ok
      obtain ⟨one, member, must⟩ := ok
      obtain ⟨name, declared⟩ := model_breaks _ _ _ must
      exact none_breaks one member name declared
  · intro project facts runs needed pinned here known broken
    refine tests_fail project facts needed pinned here ?_
    obtain ⟨held, member, why⟩ := broken
    have refused : (propTest held).passed = false := by
      cases passed : (propTest held).passed
      · rfl
      · obtain ⟨some_input, all⟩ := prop_held held passed
        rcases why with none | failed
        · exact absurd none some_input
        · exact absurd (all false failed) (by decide)
    simp only [known, testsRun, Option.map_some]
    rw [ite_eq_right]
    intro sound
    simp only [Bool.and_eq_true] at sound
    have ok := List.all_eq_true.mp sound.1.2 _ (List.mem_map_of_mem member)
    simp [isSound, refused] at ok
  · intro held passed
    simp only [propTest]
    exact List.countP_eq_length.mpr (prop_held held passed).2
  · intro project facts found needed pinned there known short
    refine own_fails project facts needed pinned ?_
    simp only [ownRun, there, known, testsFound, Option.map_some]
    rw [ite_eq_right]
    intro sound
    simp only [Bool.and_eq_true, Bool.not_eq_true', List.isEmpty_eq_false_iff, Bool.or_eq_true,
      decide_eq_true_eq] at sound
    rcases short with none | ⟨model, holds⟩
    · exact sound.1 none
    · exact holds (List.contains_iff_mem.mp (sound.2.resolve_left (fun other => other model)))
  · intro facts waiting short
    rw [LayerFacts.source, waiting]
    exact gate_runs facts.newest short
  · intro project facts others kept none_passed
    have refused : layerStatus project facts ≠ Status.pass := by
      intro passed
      obtain ⟨named, tests, ⟨test, member, ok⟩, _, known⟩ := some_passed project facts passed
      rcases none_passed with empty | none_passed
      · exact named empty
      · have given : facts.tests = some tests ∨
            ∃ passed, facts.newest = Newest.finished passed tests := by
          rcases known with ⟨_, newest, _⟩ | ⟨_, here, _⟩
          · exact .inr ⟨true, newest⟩
          · exact .inl here
        rw [none_passed tests given test member] at ok
        contradiction
    have applying : layerStatus project facts ≠ Status.doesNotApply := by
      unfold layerStatus
      split
      · decide
      · contradiction
      · split
        · decide
        · unfold ranStatus
          split
          · split <;> decide
          · decide
    unfold exitCode done
    cases status : layerStatus project facts <;> simp_all [passing]
