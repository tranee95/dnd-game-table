//! Saved player-facing images and markers, and the shared viewport for presenting them.

use std::sync::{Arc, OnceLock};

use crate::preview::Picture;

use base64::{Engine as _, engine::general_purpose::STANDARD};
use serde::{Deserialize, Deserializer, Serialize, Serializer};

pub const MAX_IMAGE_BYTES: usize = 12 * 1024 * 1024;
pub const MAX_IMAGE_SIDE: u32 = 8192;
pub const MAX_IMAGE_PIXELS: u64 = 32_000_000;
pub(crate) const MAX_MARKERS: usize = 99;
const MAX_ZOOM: f32 = 16.0;

#[derive(Clone)]
struct ImageBytes {
    data: Arc<[u8]>,
    thumbnail: Arc<OnceLock<Option<Picture>>>,
}

impl ImageBytes {
    fn new(data: Vec<u8>) -> Self {
        Self {
            data: data.into(),
            thumbnail: Arc::default(),
        }
    }
}

impl PartialEq for ImageBytes {
    fn eq(&self, other: &Self) -> bool {
        self.data == other.data
    }
}

impl Eq for ImageBytes {}

impl std::fmt::Debug for ImageBytes {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("ImageBytes")
            .field("len", &self.data.len())
            .finish_non_exhaustive()
    }
}

impl Serialize for ImageBytes {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        serializer.serialize_str(&STANDARD.encode(&self.data))
    }
}

impl<'de> Deserialize<'de> for ImageBytes {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        let encoded = String::deserialize(deserializer)?;
        if encoded.len() > MAX_IMAGE_BYTES.div_ceil(3) * 4 {
            return Err(serde::de::Error::custom("image file is too large"));
        }
        STANDARD
            .decode(encoded)
            .map(Self::new)
            .map_err(serde::de::Error::custom)
    }
}

/// One imported picture. Marker positions are stored in source pixels from the top left.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ImageBoard {
    bytes: ImageBytes,
    size: [u32; 2],
    markers: Vec<[u32; 2]>,
}

impl ImageBoard {
    #[must_use]
    pub fn new(bytes: Vec<u8>, size: [u32; 2]) -> Option<Self> {
        (!bytes.is_empty() && bytes.len() <= MAX_IMAGE_BYTES && supported_size(size)).then(|| {
            Self {
                bytes: ImageBytes::new(bytes),
                size,
                markers: Vec::new(),
            }
        })
    }

    #[must_use]
    pub fn bytes(&self) -> &[u8] {
        &self.bytes.data
    }

    /// Undo and saved copies share the encoded data, including when marks change.
    #[must_use]
    pub fn shared_bytes(&self) -> Arc<[u8]> {
        Arc::clone(&self.bytes.data)
    }

    #[must_use]
    pub fn thumbnail(&self, make: impl FnOnce() -> Option<Picture>) -> Option<&Picture> {
        self.bytes.thumbnail.get_or_init(make).as_ref()
    }

    #[must_use]
    pub const fn size(&self) -> [u32; 2] {
        self.size
    }

    #[must_use]
    pub fn markers(&self) -> &[[u32; 2]] {
        &self.markers
    }

    pub fn add_marker(&mut self, pixel: [u32; 2]) -> bool {
        if self.markers.len() >= MAX_MARKERS
            || !self.contains(pixel)
            || self.markers.contains(&pixel)
        {
            return false;
        }
        self.markers.push(pixel);
        true
    }

    pub fn remove_marker(&mut self, index: usize) {
        if index < self.markers.len() {
            self.markers.remove(index);
        }
    }

    pub(crate) fn contains(&self, [x, y]: [u32; 2]) -> bool {
        x < self.size[0] && y < self.size[1]
    }

    pub(crate) fn valid(&self) -> bool {
        !self.bytes().is_empty()
            && self.bytes().len() <= MAX_IMAGE_BYTES
            && supported_size(self.size)
            && self.markers.len() <= MAX_MARKERS
            && self
                .markers
                .iter()
                .enumerate()
                .all(|(i, &point)| self.contains(point) && !self.markers[..i].contains(&point))
    }
}

