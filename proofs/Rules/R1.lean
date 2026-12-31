import Rules.Judge
import Rules.Join
-- No proof uses these. The cases do, and `scripts/proofs.sh` builds only what a proof imports.
import Rules.LayerCase
import Rules.JoinCase

/-
R1: the gate never passes while one of its checks failed or did not run.
Covers `exit_code`, `rule_status`, `tool_status`, `lint_status`, `secret_status`, `files_status`,
`layer_status`, `stage_tests`, `pin_state`, `all_pins`, `age` and `proven_merge_status` in
`crates/core/src/lib.rs`, and `waits`, `source` and `tests_found` in
`crates/core/src/after_merge.rs`: exit code 0 means that no result failed or did not run, and that
no check of any rule did, for a rule judged by several; a check of Format or Types reads as pass
only after a clean run of a tool that matches its pins, one of Lint only when the findings on main
and those of the change under each side's settings are known and none is new; Secrets reads as pass
only when the pinned scanner finished under each side's settings and found nothing new in any
version, and Files only when main is known and each code file over 1,000 lines and each built file
was one on main too; a test layer reads as pass only with a pinned runner, once what main's command
finds is known, and after a clean run in the gate, or where main and the change have the end-to-end
or model layer wait for one workflow, after a passed run of it on main with a test that passed and
none that failed, while the change still holds a test of the layer; the first stage gives the static
layer its tests only when each of its checks has a result, or one failed; and a tool matches only
when there is a pin file and every one allows the version found, and one with several pins, such as
a version and a checksum, only when each of them matches. With Proven merge among the checks, exit
code 0 also means that the branch holds main's newest commit on the host, that dod's releases were
read, and that each names a version no higher than the dod that ran.
Covers `systems_status`, `system_code` and `joined_status` in `crates/core/src/join.rs` too, for a
project that names several systems: exit code 0 over all of them means that every run has a check of
each rule, that none failed or did not run in any of them, and that the join judged what they left;
the runs read as pass only when every named system has one, each a whole run on this commit beside
this main; and exit code 0 on one system leaves out a check that waits for the join, in a project
that names no second system, where no join has to come. That a result says what its system's run
found is given: `docs/pass-leaves-out.md` says what a change's own code could write there.
-/
open Judge

/-- What a file that is not refused shows of main. -/
theorem on_main (change : Held) (main : Option Held) :
    fileState change main ≠ FileState.refused →
      (isLong change = true → main.any isLong = true) ∧
        (change.isBuilt = true → main.any Held.isBuilt = true) := by
  unfold fileState
  cases isLong change <;> cases main.any isLong <;> cases change.isBuilt <;>
    cases main.any Held.isBuilt <;> simp

/-- What Files has seen when it reads as pass. -/
theorem files_kept (files : Option (List (Held × Option Held)))
    (passed : filesStatus files = Status.pass) :
    ∃ known, files = some known ∧ ∀ file ∈ known,
      (∀ lines, file.1.codeLines = some lines → 1000 < lines →
        ∃ old before, file.2 = some old ∧ old.codeLines = some before ∧ 1000 < before) ∧
      (file.1.isBuilt = true → ∃ old, file.2 = some old ∧ old.isBuilt = true) := by
  rcases files with _ | known
  · simp [filesStatus] at passed
  · refine ⟨known, rfl, fun file member => ?_⟩
    have kept : fileState file.1 file.2 ≠ FileState.refused := by
      intro refused
      have some_refused : known.any (fun file => fileState file.1 file.2 = .refused) = true :=
        List.any_eq_true.mpr ⟨file, member, by simp [refused]⟩
      simp [filesStatus, some_refused] at passed
    have both := on_main file.1 file.2 kept
    constructor
    · intro lines is over
      have long : isLong file.1 = true := by
        unfold isLong mostLines
        rw [is]
        exact decide_eq_true over
      have oldLong := both.1 long
      rcases there : file.2 with _ | old
      · rw [there] at oldLong; contradiction
      · rw [there] at oldLong
        rcases has : old.codeLines with _ | before
        · simp [isLong, has] at oldLong
        · simp only [Option.any_some, isLong, has] at oldLong
          exact ⟨old, before, rfl, has, of_decide_eq_true oldLong⟩
    · intro is
      have oldBuilt := both.2 is
      rcases there : file.2 with _ | old
      · rw [there] at oldBuilt; contradiction
      · rw [there] at oldBuilt
        exact ⟨old, rfl, oldBuilt⟩

