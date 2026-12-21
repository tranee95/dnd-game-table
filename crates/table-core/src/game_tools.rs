//! Transient GM controls. These choices never become part of a scene.
use crate::{
    effects::EffectId,
    menu::{Command, MenuEntry},
    session::{Carry, Session},
    spells::PlacedSpell,
    tools::{Mode, ToolKind},
};

/// A cast's position in the list can change when a flash expires with a menu open.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct CastKey(Option<u64>, usize, u64);
impl From<&PlacedSpell> for CastKey {
    fn from(s: &PlacedSpell) -> Self {
        Self(s.cast_id, s.spell, s.cast_at.to_bits())
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum GameAction {
    Pick(crate::scene::ObjectId),
    TurnSelectionLeft,
    UndoPoint,
    FogHide(bool),
    AskFog(bool),
    Cancel,
    List(bool),
    Scroll(usize),
    Turn(EffectId, bool),
    Move(EffectId),
    MoveLight(crate::scene::LightId),
    RemoveLight(crate::scene::LightId),
    Remove(EffectId),
    RemoveCast(CastKey),
    Height(bool),
}

#[must_use]
pub fn light_name(id: crate::scene::LightId) -> String {
    crate::tr_format!("Свет №{}", "Light #{}", id.0)
}

#[must_use]
pub fn fog_confirmation(reveal: bool) -> Vec<MenuEntry> {
    let (label, cmd) = if reveal {
        (
            crate::tr!("Показать весь этаж игрокам?", "Reveal this entire floor?"),
            Command::RevealAll,
        )
    } else {
        (
            crate::tr!("Скрыть весь этаж от игроков?", "Hide this entire floor?"),
            Command::HideAll,
        )
    };
    vec![
        MenuEntry {
            label: label.into(),
            key: "",
            command: None,
        },
        MenuEntry {
            label: crate::tr!("Отмена", "Cancel").into(),
            key: "Esc",
            command: Some(Command::Game(GameAction::Cancel)),
        },
        MenuEntry {
            label: if reveal {
                crate::tr!("Да, показать весь этаж", "Yes, reveal floor")
            } else {
                crate::tr!("Да, скрыть весь этаж", "Yes, hide floor")
            }
            .into(),
            key: "",
            command: Some(cmd),
        },
    ]
}

impl Session {
    pub(crate) fn game_action(&mut self, action: GameAction) {
        use GameAction as A;
        match action {
            A::Pick(id) => {
                self.pick_object(id);
            }
            A::TurnSelectionLeft => {
                self.turn_carried(false);
            }
            A::UndoPoint => {
                if self.route_ends.pop().is_some() {
                    let len = self.route_ends.last().copied().unwrap_or_default();
                    self.route.truncate(len);
                    self.measures.truncate(len);
                    self.route_unreachable = None;
                    if let Some(m) = self.measures.last().copied()
                        && m.floor != self.scene.active_floor()
                    {
                        self.select_floor(m.floor);
                    }
                }
            }
            A::FogHide(hide) => self.tools.fog_hide = hide,
            A::List(true) => self.tools.on_map = true,
            A::List(false) => {
                let mode = match self.tools.tool() {
                    ToolKind::Light => Mode::LightSource,
                    ToolKind::Effects => Mode::EffectPlace,
                    ToolKind::Spells => Mode::SpellCast,
                    _ => return,
                };
                self.set_mode(Command::SetMode(mode));
            }
            A::Height(up) => {
                if let Some(armed) = &mut self.armed_spell {
                    armed.adjust_height(up);
                }
            }
            A::MoveLight(id) => {
                if self.scene.lights().iter().any(|l| l.id == id) {
                    self.set_mode(Command::SetMode(Mode::Select));
                    self.carrying = Some(Carry::Light(id));
                }
            }
            A::RemoveLight(id) => {
                if self.scene.remove_light(id) && self.carrying == Some(Carry::Light(id)) {
                    self.carrying = None;
                }
            }
            A::Move(id) => {
                if self.scene.effects().iter().any(|e| e.id == id) {
                    self.set_mode(Command::SetMode(Mode::Select));
                    self.carrying = Some(Carry::Effect(id));
                }
            }
            A::Turn(id, clockwise) => {
                self.scene.turn_effect(id, clockwise);
            }
            A::Remove(id) => {
                self.scene.remove_effect(id);
            }
            // Confirmations belong to the popup. Removal of a cast also handles other floors.
            A::Scroll(_) | A::Cancel | A::AskFog(_) | A::RemoveCast(_) => (),
        }
    }

    #[must_use]
    pub fn effect_turns(&self) -> u8 {
        if self.tools.tool() == ToolKind::Light {
            self.tools.source_turns
        } else {
            self.tools.effect_turns
        }
    }
}

/// Preserve access when the editor is too narrow to draw a sidebar.
#[must_use]
pub fn compact_fog(scene: &crate::scene::Scene) -> Vec<MenuEntry> {
    use crate::toolbar::entry;
    let mut menu = crate::menu::Menu(Vec::new());
    menu.fog_section(scene, None, 1);
    menu.0
        .retain(|e| matches!(e.command, Some(Command::ToggleArea(_))));
    menu.0.extend([
        entry(
            crate::tr!("Открыть этаж…", "Reveal floor…").into(),
            Command::Game(GameAction::AskFog(true)),
        ),
        entry(
            crate::tr!("Скрыть этаж…", "Hide floor…").into(),
            Command::Game(GameAction::AskFog(false)),
        ),
    ]);
    menu.0
}

#[must_use]
pub fn compact_casts(s: &Session) -> Vec<MenuEntry> {
    let mut entries: Vec<_> = s
        .spells
        .iter()
        .filter_map(|cast| {
            let pos = *cast.cells.first()?;
            let name = crate::spells::SPELLS.get(cast.spell)?.display_name();
            Some(crate::toolbar::entry(
                format!("{} · {name}", crate::layout::cell_name(pos)),
                Command::CenterGmOn(pos),
            ))
        })
        .collect();
    if entries.is_empty() {
        entries.push(MenuEntry {
            label: crate::tr!("Нет действующих заклинаний", "No active spells").into(),
            key: "",
            command: None,
        });
    }
    entries
}