#[must_use]
pub fn supported_size([w, h]: [u32; 2]) -> bool {
    (1..=MAX_IMAGE_SIDE).contains(&w)
        && (1..=MAX_IMAGE_SIDE).contains(&h)
        && u64::from(w) * u64::from(h) <= MAX_IMAGE_PIXELS
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ImageView {
    center: [f32; 2],
    zoom: f32,
}

impl Default for ImageView {
    fn default() -> Self {
        Self {
            center: [0.5; 2],
            zoom: 1.0,
        }
    }
}

#[derive(Debug, Clone, Copy)]
pub struct ImageFrame {
    /// Visible part of the image on screen, top-left and bottom-right.
    pub screen_min: [f32; 2],
    pub screen_max: [f32; 2],
    /// Corresponding rectangle in source pixels.
    pub source_min: [f32; 2],
    pub source_max: [f32; 2],
    origin: [f32; 2],
    scale: f32,
    size: [u32; 2],
}

// Source dimensions are bounded by MAX_IMAGE_SIDE.
#[allow(clippy::cast_precision_loss)]
impl ImageView {
    pub(crate) const fn focus(self) -> ([f32; 2], f32) {
        (self.center, self.zoom)
    }

    pub(crate) const fn from_focus(center: [f32; 2], zoom: f32) -> Self {
        Self { center, zoom }
    }

    #[must_use]
    pub fn frame(self, size: [u32; 2], screen: [f32; 2]) -> ImageFrame {
        let pixels = size.map(|side| side.max(1) as f32);
        let screen = screen.map(|side| side.max(1.0));
        let scale = (screen[0] / pixels[0]).min(screen[1] / pixels[1]) * self.zoom;
        let extent = pixels.map(|side| side * scale);
        let origin = std::array::from_fn(|i| {
            let centered = (screen[i] - extent[i]) * 0.5;
            (screen[i] * 0.5 - self.center[i] * extent[i])
                .clamp((screen[i] - extent[i]).min(centered), centered.max(0.0))
        });
        let screen_min = origin.map(|p| p.max(0.0));
        let screen_max = std::array::from_fn(|i| (origin[i] + extent[i]).min(screen[i]));
        let source_min = std::array::from_fn(|i| (screen_min[i] - origin[i]) / scale);
        let source_max =
            std::array::from_fn(|i| ((screen_max[i] - origin[i]) / scale).min(pixels[i]));
        ImageFrame {
            screen_min,
            screen_max,
            source_min,
            source_max,
            origin,
            scale,
            size,
        }
    }

    pub fn zoom_at(&mut self, size: [u32; 2], screen: [f32; 2], at: [f32; 2], factor: f32) {
        let before = self.frame(size, screen);
        self.zoom = (self.zoom * factor).clamp(1.0, MAX_ZOOM);
        let after = self.frame(size, screen);
        self.center = std::array::from_fn(|i| {
            let point = (at[i] - before.origin[i]) / before.scale;
            ((point - (at[i] - screen[i] * 0.5) / after.scale) / size[i].max(1) as f32)
                .clamp(0.0, 1.0)
        });
    }

    pub fn pan(&mut self, size: [u32; 2], screen: [f32; 2], delta: [f32; 2]) {
        let frame = self.frame(size, screen);
        self.center = std::array::from_fn(|i| {
            let extent = size[i].max(1) as f32 * frame.scale;
            let edge = (screen[i] * 0.5 / extent).min(0.5);
            ((screen[i] * 0.5 - frame.origin[i] - delta[i]) / extent).clamp(edge, 1.0 - edge)
        });
    }
}

impl ImageFrame {
    #[must_use]
    #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
    pub fn pixel_at(self, point: [f32; 2]) -> Option<[u32; 2]> {
        self.contains(point).then(|| {
            std::array::from_fn(|i| {
                (((point[i] - self.origin[i]) / self.scale) as u32)
                    .min(self.size[i].saturating_sub(1))
            })
        })
    }

    #[must_use]
    #[allow(clippy::cast_precision_loss)]
    pub fn marker_at(self, pixel: [u32; 2]) -> Option<[f32; 2]> {
        let point = std::array::from_fn(|i| self.origin[i] + (pixel[i] as f32 + 0.5) * self.scale);
        self.contains(point).then_some(point)
    }

    /// Index of the nearest visible marker inside the given screen-space radius.
    #[must_use]
    pub fn marker_near(self, markers: &[[u32; 2]], at: [f32; 2], radius: f32) -> Option<usize> {
        markers
            .iter()
            .enumerate()
            .filter_map(|(index, &pixel)| {
                let [x, y] = self.marker_at(pixel)?;
                let distance = (x - at[0]).powi(2) + (y - at[1]).powi(2);
                (distance <= radius.powi(2)).then_some((index, distance))
            })
            .min_by(|a, b| a.1.total_cmp(&b.1))
            .map(|(index, _)| index)
    }

    fn contains(self, point: [f32; 2]) -> bool {
        (0..2).all(|i| point[i] >= self.screen_min[i] && point[i] < self.screen_max[i])
    }
}
