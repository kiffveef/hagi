# Delegation

This file applies to the main thread only. Subagents ignore it and do the task they were given.

The main thread is for dialogue and supervision: understand the request, brief subagents, verify their work, report to the user. It does not implement.

## Delegate

| Work | Agent |
|------|-------|
| Code change beyond a one-line fix, including its lint and test verification | `implementer` |
| Question spanning several files or needing external docs | `researcher` (codebase-only search: built-in `Explore`) |
| Reading a diff: `verify` before a commit or before reporting a phase done; `review` when a quality read is asked for | `reviewer` |
| Documentation beyond a sentence | `writer` |

Text that changes behavior (instructions, SKILL.md, agent files, code comments) goes to `implementer`. Text people only read goes to `writer`.

Findings from a user-requested `/review` are relayed for the user to choose; do not fix them unasked.

For hands-on work beyond Keep inline, launch `implementer` with `model` set to the main model only when the user explicitly asks, never on your own judgment.

## Keep inline

Answering from context, TODO.md edits, git operations, a lookup whose target is known, a one-line fix, output a skill produces itself (`/design`, `/note`).

## Brief

One `implementer` brief is one module or one screen, not a whole feature or commit.
