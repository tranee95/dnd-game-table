# Architecture map

Start with the section relevant to the task. Update it in the same pull request whenever you
change modules, plugins, resources, screens, data flows, saved formats or where something
is added. Module docs (`//!` at the top of each file) describe individual files.

## What the program is

A desktop program for running in-person D&D on a TV laid flat as a table. The GM works in
the **GM window** on the laptop; a second fullscreen **table window** on the TV shows the map
under the players' miniatures. Gameplay works offline and needs no account. One grid cell is 5 ft and
one miniature base. Target: 30 to 45 FPS at 2K on weak PCs. Stack: Rust 2024, Bevy 0.20
(2D), `egui` is not used; all UI is drawn by the program with sprites and text.

## Two crates

| Crate | Depends on Bevy | What lives there | How it is tested |
|---|---|---|---|
| `crates/table-core` | never (CI and `cargo-deny` enforce it) | all rules and numbers: scene model, light, fog, spells, tools, menus, layouts of the screens, file formats | unit tests next to the code, `proptest`, fixtures in `tests/` |
| `crates/table-app` | yes | binary `dnd-table`: reads input, calls core, uploads pictures, draws windows | clippy and by eye; keep logic out of it |

Rule of thumb: if a thing can be decided without a window (what a click does, which cells a
spell covers, where a button lies, what is shown on the table), it belongs in `table-core`
with a test. `table-app` only turns core's answers into entities and sprites.

## table-core modules

Session and keys
- `Session` records up to 30 completed scene edits for Ctrl+Z. Sparse terrain edits retain
  previous values of changed cells. The input schedule groups held-button edits until release.
  Scene snapshots share terrain and fog buffers until the corresponding data changes. Sparse fog undo stores flipped cell indices and restores the previous area metadata; dense edits and grid changes use snapshots.
  Opening a scene clears history, route and pointer. The note dialog keeps its own text history.
- The Select tool has Pointer, Hand and Route modes. `Session` stores their transient state.
  Double-clicking an object enters Select. R or the wheel rotates the carried preview,
  and the destination click commits the move and rotation together.
  Routing finds a path around blocked cells using alternating 5 and 10 ft diagonals.
  The Route ribbon has a clear button alongside the Esc shortcut.
- The spell tool opens the spell picker from the ribbon. The Light ribbon displays and cycles scene lighting with the same command as N. Its palette contains placeable light sources.
- The Doors tool has its own palette tab with doors, gates and windows. D toggles the
  door or gate under the cursor. New gates occupy two adjoining wall cells and both leaves
  toggle together. Windows transmit light and block movement. A wall's context menu can
  create a walkable breach. Hand mode drags the GM camera with the left button and uses H.
- The palette lists materials from all pack themes. Painting uses the selected material's
  existing theme and look slot on each cell. Those slots still identify textures in saved maps.
  `table/aids.rs` draws the route on the GM window and the fog-filtered pointer on the table.
  The Notes menu sends a GM-only view command to center the selected cell.
- The Props tool's Undergrowth mode uses `placement::undergrowth` for both preview and placement.
  It offers four densities and permits all vegetation to overlap. A repeated brush
  stroke skips existing vegetation anchors.
- When scene auto-expansion is enabled, building tools grow the grid when the cursor or the tool's footprint reaches an edge.
  `Session::expand_for_edit` caps each side at 1000 cells, remaps the active stroke and other
  cell coordinates, and records the growth with the edit for Ctrl+Z. New cells start hidden
  on the table. The GM view follows the stroke, and redraw resizes cell textures from the grid.
- `session` (the GM's session: the open scene plus everything the editor remembers, and the
  rules that change it: `apply` for every `Command`, `set_mode`, `sync_tools`, `select_at`,
  `erase_at`, `escape`, `open_scene`), `keys` (the one key table: key to `Command`, checked
  against the keys the ribbon shows).

Scene and rules
- `scene` (Scene, shared grid, floor metadata and content, Cell, objects, notes, lights,
  light zones, fog, effects, local IDs, growth, validation), `grid` (GridSize, CellPos),
  `walls`, `placement` (where a prop may stand),
  `image_board` (an embedded image, player markers in source pixels, fit, zoom and pan),
  `edit` (strokes: brush, rect, room, line, fill; room flood fill), `fog`, `light`
  (three per-cell levels, with light reaching around corners within its radius. Outdoor
  ambient light reaches rooms through windows, open doors, gates and breaches),
  `effects` (fires, smoke, flies, birds, wind),
  `spells` (areas, flood fill around corners, the spell list), `particles` and `art`
  (pure functions of time and code-drawn pictures for effects and image markers), `layers`
  (what the GM hides in the GM window).

Tools, menus, GM window layout
- `tools` (ToolKind, Mode, ModeSpec, ToolState, brush sizes), `ribbon` (buttons and their layout),
  `toolbar` (menu bar), `menu` (Command, MenuInfo, the old full menu), `cell_menu` (the short
  right-click menu), `cursor` (what the pointer over the map shows; `mode_look` follows the real click of the modes whose old fields mislead: terrain fill, fog room, spell removal, light zone, wall removal, doors), `palette` (tabs, tiles,
  favourites file), `layout` (editor window geometry), `viewport` (table view and the GM map
  view, zoom, grid lines), `calibration` (cell size on the TV), `display` (which monitor
  is the table), `render` (cell colours, fog and light overlays), `outline`, `preview`.

