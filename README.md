# D&D game table

A program for running in-person D&D on a TV laid flat as a table. The GM works in a window
on the laptop; the TV shows the map under the players' miniatures.

Status: first steps. Two windows and a calibrated grid.

## Run

```sh
cargo run --release -p table-app
```

The table opens fullscreen on the second monitor. If Windows shows only one monitor, press
Win+P and choose "Extend". Keys in the GM window: arrows move the map by one cell, `+` and
`-` change the cell size.

## Develop

Install [mise](https://mise.jdx.dev) and [rustup](https://rustup.rs), then:

```sh
mise install
mise run setup   # git hooks
mise run check   # every check CI runs
```

See [AGENTS.md](AGENTS.md) for the rules: tests first, Bevy-free core.
