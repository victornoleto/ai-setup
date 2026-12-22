---
name: test-driven-development
description: Use when implementing any feature or bugfix, before writing implementation code
---

# Test-Driven Development

Write the test, watch it fail, write the minimum that makes it pass. A test you never saw fail proves nothing: it may check the
wrong thing, or nothing at all.

It applies to features, bug fixes, refactoring and behavior changes. Throwaway prototypes, generated code and configuration
files are out.

## The cycle

**Red.** One test for one behavior, with a name that says the behavior. Exercise real code and mock only what you can't run.
Run it. It has to fail on the assertion, for the reason you expected. An error (typo, missing import) is not red yet. A pass
means the behavior already exists or the test doesn't check it.

**Green.** The simplest code that passes: no extra option, no refactor next door. Run the test again, then the project's whole
suite (bare `pytest`, `npm test`, `cargo test`, whatever the repo uses), even when the task named one test file: the task
bounds what you deliver, not what you verify. Fix what you broke. A failure you didn't cause goes in your report by name.

**Refactor.** Only on green: duplication, names, extraction. No new behavior.

Then the next behavior.

## Bugs

Reproduce the bug in a test first. The test that fails today is the proof that the fix works and the guard against it coming
back.

## If the code came first

Set it aside (`git stash`), write the test from the requirement and see it fail, then bring the code back. A test written while
looking at the code checks what you built, not what was asked.

## When it is hard to test

- Hard to test usually means hard to use: simplify the interface.
- Everything needs a mock: the code is too coupled, so inject the dependency.
- Not sure where to start: write the assertion first, for the API you wish existed.

Before writing or changing a test, read [writing-good-tests.md](writing-good-tests.md).
