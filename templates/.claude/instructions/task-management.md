# Task Management

Track multi-step work in `.claude/TODO.md`: one line per task, under In Progress or Pending, most important first. Delete a task when it is done; history lives in git.
Plain `- ` bullets: no checkboxes, labels or `Decide:` prefixes, even when the old file had them. In Progress holds only tasks being worked on now.

Decisions, rejected options, research conclusions and remaining steps go to `.claude/notes/<topic>.md`, written when they arrive, never to TODO.md. Keep a notes file short: conclusions first, history in a separate file.

The task being worked on links its notes as an import, so they load in every session and after `/clear`. Other tasks link theirs in backticks, which are not loaded:

```
- Add export command — `feat/export`, notes: @notes/export.md
- Add import command — notes: `.claude/notes/import.md`
```
