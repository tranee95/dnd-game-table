# D&D game table

A program for running in-person D&D on a TV laid flat as a table. The GM works in a window
on the laptop; the TV shows the map under the players' miniatures.

Status: early. Two windows, a calibrated grid, rule-based light, fog of war and textured
floors and walls.

## Run

```sh
cargo run --release -p table-app
```

The table opens fullscreen on the second monitor. If Windows shows only one monitor, press
Win+P and choose "Extend". Keys in the GM window: arrows move the map by one cell, `+` and
`-` change the cell size, `<` and `>` turn the map on the table a quarter either way, `T`
switches the texture theme (bright, neutral, grim). Props: `Q` and `E` choose one, `R` turns
it, Shift with the right button removes one. The right mouse button opens a menu with every
action, including placing the chosen prop in the clicked cell.

The top of the GM window has a menu bar (editor, map, fog, scene, props, effects) and a row
of buttons: fog or drawing for the left button, the drawing tools and materials, turning the
map on the table, light and theme. Hovering a button shows what it does and its key. Choosing
a prop or an effect in the menu bar makes the left button place it, one per click, until
`Esc`.

Walls are drawn one cell at a time. The brush leaves no gaps however fast the mouse moves, a
rectangle of wall is empty inside, and the line tool (`L`) joins points clicked one after
another with a gapless wall; the right button or `Esc` ends the line.

Textures come from `assets/packs/dndavid`. The program looks for the `assets` folder next to
the executable and in its parent folders, so running `target/release/dnd-table` from a
checkout finds it. Without the folder the table draws plain colours.

## Credits

The texture pack is cut from free battle maps by DnDavid. See
[assets/packs/dndavid/CREDITS.md](assets/packs/dndavid/CREDITS.md).

## Develop

Install [mise](https://mise.jdx.dev) and [rustup](https://rustup.rs), then:

```sh
mise install
mise run setup   # git hooks
mise run check   # every check CI runs
```

See [AGENTS.md](AGENTS.md) for the rules: tests first, Bevy-free core.
