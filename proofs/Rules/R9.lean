import Rules.R3
import Rules.R14
import Rules.Exceptions
-- No proof uses it. The cases do, and `scripts/proofs.sh` builds only what a proof imports.
import Rules.ExceptionCase

/-
R9: a rule is set aside only when the condition it names holds on the tracked files or on the
change. The rules built so far are Types, whose condition is that no file in Rust, Python or Java is
tracked, Format and Lint, whose condition is that no file in Rust, Shell, Python or Java is, Files,
Secrets and What was asked for, which name no condition and so are never set aside, Tests run, whose condition is that no
tracked file is code, with a condition of its own for the smoke and the contract tests in it,
Release, whose condition is that no version file is tracked, on main or in the change, Coverage,
whose condition is that the change adds no line of executable code, Honest tests, whose condition is
that no tracked file is code, Fixes bring tests, whose condition is that the change touches no code,
and Exceptions, which names no condition.
Covers `tool_status`, `lint_status`, `rule_status`, `secret_status`, `files_status`, `layer_status`,
which judges one layer of Tests run, and `release_status` in `crates/core/src/lib.rs`, `applies` in
`crates/core/src/kinds.rs`, `coverage_status` in `crates/core/src/coverage.rs`, `asked_status` in
`crates/core/src/acceptance.rs`, and `honest_tests_status`, `fixes_status` and `exceptions_status` in
`crates/core/src/exceptions.rs`: a check of a tool is set aside only when no tracked file is in
its language, a rule only when one of its checks is and each of the others is too or is a stated
line, and so Format, with a check for each language, and Lint, with one for Rust and two for each of
Shell, Python and Java, only when every tracked file is in none of them, and Types, with one for each
of Rust, Python and Java, only when every tracked file is in none of those; a layer only when no tracked file is code, but for
these: a smoke test also when every package is known, none has a program or may go to a registry, by
the change or by main, and no script starts with `#!`, the contract test of a library also when
every package is known and none with a library may go there, and that of a program also when none
has a program and no script starts with `#!`; Release only when main's files are known and neither
side tracks a version file; Coverage only when the change is known, dod reads no statement in any
line of it, and either the pinned tool left its file and that holds none of them, or each line is a
comment; Honest tests only when no tracked file is code; Fixes bring tests only when the change is
known and no file it touches is code; and Exceptions never.
-/
open Judge

