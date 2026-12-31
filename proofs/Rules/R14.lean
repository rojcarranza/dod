import Rules.Acceptance
-- No proof uses it. The cases do, and `scripts/proofs.sh` builds only what a proof imports.
import Rules.AcceptanceCase

/-
R14: what was asked for passes only when every acceptance line of the change's issue names a test
that ran and passed.
Covers `is_named`, `named`, `line_status`, `issue_status`, `issues_status` and `asked_status` in
`crates/core/src/acceptance.rs`. The rule passes only when it is known which issues the change names,
there is one or more, the text of each was read, each has an acceptance line, and each line names a
test that ran, where every test of that name passed. A gate that holds the rule passes no sooner,
whatever its other rules say. A name is a test's whole name or the end of one, from the start of a
word on. A change with no issue, an issue with no acceptance line, a line with no test, a named test
that failed, and one that no layer ran all read as fail. An issue that could not be read, as with no
network, reads as not run where nothing else is at fault. dod reads the issues of a project on GitHub alone:
on any other host the rule reads as not run, and never as a pass. The proof takes the issues' lines and the
runners' reports as given: that dod reads them rightly is shown by the samples in
`crates/dod/tests/e2e_asked.rs`.
-/
open Judge

/-- Whether a test did what its layer asks of one. -/
def Sound (ran : RanTest) : Prop :=
  ran.test.passed = true ∧ (ran.layer = Layer.property → 256 ≤ ran.test.cases) ∧
    (ran.layer = Layer.fuzz → 0 < ran.test.cases)

/-- Whether a test of this name ran, and every one of this name passed. -/
def HasPassed (name : String) (ran : List RanTest) : Prop :=
  (∃ test ∈ ran, isNamed test.name name = true) ∧
    ∀ test ∈ ran, isNamed test.name name = true → Sound test

/-- What the rule asks of a change: one issue or more, each read, with a line or more, of which each
names a test that ran and passed. -/
def Met (issues : Option (List (Option Lines))) (ran : List RanTest) : Prop :=
  ∃ known, issues = some known ∧ known ≠ [] ∧ ∀ issue ∈ known,
    ∃ lines, issue = some lines ∧ lines ≠ [] ∧ ∀ line ∈ lines,
      ∃ name, line = some name ∧ HasPassed name ran

theorem sound_iff (ran : RanTest) : isSound ran.layer ran.test = true ↔ Sound ran := by
  unfold isSound Sound
  cases ran.test.passed <;> cases ran.layer <;> simp [fewestInputs, Nat.succ_le_iff]

theorem named_passed (name : String) (ran : List RanTest) :
    named name ran = .passed ↔ HasPassed name ran := by
  unfold named HasPassed
  constructor
  · intro passed
    dsimp only at passed
    split at passed
    · contradiction
    · rename_i some_ran
      split at passed
      · rename_i sound
        constructor
        · simpa using some_ran
        · intro test member is
          exact (sound_iff test).mp (List.all_eq_true.mp sound test (List.mem_filter.mpr ⟨member, is⟩))
      · contradiction
  · rintro ⟨⟨test, member, is⟩, sound⟩
    have inside : test ∈ ran.filter (fun test => isNamed test.name name) :=
      List.mem_filter.mpr ⟨member, is⟩
    have all : (ran.filter (fun test => isNamed test.name name)).all
        (fun ran => isSound ran.layer ran.test) = true :=
      List.all_eq_true.mpr fun other within =>
        (sound_iff other).mpr (sound other (List.mem_filter.mp within).1 (List.mem_filter.mp within).2)
    dsimp only
    rw [ite_eq_right (by simpa using List.ne_nil_of_mem inside), ite_eq_left all]

/-- A rule passes only when none of its checks reads as fail or not run. -/
theorem rule_pass (checks : List Status) (passed : ruleStatus checks = .pass) :
    Status.fail ∉ checks ∧ Status.notRun ∉ checks := by
  unfold ruleStatus at passed
  by_cases failed : Status.fail ∈ checks
  · simp [failed] at passed
  · by_cases missed : Status.notRun ∈ checks
    · simp [failed, missed] at passed
    · exact ⟨failed, missed⟩

theorem rule_fail (checks : List Status) (member : Status.fail ∈ checks) :
    ruleStatus checks = .fail := by
  simp [ruleStatus, member]

