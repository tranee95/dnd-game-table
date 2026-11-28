//! Rough timing of the light map: `cargo run --release -p table-core --example light_bench`.
#![allow(clippy::print_stdout)]

use std::time::Instant;

use table_core::grid::{CellPos, GridSize};
use table_core::light::{LightLevel, LightSource, compute_lightmap};
use table_core::scene::{Cell, CellKind, Scene, ThemeId};

fn main() {
    for (side, torches) in [(100u32, 20u32), (200, 60), (512, 200)] {
        let mut scene = Scene::new(
            "bench",
            GridSize::new(side, side).unwrap_or_else(|e| panic!("{e}")),
            ThemeId(0),
        );
        for y in 0..side {
            for x in 0..side {
                // A maze-like pattern of rooms: walls every 12 cells with gaps.
                let wall = (x % 12 == 0 && y % 5 != 2) || (y % 12 == 0 && x % 7 != 3);
                let kind = if wall {
                    CellKind::Wall
                } else {
                    CellKind::Floor
                };
                let _ = scene.set_cell(
                    CellPos::new(x, y),
                    Cell {
                        kind,
                        theme: ThemeId(0),
                        look: 0,
                    },
                );
            }
        }
        let sources: Vec<LightSource> = (0..torches)
            .map(|i| LightSource {
                pos: CellPos::new((i * 37 + 5) % side, (i * 53 + 7) % side),
                bright_ft: 30,
                dim_ft: 30,
            })
            .collect();
        let runs = 20;
        let start = Instant::now();
        for _ in 0..runs {
            std::hint::black_box(compute_lightmap(&scene, LightLevel::Dark, &sources));
        }
        let per_run = start.elapsed() / runs;
        println!("{side}x{side} cells, {torches} lights (30+30 ft): {per_run:?} per light map");
    }
}