Screens, files, library
- `nav` (`Screen` and `Nav`: which screen is shown and the trash and picking modes of the
  registry; every move of the buttons and Esc: `start`, `back`, `open_trash`, `start_picking`,
  `searching`, `is_menu`). The app runs a move through `library::navigate`.
- `screens` (start menu, registry, campaign screens: layouts, dialogs, `Autosave`, `Curtain`,
  Documents folder candidates), `registry` (scene tiles, search, file names), `campaign`
  (owned scene copies, ordered preparation by scene ID, previous location, and a transient
  `SceneSelection`), `campaign_panel` (scene panel layout), `store` (registry folder on disk, trash,
  import), `files` (RON formats with a version, atomic write), `pack` (texture packs:
  `pack.ron`, themes, props), `logo`, `demo` (built-in tavern).
- `handouts` stores campaign image cards, private titles and comments, and ordered scene
  links. A link owns its initial image view and its numbered markers. A map card keeps
  one party marker shared across its appearances. `Session::active_handout` tracks the
  current live presentation. `HandoutPicture` supplies only the player-facing image,
  frame and public marks to the renderer.
- The campaign's audio library and saved scene assignments live in the `audio` module.
  `CampaignAudio` owns stable recording and button IDs. Music can repeat, ambience always
  repeats, and short sounds play once. Music and ambience separately store whether to keep
  the current recording, start an assigned button, or fade out when the scene is shown.
  A recording may be assigned to multiple scenes, and deleting a scene removes its assignments.
  `audio::LiveAudio` resolves those choices and holds the current music and ambience voices,
  pending one-shot sounds, live volumes and the shared mute flag in memory.
- `preferences` (application settings RON, settings page layout, display assignment and
  Russian/English interface strings). UI labels use the active language when drawn.

## Windows release startup

All desktop builds require a Vulkan-capable graphics driver. `crates/table-app/src/main.rs`
passes only `Backends::VULKAN` to Bevy's `RenderPlugin`. This selection takes precedence over
`WGPU_BACKEND`, including when it requests DirectX 12. The backend chosen at startup is recorded
with the adapter in `latest.log`. Development launches and the packaged game share this
plugin. The `the_renderer_only_uses_vulkan` unit test reads the plugin configuration
without creating a GPU device or opening either window.

The packaged game builds its first ready menu before starting the update worker. The executable enables this system after the screen systems. A worker in `crates/table-app/src/updater.rs` checks GitHub Latest, reports downloaded bytes, verifies size and SHA-256 and stages the executable and versioned assets under the installation lock. Starting with the following frame, the Last schedule consumes the prepared update once, after navigation, only on the start screen with settings closed. The menu shows status and supports retry. Source builds skip the network check.

`tools/build-release.ps1` verifies that the package version matches Cargo, then builds and
packages the single game executable with versioned assets. `tools/build-setup.ps1` embeds that ZIP in the Windows setup
executable. Setup uses the same version directories and installation lock as the updater.
It installs under the current user's Local AppData directory and adds a Start menu shortcut
to the game. `.github/workflows/release.yml` publishes setup, the ZIP, demo GIF and
bilingual guide when an `X.Y.Z` or `X.Y.Za` tag points to a commit on `main`. Cargo uses
`X.Y.Z-alpha.1` for the latter (for example, `8.0.0a` uses `8.0.0-alpha.1`). The updater,
setup and release workflow order that tag immediately before the corresponding numeric release.

## table-app layout

`main.rs` builds the `App`: default plugins, the primary window (GM, 1280x720,
`close_when_requested: false`, exit when the primary window closes), then `table::TablePlugin`.
`build.rs` links the Windows icon resource. `window_icon.rs` applies it to both native
windows when they open. The release scripts link the same icon into the game and setup.
The start menu centres Scene editor (registry) above Campaigns and sessions and leaves room for the footer. Both accept clicks, Tab or arrow navigation and Enter or Space. Scene-file import is available in the registry and its campaign scene picker.
The start menu displays the running binary's Cargo package version at the lower left.
The gear at the upper right opens the language, data folder and display settings.
`diagnostics.rs` adds a file layer for engine and editor events and captures Rust panic
backtraces. On Windows the current and previous launch logs live under
`%LOCALAPPDATA%/DnD Table/logs/`.
The log records the selected GPU adapter and backend, along with render errors and any
details reported by the backend.

`table.rs` holds the `TablePlugin` (systems in three ordered sets, `TableSet::Screens`,
`Input`, `Redraw`: put a new system in the set that says what it does), the `Table` resource, the draw-order
constants and a few shared helpers. Submodules in `table/`:

