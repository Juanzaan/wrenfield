---
name: swarm-ownership
description: Work safely in a shared repo tree with many agents. Use when you are one of several subagents on the same checkout - one owner per file, commit green work immediately, never revert others' edits, retry transient build races, isolate shared resources, and report files changed one line each.
---

# Swarm ownership

Many agents share one working tree at the repo root; worktrees are the exception, not the
default. Ownership is the merge strategy: the parent assigns each agent a file set and every
agent writes only inside it. This session's example: one subagent owns `.opencode/skills/**`
and may read the whole repo but touches nothing else.

## The rules

1. **Stay in your file set.** Reading is free; writing is not. Never "fix" a file outside your
   set - name the issue in your report instead. A file set can be a glob
   (`crates/ojbs-agent/**`, `.opencode/skills/**`), and ownership of a directory means every
   file under it.
2. **One owner per file.** If two tickets need the same file, the parent serialises them.
3. **Re-read before you edit.** Shared files change under you. `research/115` records line
   numbers drifting in `OjbsHelper.java` while another worker edited it.
4. **Commit green work immediately, only your paths:**
   `git add <your paths>; git commit -m "<area>: <what> (tests)"`. Small commits beat one big
   one; a green unit that is not committed is work another agent can overwrite.
5. **Never destructive git.** No `git checkout -- .`, `git reset --hard`, `git stash`,
   `git restore .`, `git clean -fd`. Each erases another agent's uncommitted work.
6. **Other agents' modifications are user work.** `git status --short` shows them; leave them
   modified, never stage them with `git add -A`.
7. **Don't regenerate shared artifacts** (Cargo.lock, checked-in `java/ojbs-helper/out`
   classes) unless your ticket owns them.
8. **Shared resources are one at a time:** one game instance per `.minecraft` natives
   directory, a unique `-OutDir` per live test, port 0 for mock servers, no two full workspace
   builds if a scoped build suffices.
9. **Retry transient races.** `Blocking waiting for file lock on build directory`, `LNK1104`
   while another link holds the exe, a locked log or PNG: wait a few seconds and retry,
   bounded. If it persists, report it - don't kill the other process or delete `target/`.
10. **Build only what you own while iterating:** `cargo build -p <crate> --offline`, not
    `--workspace`; run the full suite before a commit when it is cheap.
11. **Ground yourself at the start of a pass:** `git status --short` and
    `git log --oneline -30`. Other agents land commits while you work; re-read a file right
    before editing it rather than trusting the copy you read ten minutes ago.

## Reporting

The parent consumes reports, not diffs. Keep it dry and complete:

- one line per file changed or created;
- exact test result lines (`test result: ok. N passed; 0 failed`) with the command;
- one line per unverified or blocked item;
- anything seen outside your set that is broken, named but not touched.

## Anti-patterns

- `git add -A` sweeps another agent's half-built file into your commit.
- Deleting `target/` to fix a linker error destroys everyone's cache.
- Running the full test suite while another agent edits a crate produces false failures.
- "It was already broken" without evidence: check `git status` and the known-breakage list
  (`ARCHITECT-CHECK.md` §11.6) first.
- Fixing someone else's file "just this once" silently changes ownership; the next agent's
  patch then fails on a file they did not expect to move.
