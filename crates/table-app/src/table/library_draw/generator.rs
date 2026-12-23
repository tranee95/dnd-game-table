use super::{
    ACCENT, Anchor, Assets, BUTTON, Color, DIM, Extent3d, HOVER, Image, ImageSampler, PANEL, Pack,
    Pen, RenderAssetUsages, SHADE, TEXT, TextureDimension, TextureFormat, TileRect,
};
use crate::table::generator::{Action, Field, Generator, Layout, Problem, THEMES};
use table_core::generation::{Density, default_rooms};
use table_core::grid::GridSize;
use table_core::preview::{Picture, PropPicture, draft_frame};
use table_core::scene::Scene;

fn picture(scene: &Scene, pack: &Pack) -> Picture {
    draft_frame(
        scene,
        false,
        |pos, cell| {
            pack.minis
                .get(&pack.def.material_for(cell).id)?
                .at(pos, pack.def.cell_px)
        },
        |id| {
            let art = pack.prop_previews.get(id)?;
            Some(PropPicture {
                width: art.width,
                height: art.height,
                rgba: &art.pixels,
            })
        },
    )
}

#[allow(clippy::cast_precision_loss)]
fn draw_image(
    pen: &mut Pen,
    images: &mut Assets<Image>,
    picture: Picture,
    bounds: TileRect,
) -> TileRect {
    let (w, h) = (picture.width as f32, picture.height as f32);
    let fit = (bounds.w / w).min(bounds.h / h);
    let rect = TileRect {
        x: bounds.x + (bounds.w - w * fit) / 2.0,
        y: bounds.y + (bounds.h - h * fit) / 2.0,
        w: w * fit,
        h: h * fit,
    };
    let mut image = Image::new(
        Extent3d {
            width: picture.width,
            height: picture.height,
            depth_or_array_layers: 1,
        },
        TextureDimension::D2,
        picture.pixels,
        TextureFormat::Rgba8UnormSrgb,
        RenderAssetUsages::RENDER_WORLD,
    );
    image.sampler = ImageSampler::linear();
    pen.image(images.add(image), rect, 29.0);
    rect
}

#[allow(clippy::cast_precision_loss)]
fn draw_screen_frame(pen: &mut Pen, map: TileRect, grid: GridSize, table: GridSize) {
    let w = map.w * table.cols().min(grid.cols()) as f32 / grid.cols() as f32;
    let h = map.h * table.rows().min(grid.rows()) as f32 / grid.rows() as f32;
    let gold = Color::srgb(0.97, 0.72, 0.31);
    for (x, y, w, h) in [
        (map.x, map.y, w, 2.0),
        (map.x, map.y + h - 2.0, w, 2.0),
        (map.x, map.y, 2.0, h),
        (map.x + w - 2.0, map.y, 2.0, h),
    ] {
        pen.rect(TileRect { x, y, w, h }, gold, 30.0);
    }
}

fn label(action: Action, state: &Generator) -> (String, bool) {
    let short = match action {
        Action::OwnSize => (crate::tr!("Свой размер", "Custom size"), !state.on_table),
        Action::TableSize => (
            crate::tr!("Один экран стола", "One table screen"),
            state.on_table,
        ),
        Action::Field(field) => {
            let text = match field {
                Field::Width => state.width.clone(),
                Field::Height => state.height.clone(),
                Field::Rooms if state.rooms.is_empty() => {
                    let rooms = state.grid().map_or(1, default_rooms);
                    if state.focus == Some(field) {
                        String::new()
                    } else {
                        crate::tr_format!("Авто · {rooms}", "Auto · {rooms}")
                    }
                }
                Field::Rooms => state.rooms.clone(),
                Field::Seed => state.seed.clone(),
            };
            return (text, state.focus == Some(field));
        }
        Action::Floor(index) => {
            let draft = state.draft.as_ref();
            let title = if index == 0 {
                crate::tr!("Первый этаж", "Ground floor")
            } else if draft.is_some_and(|d| d.scene.at_floor(index).floor().elevation_ft < 0) {
                crate::tr!("Подземный этаж", "Basement")
            } else {
                crate::tr!("Второй этаж", "Upper floor")
            };
            (title, draft.is_some_and(|d| d.preview_floor == index))
        }
        Action::Density(density) => (
            match density {
                Density::Sparse => crate::tr!("Мало", "Sparse"),
                Density::Normal => crate::tr!("Обычно", "Normal"),
                Density::Dense => crate::tr!("Много", "Dense"),
            },
            state.density == density,
        ),
        Action::Preview => (crate::tr!("Предпросмотр", "Preview"), false),
        Action::Alternate => (crate::tr!("Другой вариант", "Another layout"), false),
        Action::Furnish => (
            crate::tr!("Сменить обстановку", "Change furnishings"),
            false,
        ),
        Action::UseSuggestion => (
            crate::tr!("Применить предложенный размер", "Use suggested size"),
            false,
        ),
        Action::Create => (crate::tr!("Создать сцену", "Create scene"), false),
        Action::Cancel => (crate::tr!("Закрыть", "Close"), false),
        Action::Theme(i) => {
            let (_, ru, en) = THEMES[i];
            (crate::tr!(ru, en), state.selected == i)
        }
    };
    (short.0.to_owned(), short.1)
}