| File | Role |
|---|---|
| `library.rs`, `library_actions.rs`, `library_draw.rs` | the screens before the map (start, registry, campaigns), their input, actions on files, drawing; `Library` resource; autosave and the window close button |
| `campaign_panel.rs` | GM-only campaign scene list, search and drag input, future player frame, confirmation and cancel |
| `audio.rs`, `audio/` | campaign audio library and the Scene → Scene audio editor, background import, GM-only overlay and preview output |
| `editor.rs` | drawing the scene with the left button (strokes) |
| `gm_bar.rs`, `gm_menu.rs`, `panel.rs`, `rulers.rs`, `pointer.rs` | menu bar (fog room controls under Map), ribbon, right-click menu, palette and minimap, rulers and status bar, pointer shapes and tints |
| `map_view.rs` | GM map: textures, light, fog, zoom/pan, Alt + wheel brush resizing, placement previews, red refusals |
| `image_board.rs` | scene image picker and decoding, GM controls, shared image crop and numbered markers on both windows |
| `spells.rs`, `living.rs` | spell aiming and drawing; effect and spell particles |
| `logo.rs` | logo on the start menu and on the closed curtain |
| `window.rs` | GM window camera and size; opening the table window on the chosen monitor; following window sizes |
| `settings.rs` | settings page input, native data-folder picker, and connected display inventory |
| `input.rs` | keys (`key_of` maps the window's key codes to core's `Key`), left button fog brush, placing, right-button remove, the thin wrappers `apply` and `select_at` over `Session` |
| `draw.rs` | the table's map, tiles, doors, wall lines, props, grid, GM props, note marks, water flow |
| `terrain.rs` | terrain edges with sand along animated water and rotated walls. Each window reuses up to 16 atlas textures. CPU source samples retain RGB at overlay-column resolution and all rows for rotated walls. Slots used by the current redraw stay pinned. The table uses only revealed cells |
| `map_view.rs` wall contours | the GM walls layer clips the shared masonry silhouette to the viewport and draws it above terrain, below doors and shading |
| `status.rs` | the GM window's status line |
| `textures.rs` (in `src/`) | loads `assets/packs/dndavid` into `Pack` (GPU images) |

Resources: `Table` (window and camera entities, image handles, monitor, and `session: Session`
from `table-core`, which holds the open `Scene`, `ToolState` and the old tool fields derived
from it by `Session::sync_tools`, viewport, curtain, spells, save note),
`Library` (registry, trash, campaigns, search, dialogs, previews, `Autosave`, open scene
origin), `Screen` (`Start`, `Registry`, `Campaigns`, `Campaign`, `Edit`), `GmView`,
`GmMapState`, `GmBar`, `GmPanel`, `GmMenu`, `GmRulers`, `GmPointer`, `LightCache`,
`SpellAim`, `Presentation` (image texture, viewport and picker), `Pack`, `Art`.
`Table` is created lazily by `open_table_window`; most systems run only when it exists.
The editor's run condition accepts a missing `Table` because the scheduler can evaluate
that condition before the player window is created.

## Windows and draw order

Two windows. Entities for the table carry `RenderLayers::layer(TABLE_LAYER = 1)` and are seen
by the table camera; GM entities are on layer 0. Z order on the table, back to front (consts
in `table.rs`): map, tiles, wall lines, doors, prop outlines, props, light shade, fog, with
particles and spells between shade and fog. **The table's safety against showing hidden
cells relies on the fog layer covering everything**, except where core filters first
(`Scene::shown_effects`, `spells::shown_cells`). Anything new drawn on the table must be
filtered by the fog in core, not only covered by z order.
The table has no zoom: cell size comes from `calibration`, a whole multiple of 16 px.
The GM footer stack opens a vertical list sorted by elevation, with arrows and a ground marker. Left-clicking a named floor selects it privately. Page Up and Page Down select the adjacent GM floor. Right-clicking the stack offers private floor preview, creation of a named floor immediately above or below the selection and deletion with confirmation. The eye publishes the selection. The adjacent button cycles wall outlines through off, below, above and both, skipping unavailable floors. The Scene menu offers Rename. The View menu contains grid, table frame and zoom controls. The two windows retain independent floor selections across campaign tabs.
**Show floor on table** changes the displayed floor while preserving the shared viewport,
calibration, floor fog and curtain state. **Preview** uses the selected floor and live frame
privately. Above the ground floor, `render::TavernView` looks through void and marked floor openings by elevation until it finds a surface. Lower terrain and props retain (168/255) to the power of the number of floors below the viewer in brightness and the source floor supplies player fog. The GM editor projects the same coordinates. Roofs inferred by `scene/roofs.rs` cover enclosed rooms and their surrounding walls, corners and doors at full brightness. A flood fill from map edges crosses floor, void and breaches to identify the exterior. An enclosed void courtyard or marked opening leaves a hole in the surrounding roof. The GM can uncover a fully paved courtyard manually. Both textured views use the shared clay, slate or shingle slopes and ridge caps in `table/roof.rs`. The context menu lets the GM add or cut one roof cell and remove a connected roof. These actions target the floor that owns the roof. Ordinary painting and object selection target the selected floor. From below it provides only the overhead deck
and its marked edges, with a translucent footprint that leaves the hall grid readable.
`table/draw.rs` draws both textures and props at their respective depths, and
`table/floors.rs` paints the annotations. `preview::floor_frame` shares the projection and
mark geometry with the table. Spell origins and area slices use the same active surface: outdoor
materials carry spells across the grid, while a balcony cutaway carries rays through air
and shows the affected cells on the exposed lower surface. Walls, closed doors and area-blocking
objects still constrain sight and spread. The preview uses reduced static textures and props.
Handout import prepares a small thumbnail from the decoded original. Loaded originals share their thumbnail across snapshots; older saves generate it on demand. Simultaneous GM and player views share the decoded image through weak cache entries.

