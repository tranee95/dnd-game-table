//! Persistent preferences, monitor inventory, and input on the settings page.

use std::io;
use std::path::{Path, PathBuf};
use std::sync::Mutex;
use std::sync::mpsc::{Receiver, TryRecvError};

use bevy::prelude::*;
use bevy::window::{CursorIcon, Monitor, PrimaryMonitor, PrimaryWindow};
use table_core::preferences::{
    DisplayId, Preferences, SettingButton, choose_displays, save_preferences, settings_layout,
};
use table_core::screens::{
    data_campaigns_dir, data_dir, data_scenes_dir, documents_candidates, hit,
};

use super::library::{Library, set_cursor};

#[derive(Resource)]
pub(crate) struct Settings {
    pub preferences: Preferences,
    pub open: bool,
    pub closed_this_frame: bool,
    pub page: usize,
    pub hover: Option<SettingButton>,
    pub message: Option<String>,
    default_dir: PathBuf,
    file: PathBuf,
    picker: Option<Mutex<Receiver<Option<PathBuf>>>>,
}

impl Default for Settings {
    fn default() -> Self {
        let candidates = documents_candidates(cfg!(windows), |name| std::env::var(name).ok());
        let documents = candidates
            .iter()
            .find(|dir| dir.is_dir())
            .or(candidates.first());
        let default_dir = data_dir(documents.map_or(Path::new("."), PathBuf::as_path));
        let config = if cfg!(windows) {
            std::env::var_os("LOCALAPPDATA").map(PathBuf::from)
        } else {
            std::env::var_os("XDG_CONFIG_HOME")
                .map(PathBuf::from)
                .or_else(|| {
                    std::env::var_os("HOME").map(|home| PathBuf::from(home).join(".config"))
                })
        };
        let file = config
            .map_or_else(|| default_dir.clone(), |dir| dir.join("DnD Table"))
            .join("settings.ron");
        let preferences = match Preferences::load(&file) {
            Ok(preferences) => preferences,
            Err(error) => {
                if error.kind() != io::ErrorKind::NotFound {
                    warn!(path = %file.display(), %error, "Could not read settings");
                }
                Preferences::default()
            }
        };
        table_core::preferences::set_language(preferences.language);
        Self {
            preferences,
            file,
            default_dir,
            open: false,
            closed_this_frame: false,
            page: 0,
            hover: None,
            message: None,
            picker: None,
        }
    }
}

impl Settings {
    #[cfg(debug_assertions)]
    pub(super) fn geometry_pilot_dir(&self) -> PathBuf {
        self.file.with_file_name("geometry-pilot")
    }

    pub fn data_dir(&self) -> &Path {
        self.preferences
            .data_dir
            .as_deref()
            .unwrap_or(&self.default_dir)
    }

    fn save(&mut self, preferences: Preferences) -> bool {
        match save_preferences(&self.file, &preferences) {
            Ok(()) => {
                table_core::preferences::set_language(preferences.language);
                self.preferences = preferences;
                self.message = None;
                true
            }
            Err(error) => {
                self.message = Some(crate::tr_format!(
                    "Не удалось сохранить настройки: {error}",
                    "Could not save settings: {error}"
                ));
                false
            }
        }
    }

    fn change_directory(&mut self, library: &mut Library, folder: Option<PathBuf>) {
        let root = folder.as_deref().unwrap_or(&self.default_dir);
        if let Err(error) = prepare_data_directory(&data_scenes_dir(root))
            .and_then(|()| prepare_data_directory(&data_campaigns_dir(root)))
        {
            self.message = Some(crate::tr_format!(
                "Папка данных недоступна: {error}",
                "Data folder is unavailable: {error}"
            ));
            return;
        }
        let mut preferences = self.preferences.clone();
        preferences.data_dir = folder;
        if self.save(preferences) {
            let resources = library.resources.take();
            *library = Library::new(self.data_dir());
            library.resources = resources;
            library.reload();
        }
    }

    pub fn choosing_folder(&self) -> bool {
        self.picker.is_some()
    }

    fn pick_folder(&mut self) {
        let (send, receive) = std::sync::mpsc::channel();
        let current = self.data_dir().to_owned();
        let title = crate::tr!("Выберите папку данных", "Choose the data folder");
        std::thread::spawn(move || {
            let mut dialog = rfd::FileDialog::new().set_title(title);
            if current.is_dir() {
                dialog = dialog.set_directory(current);
            }
            let _ = send.send(dialog.pick_folder());
        });
        self.picker = Some(Mutex::new(receive));
    }
}

fn prepare_data_directory(path: &Path) -> io::Result<()> {
    std::fs::create_dir_all(path)?;
    let _ = std::fs::read_dir(path)?.next().transpose()?;
    tempfile::NamedTempFile::new_in(path)?.close()
}