fn controls(pen: &mut Pen, state: &Generator, layout: &Layout) {
    for &(action, rect) in &layout.items {
        let (label, selected) = label(action, state);
        let color = if selected {
            HOVER
        } else if action == Action::Create {
            ACCENT
        } else {
            BUTTON
        };
        pen.rect(rect, color, 28.0);
        let label = if selected && matches!(action, Action::Field(_)) {
            format!("{label}▏")
        } else {
            label
        };
        pen.text(
            &label,
            rect.x + rect.w / 2.0,
            rect.y + rect.h / 2.0,
            15.0 * layout.scale,
            TEXT,
            Anchor::CENTER,
        );
    }
}

pub(super) fn draw(pen: &mut Pen, state: &Generator, pack: &Pack, images: &mut Assets<Image>) {
    let layout = Layout::new(pen.width, pen.height, state);
    let panel = layout.panel;
    let scale = layout.scale;
    pen.rect(
        TileRect {
            x: 0.0,
            y: 0.0,
            w: pen.width,
            h: pen.height,
        },
        SHADE,
        26.0,
    );
    pen.rect(panel, PANEL, 27.0);
    pen.z = 31.0;
    controls(pen, state, &layout);
    let text = |pen: &mut Pen, x: f32, y: f32, line: &str, size: f32, color| {
        pen.text(
            line,
            panel.x + (x + 230.0) * scale,
            panel.y + y * scale,
            size * scale,
            color,
            Anchor::CENTER_LEFT,
        );
    };
    text(
        pen,
        22.0,
        33.0,
        crate::tr!("Генератор сцен", "Scene generator"),
        24.0,
        TEXT,
    );
    text(
        pen,
        -217.0,
        45.0,
        crate::tr!("Биом и тип локации", "Biome and location"),
        16.0,
        TEXT,
    );
    let (_, ru, en) = THEMES[state.selected];
    text(pen, 22.0, 96.0, crate::tr!(ru, en), 20.0, TEXT);
    if state.draft.is_none()
        && state.problem.is_none()
        && THEMES[state.selected].0 == table_core::generation::DUNGEON_THEME
    {
        draw_image(pen, images, picture(&state.sample, pack), layout.preview);
    }
    draw_form(pen, state, text);
    if let Some(draft) = &state.draft {
        let grid = draft.scene.grid();
        let map = draw_image(
            pen,
            images,
            picture(&draft.scene.at_floor(draft.preview_floor), pack),
            layout.preview,
        );
        if let Some(table) = state.table {
            draw_screen_frame(pen, map, grid, table);
            text(
                pen,
                334.0,
                424.0,
                crate::tr!("Рамка · первый экран стола", "Frame · first table screen"),
                13.0,
                DIM,
            );
        }
        let variant = draft.variant;
        text(
            pen,
            675.0,
            424.0,
            &crate::tr_format!("Обстановка {variant}", "Furnishings {variant}"),
            13.0,
            DIM,
        );
    }
    if let Some(problem) = state.problem {
        let message = problem_message(problem);
        let y = if matches!(problem, Problem::Save | Problem::NoAlternative) {
            437.0
        } else {
            412.0
        };
        text(pen, 334.0, y, &message, 13.0, TEXT);
    }
}

fn draw_form(
    pen: &mut Pen,
    state: &Generator,
    text: impl Fn(&mut Pen, f32, f32, &str, f32, Color),
) {
    text(
        pen,
        22.0,
        174.0,
        crate::tr!("Размер в клетках", "Size in cells"),
        14.0,
        DIM,
    );
    if state.on_table {
        if let Some(grid) = state.table {
            let (cols, rows) = (grid.cols(), grid.rows());
            text(pen, 22.0, 257.0, &format!("{cols} × {rows}"), 17.0, TEXT);
        }
    } else {
        text(pen, 22.0, 233.0, crate::tr!("Ширина", "Width"), 12.0, DIM);
        text(pen, 124.0, 233.0, crate::tr!("Высота", "Height"), 12.0, DIM);
        if let Some(grid) = state.table {
            let (cols, rows) = (grid.cols(), grid.rows());
            text(pen, 225.0, 261.0, &format!("ТВ {cols} × {rows}"), 12.0, DIM);
        }
    }
    text(
        pen,
        164.0,
        306.0,
        crate::tr!("Комнат на этаж", "Rooms per floor"),
        14.0,
        DIM,
    );
    text(
        pen,
        22.0,
        339.0,
        crate::tr!("Плотность предметов", "Furnishing density"),
        14.0,
        DIM,
    );
    text(pen, 22.0, 401.0, "Seed", 14.0, DIM);
}

fn problem_message(problem: Problem) -> String {
    match problem {
        Problem::Input => crate::tr!(
            "Проверьте размеры, число комнат и seed.",
            "Check the size, number of rooms and seed."
        )
        .to_owned(),
        Problem::Layout => crate::tr!(
            "Не удалось соединить комнаты. Попробуйте другой seed.",
            "Could not connect the rooms. Try another seed."
        )
        .to_owned(),
        Problem::NoAlternative => crate::tr!(
            "Для этой карты не удалось подобрать другую расстановку.",
            "Could not find a different furnishing arrangement for this map."
        )
        .to_owned(),
        Problem::Save => crate::tr!(
            "Сохранить сцену не удалось. Повторите попытку.",
            "Could not save the scene. Try again."
        )
        .to_owned(),
        Problem::Size(error) => {
            let (cols, rows, rooms) = (error.suggested.cols(), error.suggested.rows(), error.rooms);
            crate::tr_format!(
                "Доступный вариант · {cols} × {rows} · на этаж {rooms}",
                "Available option · {cols} × {rows} · per floor {rooms}"
            )
        }
    }
}
