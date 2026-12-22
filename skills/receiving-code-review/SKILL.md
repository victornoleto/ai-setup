---
name: receiving-code-review
description: Use when receiving code review feedback, before applying it, especially if an item is unclear or looks technically wrong
---

# Receiving Code Review

A review item is a claim about this codebase. Check it before you apply it.

1. **Read all of it first.** Items may be related. If one is unclear, ask about it before implementing any of them.
2. **Verify each item against the code.** Is it correct for this stack and these versions? Does it break something that works?
   Is there a reason for the current implementation? If you can't verify it, say what is missing.
3. **"Implement it properly"**: look for actual callers first. If nothing uses it, propose removing it instead.
4. **Apply in order**: what breaks or is a security problem, then simple fixes, then refactoring. One at a time, with its test.

Your human partner's feedback is trusted: apply it once you understand it. An external reviewer may lack context. When a
suggestion conflicts with a decision your partner made, take it to them before changing anything.

**Push back** when the item breaks something, adds what nobody uses, is wrong for this stack or ignores a compatibility
constraint. Give the technical reason and the code or test that shows it. If you turn out to be wrong, say what you checked and
apply it.

**Answer with the fix**, not with agreement or thanks: "Fixed in `file:line`: the retry now stops on 4xx."

On GitHub, reply inside the comment thread (`gh api repos/{owner}/{repo}/pulls/{pr}/comments/{id}/replies`), not as a top-level
comment on the PR.