#[derive(Resource, Default, PartialEq, Eq)]
pub(super) struct Displays {
    pub ids: Vec<DisplayId>,
    pub entities: Vec<Entity>,
    pub primary: Option<usize>,
}

impl Displays {
    pub fn assignment(&self, preferences: &Preferences) -> Option<(usize, usize)> {
        choose_displays(
            &self.ids,
            self.primary,
            preferences.gm_display.as_ref(),
            preferences.table_display.as_ref(),
        )
    }
}

pub(super) fn refresh_displays(
    mut displays: ResMut<Displays>,
    monitors: Query<(Entity, Ref<Monitor>, Has<PrimaryMonitor>)>,
) {
    let primary = monitors
        .iter()
        .find(|(_, _, primary)| *primary)
        .map(|(entity, _, _)| entity);
    let last_primary = displays.primary.map(|index| displays.entities[index]);
    if primary == last_primary
        && monitors.iter().len() == displays.entities.len()
        && !monitors.iter().any(|(_, monitor, _)| monitor.is_changed())
    {
        return;
    }
    let mut connected: Vec<_> = monitors.iter().collect();
    connected.sort_by_key(|(entity, monitor, primary)| {
        (
            !primary,
            monitor.physical_position.x,
            monitor.physical_position.y,
            *entity,
        )
    });
    let current = Displays {
        primary: connected.iter().position(|(_, _, primary)| *primary),
        entities: connected.iter().map(|(entity, _, _)| *entity).collect(),
        ids: connected
            .iter()
            .map(|(_, monitor, _)| DisplayId {
                name: monitor.name.clone().unwrap_or_default(),
                position: monitor.physical_position.to_array(),
                size: [monitor.physical_width, monitor.physical_height],
            })
            .collect(),
    };
    if *displays != current {
        *displays = current;
    }
}

fn assign_display(
    settings: &mut Settings,
    displays: &Displays,
    index: Option<usize>,
    gm_role: bool,
) {
    let mut next = settings.preferences.clone();
    let id = index.map(|index| displays.ids[index].clone());
    if let (Some(index), Some((gm, table))) = (index, displays.assignment(&next))
        && gm != table
    {
        if gm_role && index == table {
            next.table_display = Some(displays.ids[gm].clone());
        } else if !gm_role && index == gm {
            next.gm_display = Some(displays.ids[table].clone());
        }
    }
    if gm_role {
        next.gm_display = id;
    } else {
        next.table_display = id;
    }
    settings.save(next);
}

#[allow(clippy::too_many_arguments)]
pub(super) fn settings_input(
    mut commands: Commands,
    mut settings: ResMut<Settings>,
    mut library: ResMut<Library>,
    displays: Res<Displays>,
    mouse: Res<ButtonInput<MouseButton>>,
    keys: Res<ButtonInput<KeyCode>>,
    windows: Query<(Entity, &Window, Option<&CursorIcon>), With<PrimaryWindow>>,
) {
    if settings.closed_this_frame {
        settings.closed_this_frame = false;
    }
    if !settings.open {
        return;
    }
    let Ok((entity, window, icon)) = windows.single() else {
        return;
    };
    if let Some(picker) = &settings.picker {
        let result = picker.lock().ok().map(|receiver| receiver.try_recv());
        if !matches!(result, Some(Err(TryRecvError::Empty))) {
            settings.picker = None;
            if let Some(Ok(Some(folder))) = result {
                settings.change_directory(&mut library, Some(folder));
            }
        }
        return;
    }
    let layout = settings_layout(
        window.width(),
        window.height(),
        displays.ids.len(),
        settings.page,
    );
    if settings.page != layout.first / layout.rows {
        settings.page = layout.first / layout.rows;
    }
    let hover = window
        .cursor_position()
        .and_then(|p| hit(&layout.buttons, p.x, p.y));
    if settings.hover != hover {
        settings.hover = hover;
    }
    set_cursor(&mut commands, entity, icon, hover.is_some());
    let action = if keys.just_pressed(KeyCode::Escape) {
        Some(SettingButton::Back)
    } else if mouse.just_pressed(MouseButton::Left) {
        hover
    } else {
        None
    };
    match action {
        Some(SettingButton::Back) => {
            settings.open = false;
            settings.closed_this_frame = true;
            settings.hover = None;
        }
        Some(SettingButton::Language(language)) => {
            let mut preferences = settings.preferences.clone();
            preferences.language = language;
            settings.save(preferences);
        }
        Some(SettingButton::Folder) => settings.pick_folder(),
        Some(SettingButton::DefaultFolder) => settings.change_directory(&mut library, None),
        Some(SettingButton::Gm(index)) => assign_display(&mut settings, &displays, index, true),
        Some(SettingButton::Table(index)) => assign_display(&mut settings, &displays, index, false),
        Some(SettingButton::Previous) => settings.page = settings.page.saturating_sub(1),
        Some(SettingButton::Next) => settings.page += 1,
        None => {}
    }
}

