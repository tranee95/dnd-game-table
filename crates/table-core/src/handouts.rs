//! Campaign-owned images and ordered scene links. Pixels are measured in the original image.

use std::collections::{BTreeMap, BTreeSet};

use serde::{Deserialize, Serialize};

use crate::campaign::CampaignSceneId;
use crate::image_board::{ImageBoard, ImageView, MAX_MARKERS};

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
pub struct HandoutId(u32);

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum HandoutKind {
    Note,
    Portrait,
    Map,
    Artifact,
}

impl HandoutKind {
    pub const ALL: [Self; 4] = [Self::Note, Self::Portrait, Self::Map, Self::Artifact];

    #[must_use]
    pub fn label(self) -> &'static str {
        match self {
            Self::Note => crate::tr!("Записка", "Note"),
            Self::Portrait => crate::tr!("Портрет", "Portrait"),
            Self::Map => crate::tr!("Карта местности", "Regional map"),
            Self::Artifact => crate::tr!("Артефакт", "Artifact"),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Handout {
    id: HandoutId,
    name: String,
    kind: HandoutKind,
    comment: String,
    image: ImageBoard,
    party: Option<[u32; 2]>,
}

impl Handout {
    #[must_use]
    pub const fn id(&self) -> HandoutId {
        self.id
    }

    #[must_use]
    pub fn name(&self) -> &str {
        &self.name
    }

    #[must_use]
    pub const fn kind(&self) -> HandoutKind {
        self.kind
    }

    #[must_use]
    pub fn comment(&self) -> &str {
        &self.comment
    }

    #[must_use]
    pub const fn image(&self) -> &ImageBoard {
        &self.image
    }
}

/// Fixed-point focus and relative zoom. The same settings work on both displays.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
struct SavedImageView {
    center: [u16; 2],
    zoom: u16,
}

impl SavedImageView {
    const CENTER_UNITS: u16 = 32768;
    const ZOOM_UNITS: u16 = 2048;

    #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
    fn capture(view: ImageView) -> Self {
        let (center, zoom) = view.focus();
        Self {
            center: center.map(|p| (p * f32::from(Self::CENTER_UNITS)).round() as u16),
            zoom: (zoom * f32::from(Self::ZOOM_UNITS)).round() as u16,
        }
    }

    fn view(self) -> ImageView {
        ImageView::from_focus(
            self.center
                .map(|p| f32::from(p) / f32::from(Self::CENTER_UNITS)),
            f32::from(self.zoom) / f32::from(Self::ZOOM_UNITS),
        )
    }

    fn valid(self) -> bool {
        self.center.iter().all(|&p| p <= Self::CENTER_UNITS)
            && (Self::ZOOM_UNITS..=16 * Self::ZOOM_UNITS).contains(&self.zoom)
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct HandoutLink {
    id: HandoutId,
    frame: Option<SavedImageView>,
    markers: Vec<[u32; 2]>,
}

impl HandoutLink {
    #[must_use]
    pub const fn id(&self) -> HandoutId {
        self.id
    }
}

/// The renderer gets the image, crop and public marks. GM metadata stays on the card.
#[derive(Debug)]
pub struct HandoutPicture<'a> {
    pub image: &'a ImageBoard,
    pub view: ImageView,
    pub markers: &'a [[u32; 2]],
    pub party: Option<[u32; 2]>,
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Handouts {
    next_id: u32,
    cards: BTreeMap<HandoutId, Handout>,
    scenes: BTreeMap<CampaignSceneId, Vec<HandoutLink>>,
}

impl Handouts {
    pub fn add(
        &mut self,
        name: impl Into<String>,
        kind: HandoutKind,
        image: ImageBoard,
    ) -> Option<HandoutId> {
        let name = name.into();
        let name = name.trim();
        if name.is_empty() || !image.valid() || !image.markers().is_empty() {
            return None;
        }
        let id = HandoutId(self.next_id);
        self.next_id = self.next_id.checked_add(1)?;
        self.cards.insert(
            id,
            Handout {
                id,
                name: name.into(),
                kind,
                comment: String::new(),
                image,
                party: None,
            },
        );
        Some(id)
    }

    #[must_use]
    pub fn card(&self, id: HandoutId) -> Option<&Handout> {
        self.cards.get(&id)
    }

    pub fn search(&self, query: &str, kind: Option<HandoutKind>) -> impl Iterator<Item = &Handout> {
        let query = query.to_lowercase();
        self.cards
            .values()
            .filter(move |card| Self::matches(card, &query, kind))
    }

    fn matches(card: &Handout, query: &str, kind: Option<HandoutKind>) -> bool {
        if kind.is_some_and(|filter| filter != card.kind) {
            return false;
        }
        let name = card.name.to_lowercase();
        let label = card.kind.label().to_lowercase();
        query
            .split_whitespace()
            .all(|word| name.contains(word) || label.contains(word))
    }

    pub fn edit(&mut self, id: HandoutId, name: &str, kind: HandoutKind, comment: &str) -> bool {
        let Some(card) = self.cards.get_mut(&id).filter(|_| !name.trim().is_empty()) else {
            return false;
        };
        card.name = name.trim().into();
        card.kind = kind;
        card.comment = comment.into();
        if kind != HandoutKind::Map {
            card.party = None;
        }
        true
    }

    #[must_use]
    pub fn links(&self, scene: CampaignSceneId) -> &[HandoutLink] {
        self.scenes.get(&scene).map_or(&[], Vec::as_slice)
    }

    pub(crate) fn attach(&mut self, scene: CampaignSceneId, id: HandoutId) -> bool {
        if self.card(id).is_none() || self.links(scene).iter().any(|link| link.id == id) {
            return false;
        }
        self.scenes.entry(scene).or_default().push(HandoutLink {
            id,
            frame: None,
            markers: Vec::new(),
        });
        true
    }

    pub fn detach(&mut self, scene: CampaignSceneId, id: HandoutId) -> bool {
        let Some(links) = self.scenes.get_mut(&scene) else {
            return false;
        };
        let old_len = links.len();
        links.retain(|link| link.id != id);
        let changed = old_len != links.len();
        if links.is_empty() {
            self.scenes.remove(&scene);
        }
        changed
    }

    pub fn move_by(&mut self, scene: CampaignSceneId, id: HandoutId, offset: isize) -> bool {
        let Some(links) = self.scenes.get_mut(&scene) else {
            return false;
        };
        let Some(index) = links.iter().position(|link| link.id == id) else {
            return false;
        };
        let Some(target) = index
            .checked_add_signed(offset)
            .filter(|&i| i < links.len() && i != index)
        else {
            return false;
        };
        let link = links.remove(index);
        links.insert(target, link);
        true
    }

    pub(crate) fn remove_scene(&mut self, scene: CampaignSceneId) {
        self.scenes.remove(&scene);
    }

    fn link_mut(&mut self, scene: CampaignSceneId, id: HandoutId) -> Option<&mut HandoutLink> {
        self.scenes
            .get_mut(&scene)?
            .iter_mut()
            .find(|link| link.id == id)
    }

    #[must_use]
    pub fn picture(&self, scene: CampaignSceneId, id: HandoutId) -> Option<HandoutPicture<'_>> {
        let card = self.card(id)?;
        let link = self.links(scene).iter().find(|link| link.id == id);
        Some(HandoutPicture {
            image: &card.image,
            view: link
                .and_then(|link| link.frame)
                .map_or_else(ImageView::default, SavedImageView::view),
            markers: link.map_or(&[], |link| link.markers.as_slice()),
            party: card.party,
        })
    }

    pub fn save_frame(&mut self, scene: CampaignSceneId, id: HandoutId, view: ImageView) -> bool {
        let Some(link) = self.link_mut(scene, id) else {
            return false;
        };
        link.frame = Some(SavedImageView::capture(view));
        true
    }

    pub fn add_marker(&mut self, scene: CampaignSceneId, id: HandoutId, pixel: [u32; 2]) -> bool {
        if !self.card(id).is_some_and(|card| card.image.contains(pixel)) {
            return false;
        }
        let Some(link) = self.link_mut(scene, id) else {
            return false;
        };
        if link.markers.len() >= MAX_MARKERS || link.markers.contains(&pixel) {
            return false;
        }
        link.markers.push(pixel);
        true
    }

    pub fn remove_marker(&mut self, scene: CampaignSceneId, id: HandoutId, index: usize) -> bool {
        let Some(link) = self
            .link_mut(scene, id)
            .filter(|link| index < link.markers.len())
        else {
            return false;
        };
        link.markers.remove(index);
        true
    }

    /// Replaces the one party marker on this map, independently of the scene.
    pub fn place_party(&mut self, id: HandoutId, pixel: [u32; 2]) -> bool {
        let Some(card) = self.cards.get_mut(&id) else {
            return false;
        };
        if card.kind != HandoutKind::Map || !card.image.contains(pixel) || card.party == Some(pixel)
        {
            return false;
        }
        card.party = Some(pixel);
        true
    }

    pub(crate) fn validate(
        &self,
        scene_exists: impl Fn(CampaignSceneId) -> bool,
    ) -> Result<(), String> {
        for (&id, card) in &self.cards {
            if id != card.id
                || id.0 >= self.next_id
                || card.name.trim().is_empty()
                || !card.image.valid()
                || !card.image.markers().is_empty()
                || card.party.is_some_and(|point| {
                    card.kind != HandoutKind::Map || !card.image.contains(point)
                })
            {
                return Err("invalid handout card".into());
            }
        }
        for (&scene, links) in &self.scenes {
            if !scene_exists(scene) || links.is_empty() {
                return Err("invalid scene handout list".into());
            }
            let mut ids = BTreeSet::new();
            for link in links {
                let Some(card) = self.card(link.id) else {
                    return Err("missing campaign handout".into());
                };
                if !ids.insert(link.id)
                    || link.frame.is_some_and(|frame| !frame.valid())
                    || link.markers.len() > MAX_MARKERS
                    || !link.markers.iter().enumerate().all(|(i, &point)| {
                        card.image.contains(point) && !link.markers[..i].contains(&point)
                    })
                {
                    return Err("invalid scene handout link".into());
                }
            }
        }
        Ok(())
    }
}

/// Compact GM panel. Rows snap to the viewport so click targets and thumbnails share bounds.
#[derive(Debug, Clone, Copy)]
pub struct PanelLayout {
    pub panel: crate::registry::TileRect,
    pub visible: usize,
}

#[allow(
    clippy::cast_possible_truncation,
    clippy::cast_precision_loss,
    clippy::cast_sign_loss
)]
impl PanelLayout {
    const TOP: f32 = 143.0;
    const ROW: f32 = 52.0;

    #[must_use]
    pub fn new(width: f32, height: f32, centered: bool) -> Self {
        let w = if centered { width - 24.0 } else { width * 0.53 }.clamp(1.0, 470.0);
        let x = if centered {
            (width - w) * 0.5
        } else {
            width - w - 12.0
        };
        let h = (height - 24.0).max(1.0);
        Self::within(crate::registry::TileRect { x, y: 12.0, w, h })
    }

    #[must_use]
    pub fn within(panel: crate::registry::TileRect) -> Self {
        Self {
            panel,
            visible: ((panel.h - Self::TOP - 56.0) / Self::ROW).floor().max(0.0) as usize,
        }
    }

    #[must_use]
    pub fn row(self, index: usize) -> crate::registry::TileRect {
        crate::registry::TileRect {
            x: self.panel.x + 12.0,
            y: self.panel.y + Self::TOP + index as f32 * Self::ROW,
            w: self.panel.w - 24.0,
            h: Self::ROW - 4.0,
        }
    }
}