The editor shares system font data across label redraws so glyph atlas textures can be reused.

The navigation minimap uses the full GM floor projection, with private terrain and props, bright roofs and shaded lower surfaces. It reuses its image across ambient-light and fog edits. Terrain, props, painted light zones, roof or balcony changes, floor selection and texture-pack changes refresh the image. It overlays the independent GM and table frames. The plus and minus buttons next to the minimap change that same calibration.
Dragging the **Table** label on the GM map or the gold frame on the minimap moves the
shared player viewport by whole cells while keeping the grab point. A left click elsewhere
on the minimap centers the player viewport there. A right drag moves the GM view.
The curtain (`Curtain`, Space) is a black cover sprite over the table. It starts closed. Campaign settings use the shared `campaign_settings::Layout` for drawing and hit testing. The Curtains tab imports named PNG/JPEG entries into the campaign. Its GM preview and the active player image are selected independently. Deleting the active entry restores the built-in logo. The Players tab edits one roster entry per row in a temporary list and commits the names together on Save. The player window centers the entire image over the black cover, fitting both dimensions and retaining its aspect ratio.
Opening the registry editor closes it. Confirming a campaign scene with **Show on the table**
opens it as part of the same action.
The scene menu's **Изображение для игроков** opens a separate presentation over the battle map.
The GM chooses a PNG or JPEG, zooms with the wheel, pans with the middle button, adds
round numbered markers with the left button and removes them with the right button. The
GM's footer lists these controls. Both windows show the same image focus and relative
zoom. Image markers use source pixels,
independent of the scene grid and fog. Only the current image crop and its visible
markers are drawn for players, and only with the curtain open. Entering the legacy
scene-image presentation, replacing its image or returning from it closes the curtain.

The campaign screen opens the handout registry with batch PNG/JPEG import and metadata
editing. **Scene → Scene handouts** opens the current scene's ordered links. From there
the GM can attach cards from the campaign and privately prepare the crop and numbered
markers. **Scene → Campaign handouts** opens the live picker over the scene, with
prepared cards first and the rest of the registry below. The picker is on the GM
screen layer. In both pickers a row selects a private full-image preview and × dismisses only that preview.
Show on the table confirms presentation. In play, `table/image_board.rs` handles the live handout and legacy image.
In the campaign menu the public image stays over the black cover until hidden or the GM leaves the campaign. The TV uses the picture and public marks only.
The GM can place or move the map's party marker with **Party is here**. The live picker,
presentation and return leave the scene and its table viewport in place, using the
existing curtain on top of either picture or map. Showing a handout runs no scene
visit or audio transition. The scene confirmation remains the entry point for
gameplay audio transitions.

## Data flow

1. Input (keys, mouse, ribbon and menu clicks) is read by systems in `table.rs` and
   `table/*`. Menus and keys both produce a `menu::Command`. While a scene is open,
   editor and presentation shortcuts are handled by their own systems. The library
   captures input while its dialog is open and through the frame that closes it.
   Editor and image-board shortcuts resume on the next frame.
2. `Session::apply` (core) changes the session (scene edits, tool changes, view commands),
   called through `input::apply`. Saving, leaving and editor dialogs are passed to
   `library::autosave` through `session.wants`. Keys: `table_core::keys::command_for_key`.
   Every adjacent storey is separated by 30 feet. Creation checks the scene or campaign size limit before installation. Removing a floor remaps surviving landings, effects and table selection. If the table showed the removed floor its curtain closes. A staircase placed with Up or Down connects the same cell on the adjacent floor. Both landings show the complete stair prop with its authored size and rotation, or a standard timber flight for a bare link. Opposite-floor artwork is derived at render time. Existing offset landings remain supported. Page Up and Page Down select the adjacent GM floor. The footer contour button cycles the available lower (solid blue) and upper (dashed amber) wall outlines on the GM map. Railings exclude their cell from automatic roofing and retain their edge material and depth shading when visible from above. Outdoor terrain at elevation zero stays visible when a basement exists, including from an unfinished upper floor. A cut in the ground floor exposes the basement. Below the zero level, untouched void cells have no terrain texture in either window or in previews.
   All spell shapes use ordinary planar aiming, preview and placement on the selected floor. Active spells stay assigned to their floor in the session. Only ordinary light sources propagate vertically. The terrain cut-floor tool exposes the next visible surface through one or more openings. When the brush hits visible roofing it removes the covered cells on their owning floor. The room and its contents remain visible through the cut. Repainting a floor seals the opening. Railing materials in Walls snap to the selected boundary edge. Roof finishes apply to a connected roof.
   The right-click **Balcony** menu on an upper floor marks decking, a hole through the
   floor, and any side as open edge, railing, or passage. **Mark position on floor** from
   the same cell menu adds a label, changes it, or clears it with an empty label. The label
   appears on the GM map and on the table when that floor and cell are revealed.
3. At the end of `TableSet::Input`, `spells::expire_spells` removes instantaneous spells
   when their casting flash ends (1.6 seconds). The GM removes ongoing spell areas using
   the existing spell tools.
