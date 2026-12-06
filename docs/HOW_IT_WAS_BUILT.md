# How Glowbar is built

Glowbar is built by directing AI coding agents. The maintainer decides what Glowbar should do,
sets the requirements, checks the results on a real monitor, and ships the releases. Agents
([Claude Code](https://claude.com/claude-code)) write the code, the tests, the docs and the
pull requests. Commits carry a `Co-Authored-By: Claude` trailer and PRs end with "Generated with Claude
Code", because that's how the work gets done.

This page shows the workflow, with links to the real issues and PRs.

## The loop

### 1. A spec, written as an issue

Each piece of work starts as a GitHub issue that an agent can carry out without asking. The
maintainer's request comes first, in their own words, and an agent writes the rest of the spec
around it:

- **Request:** the maintainer's own words, quoted.
- **What's there now:** the current behavior and the files involved.
- **Acceptance criteria:** checkboxes the PR has to tick.
- **Testing decisions:** which contract is tested, at what boundary, in which file.
- **Out of scope:** what not to touch.

[#9](https://github.com/Kombuchelada/glowbar/issues/9) is a good example. Its testing
decisions table names each behavior (restore on reconnect, debounce, persistence), the seam
that reaches it, and the test file that proves it, before any code exists.

### 2. Agents implement in isolated worktrees

For each spec, an orchestrator agent reads the issue, splits it into tickets if it's big
enough to need them, and opens a branch and a draft PR. Implementer agents each work in their
own git worktree and branch, test first: a failing test through the public interface, then
the code that makes it pass. A merger agent brings their branches together on the PR branch.

Separate worktrees let several specs run at once. [#9](https://github.com/Kombuchelada/glowbar/issues/9),
[#10](https://github.com/Kombuchelada/glowbar/issues/10),
[#11](https://github.com/Kombuchelada/glowbar/issues/11) and
[#12](https://github.com/Kombuchelada/glowbar/issues/12) ran side by side, each told which
part of the README was its own, so their PRs don't conflict.

### 3. Review passes

Before a PR leaves draft, it gets two reviews from fresh agents that didn't write it:

- **Code review**, against the repo's conventions in [AGENTS.md](../AGENTS.md) and against the
  spec's acceptance criteria.
- **Test review:** does each new test prove a contract from the spec, fail for the right
  reason, and run fast? Tests that only restate the code are cut.

One more agent fixes the findings that are in scope. Findings that would change the scope, or
that need judgment, go into the PR description as open questions for the maintainer. The PR
for this page, [#21](https://github.com/Kombuchelada/glowbar/pull/21), lists what its review
found and what changed because of it.

### 4. CI as the guardrail

Every PR builds and runs the tests on a GitHub Actions macOS runner, and a PR leaves draft
only once CI is green. [#10](https://github.com/Kombuchelada/glowbar/issues/10) is adding
format and workflow linting and a packaging check, and moving releases into a tag-triggered
workflow.

CI has already earned its place. Its runner has an older Swift than the maintainer's Mac, and
it timed out type-checking long byte-array literals that built fine locally. That lesson is
now a rule in [AGENTS.md](../AGENTS.md), so no agent writes that code again.

### 5. Evidence in every PR

A PR says what changed, how it was tested, and what couldn't be tested:

- [#1](https://github.com/Kombuchelada/glowbar/pull/1), Home Assistant support: an end-to-end
  table against Mosquitto and Home Assistant in Docker, covering sleep, wake, broker restarts
  and a killed process.
- [#5](https://github.com/Kombuchelada/glowbar/pull/5), the standby fix: the overnight log
  counts that showed the cause.
- [#7](https://github.com/Kombuchelada/glowbar/pull/7), notarization: a comparison with the
  previous release, and a plain note that no monitor was attached, asking the maintainer to
  try the signed build on the hardware before merging.

## What the maintainer owns

- **Product decisions.** What Glowbar is for, what's in scope, and which trade-offs to make:
  no dependencies ([ADR 0001](adr/0001-no-dependencies.md)), Home Assistant built for laptops
  ([ADR 0005](adr/0005-laptop-first-home-assistant.md)), three ways to install
  ([ADR 0006](adr/0006-signed-notarized-distribution.md)). The maintainer merges every PR.
- **Verifying on real hardware.** Agents never send commands to a monitor. The maintainer
  checks changes that reach the monitor on an AORUS FO32U2P, and named effects such as
  Scanner, Expand and Wave from watching them run.
- **Diagnosing the real world.** The light bar flashing all night wasn't in the code. The
  maintainer traced it, from system logs, to the monitor repowering its USB section about
  every 30 seconds in standby ([ADR 0004](adr/0004-restore-on-every-connect.md) has the
  evidence).
- **Release and signing.** The Developer ID certificates, notarization, the Homebrew tap, and
  the decision to publish.
- **The rules.** [AGENTS.md](../AGENTS.md), and the [design records](adr/README.md) that
  keep agents from undoing a deliberate choice.

## Worked examples

The maintainer asked an agent to review the repo, picked the items worth doing, and each one
became a spec, closed by its own PR. GitHub lists that PR on each issue.

| Issue | What it asked for | PR |
| --- | --- | --- |
| [#9](https://github.com/Kombuchelada/glowbar/issues/9) | Test seams and behavior tests for reconnect, debounce, Home Assistant and MQTT | [#19](https://github.com/Kombuchelada/glowbar/pull/19) |
| [#10](https://github.com/Kombuchelada/glowbar/issues/10) | Lint and format checks, a packaging check, and an automated release workflow | [#23](https://github.com/Kombuchelada/glowbar/pull/23) |
| [#11](https://github.com/Kombuchelada/glowbar/issues/11) | The design records, this page, and AGENTS.md | [#21](https://github.com/Kombuchelada/glowbar/pull/21) |
| [#12](https://github.com/Kombuchelada/glowbar/issues/12) | A project site on GitHub Pages, and README wording for search | [#22](https://github.com/Kombuchelada/glowbar/pull/22) |

## Why it works

The spec and the PR are the record. Anyone can read why a change was made, what it was
checked against, and what was left open. Agents do the typing, the test-writing and the
first reviews. The maintainer's time goes to the things agents can't do: deciding what's
worth building, and looking at the monitor.
