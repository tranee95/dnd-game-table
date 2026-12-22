use table_core::layout::{EditorLayout, STATUS_LINE_HEIGHT, floor_buttons, floor_command_at};
use table_core::menu::{Command, MenuInfo};
use table_core::palette::PaletteLayout;
use table_core::ribbon::ribbon;
use table_core::ribbon::rows::{bars, bars_bottom};
use table_core::tools::{Mode, ToolKind};

#[test]
fn ui01_panels_leave_a_searchable_palette_and_floor_commands_below_the_hint() {
    for (width, height) in [(1366., 768.), (1920., 1080.)] {
        for scale in [1., 1.25, 1.5] {
            let (w, h) = (width / scale, height / scale);
            let layout = EditorLayout::new(w, h, bars_bottom(w));
            let side = layout.side.expect("pinned panel");
            let panel = PaletteLayout::place(side, &["Все".into(), "Избранное".into()], 40, 0);
            let floating = table_core::palette::mini::MiniLayout::new(layout.map);
            let mini = floating.minimap;
            assert!(mini.x >= layout.map.x + layout.map.w * 0.45 && mini.x + mini.w <= w);
            assert!(mini.y >= layout.map.y && mini.y + mini.h <= layout.status.y);
            assert!(panel.tab(table_core::palette::Tab::Terrain).y <= side.y + 12.);
            if h >= 720. {
                assert!(panel.rows_shown() >= 3);
            }
            assert!(
                !panel.in_sight().is_empty(),
                "no room for a prop at {w} x {h}"
            );
            assert!(side.x.abs() < 0.01);
            for r in [panel.search, panel.tiles_area] {
                assert!(r.x >= side.x && r.x + r.w <= side.x + side.w);
            }
            let preview = floating.comparison();
            assert!(preview.w > 0. && preview.x >= side.x + side.w);
            assert!(preview.x + preview.w <= mini.x && preview.y + preview.h <= layout.status.y);
            let map = layout.map;
            assert!(map.contains(map.x, map.y));
            assert!(!map.contains(side.x, map.y));
            assert!(!map.contains(map.x, layout.status.y));
            assert!(!map.contains(map.x, map.y - 0.5));
            for (command, r) in floor_buttons(w, h) {
                assert!(r.y >= h - STATUS_LINE_HEIGHT);
                assert_eq!(floor_command_at(w, h, r.x, r.y), Some(command));
                assert_ne!(floor_command_at(w, h, r.x + r.w, r.y), Some(command));
            }
        }
    }
}

#[test]
fn ui01_object_tools_are_reachable_below_the_seven_sections_and_quick_tools() {
    let mut info = MenuInfo::default();
    info.tools.set_mode(Mode::PropPlace);
    let buttons = ribbon(&info);
    for w in [910., 1092., 1280., 1366., 1536., 1920.] {
        let (_, layout) = bars(w, &buttons);
        let rect = |cmd| {
            let i = buttons
                .iter()
                .position(|b| b.command == Some(cmd))
                .unwrap_or_else(|| panic!("missing {cmd:?}"));
            let r = layout.rect(i);
            assert_eq!(layout.at(r.x, r.y), Some(i));
            assert_ne!(layout.at(r.x, r.y + r.h), Some(i));
            assert!(r.x + r.w <= w && r.y + r.h <= 148.);
            r
        };
        let props = rect(Command::SetToolKind(ToolKind::Props));
        for &mode in ToolKind::Select.modes() {
            let r = rect(Command::SetMode(mode));
            assert!(r.y + r.h <= props.y);
        }
        let mut tabs = 0;
        for button in &buttons {
            if let Some(cmd @ Command::SetToolKind(_)) = button.command {
                assert!((rect(cmd).y - props.y).abs() < 0.01);
                tabs += 1;
            }
        }
        assert_eq!(tabs, 7);
        for &mode in ToolKind::Props.modes() {
            assert!(rect(Command::SetMode(mode)).y >= props.y + props.h);
        }
        assert!(!buttons.iter().any(|b| b.command == Some(Command::TurnProp)));
    }
}

#[test]
fn ui01_every_mode_fits_between_menu_and_map_in_both_entry_paths() {
    use table_core::layout::palette_search;
    for width in [420., 910., 1092.8, 1280., 1366., 1536., 1920.] {
        let bottom = bars_bottom(width);
        assert!(
            bottom <= if width < 860. { 200. } else { 148. },
            "width {width}: {bottom}"
        );
        for &mode in ToolKind::ALL.iter().flat_map(|t| t.modes()) {
            for in_campaign in [false, true] {
                let mut info = MenuInfo {
                    in_campaign,
                    curtain: in_campaign,
                    prop_turn: 270,
                    ..MenuInfo::default()
                };
                info.tools.set_mode(mode);
                let buttons = ribbon(&info);
                let (menu, tools) = bars(width, &buttons);
                if let Some(search) = palette_search(width) {
                    let last = menu.rect(menu.len() - 1);
                    assert!(last.x + last.w < search.x);
                }
                for i in 0..buttons.len() {
                    let r = tools.rect(i);
                    assert!(
                        r.y + r.h <= bottom && r.x + r.w <= width,
                        "{mode:?} {width} {r:?}"
                    );
                    assert_eq!(tools.at(r.x + r.w / 2., r.y + r.h / 2.), Some(i));
                    assert_eq!(menu.at(r.x, r.y), None);
                }
            }
        }
    }
}

#[test]
fn ui01_floor_management_is_visible_on_left_click_too() {
    let scene = table_core::demo::demo_tavern();
    let menu = table_core::toolbar::floor_popup(&scene, false);
    for entry in table_core::toolbar::floor_popup(&scene, true) {
        assert!(menu.contains(&entry));
    }
}

#[test]
fn ui01_short_client_area_keeps_search_filters_and_scrollable_results() {
    let labels = vec![
        "Все".into(),
        "Мебель".into(),
        "Декор".into(),
        "Склад".into(),
        "Природа".into(),
        "Избранное".into(),
    ];
    for height in [448., 480., 510.] {
        let layout = EditorLayout::new(910., height, bars_bottom(910.));
        let side = layout.side.expect("pinned");
        let panel = PaletteLayout::place(side, &labels, 81, 0);
        assert!(panel.rows_shown() >= 1, "height {height}");
        assert!(
            table_core::palette::mini::MiniLayout::new(layout.map)
                .minimap
                .h
                >= 60.
        );
        let chip = panel.chip(0).expect("filter");
        assert!(!panel.search.contains(chip.x, chip.y));
        let end = PaletteLayout::place(side, &labels, 81, usize::MAX);
        let tile = end.tile(80).expect("last prop");
        assert!(tile.y + tile.h <= layout.status.y);
        assert_eq!(
            panel.tab(table_core::palette::Tab::Terrain),
            end.tab(table_core::palette::Tab::Terrain)
        );
        assert_eq!(panel.search, PaletteLayout::place(side, &[], 0, 0).search);
    }
}