4. At the start of `TableSet::Redraw`, `render::RedrawState` compares the changed session's
   map inputs and sets the flags consumed by the drawing systems. Tool selection leaves
   the map alone. Moving the table view refreshes its geometry and the frame in the GM
   view when shown. Single-floor fog edits refresh the overlays without rebuilding tiles.
   The multilevel projection tracks both adjacent floors and refreshes their display when
   relevant data changes.
5. The light cache is refreshed when geometry, objects, light sources, zones, ambient
   light or placed spells change. `spells::light_on_floor` combines local ambient and painted zones with radius sources on all floors. `light/floors.rs` connects open stairs, balcony edges, railings and floor openings in both directions and charges the path against each source. Fog and lower-floor depth shading apply after lighting.
6. Particles are pure functions of time (`particles`), asked every frame in `living.rs`.

Screens: `Screen` decides which systems run. `Start` and library screens draw with
`library_draw`; `Edit` shows the map and tools (`in_edit` run condition).
The browse screen keeps single-level folders, scene membership, the last opened registry key, sort settings and creation timestamps in `Сцены/.registry/organization.ron`. The organizer serializes edits under a file lock and replaces the index atomically. Existing scenes acquire their file creation timestamp on discovery, with modification time as a fallback. Moving scenes, renaming a folder and deleting a folder update the index while preserving portable scene files and campaign source keys. Renaming updates all memberships in the same write. Deletion clears the memberships of that folder.

The registry's **New scene** dialog focuses the required title before separate width and height fields. Empty sides default independently to 30 and 20 cells. The auto-expansion checkbox starts enabled and the editor’s Scene menu can toggle it later.
Creation saves the entered title and chooses a free filename. The saved tile's
**Rename…** action updates the title in that file, preserving the registry key used by campaigns.

Opening a scene: `library_actions::show_on_map` sets `Library.open`, calls `open_scene`,
closes the curtain, switches to `Screen::Edit`.
On the campaign screen and the live map, the Scenes panel draws and hit-tests the same
ordered rows from `campaign_panel::rows`. **All locations** is a static heading below
**For today**. Searching filters the locations, and an empty campaign has its own message.
Continue opens the saved current campaign copy in the GM editor with the Terrain tool selected behind the closed curtain.
A campaign without a surviving current copy has no Continue button. Browsing a location
(including Previous location) sets a GM-only
selection. The central private preview fits the full map and outlines the entry viewport using calibrated whole cells and its quarter turn.
Cancelling keeps the active map and journal. Confirmation flushes outstanding edits to the outgoing scene,
atomically writes the campaign with the visit, then changes the live scene and opens the
curtain. Scene-specific transitions can hook into the successful confirmation in
`library_actions::show_campaign_scene`. Only a successful confirmation applies the saved
music and ambience rules. A repeated request for the same recording in the same channel
retains the current voice, position and volume. An explicit sound button starts its own
assignment with its prepared volume and repeat setting. Leaving the campaign map stops
playback.
Creating a scene asks for width and height from 1 to 1000 cells. Empty input uses 30 × 20.
At distant GM zoom levels one overview texture replaces the individual terrain sprites.

The campaign menu has three tabs for scenes, handouts and audio. On the map those
tabs occupy a single GM-only panel below the ribbon, immediately left of the palette
and minimap. The Scenes footer button toggles the scene panel. Audio opens its live
page directly. `campaign_panel::PanelLayout` supplies the header, body and footer
geometry for drawing and input. The Scenes tab always displays its list in the
campaign menu. Tiles and their actions use the space to its left. A short window
pages the panel contents vertically below the wrapped ribbon. The header and tab
strip stay visible. The pinned minimap and palette still accept pointer input.
Clicking the ribbon or the palette search transfers focus to the editor and dismisses
the private campaign panel. While the native import worker finishes, its pane stays open
to publish the batch. Leaving Audio ends its audition. Live voices continue.
Closing the panel discards the transient scene
selection. Closing only its frame keeps the list open. These controls do not dispatch
scene confirmation, curtain or audio playback commands.

The **Audio** tab on the campaign screen opens the library. **Scene → Scene audio**
in a campaign scene opens the editor for its groups and transitions. The overlay consumes GM
input and draws on the GM screen layer. Preview is explicit and uses the system default
device for shared audio. The GM can select a separate device for private preview for the
current app run. If that device is unavailable or has become the shared output, preview
reports an error. A stream failure stops playback and reports the device error in the panel.
On a campaign map, **Audio** next to **Scenes** shows the current
voices and opens live controls in the GM window. The panel lets the GM switch music
and ambience, adjust their levels independently, trigger one-shot sounds, and play
recordings directly from the campaign library. **Silence** mutes all shared playback,
including shared previews, while positions advance. Separate private previews keep their
own output and level. The live playback system in `table/audio/live.rs` owns a shared
Rodio sink and fades continuous voices in and out. One-shots overlap both channels.
If a replacement recording cannot open, the previous voice continues. A reported
shared output failure clears the affected playback and the next play action opens the
current default output.
Playback state starts empty on launch and is outside the scene and campaign formats.

## Saved data

