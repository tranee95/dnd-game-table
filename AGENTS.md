# Rules for contributors and AI agents

## Tests first

1. Write a failing test for the behaviour, commit it (`test: ...`).
2. Write the smallest code that makes it pass (`feat: ...` or `fix: ...`).
3. Refactor with the tests green.

Logic lives in `crates/table-core` and is tested there. `crates/table-app` only shows
what core computes; visuals are checked by eye against the checklist in the pull request.

## Boundaries

- `table-core` never depends on Bevy. `mise run check` and `cargo-deny` both enforce this.
- The table screen has no zoom. The cell size comes from calibration only, as a whole
  multiple of the 16 px tile, so pixel art stays crisp.
- Art assets: only CC0 or CC-BY, each pack with a file recording its license.

## Before pushing

Run `mise run check`. It runs rustfmt, Clippy, tests, cargo-deny, typos, Betterleaks and the
Bevy-free-core guard, the same set CI runs.

Commit messages follow Conventional Commits (`feat:`, `fix:`, `test:`, `chore:`, `docs:`).