theorem line_only (line : Option String) (ran : List RanTest) (isWhole : Bool) :
    lineStatus line ran isWhole = .pass ∨ lineStatus line ran isWhole = .fail ∨
      lineStatus line ran isWhole = .notRun := by
  unfold lineStatus
  cases isWhole <;> split <;> simp

theorem line_pass (line : Option String) (ran : List RanTest) (isWhole : Bool)
    (passed : lineStatus line ran isWhole = .pass) : ∃ name, line = some name ∧ HasPassed name ran := by
  cases line with
  | none => simp [lineStatus] at passed
  | some name =>
    refine ⟨name, rfl, (named_passed name ran).mp ?_⟩
    unfold lineStatus at passed
    cases became : named name ran <;> simp [became] at passed ⊢
    cases isWhole <;> simp at passed

theorem rule_only (checks : List Status)
    (only : ∀ status ∈ checks, status = .pass ∨ status = .fail ∨ status = .notRun) :
    ruleStatus checks = .pass ∨ ruleStatus checks = .fail ∨ ruleStatus checks = .notRun := by
  have kept : Status.doesNotApply ∉ checks := fun member => by
    rcases only _ member with is | is | is <;> contradiction
  have judged : Status.stated ∉ checks := fun member => by
    rcases only _ member with is | is | is <;> contradiction
  unfold ruleStatus
  by_cases failed : Status.fail ∈ checks <;> by_cases missed : Status.notRun ∈ checks <;>
    by_cases passed : Status.pass ∈ checks <;> simp [failed, missed, passed, kept, judged]

theorem issue_only (lines : Option Lines) (ran : List RanTest) (isWhole : Bool) :
    issueStatus lines ran isWhole = .pass ∨ issueStatus lines ran isWhole = .fail ∨
      issueStatus lines ran isWhole = .notRun := by
  unfold issueStatus
  split
  · simp
  · split
    · simp
    · refine rule_only _ fun status member => ?_
      obtain ⟨line, _, rfl⟩ := List.mem_map.mp member
      exact line_only line ran isWhole

/-- What was asked for is judged for every change: it is never set aside, and never only stated. -/
theorem asked_only (issues : Option (List (Option Lines))) (ran : List RanTest) (isWhole : Bool) :
    issuesStatus issues ran isWhole = .pass ∨ issuesStatus issues ran isWhole = .fail ∨
      issuesStatus issues ran isWhole = .notRun := by
  unfold issuesStatus
  split
  · simp
  · split
    · simp
    · refine rule_only _ fun status member => ?_
      obtain ⟨issue, _, rfl⟩ := List.mem_map.mp member
      exact issue_only issue ran isWhole

theorem passes (checks : List Status) (passed : ruleStatus checks = .pass)
    (only : ∀ status ∈ checks, status = .pass ∨ status = .fail ∨ status = .notRun) :
    ∀ status ∈ checks, status = .pass := by
  have none := rule_pass checks passed
  intro status member
  rcases only status member with is | is | is
  · exact is
  · exact absurd (is ▸ member) none.1
  · exact absurd (is ▸ member) none.2

theorem issue_pass (issue : Option Lines) (ran : List RanTest) (isWhole : Bool)
    (passed : issueStatus issue ran isWhole = .pass) :
    ∃ lines, issue = some lines ∧ lines ≠ [] ∧ ∀ line ∈ lines,
      ∃ name, line = some name ∧ HasPassed name ran := by
  unfold issueStatus at passed
  split at passed
  · contradiction
  · rename_i lines
    split at passed
    · contradiction
    · rename_i some_line
      refine ⟨lines, rfl, by simpa using some_line, fun line member => line_pass line ran isWhole ?_⟩
      refine passes _ passed ?_ _ (List.mem_map.mpr ⟨line, member, rfl⟩)
      intro status inside
      obtain ⟨line, _, rfl⟩ := List.mem_map.mp inside
      exact line_only line ran isWhole

theorem asked_pass (issues : Option (List (Option Lines))) (ran : List RanTest) (isWhole : Bool)
    (passed : issuesStatus issues ran isWhole = .pass) : Met issues ran := by
  unfold issuesStatus at passed
  split at passed
  · contradiction
  · rename_i known
    split at passed
    · contradiction
    · rename_i some_issue
      refine ⟨known, rfl, by simpa using some_issue, fun issue member =>
        issue_pass issue ran isWhole ?_⟩
      refine passes _ passed ?_ _ (List.mem_map.mpr ⟨issue, member, rfl⟩)
      intro status inside
      obtain ⟨issue, _, rfl⟩ := List.mem_map.mp inside
      exact issue_only issue ran isWhole