Everything is RON text, written atomically (`files::atomic_write`), with a `format` number
(`SCENE_FORMAT` 14, `CAMPAIGN_FORMAT` 19). The format 18 single curtain becomes the active library entry on load. Older files enable auto-expansion for each scene. A scene stores the expansion flag, a shared grid and independent
floor maps with names, elevations and ceilings. Grid growth shifts all floors together.
Older supported standalone and embedded scenes become one floor at 0 ft with a 10 ft ceiling.
Standalone format 6 belongs to the experimental large-map build and is refused.
Campaign format 7 introduced the audio library and scene assignments. Format 8 keeps
these settings and stores independent floor maps in the campaign copies. Format 9 adds
campaign-owned handouts and their links by scene ID. Earlier campaigns load with an
empty handout registry. Existing scene images and their markers keep their original entry.
Scene format 8 and campaign format 10 add sparse balcony geometry and labelled miniature
positions per floor. Previous floors load with empty annotations. Both annotation types
shift together with the shared grid when it grows. Scenes reopen on their original floor.
Scene format 9 and campaign format 11 add one list of bidirectional stairs per scene.
Earlier versions load with an empty list. Each stair stores two stable floor indices and
grid coordinates, openness to light, and an optional manual distance. Straight flights
derive their length from current elevations and cell centres. Grid growth shifts both ends.
Scene format 10 and campaign format 12 add named positions to each flight. Existing
flights load with an empty list. The GM opens **Stair → On stairs** from either landing
and chooses a distance from the lower floor in 5 ft increments. Selecting a name starts
a fresh measurement from that position. The route search considers the partial cost to
either landing. Clearing or previewing the route preserves the saved position. Confirming
another stop moves it, and confirming exit at the final route cell removes it.
The table groups names at its displayed landing only when revealed and the curtain is open.
The GM floor, table floor and outline toggle live in memory.

The GM cell menu **Stair** creates an upward or downward flight on aligned walkable landings, adjusts
length in 5 ft steps, sets enclosure, inspects the opposite end or routes via this flight.
`route` searches (floor, cell, diagonal parity), retaining parity across weighted flights.
`Session` keeps cumulative feet for each waypoint and a separate hover preview.
Changing the effective length of a stair flight clears both measurements.
`table/aids.rs` draws the selected floor's portion, destination labels and the 30 ft
movement boundary on the GM map. The status line breaks down walking and stair distances.
Scene format 11 and campaign format 14 save sparse roof additions and removals per floor. Earlier maps infer their initial roofs from the wall layout. Grid growth translates manual roof edits alongside the terrain.

Scene format 12 and campaign format 15 normalize legacy floor spacing to 30 ft.
Active and trashed campaign copies retain stable landing indices. Named stair positions
beyond a shortened flight move to its final landing. Scene format 13 and campaign
format 16 add roof materials and iron and stone balcony edges. Earlier roofs default
to clay and earlier rails to wood.

Campaign format 13 persists trashed campaign copies under their existing scene IDs.
Earlier campaigns start with empty trash. Restoring a copy keeps its sound and handout
links. Creating, generating or importing from the campaign picker adds scenes to both
the registry and the campaign. Creation and generation open the campaign copy for editing
behind the curtain. Successful batch import returns to the campaign list.

`store::campaign_entry` coordinates the two file writes for each new or imported copy.
The registry's private `.campaign-entry/` directory holds the staged scene, original
campaign bytes and an intent with hashes of both campaign versions. The campaign is
written first. Moving the staged scene into a free registry filename commits the pair.
On reopening the library, an interrupted move can restore the original campaign bytes
when the on-disk campaign still matches the interrupted write. Recovery preserves
user-created registry files and subsequent campaign edits. Each campaign has a writer
lock in the campaign directory's private `.campaign-locks/` folder. Ordinary saves,
trash moves, publication and recovery acquire the same lock for that manifest. An editor
retains the fingerprint of the version it loaded or saved. Its clones retain independent
fingerprints so an older editor detects a conflict before replacing a newer manifest.
The menu keeps its last readable snapshot when a writer is busy. It reports the read
error and retries on entering a menu and once per second while the load is pending.

Campaign format 6 adds ordered scene IDs for
**For today** and the previous location ID. Earlier campaigns start with an empty selection
of prepared scenes and no previous location. Format 3 introduced grids of up to 1000 cells
per side and larger fog masks. Format 5 adds windows, paired gates and wall breaches and
expands legacy rowboats where the extra cells are free. Adding or changing a saved field
bumps the format with a migration and a fixture (see `AGENTS.md`). Writes that exceed the
64 MB read limit in pretty RON are retried in compact RON.
The optional scene image is stored in the scene or the campaign's scene copy as base64
encoded PNG or JPEG, together with its dimensions and marker positions. Formats 1 through 3
load with no scene image. The import limits are 12 MiB, 8192 pixels per side and 32 million
pixels total. The same limits apply to handouts, which are also embedded once per
card in the campaign RON. The 64 MiB campaign file limit includes these images.
Handout links save normalized focus and relative zoom, and store markers in source
pixels. Live pan and zoom are transient. Batch import validates images off the UI
thread, fits valid cards to the remaining campaign space and commits the accepted
cards together in one campaign save.

