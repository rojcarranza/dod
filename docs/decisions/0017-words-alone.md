# 0017 A change of words alone quotes the words it adds or removes

Status: accepted
Date: 2027-01-02

## Context

What was asked for wants each acceptance line of a change's issue to name a test that ran and passed.
A change of words alone, such as one instruction line, has nothing a test can run.
So such a change was refused, or its issue named a test that shows nothing of it.
dod's own issues for documents did the second, and its first pilot met the first.

## Options considered

| Option | Gets | Gives up |
|---|---|---|
| In a change of Markdown files alone, a line may quote the words that the change adds to or removes from a file it names, and dod looks for them | A check of what was asked, which dod runs itself. No test to keep | It shows that the words are there, and not that they are right. One more form of line to learn |
| The change brings a test that reads the words | No change to dod or to the rule | Each sentence leaves a test behind, which only says the sentence a second time and breaks when it is reworded |
| The rule does not apply to a change of Markdown files alone | Nothing to write in the issue | Nothing checks what was asked, and a change that did none of it passes |
| A line may say that no test can show it | Works for any change | A line the project writes about itself proves nothing ([RUN-1](../PRD.md)), so it reads as stated and the project is never done |

## Decision

The first. [design/checks.md](../design/checks.md#a-change-of-words-alone) says how dod decides it.

## Consequences

- Rule R14 of the [design](../ARCHITECTURE.md#101-rules-to-prove) names this second kind of line.
- A change that touches any other file gains nothing: each of its lines still names a test.
- An issue that asks for a program to do something can be answered by words about it. The change then shows words alone, which its reader sees.
- Until the piece that builds this is done, dod accepts tests alone, which the new rule allows.

## How we will check that it holds

The proof of R14, and samples on both sides: words that the change adds or removes, words that main's file held already, words in another file, and the same lines in a change that also holds code.