theorem issue_fails (lines : Lines) (ran : List RanTest) (isWhole : Bool) (line : Option String)
    (member : line ∈ lines) (failed : lineStatus line ran isWhole = .fail) :
    issueStatus (some lines) ran isWhole = .fail := by
  unfold issueStatus
  have some_line : lines.isEmpty = false := by simpa using List.ne_nil_of_mem member
  simp only [some_line, Bool.false_eq_true, ite_false]
  exact rule_fail _ (List.mem_map.mpr ⟨line, member, failed⟩)

theorem asked_fails (known : List (Option Lines)) (ran : List RanTest) (isWhole : Bool)
    (issue : Option Lines) (member : issue ∈ known) (failed : issueStatus issue ran isWhole = .fail) :
    issuesStatus (some known) ran isWhole = .fail := by
  unfold issuesStatus
  have some_issue : known.isEmpty = false := by simpa using List.ne_nil_of_mem member
  simp only [some_issue, Bool.false_eq_true, ite_false]
  exact rule_fail _ (List.mem_map.mpr ⟨issue, member, failed⟩)

/-- A name that a line gives is the end of the test's own, and starts where a word does. -/
theorem named_end (test name : String) (is : isNamed test name = true) :
    ∃ before, test.toList = before ++ name.toList ∧
      (before = [] ∨ ∃ mark ∈ [' ', ':', '/'], before.getLast? = some mark) := by
  have parts : test.toList = test.toList.takeWhile (· != ' ') ++ test.toList.dropWhile (· != ' ') :=
    (List.takeWhile_append_dropWhile).symm
  unfold isNamed ownName at is
  cases rest : test.toList.dropWhile (· != ' ') with
  | nil =>
    simp only [rest, Bool.or_eq_true, Bool.and_eq_true, beq_iff_eq, List.isSuffixOf_iff_suffix] at is
    rcases is with (is | is) | ⟨⟨before, is⟩, _⟩
    · exact ⟨[], by simp [is], .inl rfl⟩
    · exact ⟨[], by simp [is], .inl rfl⟩
    · exact ⟨before ++ ['/'], by simp [← is], .inr ⟨'/', by simp, by simp⟩⟩
  | cons first own =>
    have space : first = ' ' := by
      have head := List.head?_dropWhile_not (· != ' ') test.toList
      rw [rest] at head
      simpa using head
    subst space
    rw [rest] at parts
    simp only [rest, Bool.or_eq_true, Bool.and_eq_true, beq_iff_eq, List.isSuffixOf_iff_suffix] at is
    rcases is with (is | is) | ⟨⟨before, is⟩, _⟩
    · exact ⟨[], by simp [is], .inl rfl⟩
    · refine ⟨test.toList.takeWhile (· != ' ') ++ [' '], ?_, .inr ⟨' ', by simp, by simp⟩⟩
      rw [← is]
      simpa using parts
    · refine ⟨(test.toList.takeWhile (· != ' ') ++ ' ' :: before) ++ [':', ':'], ?_,
        .inr ⟨':', by simp, by rw [List.getLast?_append]; rfl⟩⟩
      rw [← is] at parts
      simpa using parts

/-- A pass comes from GitHub alone. -/
theorem here (site : Site) (issues : Option (List (Option Lines))) (ran : List RanTest)
    (isWhole : Bool) (passed : askedStatus site issues ran isWhole = .pass) :
    site = .github ∧ Met issues ran := by
  cases site
  · exact ⟨rfl, asked_pass issues ran isWhole passed⟩
  · simp [askedStatus] at passed