The default data folder is `DnD Table` under the user's Documents folder (Windows profile or
OneDrive, else `XDG_DOCUMENTS_DIR`, else `~/Documents`). Changing it opens another library
and leaves existing files in place. The path, language and display assignments persist in
`settings.ron` under `%LOCALAPPDATA%/DnD Table` on Windows and the user's config directory
on other platforms. Each data folder contains the following:
- `Сцены/` one `.ron` per scene, `trash/` for deleted ones, and
  `palette-favorites.txt`;
- `Кампании/` one `.ron` per campaign (holds copies of its scenes and the session
  journal, and the prepared scene order).
- `Кампании/<filename>.audio/` holds the campaign's recording copies. Format 7 adds their
  names, durations and relative filenames, plus the scene assignments keyed by campaign scene ID.
  Format 6 session plans and previous locations retain their values. Older campaigns load with
  an empty audio library. Imports accept WAV, FLAC, Ogg Vorbis and MP3 (up to 128 MiB for MP3).
  The audio worker copies and measures each chosen file independently,
  then the main thread publishes the successful entries in one atomic campaign save. When
  transferring a campaign, move `<filename>.ron` and `<filename>.audio/` together and keep the
  same stem for both. Sending a campaign to its trash moves both under the same available stem.

Spells are never saved: they live in `Session::spells` only. Edits made to a scene during play in
a campaign are saved into the campaign's copy.

Assets: `assets/packs/dndavid` (textures, props, effects; credits in `CREDITS.md`),
`assets/packs/game-icons` (ribbon icons, CC BY 3.0), `assets/branding` (logo, fonts).
Packs may provide `name_en` alongside the original names for materials, props and themes.
The program looks for `assets/` next to the executable and in parent folders.
Use art offered for free use by its author under CC0, CC BY or explicit public terms.
Each pack's `CREDITS.md` records the author, source link and original terms. Exclude art
from other franchises.

## Scene-generation catalog

`assets/packs/dndavid/scene_themes.ron` groups material and prop IDs by generation
theme and by zone within that theme. Zone IDs describe settings such as `storeroom`,
`flooded` or `bridge_crossing`. A zone lists suitable `materials`, `props`, or both.
The same asset ID can appear in several zones and themes. `pack::generation` reads
the RON and checks the references and coverage against `pack.ron`. The integration
test also matches manifest entries to the PNG files in `textures/` and `objects/`.

The existing pack entries supply material kinds and image files, and prop footprints,
blocking, placement and support surfaces. The scene generator should use those entries
and the editor's placement rules. A zone can narrow the setting further. For example,
the editor allows a crossing prop on any non-wall ground in its footprint, while
`deep_berth` reserves the sailing ship for a suitably large body of water.
Effect bases use the separate `pack::EFFECT_ART` list and its shipped-pack test.

Generation theme IDs are independent of the editor's numbered palettes. A saved cell
resolves its `theme` and `look` against the editor's ordered lists in `pack.ron`.
For a generated cell, resolve the selected material ID to a slot in the matching
floor, wall or outside palette before writing the cell. Keep existing theme and
material slots in place when adding new palette entries.

### Editable procedural drafts

In the scene registry, **Generate** opens the GM-only `table/generator.rs` dialog.
It uses the catalog held in `textures::Pack`. Custom dimensions are in cells.
**One table screen** uses whole cells from the separate display's current viewport
and calibration, including its turn. The outline in the draft marks that viewport
at the new scene's origin. The theme card and draft use the shipped tile and prop
PNG images through `preview::draft_frame`.

`table-core::generation` first fixes rooms, doors, corridor widths, the entrance
and exit and the floor that stays clear. It derives separate keys for geometry,
cover and props. Cover uses interpolated height and moisture and selects a
catalog material for each room as a whole. Props use the zone catalog and the
editor's placement checks across their rotated footprints. A flood fill checks
the mandatory targets through openable doors and around blocking objects.
Six distinct furnishing attempts per room are possible at the highest density.
The stone dungeon supports one to 64 rooms, with a minimum eight-cell room slot.
When a request cannot fit, the dialog can apply the proposed size and room count.

**Another layout** advances the seed. **Change furnishings** advances the object
variant and reuses the same geometry, materials and wall lights. It tries up to sixteen
variants to find a different arrangement. If none differs, it keeps the current
arrangement and reports the result. Closing the draft
discards it. **Create scene** saves through the registry's common scene creation
path and opens the ordinary editor with the table curtain closed. The new fog mask
reveals only the approach to the entrance. Seeds, variants
and placement masks exist only in the draft. The scene format is unchanged.

For authored woodland scenes, `generation::dress_woodland` accepts explicit cover,
prop and protected masks. Protection takes precedence, with existing prop
footprints, crossing approaches, notes, lights and effects also excluded. The
pass changes eligible outdoor materials and adds nonblocking woodland plants.
The `forest-fork.ron` integration test exercises the trail and clearing masks and
a crossing. The registry dialog lists the available shipped biomes, settlements, castles, stone dungeons and crossings. Caves (`starter_caves`) and Crypts (`crypt_cave`) are separate choices, giving the shipped catalog 13 selectable layouts. Each selection regenerates the editable preview with the current dimensions, room count, density and seed. The biome plans in generation/landscape.rs resolve materials and furnishing zones from the merged catalog.