#[cfg(test)]
mod tests {
    #![allow(clippy::unwrap_used)]

    use super::*;
    use table_core::campaign::Campaign;
    use table_core::demo::demo_tavern;
    use table_core::store::{save_campaign, save_scene};

    #[test]
    fn fresh_default_library_opens_home_before_the_registry() {
        use crate::table::library::{Screen, setup_library, start_input};
        use table_core::screens::{StartItem, start_buttons};

        let temp = tempfile::tempdir().unwrap();
        let root = temp.path().join("DnD Table");
        let mut app = App::new();
        app.insert_resource(Settings {
            preferences: Preferences::default(),
            default_dir: root.clone(),
            file: temp.path().join("settings.ron"),
            open: false,
            closed_this_frame: false,
            page: 0,
            hover: None,
            message: None,
            picker: None,
        })
        .init_resource::<Assets<Image>>()
        .init_resource::<Screen>()
        .init_resource::<crate::updater::Updater>()
        .init_resource::<ButtonInput<MouseButton>>()
        .init_resource::<ButtonInput<KeyCode>>()
        .add_systems(Startup, (crate::textures::load_pack, setup_library).chain())
        .add_systems(Update, start_input.run_if(resource_equals(Screen::Start)));

        let mut window = Window {
            resolution: (1280, 720).into(),
            ..default()
        };
        let (_, editor) = start_buttons(window.width(), window.height())
            .into_iter()
            .find(|(item, _)| *item == StartItem::Editor)
            .unwrap();
        window.set_cursor_position(Some(Vec2::new(
            editor.x + editor.w / 2.0,
            editor.y + editor.h / 2.0,
        )));
        app.world_mut().spawn((window, PrimaryWindow));
        app.update();

        let library = app.world().resource::<Library>();
        assert_eq!(library.dir, data_scenes_dir(&root));
        assert_eq!(library.scenes.len(), 32);
        assert!(library.unavailable.is_empty());
        assert!(library.dir.join(".starter-scenes").is_dir());
        assert_eq!(*app.world().resource::<Screen>(), Screen::Start);

        app.world_mut()
            .resource_mut::<ButtonInput<MouseButton>>()
            .press(MouseButton::Left);
        app.update();
        assert_eq!(*app.world().resource::<Screen>(), Screen::Registry);
    }

    #[test]
    fn changing_folders_reloads_the_library_and_keeps_the_previous_files() {
        let temp = tempfile::tempdir().unwrap();
        let original = temp.path().join("original");
        let selected = temp.path().join("selected");
        let mut settings = Settings {
            preferences: Preferences::default(),
            open: true,
            closed_this_frame: false,
            page: 0,
            hover: None,
            message: None,
            default_dir: original.clone(),
            file: temp.path().join("config").join("settings.ron"),
            picker: None,
        };
        let mut library = Library::new(&original);
        let pack = table_core::pack::pack_from_ron(include_str!(
            "../../../../assets/packs/dndavid/pack.ron"
        ))
        .unwrap();
        library.resources = Some(table_core::pack::SceneResources::new(
            &pack,
            std::collections::HashSet::new(),
            std::collections::HashSet::new(),
        ));
        save_scene(&library.dir, "original", &demo_tavern()).unwrap();
        save_scene(&data_scenes_dir(&selected), "selected", &demo_tavern()).unwrap();
        save_campaign(
            &data_campaigns_dir(&selected),
            "selected",
            &Campaign::new("Campaign"),
        )
        .unwrap();

        settings.change_directory(&mut library, Some(selected.clone()));
        assert!(library.scene("selected").is_some());
        assert!(!library.unavailable.is_empty());
        assert!(library.scene("original").is_none());
        assert_eq!(library.campaigns.len(), 1);
        assert!(data_scenes_dir(&original).join("original.ron").is_file());
        assert_eq!(
            Preferences::load(&settings.file).unwrap().data_dir,
            Some(selected.clone())
        );

        let invalid = temp.path().join("file");
        std::fs::write(&invalid, []).unwrap();
        settings.change_directory(&mut library, Some(invalid));
        assert_eq!(settings.data_dir(), selected);
        assert!(library.scene("selected").is_some());
        assert!(!library.unavailable.is_empty());
        assert!(settings.message.is_some());

        settings.change_directory(&mut library, None);
        assert!(library.scene("original").is_some());
        assert_eq!(library.campaigns, []);
        assert!(data_scenes_dir(&selected).join("selected.ron").is_file());
        assert_eq!(Preferences::load(&settings.file).unwrap().data_dir, None);
    }
}
