# D&D game table

A program for running in-person D&D on a TV laid flat as a table. The GM works in a window
on the laptop; the TV shows the map under the players' miniatures.

Download and run `dnd-table-setup-windows-x64.exe`, then open **D&D Game Table** from the
Start menu. A portable ZIP is also available. The launcher installs newer GitHub releases
before opening the game.
[GitHub Releases](https://github.com/tranee95/dnd-game-table/releases/latest) ·
[User guide in Russian and English](docs/USER_GUIDE.md)

## Run from source

```sh
cargo run --release -p table-app
```

The table opens fullscreen on the second monitor. If Windows shows only one monitor, press
Win+P and choose "Extend". In the GM window, use `+` and `-` to calibrate the table's cell
size and `,` and `.` to turn its map by a quarter turn.
The table has no zoom. Its curtain closes whenever you open a scene. Press Space to toggle it.

The editor ribbon shows the modes for the selected tool and a size slider for brush modes.
Hover over a button to see its action and keyboard shortcut. Use the palette to choose what
to place on the map. The right mouse button opens actions for the clicked cell. If several
items share the cell, choose which one to act on first. Double-click an object to select
it, rotate with R or the wheel, then click where it should go. The palette shows materials from
all themes. Use Alt + wheel over the GM map to resize a brush and H to drag the camera
with the left button.

The Doors tool contains ordinary doors, secret doors, gates and windows. New gates occupy
two wall cells. Use D over a door or gate to open or close it. The wall context menu can
open a breach. Outdoor light enters enclosed rooms through openings, and the minimap's
plus and minus buttons adjust the table's calibrated cell size. The Route mode under
Select automatically avoids obstacles and counts alternating diagonal steps as 5 and 10 feet. The trash button or
Esc clears the route.

On Windows, the application records diagnostics in
`%LOCALAPPDATA%/DnD Table/logs/latest.log` and keeps the previous launch in `previous.log`.

Walls are drawn one cell at a time. The brush leaves no gaps however fast the mouse moves, a
rectangle of wall is empty inside, and the Walls tool's Line mode joins points clicked one after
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

See [AGENTS.md](AGENTS.md) for contributor rules and [the architecture map](docs/ARCHITECTURE.md)
for modules, data flow and the current refactoring plan.
