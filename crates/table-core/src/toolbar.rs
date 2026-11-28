//! The GM window's menu bar and button row: the same commands as the right-click menu,
//! always in sight. What they hold and where each button lies is decided here; the app only
//! draws them.

#[cfg(test)]
mod tests {
    use super::*;
    use crate::demo::demo_tavern;
    use crate::edit::{Paint, Tool};
    use crate::effects::EffectKind;
    use crate::menu::{Command, MenuInfo};

    fn info() -> MenuInfo {
        MenuInfo {
            prop_name: Some("Бочка".into()),
            brush: 1,
            prop_turn: 0,
            editing: false,
            tool: Tool::Brush,
            paint: Paint::Floor,
            looks: Vec::new(),
            look: 0,
            placing: None,
        }
    }

    fn all(menus: &[BarMenu]) -> Vec<Command> {
        menus
            .iter()
            .flat_map(|m| m.entries.iter().filter_map(|e| e.command))
            .collect()
    }

    #[test]
    fn the_menu_bar_has_every_section_and_nothing_tied_to_a_cell() {
        let menus = menu_bar(&demo_tavern(), &info());
        let titles: Vec<&str> = menus.iter().map(|m| m.title.as_str()).collect();
        assert_eq!(
            titles,
            ["Редактор", "Карта", "Туман", "Сцена", "Предметы", "Эффекты"]
        );
        for m in &menus {
            assert!(m.entries.iter().any(|e| e.command.is_some()), "{}", m.title);
        }
        let got = all(&menus);
        for kind in EffectKind::ALL {
            assert!(got.contains(&Command::ArmEffect(kind)), "{kind:?}");
        }
        assert!(got.contains(&Command::ArmProp));
        assert!(got.contains(&Command::NextLight));
        assert!(got.contains(&Command::TurnClockwise));
        assert!(!got.iter().any(|c| matches!(
            c,
            Command::CenterOn(_)
                | Command::RevealAt(_)
                | Command::HideAt(_)
                | Command::PlacePropAt(_)
                | Command::PlaceEffectAt(..)
        )));
    }

    #[test]
    fn the_armed_effect_is_marked_in_the_menu_bar() {
        let armed = MenuInfo {
            placing: Some(Placing::Effect(EffectKind::Fireplace)),
            ..info()
        };
        let menus = menu_bar(&demo_tavern(), &armed);
        let effects = menus.iter().find(|m| m.title == "Эффекты").unwrap();
        for e in &effects.entries {
            let marked = e.label.starts_with("• ");
            let is_it = e.command == Some(Command::ArmEffect(EffectKind::Fireplace));
            assert_eq!(marked, is_it, "{}", e.label);
        }
    }

    #[test]
    fn buttons_switch_modes_tools_materials_and_the_table() {
        let buttons = toolbar(&info());
        let got: Vec<Command> = buttons.iter().map(|b| b.command).collect();
        for c in [
            Command::FogMode,
            Command::DrawMode,
            Command::TurnCounterclockwise,
            Command::TurnClockwise,
            Command::NextLight,
            Command::NextTheme,
        ] {
            assert!(got.contains(&c), "{c:?}");
        }
        for tool in [Tool::Brush, Tool::Rect, Tool::Room, Tool::Fill] {
            assert!(got.contains(&Command::SetTool(tool)), "{tool:?}");
        }
        for paint in [Paint::Floor, Paint::Wall, Paint::Door, Paint::Void] {
            assert!(got.contains(&Command::SetPaint(paint)), "{paint:?}");
        }
        for b in &buttons {
            assert!(!b.label.is_empty() && !b.hint.is_empty(), "{b:?}");
            assert!(b.label.chars().count() <= 12, "short labels: {}", b.label);
        }
    }

    #[test]
    fn the_buttons_show_what_the_left_button_does_now() {
        let active = |info: &MenuInfo| -> Vec<Command> {
            toolbar(info)
                .into_iter()
                .filter(|b| b.active)
                .map(|b| b.command)
                .collect()
        };
        assert_eq!(active(&info()), [Command::FogMode]);
        let drawing = MenuInfo {
            editing: true,
            tool: Tool::Room,
            paint: Paint::Wall,
            ..info()
        };
        assert_eq!(
            active(&drawing),
            [
                Command::DrawMode,
                Command::SetTool(Tool::Room),
                Command::SetPaint(Paint::Wall)
            ]
        );
        let placing = MenuInfo {
            placing: Some(Placing::Prop),
            ..drawing
        };
        assert!(
            active(&placing).is_empty(),
            "placing is neither fog nor drawing"
        );
    }

    #[test]
    fn the_hint_names_the_key() {
        let buttons = toolbar(&info());
        let room = buttons
            .iter()
            .find(|b| b.command == Command::SetTool(Tool::Room))
            .unwrap();
        assert!(room.hint.contains('K'), "{}", room.hint);
    }

    #[test]
    fn buttons_lie_left_to_right_and_wrap_inside_the_window() {
        let widths = [80.0, 120.0, 60.0, 200.0];
        let gaps = [false, false, true, false];
        let bar = BarLayout::place(&widths, &gaps, 16.0, 40.0, 400.0);
        let r: Vec<_> = (0..4).map(|i| bar.rect(i)).collect();
        assert_eq!((r[0].x, r[0].y), (16.0, 40.0));
        assert!(r[1].x >= r[0].x + r[0].w, "no overlap");
        assert!(r[2].x > r[1].x + r[1].w + 4.0, "a gap before a new group");
        assert!(r[3].y > r[0].y, "too wide: goes to the next row");
        for x in &r {
            assert!(x.x + x.w <= 16.0 + 400.0);
            assert_eq!(
                bar.at(x.x + x.w / 2.0, x.y + x.h / 2.0),
                Some(r.iter().position(|y| y == x).unwrap())
            );
        }
        assert_eq!(bar.at(5.0, 5.0), None);
        assert!((bar.height() - 2.0 * r[0].h).abs() <= 2.0 * BAR_SPACING + 0.01);
    }

    #[test]
    fn a_label_is_wide_enough_for_its_text() {
        assert!(label_width("Комната", 15.0) > label_width("Пол", 15.0));
        assert!(label_width("Пол", 15.0) >= 3.0 * 7.0);
    }
}
