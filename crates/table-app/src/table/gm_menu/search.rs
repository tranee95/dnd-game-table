//! Search shares the menu renderer, pointer capture and command dispatcher.
use super::{GmMenu, OpenMenu, Pack, Table, apply, menu_info};
use bevy::{
    input::{ButtonState, keyboard::KeyboardInput, mouse::MouseWheel},
    prelude::*,
};
use table_core::{
    menu::{MenuEntry, MenuLayout},
    screens::edit_text,
    search::{Choice, Scope, catalog, matches, notes},
};

pub(super) struct Search {
    scope: Scope,
    query: String,
    choices: Vec<Choice>,
    hits: Vec<usize>,
    index: usize,
    size: Vec2,
    last_cursor: Option<Vec2>,
}
const PAGE: usize = 9;
impl Search {
    fn filter(&mut self) {
        self.hits = matches(&self.choices, &self.query);
        self.index = 0;
    }
    fn page(&self) -> usize {
        self.index / PAGE * PAGE
    }
    fn show(&self, window: &Window) -> OpenMenu {
        let title = match self.scope {
            Scope::Tools => crate::tr!("Поиск · Ctrl+K", "Search · Ctrl+K"),
            Scope::Floor => crate::tr!("Заметки этажа · Tab ⇄", "Floor notes · Tab ⇄"),
            Scope::Scene => crate::tr!("Заметки сцены · Tab ⇄", "Scene notes · Tab ⇄"),
        };
        let mut entries = vec![MenuEntry {
            label: format!("{title}    {}▏", self.query),
            key: "Esc",
            command: None,
        }];
        for &i in self.hits.iter().skip(self.page()).take(PAGE) {
            let choice = &self.choices[i];
            entries.push(MenuEntry {
                label: format!("{}   ·   {}", choice.title, choice.group),
                key: "",
                command: choice.commands.first().copied(),
            });
        }
        let total = self.hits.len();
        let label = if total == 0 {
            crate::tr!("Ничего не найдено", "No matches").to_owned()
        } else {
            crate::tr_format!(
                "{} из {total}    ↑ ↓ выбрать    Enter открыть",
                "{} of {total}    ↑ ↓ select    Enter open",
                self.index + 1
            )
        };
        entries.push(MenuEntry {
            label,
            key: "",
            command: None,
        });
        let w = window.width().min(510.);
        let layout = MenuLayout::place_with_width(
            window.width() - w - 12.,
            35.,
            entries.len(),
            window.width(),
            window.height(),
            w,
        );
        OpenMenu {
            layout,
            entries,
            hover: (!self.hits.is_empty()).then_some(self.index % PAGE + 1),
        }
    }
}
impl GmMenu {
    pub(in crate::table) fn searching(&self) -> bool {
        self.search.is_some()
    }

    pub(in crate::table) fn start_search(
        &mut self,
        scope: Scope,
        table: &Table,
        pack: Option<&Pack>,
        window: &Window,
    ) {
        let choices = match scope {
            Scope::Tools => catalog(
                &menu_info(table, pack),
                pack.map(|p| &p.def),
                super::super::scene_theme(table),
            ),
            _ => notes(&table.session.scene, scope),
        };
        let mut search = Search {
            scope,
            query: String::new(),
            choices,
            hits: Vec::new(),
            index: 0,
            size: window.size(),
            last_cursor: window.cursor_position(),
        };
        search.filter();
        self.close();
        self.open = Some(search.show(window));
        self.search = Some(search);
        self.dirty = true;
    }
    #[allow(clippy::too_many_arguments, clippy::too_many_lines)]
    pub(super) fn search_input(
        &mut self,
        table: &mut Table,
        pack: Option<&Pack>,
        window: &Window,
        keys: &ButtonInput<KeyCode>,
        mouse: &ButtonInput<MouseButton>,
        typed: &mut MessageReader<KeyboardInput>,
        wheel: &mut MessageReader<MouseWheel>,
    ) -> bool {
        let left = mouse.just_pressed(MouseButton::Left);
        let click = window.cursor_position().filter(|_| left);
        if window.focused
            && ((super::super::input::ctrl_active(keys) && keys.just_pressed(KeyCode::KeyK))
                || click.is_some_and(|c| {
                    table_core::layout::palette_search(window.width())
                        .is_some_and(|r| r.contains(c.x, c.y))
                }) && !self.is_open())
        {
            self.start_search(Scope::Tools, table, pack, window);
            typed.clear();
            wheel.clear();
            return true;
        }
        let (Some(s), Some(open)) = (&mut self.search, &self.open) else {
            typed.clear();
            wheel.clear();
            return false;
        };
        if keys.just_pressed(KeyCode::Escape)
            || mouse.just_pressed(MouseButton::Right)
            || !window.focused
        {
            self.close();
            if mouse.just_pressed(MouseButton::Right) {
                self.swallow_click();
            }
            return true;
        }
        let mut refresh = s.size != window.size();
        s.size = window.size();
        let mut accept = keys.any_just_pressed([KeyCode::Enter, KeyCode::NumpadEnter]);
        let mut step = 0_isize;
        let mut filter = false;
        for key in typed.read().filter(|k| k.state == ButtonState::Pressed) {
            match key.key_code {
                KeyCode::Enter | KeyCode::NumpadEnter => accept = true,
                KeyCode::Escape => {
                    self.close();
                    return true;
                }
                KeyCode::Backspace => {
                    s.query.pop();
                    filter = true;
                }
                _ => {
                    if let Some(t) = &key.text
                        && !t.chars().any(char::is_control)
                    {
                        edit_text(&mut s.query, t, false);
                        filter = true;
                    }
                }
            }
        }
        let cursor = window.cursor_position();
        if cursor != s.last_cursor
            && let Some(i) = cursor.and_then(|p| open.layout.row_at(p.x, p.y))
            && i > 0
            && i + 1 < open.entries.len()
        {
            s.index = s.page() + i - 1;
            refresh = true;
        }
        s.last_cursor = cursor;
        let row = click.and_then(|p| open.layout.row_at(p.x, p.y));
        if s.scope != Scope::Tools && (keys.just_pressed(KeyCode::Tab) || row == Some(0)) {
            s.scope = if s.scope == Scope::Floor {
                Scope::Scene
            } else {
                Scope::Floor
            };
            s.choices = notes(&table.session.scene, s.scope);
            filter = true;
        }
        if filter {
            s.filter();
            refresh = true;
        }
        if keys.just_pressed(KeyCode::ArrowDown) {
            step = 1;
        }
        if keys.just_pressed(KeyCode::ArrowUp) {
            step = -1;
        }
        for w in wheel.read() {
            step = if w.y > 0. { -1 } else { 1 };
        }
        if step != 0 {
            s.index = s
                .index
                .saturating_add_signed(step)
                .min(s.hits.len().saturating_sub(1));
            refresh = true;
        }
        if left {
            if let Some(i) = row {
                if i > 0 && i + 1 < open.entries.len() {
                    s.index = s.page() + i - 1;
                    accept = true;
                }
            } else {
                self.close();
                self.swallow_click();
                return true;
            }
        }
        if accept && let Some(&i) = s.hits.get(s.index) {
            for &cmd in &s.choices[i].commands {
                apply(table, pack, cmd);
            }
            self.close();
            // Enter can be followed by a new map click on the very next frame.
            if left || mouse.pressed(MouseButton::Left) {
                self.swallow_click();
            }
        } else if refresh {
            self.open = Some(s.show(window));
            self.dirty = true;
        }
        true
    }
}