/-- A tool reads as pass only when it matches its pins and ran clean. -/
theorem ran_clean (pin : Pin) (run : Option ToolRun) (passed : ranStatus pin run = Status.pass) :
    pin = Pin.matches ∧ run = some ToolRun.clean := by
  unfold ranStatus at passed
  split at passed
  · rename_i pinned
    split at passed <;> first | exact ⟨pinned, rfl⟩ | contradiction
  · contradiction

/-- A rule that a language does not call for never reads as pass. -/
theorem tool_clean (language : Language) (tracked : List File) (pin : Pin) (run : Option ToolRun)
    (passed : toolStatus language tracked pin run = Status.pass) :
    pin = Pin.matches ∧ run = some ToolRun.clean := by
  unfold toolStatus at passed
  split at passed
  · exact ran_clean pin run passed
  · contradiction

/-- The runs under both sides' settings are clean only when each one is. -/
theorem both_clean (own mains : Option ToolRun) (ran : stricter own mains = some ToolRun.clean) :
    own = some ToolRun.clean ∧ mains = some ToolRun.clean := by
  rcases own with _ | own <;> rcases mains with _ | mains <;>
    (try cases own) <;> (try cases mains) <;> simp_all [stricter]

/-- What makes a project need a layer. Each asks for code. A smoke test is needed where a script
starts with `#!`, or a package has a program or may go to a registry, by its own manifest or by
main's. A contract test is needed for a library that may go there, and for a program or a script. -/
def Needs (layer : Layer) (project : Tracked) : Prop :=
  true ∈ project.code ∧
    match layer with
    | .smoke => true ∈ project.scripts ∨ ∃ packages, project.packages = some packages ∧
        ∃ package ∈ packages, package.hasProgram = true ∨ package.isPublished = true ∨
          package.isPublishedOnMain = true
    | .programContract => true ∈ project.scripts ∨ ∃ packages, project.packages = some packages ∧
        ∃ package ∈ packages, package.hasProgram = true
    | .libraryContract => ∃ packages, project.packages = some packages ∧
        ∃ package ∈ packages, package.hasLibrary = true ∧
          (package.isPublished = true ∨ package.isPublishedOnMain = true)
    | _ => True

/-- A layer applies exactly where the project needs it. -/
theorem applies_needs (layer : Layer) (project : Tracked) :
    applies layer project = some true ↔ Needs layer project := by
  unfold applies Needs
  by_cases code : true ∈ project.code
  · cases layer <;> simp only [List.contains_iff_mem, code, ite_true, true_and] <;>
      (try simp) <;> by_cases script : true ∈ project.scripts <;>
        simp [script, Package.ships]
  · simp [code]

/-- What a test layer has when it reads as pass. -/
theorem layer_clean (project : Tracked) (facts : LayerFacts)
    (passed : layerStatus project facts = Status.pass) :
    Needs facts.layer project ∧
      (runner facts.layer facts.command).isSome = true ∧ facts.pin = Pin.matches ∧
        ownRun facts = some ToolRun.clean ∧ keptRun facts = some ToolRun.clean := by
  unfold layerStatus at passed
  split at passed
  · contradiction
  · contradiction
  · rename_i needed
    split at passed
    · contradiction
    · rename_i known
      obtain ⟨pinned, ran⟩ := ran_clean _ _ passed
      obtain ⟨own, mains⟩ := both_clean _ _ ran
      exact ⟨(applies_needs _ _).mp needed, by simpa [Option.isSome_iff_ne_none] using known,
        pinned, own, mains⟩

