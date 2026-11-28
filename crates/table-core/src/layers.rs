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
    pub const fn name(self) -> &'static str {
        unimplemented!()
    }

    /// What it hides, for the hint.
    #[must_use]
    pub const fn hint(self) -> &'static str {
        unimplemented!()
    }

    const fn bit(self) -> u8 {
        unimplemented!()
    }
}

/// Which layers the GM window shows. All of them at first.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct Layers(u8);

impl Default for Layers {
    fn default() -> Self {
        unimplemented!()
    }
}

impl Layers {
    #[must_use]
    pub const fn shows(self, layer: Layer) -> bool {
        unimplemented!()
    }

    pub fn toggle(&mut self, layer: Layer) {
        unimplemented!()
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