theorem R9 :
    (∀ (language : Language) (tracked : List File) (pin : Pin) (run : Option ToolRun),
      toolStatus language tracked pin run = Status.doesNotApply →
        ∀ file ∈ tracked, language.holds file = false) ∧
    (∀ (language : Language) (tracked : List File) (pin : Pin)
        (own mains main : Option (List Finding)),
      lintStatus language tracked pin own mains main = Status.doesNotApply →
        ∀ file ∈ tracked, language.holds file = false) ∧
    (∀ checks : List Status, ruleStatus checks = Status.doesNotApply →
      Status.doesNotApply ∈ checks ∧
        ∀ status ∈ checks, status = Status.doesNotApply ∨ status = Status.stated) ∧
    (∀ (tracked : List File) (rustPin shellPin pythonPin javaPin : Pin)
        (rustRun shellRun pythonRun javaRun : Option ToolRun),
      ruleStatus [toolStatus .rust tracked rustPin rustRun,
        toolStatus .shell tracked shellPin shellRun,
        toolStatus .python tracked pythonPin pythonRun,
        toolStatus .java tracked javaPin javaRun] = Status.doesNotApply →
          ∀ file ∈ tracked, ∀ language : Language, language.holds file = false) ∧
    (∀ (tracked : List File) (clippy shellcheck shfmt ruff python pmd checkstyle : Pin)
        (a b c d e f g h i j k l m n o p q r s t u : Option (List Finding)),
      ruleStatus [lintStatus .rust tracked clippy a b c, lintStatus .shell tracked shellcheck d e f,
        lintStatus .shell tracked shfmt g h i, lintStatus .python tracked ruff j k l,
        lintStatus .python tracked python m n o, lintStatus .java tracked pmd p q r,
        lintStatus .java tracked checkstyle s t u] = Status.doesNotApply →
          ∀ file ∈ tracked, ∀ language : Language, language.holds file = false) ∧
    (∀ (tracked : List File) (rustPin pythonPin javaPin : Pin)
        (rustRun pythonRun javaRun : Option ToolRun),
      ruleStatus [toolStatus .rust tracked rustPin rustRun,
        toolStatus .python tracked pythonPin pythonRun,
        toolStatus .java tracked javaPin javaRun] = Status.doesNotApply →
          ∀ file ∈ tracked, Language.rust.holds file = false ∧ Language.python.holds file = false ∧
            Language.java.holds file = false) ∧
    (∀ (pin : Pin) (own mains : Option (List Version)),
      secretStatus pin own mains ≠ Status.doesNotApply) ∧
    (∀ files : Option (List (Held × Option Held)), filesStatus files ≠ Status.doesNotApply) ∧
    (∀ (tracked : List String) (mains : Option (List String)) (change : Option (List Release))
        (main : List Given),
      releaseStatus tracked mains change main = Status.doesNotApply →
        ∃ names, mains = some names ∧ ∀ path ∈ tracked ++ names, isVersionFile path = false) ∧
    (∀ (project : Tracked) (facts : LayerFacts),
      layerStatus project facts = Status.doesNotApply →
        (∀ is_code ∈ project.code, is_code = false) ∨
          ∃ packages, project.packages = some packages ∧
            (facts.layer = Layer.libraryContract ∧ (∀ package ∈ packages,
                package.hasLibrary = true →
                  package.isPublished = false ∧ package.isPublishedOnMain = false) ∨
              (∀ is_script ∈ project.scripts, is_script = false) ∧
                (∀ package ∈ packages, package.hasProgram = false) ∧
                  (facts.layer = Layer.programContract ∨
                    facts.layer = Layer.smoke ∧ ∀ package ∈ packages,
                      package.isPublished = false ∧ package.isPublishedOnMain = false))) ∧
    (∀ (pin : Pin) (files : Option (List Covered)) (isMeasured : Bool),
      coverageStatus pin files isMeasured = Status.doesNotApply →
        ∃ known, files = some known ∧
          (∀ file ∈ known, ∀ line ∈ file.changed, ¬ IsCode line file.hits) ∧
          (pin = Pin.matches ∧ isMeasured = true ∨ ∀ file ∈ known, file.changed = [])) ∧
    (∀ (site : Site) (issues : Option (List (Option Lines))) (ran : List RanTest) (isWhole : Bool),
      askedStatus site issues ran isWhole ≠ Status.doesNotApply) ∧
    (∀ (code : List Bool) (markers : Option Nat) (skips : Option (List ExceptionState)),
      honestTestsStatus code markers skips = Status.doesNotApply → ∀ is_code ∈ code, is_code = false) ∧
    (∀ touched : Option (List Bool), fixesStatus touched = Status.doesNotApply →
      ∃ files, touched = some files ∧ ∀ is_code ∈ files, is_code = false) ∧
    (∀ silenced : Option (List ExceptionState),
      exceptionsStatus silenced ≠ Status.doesNotApply) := by
  have always : ∀ silenced : Option (List ExceptionState),
      exceptionsStatus silenced ≠ Status.doesNotApply := by
    intro silenced
    unfold exceptionsStatus
    split
    · decide
    · split <;> decide
  have no_code : ∀ code : List Bool, ¬ code.any id = true → ∀ is_code ∈ code, is_code = false := by
    intro code none is_code member
    cases is_code
    · rfl
    · exact absurd (List.any_eq_true.mpr ⟨true, member, rfl⟩) none
  have applies : ∀ (pin : Pin) (run : Option ToolRun), ranStatus pin run ≠ Status.doesNotApply := by
    intro pin run
    unfold ranStatus
    split
    · split <;> decide
    · decide
  have tool : ∀ (language : Language) (tracked : List File) (pin : Pin) (run : Option ToolRun),
      toolStatus language tracked pin run = Status.doesNotApply →
        ∀ file ∈ tracked, language.holds file = false := by
    intro language tracked pin run aside file member
    unfold toolStatus at aside
    split at aside
    · exact absurd aside (applies pin run)
    · rename_i none
      cases held : language.holds file
      · rfl
      · exact absurd (List.any_eq_true.mpr ⟨file, member, held⟩) none
  have ran : ∀ (language : Language) (tracked : List File) (pin : Pin) (run : Option ToolRun),
      toolStatus language tracked pin run ≠ Status.stated := by
    intro language tracked pin run
    unfold toolStatus ranStatus
    split
    · split
      · split <;> simp
      · simp
    · simp
  have rule : ∀ checks : List Status, ruleStatus checks = Status.doesNotApply →
      Status.doesNotApply ∈ checks ∧
        ∀ status ∈ checks, status = Status.doesNotApply ∨ status = Status.stated := by
    intro checks aside
    unfold ruleStatus at aside
    by_cases failed : Status.fail ∈ checks <;> by_cases missed : Status.notRun ∈ checks <;>
      by_cases passed : Status.pass ∈ checks <;> by_cases held : Status.doesNotApply ∈ checks <;>
        by_cases stated : Status.stated ∈ checks <;>
          simp [failed, missed, stated, passed, held] at aside
    all_goals
      refine ⟨held, fun status member => ?_⟩
      cases status <;> first | contradiction | simp
  have part : ∀ parts : List Part, partsStatus parts ≠ Status.doesNotApply := by
    intro parts
    unfold partsStatus
    split
    · simp
    · split <;> simp
  have release : ∀ releases : List Release,
      ruleStatus (releases.map (fun release => partsStatus release.parts)) ≠ Status.doesNotApply := by
    intro releases aside
    obtain ⟨one, _, is⟩ := List.mem_map.mp (rule _ aside).1
    exact part _ is
  have alone : ∀ (language : Language) (tracked : List File) (pin : Pin) (run : Option ToolRun)
      (checks : List Status), ruleStatus checks = Status.doesNotApply →
        toolStatus language tracked pin run ∈ checks → ∀ file ∈ tracked, language.holds file = false := by
    intro language tracked pin run checks aside member
    rcases (rule _ aside).2 _ member with is | is
    · exact tool _ _ _ _ is
    · exact absurd is (ran _ _ _ _)
  refine ⟨tool, fun language tracked pin own mains main => tool language tracked pin _, rule, ?_, ?_, ?_,
    fun pin own mains => applies pin _, fun files => ?_, ?_, ?_, ?_,
    fun site issues ran isWhole aside => ?_, ?_, ?_, always⟩
  · intro tracked rustPin shellPin pythonPin javaPin rustRun shellRun pythonRun javaRun aside file member
      language
    cases language
    · exact alone .rust tracked rustPin rustRun _ aside (by simp) file member
    · exact alone .shell tracked shellPin shellRun _ aside (by simp) file member
    · exact alone .python tracked pythonPin pythonRun _ aside (by simp) file member
    · exact alone .java tracked javaPin javaRun _ aside (by simp) file member
  · intro tracked clippy shellcheck shfmt ruff python pmd checkstyle a b c d e f g h i j k l m n o p q r
      s t u aside file member language
    cases language
    · exact alone .rust tracked clippy _ _ aside (.head _) file member
    · exact alone .shell tracked shellcheck _ _ aside (.tail _ (.head _)) file member
    · exact alone .python tracked ruff _ _ aside (.tail _ (.tail _ (.tail _ (.head _)))) file member
    · exact alone .java tracked pmd _ _ aside
        (.tail _ (.tail _ (.tail _ (.tail _ (.tail _ (.head _)))))) file member
  · intro tracked rustPin pythonPin javaPin rustRun pythonRun javaRun aside file member
    exact ⟨alone .rust tracked rustPin rustRun _ aside (by simp) file member,
      alone .python tracked pythonPin pythonRun _ aside (by simp) file member,
      alone .java tracked javaPin javaRun _ aside (by simp) file member⟩
  · unfold filesStatus
    split
    · decide
    · split <;> decide
  · intro tracked mains change main aside
    unfold releaseStatus at aside
    split at aside
    · contradiction
    · rename_i names
      split at aside
      · split at aside
        · contradiction
        · dsimp only at aside
          split at aside
          · contradiction
          · exact absurd aside (release _)
      · rename_i none
        refine ⟨names, rfl, fun path member => ?_⟩
        cases version : isVersionFile path
        · rfl
        · exact absurd (List.any_eq_true.mpr ⟨path, member, version⟩) none
  · intro project facts aside
    have never : ∀ flags : List Bool, true ∉ flags → ∀ flag ∈ flags, flag = false := by
      intro flags none flag member
      cases flag
      · rfl
      · exact absurd member none
    unfold layerStatus at aside
    split at aside
    · contradiction
    · rename_i unneeded
      unfold Judge.applies at unneeded
      by_cases code : true ∈ project.code
      · refine .inr ?_
        rcases known : project.packages with _ | packages <;>
          cases layer : facts.layer <;>
            by_cases script : true ∈ project.scripts <;>
              simp [code, layer, script, known, Package.ships] at unneeded ⊢
        · exact ⟨fun package member => (unneeded package member).1,
            fun package member => (unneeded package member).2⟩
        · exact unneeded
        · exact unneeded
        · exact unneeded
      · exact .inl (never _ code)
    · split at aside
      · contradiction
      · exact absurd aside (applies facts.pin _)
  · intro pin files isMeasured aside
    unfold coverageStatus at aside
    split at aside
    · contradiction
    · rename_i known
      split at aside
      · exact absurd aside (applies pin _)
      · rename_i none
        split at aside
        · rename_i sure
          refine ⟨known, rfl, fun file in_files line in_file code => none ?_, by simpa using sure⟩
          refine List.any_eq_true.mpr ⟨file, in_files, List.any_eq_true.mpr ⟨line, in_file, ?_⟩⟩
          rcases code with code | ⟨times, member⟩
          · simp [Covered.holdsCode, code]
          · cases found : file.hits.of line.line
            · exact absurd member (hit_lacks _ _ found _)
            · simp [Covered.holdsCode, found]
        · contradiction
  · cases site
    · change issuesStatus issues ran isWhole = _ at aside
      rcases asked_only issues ran isWhole with is | is | is <;> rw [is] at aside <;> contradiction
    · contradiction
  · intro code markers skips aside
    unfold honestTestsStatus at aside
    split at aside
    · split at aside
      · contradiction
      · exact absurd aside (always skips)
      · contradiction
    · rename_i none
      exact no_code code none
  · intro touched aside
    unfold fixesStatus at aside
    split at aside
    · contradiction
    · rename_i files
      split at aside
      · contradiction
      · rename_i none
        exact ⟨files, rfl, no_code files none⟩
