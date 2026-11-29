# Rules for contributors and AI agents

## The map of the app

`docs/ARCHITECTURE.md` is the map: modules, resources, screens, data flows, saved data and
where to add things. Read it before working on the code, and update it in the same pull
request whenever you change any of those.

## Tests first

1. Write a failing test for the behaviour, commit it (`test: ...`).
2. Write the smallest code that makes it pass (`feat: ...` or `fix: ...`).
3. Refactor with the tests green.

Logic lives in `crates/table-core` and is tested there. `crates/table-app` only shows
what core computes; visuals are checked by eye against the checklist in the pull request.

## Boundaries

- `table-core` never depends on Bevy. `mise run check` and `cargo-deny` both enforce this.
- The table screen has no zoom. The cell size comes from calibration only, as a whole
  multiple of 16 px.
- Art assets: only free art whose author allows use (CC0, CC-BY, or an author's public
  free-use post). Each pack has a `CREDITS.md` naming the author, the source link and the
  terms as written. No art from other franchises.

## Saved files

Adding or changing a field or an enum variant in anything saved (scene, campaign) bumps
`SCENE_FORMAT` / `CAMPAIGN_FORMAT` in `table-core/src/files.rs` in the same change, with a
migration and a frozen fixture of the old format. Otherwise an older program drops the new
data on its next save.

## Before pushing

Run `mise run check`. It runs rustfmt, Clippy, tests, cargo-deny, typos, Betterleaks and the
Bevy-free-core guard, the same set CI runs.

Commit messages follow Conventional Commits (`feat:`, `fix:`, `test:`, `chore:`, `docs:`).
