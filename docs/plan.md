# Plan

## Rules

- **Under 16ms to first frame.** No empty panels, no layout shift.
- **No subprocesses on the hot path.** Read the repo with
  [gitoxide](https://github.com/GitoxideLabs/gitoxide). Shell out to `git` only for
  rebases, hooks, and ssh pushes.
- **Network never blocks.** Fetches run in the background.
- **Lives in a tmux popup.** `q` hides it, the process stays warm, focus refreshes.
- **Plain.** ASCII, square borders, Flexoki, colored extensions instead of icons.
- **Keyboard only.** No mouse, plugins, or config DSL.

## Scope

Now: status tree, hunk/line staging, commit/amend, branches, log graph,
push/pull/fetch, stash.

Later: interactive rebase, worktrees, submodules, PR status.

## Budget

| step                | target  |
| ------------------- | ------- |
| launch to frame     | < 16ms  |
| keypress to redraw  | < 4ms   |
| refresh on focus    | < 10ms  |

A regression is a bug.