/-- Main's run stands for a layer only when the layer waits for the merge and that run passed, with
a test that passed and none that failed. -/
theorem main_ran (waiting : Bool) (newest : Newest) (from_main : source waiting newest = .main) :
    waiting = true ∧ ∃ tests, newest = .finished true tests ∧ tests ≠ [] ∧
      ∀ test ∈ tests, test.passed = true := by
  unfold source at from_main
  split at from_main
  · rename_i waiting
    refine ⟨waiting, ?_⟩
    rcases newest with _ | _ | ⟨passed, tests⟩ <;> try contradiction
    simp only at from_main
    split at from_main
    · rename_i sound
      simp only [Bool.and_eq_true, Bool.not_eq_true', List.isEmpty_eq_false_iff] at sound
      exact ⟨tests, by rw [sound.1.1], sound.1.2, List.all_eq_true.mp sound.2⟩
    · contradiction
  · contradiction

/-- A layer waits for the merge only where it may, and main names the same workflow. -/
theorem waits_named (layer : Layer) (own : Runs) (mains : Option Runs)
    (waiting : waits layer own mains = true) :
    (layer = .endToEnd ∨ layer = .model) ∧ ∃ workflow, own = .afterMerge workflow ∧
      mains = some (.afterMerge workflow) := by
  simp only [waits, Bool.and_eq_true, Bool.or_eq_true, decide_eq_true_eq] at waiting
  obtain ⟨⟨late, other⟩, same⟩ := waiting
  rcases own with _ | workflow
  · exact absurd rfl other
  · exact ⟨late, workflow, rfl, same⟩

/-- What the change still holds of a layer that main's run stands for. -/
theorem found_clean (layer : Layer) (found : Option (List Bool))
    (clean : testsFound layer found = some ToolRun.clean) :
    ∃ known, found = some known ∧ known ≠ [] ∧ (layer = Layer.model → true ∈ known) := by
  rcases found with _ | known
  · simp [testsFound] at clean
  · refine ⟨known, rfl, ?_⟩
    simp only [testsFound, Option.map_some, Option.some.injEq] at clean
    split at clean
    · rename_i sound
      simp only [Bool.and_eq_true, Bool.not_eq_true', List.isEmpty_eq_false_iff, Bool.or_eq_true,
        decide_eq_true_eq] at sound
      refine ⟨sound.1, fun is => ?_⟩
      exact List.contains_iff_mem.mp (sound.2.resolve_left (fun other => other is))
    · contradiction

/-- Where the clean result of a layer comes from. -/
theorem own_clean (facts : LayerFacts) (ran : ownRun facts = some ToolRun.clean) :
    facts.source = .gate ∧ testsRun facts.layer facts.tests = some ToolRun.clean ∨
      (facts.waits = true ∧ ∃ tests, facts.newest = .finished true tests ∧ tests ≠ [] ∧
        ∀ test ∈ tests, test.passed = true) ∧
          ∃ found, facts.found = some found ∧ found ≠ [] := by
  unfold ownRun at ran
  split at ran
  · rename_i here
    exact .inl ⟨here, ran⟩
  · rename_i there
    obtain ⟨found, known, filled, _⟩ := found_clean _ _ ran
    exact .inr ⟨main_ran _ _ there, found, known, filled⟩
  · contradiction

/-- The static layer has no failed test only when every check of the first stage was met. -/
theorem stage_clean (results : List Status) (tests : List Test)
    (known : stageTests results = some tests) (all : ∀ test ∈ tests, test.passed = true) :
    done results = true := by
  unfold stageTests at known
  split at known
  · rename_i judged
    rw [Bool.or_eq_true] at judged
    rcases judged with met | failed
    · exact met
    · cases known
      have test := all { passed := false, cases := 0 }
        (List.mem_filterMap.mpr ⟨Status.fail, by simpa using failed, rfl⟩)
      contradiction
  · contradiction

/-- A clean run of Lint knows both sides and finds nothing new. -/
theorem lint_clean (change main : Option (List Finding))
    (ran : lintRun change main = some ToolRun.clean) :
    ∃ found old, change = some found ∧ main = some old ∧ newFindings found old = [] := by
  unfold lintRun at ran
  split at ran
  · split at ran
    · rename_i found old none_new
      exact ⟨found, old, rfl, rfl, List.isEmpty_iff.mp none_new⟩
    · contradiction
  · contradiction

/-- A clean run of Secrets knows each version and finds nothing new in any. -/
theorem secrets_clean (versions : Option (List Version))
    (ran : secretRun versions = some ToolRun.clean) :
    ∃ known, versions = some known ∧
      ∀ version ∈ known, newFindings version.found version.main = [] := by
  rcases versions with _ | known
  · simp [secretRun] at ran
  · refine ⟨known, rfl, fun version member => ?_⟩
    simp only [secretRun, Option.map_some, Option.some.injEq] at ran
    split at ran
    · rename_i all
      exact List.isEmpty_iff.mp (List.all_eq_true.mp all version member)
    · contradiction

/-- Exit code 0 leaves out a result that failed or did not run. -/
theorem exit_clean (results : List Status) (zero : exitCode results = 0) :
    ∀ status ∈ results, status ≠ Status.fail ∧ status ≠ Status.notRun := by
  intro status member
  unfold exitCode done at zero
  split at zero
  · rename_i all
    have ok := List.all_eq_true.mp all status member
    cases status <;> simp_all [passing]
  · contradiction

/-- Exit code 0 leaves out a rule with a check that failed or did not run. -/
theorem rules_clean (rules : List (List Status)) (zero : exitCode (rules.map ruleStatus) = 0) :
    ∀ checks ∈ rules, checks ≠ [] ∧
      ∀ status ∈ checks, status ≠ Status.fail ∧ status ≠ Status.notRun := by
  intro checks member
  have ok := exit_clean _ zero _ (List.mem_map_of_mem member)
  unfold ruleStatus at ok
  refine ⟨fun none => ?_, fun status held => ⟨fun failed => ?_, fun missed => ?_⟩⟩
  · subst none
    simp at ok
  · subst failed
    simp [held] at ok
  · subst missed
    by_cases failed : Status.fail ∈ checks <;> simp [held, failed] at ok

/-- A tool matches only when there is a pin and each pin allows the version found. -/
theorem pin_matches (sources : List (List String)) (found : Option String)
    (matched : pinState sources found = Pin.matches) :
    sources ≠ [] ∧ ∀ source ∈ sources, ∃ version, found = some version ∧ version ∈ source := by
  unfold pinState at matched
  split at matched
  · contradiction
  · rename_i filled
    split at matched
    · rename_i all
      refine ⟨by simpa using filled, fun source member => ?_⟩
      have ok := List.all_eq_true.mp all source member
      cases found <;> simp_all
    · contradiction

/-- A tool with more than one pin matches only when there is a pin and each one matches. -/
theorem pins_match (pins : List Pin) (matched : allPins pins = Pin.matches) :
    pins ≠ [] ∧ ∀ pin ∈ pins, pin = Pin.matches := by
  unfold allPins at matched
  split at matched
  · contradiction
  · rename_i present
    split at matched
    · contradiction
    · rename_i none_differs
      simp only [Bool.or_eq_true, List.isEmpty_iff, List.contains_iff_mem, not_or] at present
      refine ⟨present.1, fun pin member => ?_⟩
      cases pin
      · rfl
      · exact absurd (List.contains_iff_mem.mpr member) none_differs
      · exact absurd member present.2

/-- Exit code 0 with Proven merge among the checks: the project is on GitHub, the branch holds main,
and no release is newer than the dod that ran. -/
theorem merge_held (site : Site) (own : String) (released : Option (List String)) (holds : Option Bool)
    (rules : List (List Status)) (zero : exitCode (rules.map ruleStatus) = 0) :
    ∀ checks ∈ rules, provenMergeStatus site (age own released) holds ∈ checks →
      site = .github ∧ holds = some true ∧ ∃ mine tags, tagVersion own = some mine ∧ released = some tags ∧
        ∀ tag ∈ tags, ∃ theirs, tagVersion tag = some theirs ∧ newer theirs mine = false := by
  intro checks held_by member
  obtain ⟨no_fail, no_gap⟩ := (rules_clean rules zero checks held_by).2 _ member
  have both : site = .github ∧ age own released = .newest ∧ holds = some true := by
    cases site <;> cases state : age own released <;> rcases holds with _ | _ | _ <;>
      simp_all [provenMergeStatus]
  obtain ⟨here, newest, held⟩ := both
  refine ⟨here, held, ?_⟩
  unfold age at newest
  split at newest
  · rename_i mine tags mine_read
    refine ⟨mine, tags, mine_read, rfl, fun tag tag_in => ?_⟩
    split at newest
    · contradiction
    · rename_i none_newer
      split at newest
      · contradiction
      · rename_i all_read
        cases theirs : tagVersion tag with
        | none => exact absurd (List.any_eq_true.mpr ⟨tag, tag_in, by simp [theirs]⟩) all_read
        | some theirs' =>
          refine ⟨theirs', rfl, ?_⟩
          cases higher : newer theirs' mine
          · rfl
          · exact absurd (List.any_eq_true.mpr
              ⟨theirs', List.mem_filterMap.mpr ⟨tag, tag_in, theirs⟩, higher⟩) none_newer
  · contradiction

/-- Exit code 0 over every system leaves out a check that failed or did not run on any of them. -/
theorem joined_clean (rules : List (List (List (Option Status)) × List Status))
    (zero : exitCode (rules.map fun rule => joinedStatus rule.1 rule.2) = 0) :
    ∀ rule ∈ rules, (rule.1 ≠ [] ∨ rule.2 ≠ []) ∧
      (∀ run ∈ rule.1, run ≠ [] ∧
        ∀ check ∈ run, check ≠ some Status.fail ∧ check ≠ some Status.notRun) ∧
      ((∃ run ∈ rule.1, none ∈ run) → rule.2 ≠ []) ∧
        ∀ status ∈ rule.2, status ≠ Status.fail ∧ status ≠ Status.notRun := by
  intro rule member
  have ok : passing (joinedStatus rule.1 rule.2) = true := by
    unfold exitCode done at zero
    split at zero
    · rename_i all
      exact List.all_eq_true.mp all _ (List.mem_map_of_mem member)
    · contradiction
  have fine : ∀ checks, Met checks → ∀ status ∈ checks,
      status ≠ Status.fail ∧ status ≠ Status.notRun := by
    intro checks met status held
    rcases met.2 status held with is | is | is <;> subst is <;> simp
  obtain ⟨some, each, left⟩ := (joined_met _ _).mp ok
  refine ⟨some, fun run held => ⟨(each run held).1, fun check inside => ?_⟩, fun waits => ?_,
    fun status held => fine _ (left (.inr (List.ne_nil_of_mem held))) _ held⟩
  · cases check with
    | none => simp
    | some status =>
      have judged : status ∈ judgedOf run := List.mem_filterMap.mpr ⟨_, inside, rfl⟩
      simpa using fine _ ((each run held).2 (List.ne_nil_of_mem judged)) _ judged
  · obtain ⟨⟨_, held, _⟩, _⟩ := left (.inl waits)
    exact List.ne_nil_of_mem held

/-- What stands behind a pass of the runs: one of each named system on this commit. -/
theorem every_system (named : List String) (commit main : Option String) (runs : List SystemRun)
    (passed : systemsStatus named commit main runs = Status.pass) :
    runs ≠ [] ∧
      (∀ run ∈ runs, run.isWhole = true ∧ (∃ judged, run.commit = some judged ∧ commit = some judged) ∧
        ∃ beside, run.main = some beside ∧ main = some beside) ∧
      ∀ system ∈ named, ∃ run ∈ runs, run.system = system := by
  unfold systemsStatus at passed
  split at passed
  · rename_i all
    simp only [Bool.and_eq_true, Bool.not_eq_true', List.isEmpty_eq_false_iff, List.all_eq_true,
      List.any_eq_true, decide_eq_true_eq] at all
    refine ⟨all.1.1, fun run member => ?_, all.2⟩
    have counts := all.1.2 run member
    simp only [SystemRun.counts, Bool.and_eq_true, decide_eq_true_eq] at counts
    obtain ⟨⟨whole, commits, same⟩, mains, beside⟩ := counts
    obtain ⟨judged, is⟩ := Option.isSome_iff_exists.mp commits
    obtain ⟨old, was⟩ := Option.isSome_iff_exists.mp mains
    exact ⟨whole, ⟨judged, is, same ▸ is⟩, old, was, beside ▸ was⟩
  · contradiction

/-- One system's exit code 0 leaves nothing to a join that no second system asks for. -/
theorem system_clean (results : List Status) (left named : Nat)
    (zero : systemCode results left named = 0) :
    (∀ status ∈ results, status ≠ Status.fail ∧ status ≠ Status.notRun) ∧
      (0 < left → 2 ≤ named) := by
  unfold systemCode at zero
  split at zero
  · contradiction
  · rename_i alone
    exact ⟨exit_clean _ zero, fun some => by omega⟩

theorem R1 :
    (∀ results : List Status, exitCode results = 0 →
      ∀ status ∈ results, status ≠ Status.fail ∧ status ≠ Status.notRun) ∧
    (∀ rules : List (List Status), exitCode (rules.map ruleStatus) = 0 →
      ∀ checks ∈ rules, checks ≠ [] ∧
        ∀ status ∈ checks, status ≠ Status.fail ∧ status ≠ Status.notRun) ∧
    (∀ (language : Language) (tracked : List File) (pin : Pin) (run : Option ToolRun),
      toolStatus language tracked pin run = Status.pass →
        pin = Pin.matches ∧ run = some ToolRun.clean) ∧
    (∀ (language : Language) (tracked : List File) (pin : Pin)
        (own mains main : Option (List Finding)),
      lintStatus language tracked pin own mains main = Status.pass →
        pin = Pin.matches ∧ ∃ old, main = some old ∧
          (∃ found, own = some found ∧ newFindings found old = []) ∧
            ∃ found, mains = some found ∧ newFindings found old = []) ∧
    (∀ (pin : Pin) (own mains : Option (List Version)),
      secretStatus pin own mains = Status.pass →
        pin = Pin.matches ∧
          (∃ versions, own = some versions ∧
            ∀ version ∈ versions, newFindings version.found version.main = []) ∧
          ∃ versions, mains = some versions ∧
            ∀ version ∈ versions, newFindings version.found version.main = []) ∧
    (∀ files : Option (List (Held × Option Held)),
      filesStatus files = Status.pass →
        ∃ known, files = some known ∧ ∀ file ∈ known,
          (∀ lines, file.1.codeLines = some lines → 1000 < lines →
            ∃ old before, file.2 = some old ∧ old.codeLines = some before ∧ 1000 < before) ∧
          (file.1.isBuilt = true → ∃ old, file.2 = some old ∧ old.isBuilt = true)) ∧
    (∀ (project : Tracked) (facts : LayerFacts), layerStatus project facts = Status.pass →
      facts.pin = Pin.matches ∧ facts.mains.isSome = true ∧
        (testsRun facts.layer facts.tests = some ToolRun.clean ∨
          (facts.layer = Layer.endToEnd ∨ facts.layer = Layer.model) ∧
            (∃ workflow, facts.runs = Runs.afterMerge workflow ∧
              facts.mainsRuns = some (Runs.afterMerge workflow)) ∧
            (∃ tests, facts.newest = Newest.finished true tests ∧ tests ≠ [] ∧
              ∀ test ∈ tests, test.passed = true) ∧
            ∃ found, facts.found = some found ∧ found ≠ [])) ∧
    (∀ (results : List Status) (tests : List Test), stageTests results = some tests →
      (∀ test ∈ tests, test.passed = true) →
        ∀ status ∈ results, status ≠ Status.fail ∧ status ≠ Status.notRun) ∧
    (∀ (sources : List (List String)) (found : Option String),
      pinState sources found = Pin.matches →
        sources ≠ [] ∧
          ∀ source ∈ sources, ∃ version, found = some version ∧ version ∈ source) ∧
    (∀ pins : List Pin, allPins pins = Pin.matches →
      pins ≠ [] ∧ ∀ pin ∈ pins, pin = Pin.matches) ∧
    (∀ (site : Site) (own : String) (released : Option (List String)) (holds : Option Bool)
        (rules : List (List Status)), exitCode (rules.map ruleStatus) = 0 →
      ∀ checks ∈ rules, provenMergeStatus site (age own released) holds ∈ checks →
        site = Site.github ∧ holds = some true ∧ ∃ mine tags, tagVersion own = some mine ∧ released = some tags ∧
          ∀ tag ∈ tags, ∃ theirs, tagVersion tag = some theirs ∧ newer theirs mine = false) ∧
    (∀ rules : List (List (List (Option Status)) × List Status),
      exitCode (rules.map fun rule => joinedStatus rule.1 rule.2) = 0 →
        ∀ rule ∈ rules, (rule.1 ≠ [] ∨ rule.2 ≠ []) ∧
          (∀ run ∈ rule.1, run ≠ [] ∧
            ∀ check ∈ run, check ≠ some Status.fail ∧ check ≠ some Status.notRun) ∧
          ((∃ run ∈ rule.1, none ∈ run) → rule.2 ≠ []) ∧
            ∀ status ∈ rule.2, status ≠ Status.fail ∧ status ≠ Status.notRun) ∧
    (∀ (named : List String) (commit main : Option String) (runs : List SystemRun),
      systemsStatus named commit main runs = Status.pass →
        runs ≠ [] ∧
          (∀ run ∈ runs, run.isWhole = true ∧
            (∃ judged, run.commit = some judged ∧ commit = some judged) ∧
              ∃ beside, run.main = some beside ∧ main = some beside) ∧
          ∀ system ∈ named, ∃ run ∈ runs, run.system = system) ∧
    (∀ (results : List Status) (left named : Nat), systemCode results left named = 0 →
      (∀ status ∈ results, status ≠ Status.fail ∧ status ≠ Status.notRun) ∧
        (0 < left → 2 ≤ named)) := by
  refine ⟨exit_clean, rules_clean, tool_clean,
    fun language tracked pin own mains main passed => ?_,
    fun pin own mains passed => ?_, files_kept, fun project facts passed => ?_,
    fun results tests known all =>
      exit_clean results (by simp [exitCode, stage_clean _ _ known all]),
    pin_matches, pins_match, merge_held, joined_clean, every_system, system_clean⟩
  · obtain ⟨pinned, ran⟩ := tool_clean language tracked pin _ passed
    obtain ⟨own_clean, mains_clean⟩ := both_clean _ _ ran
    obtain ⟨found, old, own_known, main_known, own_none⟩ := lint_clean _ _ own_clean
    obtain ⟨other, same, mains_known, main_same, mains_none⟩ := lint_clean _ _ mains_clean
    cases main_known.symm.trans main_same
    exact ⟨pinned, old, main_known, ⟨found, own_known, own_none⟩, other, mains_known, mains_none⟩
  · obtain ⟨pinned, ran⟩ := ran_clean pin _ passed
    obtain ⟨own_clean, mains_clean⟩ := both_clean _ _ ran
    exact ⟨pinned, secrets_clean own own_clean, secrets_clean mains mains_clean⟩
  · obtain ⟨_, _, pinned, own, mains⟩ := layer_clean project facts passed
    refine ⟨pinned, ?_, ?_⟩
    · rcases has : facts.mains with _ | mains
      · simp [keptRun, has] at mains
      · rfl
    · rcases own_clean facts own with ⟨_, here⟩ | ⟨⟨waiting, there⟩, found⟩
      · exact .inl here
      · have named := waits_named _ _ _ waiting
        exact .inr ⟨named.1, named.2, there, found⟩
