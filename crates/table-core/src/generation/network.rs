//! Connect neighbouring slots using a seeded spanning tree and a few spare links.
use super::terrain::{coordinate_hash, noise_key};
use crate::grid::CellPos;

pub(super) fn links(slots: &[CellPos], seed: u64) -> Vec<(usize, usize)> {
    let key = noise_key(seed, b"connections");
    let mut candidates = Vec::new();
    for (i, a) in slots.iter().enumerate() {
        for (j, b) in slots.iter().enumerate().skip(i + 1) {
            if a.x.abs_diff(b.x) + a.y.abs_diff(b.y) == 1 {
                candidates.push((i, j));
            }
        }
    }
    candidates.sort_by_key(|&(i, j)| {
        coordinate_hash(
            key,
            slots[i].x,
            slots[i].y * 2 + u32::from(slots[i].y == slots[j].y),
        )
    });
    let mut labels: Vec<_> = (0..slots.len()).collect();
    let mut paths = Vec::new();
    let mut spares = Vec::new();
    for (i, j) in candidates {
        let (from, to) = (labels[i], labels[j]);
        if from == to {
            spares.push((i, j));
        } else {
            paths.push((i, j));
            for group in &mut labels {
                if *group == from {
                    *group = to;
                }
            }
        }
    }
    // One loop on small maps. Larger ones keep dead ends as well as shortcuts.
    let loops = slots.len().div_ceil(if key & 1 == 0 { 7 } else { 10 });
    paths.extend(spares.into_iter().take(loops));
    paths
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn seeds_change_connections_even_when_room_sizes_are_fixed() {
        let slots: Vec<_> = (0..3)
            .flat_map(|y| (0..4).map(move |x| CellPos::new(x, y)))
            .collect();
        let mut variants = std::collections::BTreeSet::new();
        for seed in 0..32 {
            let mut edges = links(&slots, seed);
            let mut degree = [0; 12];
            let mut joined = [false; 12];
            joined[0] = true;
            for &(a, b) in &edges {
                degree[a] += 1;
                degree[b] += 1;
            }
            for _ in 0..slots.len() {
                for &(a, b) in &edges {
                    if joined[a] || joined[b] {
                        joined[a] = true;
                        joined[b] = true;
                    }
                }
            }
            assert!(joined.into_iter().all(|v| v));
            assert!(degree.into_iter().any(|d| d >= 3));
            assert!(edges.len() >= slots.len());
            edges.sort_unstable();
            variants.insert(edges);
        }
        assert!(variants.len() >= 16);
    }
}