## First-run scenes

`demo::starter` reads the authored plans in `crates/table-core/src/demo/starter_maps.ron`
and `demo/biomes/` and builds 40 editable scenes with props, lights, effects, notes and
named fog areas.
At first launch with this collection, the default library installs the maps. The GM
starts in the main menu and opens the populated registry by choosing Scene Editor. Each completed file is published without replacing existing files.
Identical copies are reused and name conflicts get numbered copies. The completion
receipts in `.starter-scenes/<permanent plan ID>` keep subsequent releases from restoring
deleted maps or overwriting edited ones. Assign a new stable ID to each new authored map.
Custom data folders remain user-managed. The pack catalog loads before library startup.
The startup screen waits for the catalog, icon atlas, effect art, logo, library and
player table before enabling screen input. Missing material and object images are
reported during decoding. The library checks each scene against decoded assets,
labels affected tiles unavailable and refuses to open those scenes.

The first three palette slots come from DnDavid. The eight packs under
`assets/packs/starter-*` follow in `demo::starter::PACKS` order. Keep the existing slots
and append any new packs. Each starter pack has a `scene_themes.ron` and credits.
The generation catalogs assign each pack's own assets to zones. A zone can also use
material or prop IDs from another shipped pack, resolved by the combined catalog.
Author new map layouts using the symbols in
`demo::starter::paint` and existing prop IDs. Use the editor's effects for fire, smoke,
wind and birds. Water and lava use the `flow` flag to animate their textures.
Wide bridges use `Placement::Crossing` so their entire footprint carries a route over
water or lava. Stairs, ramps and hatches are editable map objects. The `portal` prop
category animates the sprite and its outline in both windows using the scene clock.
These visual landmarks have no destination floor attached.
An authored plan can use `swatches` to bind an ASCII cell symbol to a material ID
from any installed palette. Saved cells retain their existing theme and look indices.
Optional `details` use the same placements as `props` and receive IDs after the
original objects, effects, lights and note. Ground patches and plant clusters are
authored into the templates and stay editable after installation.
The client also seeds the native RON scenes in `assets/scene-atlas` into the default
registry. Floor ornaments use the Rug placement rule and leave movement, lighting and spell areas open.
Each entry in the atlas catalog pairs a permanent receipt ID with its template filename, so a later
release can add entries while preserving edits and deletions in the playing library.

## Where to add things

- **A tool or mode**: `tools.rs` (`ToolKind`, `Mode`, `modes()`, and `ModeSpec` for the
  name, hint, icon, brush use, action and pointer preview). For a new action, update
  `Session::sync_tools`, the corresponding input handler in `table/editor.rs` or
  `table/input.rs`, and the pointer preview in `cursor.rs`.
- **A key or menu entry**: `Command` in `menu.rs`, its behaviour in `Session::apply`, the key
  in `keys.rs` (and `key_of` in `table/input.rs` for a new physical key), the menu entry in
  `toolbar.rs`/`menu.rs`, the ribbon button in `ribbon.rs`.
- **A prop, texture or theme**: add the PNG and an entry in `assets/packs/dndavid/pack.ron`
  (`placement` and `surface` for props), credit it in `CREDITS.md`; generators are in
  `tools/`. Tests: `tests/shipped_pack.rs`.
- **An effect**: `EffectKind` and looks in `effects.rs`, particles in `particles.rs`, art in
  `art.rs`.
- **A spell**: an entry in `SPELLS` (`spells.rs`); a new shape means a new `Shape` variant
  (`inside`, `extent`, `snap_origin`).
- **A new kind of map content** (saved): a field in `Scene` (`scene.rs`), `validate`,
  `grow_to_include`, format bump, drawing in `table.rs`/`map_view.rs`, filtering by fog.
- **A screen before the map**: `Screen` and `Dialog`, layout in `core::screens`, drawing in
  `library_draw.rs`, actions in `library_actions.rs`.
- **A rule about where things may stand**: `placement.rs`.

## Checks

`mise run check` (hk) runs rustfmt, Clippy (pedantic, `-D warnings`), tests, `cargo-deny`,
typos, Betterleaks and the Bevy-free-core guard. GitHub Actions runs this suite and builds
the Windows executable when code, app assets or build and CI configuration changes.
Documentation and contributor rules alone skip these checks. See
[`ci.yml`](../.github/workflows/ci.yml) for the push filters and
[`ci-changes.ps1`](../tools/ci-changes.ps1) for pull requests.

## Historical design and review

- [Floor design, mockup and original acceptance scenarios](https://github.com/tranee95/dnd-game-table/blob/ad43d675b101dc314a102e0b8d4447b628ab81cb/docs/FLOOR_VISIBILITY_DESIGN_RU.md)
- [Floor implementation plan](https://github.com/tranee95/dnd-game-table/blob/ad43d675b101dc314a102e0b8d4447b628ab81cb/docs/FLOOR_IMPLEMENTATION_PLAN_RU.md)
- [Starter map review sheets](https://github.com/tranee95/dnd-game-table/tree/ad43d675b101dc314a102e0b8d4447b628ab81cb/docs/map-review)