theorem R14 :
    (∀ (site : Site) (issues : Option (List (Option Lines))) (ran : List RanTest) (isWhole : Bool),
      askedStatus site issues ran isWhole = Status.pass → site = Site.github ∧ Met issues ran) ∧
    (∀ (site : Site) (issues : Option (List (Option Lines))) (ran : List RanTest) (isWhole : Bool)
        (others : List Status),
      exitCode (askedStatus site issues ran isWhole :: others) = 0 →
        site = Site.github ∧ Met issues ran) ∧
    (∀ (test name : String), isNamed test name = true →
      ∃ before, test.toList = before ++ name.toList ∧
        (before = [] ∨ ∃ mark ∈ [' ', ':', '/'], before.getLast? = some mark)) ∧
    (∀ (ran : List RanTest) (isWhole : Bool), askedStatus .github (some []) ran isWhole = Status.fail) ∧
    (∀ (known : List (Option Lines)) (ran : List RanTest) (isWhole : Bool),
      some [] ∈ known → askedStatus .github (some known) ran isWhole = Status.fail) ∧
    (∀ (known : List (Option Lines)) (lines : Lines) (ran : List RanTest) (isWhole : Bool),
      some lines ∈ known → none ∈ lines → askedStatus .github (some known) ran isWhole = Status.fail) ∧
    (∀ (known : List (Option Lines)) (lines : Lines) (name : String) (ran : List RanTest)
        (isWhole : Bool),
      some lines ∈ known → some name ∈ lines →
        (∃ test ∈ ran, isNamed test.name name = true ∧ ¬ Sound test) →
          askedStatus .github (some known) ran isWhole = Status.fail) ∧
    (∀ (known : List (Option Lines)) (lines : Lines) (name : String) (ran : List RanTest),
      some lines ∈ known → some name ∈ lines → (∀ test ∈ ran, isNamed test.name name = false) →
        askedStatus .github (some known) ran true = Status.fail) ∧
    (∀ (ran : List RanTest) (isWhole : Bool), askedStatus .github none ran isWhole = Status.notRun) ∧
    (∀ (known : List (Option Lines)) (ran : List RanTest) (isWhole : Bool),
      none ∈ known → (∀ issue ∈ known, issueStatus issue ran isWhole ≠ Status.fail) →
        askedStatus .github (some known) ran isWhole = Status.notRun) ∧
    (∀ (issues : Option (List (Option Lines))) (ran : List RanTest) (isWhole : Bool),
      askedStatus .elsewhere issues ran isWhole = Status.notRun) := by
  refine ⟨here, ?_, named_end, fun _ _ => rfl, ?_, ?_, ?_, ?_, fun _ _ => rfl, ?_,
    fun _ _ _ => rfl⟩
  · intro site issues ran isWhole others passed
    refine here site issues ran isWhole ?_
    cases site
    · show issuesStatus issues ran isWhole = .pass
      rcases asked_only issues ran isWhole with is | is | is
      · exact is
      all_goals simp [askedStatus, exitCode, done, passing, is] at passed
    · simp [askedStatus, exitCode, done, passing] at passed
  · exact fun known ran isWhole member => asked_fails known ran isWhole _ member rfl
  · exact fun known lines ran isWhole issue line =>
      asked_fails known ran isWhole _ issue (issue_fails lines ran isWhole _ line rfl)
  · rintro known lines name ran isWhole issue line ⟨test, member, is, unsound⟩
    refine asked_fails known ran isWhole _ issue (issue_fails lines ran isWhole _ line ?_)
    unfold lineStatus
    cases became : named name ran with
    | passed => exact absurd (((named_passed name ran).mp became).2 test member is) unsound
    | failed => simp [became]
    | missing =>
      unfold named at became
      dsimp only at became
      split at became
      · rename_i nobody
        have inside : test ∈ ran.filter (fun test => isNamed test.name name) :=
          List.mem_filter.mpr ⟨member, is⟩
        simp only [List.isEmpty_iff] at nobody
        rw [nobody] at inside
        contradiction
      · split at became <;> contradiction
  · intro known lines name ran issue line nobody
    refine asked_fails known ran true _ issue (issue_fails lines ran true _ line ?_)
    have empty : ran.filter (fun test => isNamed test.name name) = [] :=
      List.filter_eq_nil_iff.mpr fun test member => by simp [nobody test member]
    have became : named name ran = .missing := by simp only [named, empty, List.isEmpty_nil, ite_true]
    simp [lineStatus, became]
  · intro known ran isWhole unread fine
    show issuesStatus (some known) ran isWhole = .notRun
    unfold issuesStatus
    have some_issue : known.isEmpty = false := by simpa using List.ne_nil_of_mem unread
    simp only [some_issue, Bool.false_eq_true, ite_false]
    have missed : Status.notRun ∈ known.map (fun lines => issueStatus lines ran isWhole) :=
      List.mem_map.mpr ⟨none, unread, rfl⟩
    have unfailed : Status.fail ∉ known.map (fun lines => issueStatus lines ran isWhole) := by
      intro failed
      obtain ⟨issue, member, is⟩ := List.mem_map.mp failed
      exact fine issue member is
    simp [ruleStatus, missed, unfailed]
