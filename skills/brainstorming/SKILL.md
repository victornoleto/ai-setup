---
name: brainstorming
description: "Use before building a feature or making any non-trivial change: understand the intent, choose an approach and get the design approved once, before implementation."
---

# Brainstorming

Turn a request into a design your human partner recognizes as what they want, and get it approved once, before
implementing.

## 1. Pick the path

Say which one you picked, so your partner can override it.

- **Spike**: a feasibility question ("can we...", "is it possible..."). The output is an answer, not code you keep. State the
  question and the probe in 2-3 sentences, get a nod, find out as cheaply as correctness allows, and report a
  recommendation. Keeping the code is a new request.
- **Bounded**: a well-scoped change to a flow that already exists in this repo (a flag, a small endpoint, a one-file fix).
  Present a short design in chat: approach, files touched, how it will be tested. No spec file, no plan document.
- **Architectural**: a new project or subsystem, or a change to interfaces other code depends on. Write a spec.

Between two paths, take the heavier one. If hidden complexity shows up midway, say so and move up a path.

## 2. Understand

- Read the code, docs and recent commits first. What the repository can answer is yours to find.
- Know the outcome, who it is for and what success looks like. If the request doesn't say, ask before proposing features:
  knowing the kind of app doesn't tell you why your partner wants it.
- Ask only what changes the design, as choices, with your recommendation.
- Several independent subsystems in one request: say so first and split it. Each part gets its own design.
- Write back in a few lines the outcome, the constraints and the success criteria, marking what you assumed.

## 3. Design

- Architectural: compare 2-3 approaches, leading with the one you recommend and why.
- Cover what applies: units and their boundaries, data flow, error handling, tests. For each unit, what it does, how it is
  used and what it depends on.
- Follow the patterns already in the codebase. Improve existing code only where it gets in the way of this work.
- Take out every feature the outcome doesn't need.
- Architectural: write the spec where the project keeps specs, else in
  `docs/superpowers/specs/YYYY-MM-DD-<topic>-design.md`. Reread it for placeholders, contradictions and requirements that can
  be read two ways.

## 4. One approval

Present the whole design, then stop until your partner says yes. In plan mode, the plan is the design and its approval is
this one. Until then, stay read-only: no product code, scaffolding, dependency or external project.

The yes covers the design you showed. Scope that appears later, or a follow-up task, needs its own.

After the yes, a bounded change goes straight to implementation, with tests first; architectural work goes to
`writing-plans`. Neither asks again about what was already approved.

## Showing instead of telling

When a question is clearer seen than read (mockup, layout, diagram), offer the browser companion, once. If they accept, read
`visual-companion.md` in this folder first. Conceptual questions stay in the chat, even when they are about UI.
