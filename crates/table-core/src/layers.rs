//! What the GM's map shows: floor, walls, props, effects, light and fog can each be hidden in
//! the GM window, to see what lies under them. The table always shows everything.

/// A part of the map the GM can hide in the GM window.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Layer {
    Floor,
    Walls,
    Props,
    Effects,
    Light,
    Fog,
}

impl Layer {
    pub const ALL: [Self; 6] = [
        Self::Floor,
        Self::Walls,
        Self::Props,
        Self::Effects,
        Self::Light,
        Self::Fog,
    ];

    /// The short name under its eye on the ribbon.
    #[must_use]
    pub fn name(self) -> &'static str {
        match self {
            Self::Floor => crate::tr!("Пол", "Floor"),
            Self::Walls => crate::tr!("Стены", "Walls"),
            Self::Props => crate::tr!("Предм.", "Props"),
            Self::Effects => crate::tr!("Эффекты", "Effects"),
            Self::Light => crate::tr!("Свет", "Light"),
            Self::Fog => crate::tr!("Туман", "Fog"),
        }
    }

    /// What it hides, for the hint.
    #[must_use]
    pub fn hint(self) -> &'static str {
        match self {
            Self::Floor => crate::tr!("пол и землю", "floor and ground"),
            Self::Walls => crate::tr!("стены и двери", "walls and doors"),
            Self::Props => crate::tr!("предметы", "props"),
            Self::Effects => crate::tr!(
                "огонь, дым и прочие эффекты",
                "fire, smoke and other effects"
            ),
            Self::Light => crate::tr!("тени от освещения", "lighting shadows"),
            Self::Fog => crate::tr!("туман войны", "fog of war"),
        }
    }

    const fn bit(self) -> u8 {
        match self {
            Self::Floor => 1,
            Self::Walls => 2,
            Self::Props => 4,
            Self::Effects => 8,
            Self::Light => 16,
            Self::Fog => 32,
        }
    }
}

/// Which layers the GM window shows. All of them at first.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct Layers(u8);

impl Default for Layers {
    fn default() -> Self {
        Self(0b11_1111)
    }
}

impl Layers {
    #[must_use]
    pub const fn shows(self, layer: Layer) -> bool {
        self.0 & layer.bit() != 0
    }

    pub fn toggle(&mut self, layer: Layer) {
        self.0 ^= layer.bit();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_layer_shows_at_first_and_toggles_on_its_own() {
        let mut layers = Layers::default();
        for layer in Layer::ALL {
            assert!(layers.shows(layer), "{layer:?}");
        }
        layers.toggle(Layer::Fog);
        assert!(!layers.shows(Layer::Fog));
        for layer in Layer::ALL.into_iter().filter(|&l| l != Layer::Fog) {
            assert!(layers.shows(layer), "{layer:?}");
        }
        layers.toggle(Layer::Fog);
        assert_eq!(layers, Layers::default());
    }

    #[test]
    fn layers_have_short_distinct_names_and_hints() {
        let names: Vec<&str> = Layer::ALL.iter().map(|l| l.name()).collect();
        for (i, n) in names.iter().enumerate() {
            assert!(n.chars().count() <= 7, "{n}");
            assert!(!names[i + 1..].contains(n), "{n}");
        }
        for l in Layer::ALL {
            assert_ne!(l.hint(), "");
        }
    }
}
