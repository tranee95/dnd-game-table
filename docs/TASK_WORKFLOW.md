# Task workflow

## Intake and plan

1. Read the request and any linked issue. Ask one batch of questions about unresolved behavior, scope or acceptance criteria. Use the answers in the plan. If the request already settles those decisions, start with the plan.
2. Share the intended outcome, the implementation steps and how to verify the result. Keep the plan in the chat or issue. Use a separate `codex/` branch from current `origin/main`, with a worktree when the current checkout contains other work. Record the absolute path of the worktree you create and keep task-generated logs and build artifacts inside it.

## Implement

- Read the relevant code and tests. For a behavior change, write a regression test, use the check runner to verify the expected failure, then commit `test: ...`. Implement the smallest fix or feature and verify that the same test passes.
- Read a skill when its trigger matches the task. Keep project skills for recurring specialist work, with short descriptions and references loaded as needed. Store deterministic commands in `tools/` and project conventions in `AGENTS.md` or the relevant guide.

### Clean Windows test profile

From the repository root, launch a built game with a fresh profile in PowerShell 7.4 or later. Use a new profile path for a first-run test and reuse the path to test a subsequent launch.

```powershell
$gameEnvironment = .\tools\prepare-test-profile.ps1 -ProfilePath '.\target\qa\Clean profile'
Start-Process -FilePath '.\target\debug\dnd-table.exe' -Environment $gameEnvironment
```

The helper creates `Documents` for the game library and `AppData\Local` for Windows and the graphics driver. `Start-Process` applies the returned paths to the game process.

## Review and check in parallel

For changes limited to documentation or contributor rules, make a `docs:` commit.
The full check suite applies to changes that affect code, app assets, builds or CI.

After implementation, start one read-only reviewer subagent and the check runner in parallel against the same committed revision and a clean worktree. Give the reviewer the base and head SHAs, acceptance criteria and any relevant constraints. Ask for actionable findings with file and line references, or an explicit pass. Use a fresh context when supported. Repeat affected checks and review any follow-up diff before publishing. Record the manual visual checks and their results for UI changes.

Use PowerShell 7 (`pwsh`) to run the checks as a background tool process. `mise install` installs the project's check tools.

```powershell
# Test-first iteration: replace the filter with the regression test name.
pwsh -NoProfile -File tools/agent-check.ps1 cargo test --locked -p table-core regression_test_name

# Before pushing code: use the same suite as the Windows CI job.
pwsh -NoProfile -File tools/agent-check.ps1 mise run check
```

Read the summary and exit status. Open the log under `target/agent-checks/` when the failure summary needs more context. When a pre-push hook is installed, let it run as configured.

## Publish, merge and close

1. After local checks and review pass, push the task branch and open a PR targeting `main`. Include the outcome, checks and any visual checklist. Link a supplied issue. Use `Closes #N` when `main` is the GitHub default branch. Otherwise use `Refs #N` and close it after merge.
2. Wait for **Build and test (Windows)** and any other required GitHub gates on the current PR head. For documentation-only PRs, the Windows job reports the required status after checking which files changed. Resolve blocking findings and repeat verification when the head changes. Merge the verified head using the repository's allowed strategy. With GitHub CLI, pass `--match-head-commit <sha>` and the appropriate merge strategy to `gh pr merge`.
3. Confirm the PR is merged into `main`. Verify that the linked issue is closed and close it if it still needs manual closure. If a required gate blocks delivery, report the blocker and keep the task and worktree open.

## Release notes

1. Compare the candidate commit on `main` with the previous stable tag. For a first release, summarize the capabilities users receive in that build.
2. Before pushing the version tag, update the Russian and English version sections in [RELEASE_NOTES.md](RELEASE_NOTES.md). Use the exact version and list user-visible additions, changes and fixes. Include upgrade steps when users need to take action. Keep the general feature overview and links in the same notes.
3. After the tag-triggered workflow publishes, check the change lists, links and downloadable assets on the GitHub Release page.

## Clean up before reporting completion

If you created a worktree, clean it up after confirming the merge and closing any linked issue. Wait for all task processes to exit. From the original checkout, match the recorded absolute task worktree path against `git worktree list --porcelain`. Inspect `git -C <task-worktree> status --porcelain=v1 --untracked-files=all --ignored=traditional` so the list includes individual ignored files. Summarize long lists locally. Proceed only if the worktree belongs to this task, has no tracked changes or untracked files, and contains only disposable task outputs among its ignored files.

Run `git worktree remove <task-worktree>` without `--force`, then verify that the directory and its registration are gone. This removes local outputs such as the worktree's `target/` directory. If the worktree is locked, contains unexpected files, or Git refuses removal, keep it and report the path and reason. Leave the original checkout and any other worktrees untouched.
