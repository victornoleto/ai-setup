---
name: systematic-debugging
description: Use for any bug, test failure or unexpected behavior, before proposing a fix
---

# Systematic Debugging

Find the root cause, then fix it there. A change that makes the symptom go away without explaining it hides the bug and
usually moves it somewhere else.

## 1. Find the root cause

1. **Read the whole error**: message, stack trace, line numbers, and the warnings above it.
2. **Reproduce it** with exact steps. If you can't yet, gather more data instead of guessing.
3. **Check what changed**: diff, recent commits, dependencies, config, environment.
4. **Several components** (CI → build → signing, API → service → database): log what enters and what leaves each boundary, run
   once, and let the output show which one fails. Then dig into that one.
5. **Bad value deep in the stack**: trace it back to where it was born, with `root-cause-tracing.md`.

## 2. Compare with something that works

Find similar working code in the same codebase, or the reference implementation, and read it in full. List every difference,
including the ones that look irrelevant.

## 3. Test one hypothesis

State it: "X is the cause because Y". Make the smallest change that would prove it wrong, one variable at a time. If it was
wrong, undo that change before trying the next one.

## 4. Fix

1. Write a test that fails because of the bug (`test-driven-development`), or a one-off script where there is no test
   framework.
2. Make one change, at the source. Leave unrelated improvements out.
3. Run that test, the project's suite and the original reproduction.

**After three failed fixes, stop.** Each fix uncovering a new problem somewhere else points to the design, not to the next
hypothesis. Say which assumption you now doubt and discuss it before a fourth.

## When there is no root cause in the code

Timing, environment and external services can be the cause. Report what you ruled out and how, handle it (retry, timeout,
clear error) and leave a log for next time. Most cases that look like this are an investigation that stopped early.

## In this folder

- `root-cause-tracing.md`: trace a bug backward through the call stack. `find-polluter.sh` finds the test that dirties others.
- `defense-in-depth.md`: validate at more than one layer, once the cause is known.
- `condition-based-waiting.md`: wait for a condition instead of sleeping.
