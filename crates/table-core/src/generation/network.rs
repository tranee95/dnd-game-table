//! Grow outwards from a landmark. Prefer nearby neighbours, then close
//! the longest detours first. River banks form separate components.
use super::{
    district::{Site, sample},
    terrain::{coordinate_hash, noise_key},
};

fn neighbours(a: Site, b: Site) -> bool {
    ((a.x + a.w == b.x || b.x + b.w == a.x) && a.y.max(b.y) < (a.y + a.h).min(b.y + b.h))
        || ((a.y + a.h == b.y || b.y + b.h == a.y) && a.x.max(b.x) < (a.x + a.w).min(b.x + b.w))
}

pub(super) fn links(sites: &[Site], focal: usize, seed: u64) -> Vec<(usize, usize)> {
    let key = noise_key(seed, b"connections");
    let mut candidates = Vec::new();
    for (i, &a) in sites.iter().enumerate() {
        for (j, &b) in sites.iter().enumerate().skip(i + 1) {
            if neighbours(a, b) {
                candidates.push((i, j));
            }
        }
    }
    candidates.sort_by_cached_key(|&(i, j)| {
        let (a, b) = (sites[i].center(), sites[j].center());
        let distance = a.x.abs_diff(b.x) + a.y.abs_diff(b.y);
        let bias = if key & 1 == 0 && (i == focal || j == focal) {
            2
        } else {
            1
        };
        distance / bias + sample(coordinate_hash(key, a.x + b.x, a.y + b.y), 17)
    });
    let mut reached = vec![false; sites.len()];
    reached[focal] = true;
    let mut edges = Vec::new();
    while let Some(next) = reached.iter().position(|&v| !v) {
        if let Some(k) = candidates
            .iter()
            .position(|&(a, b)| reached[a] != reached[b])
        {
            let (a, b) = candidates.remove(k);
            reached[a] = true;
            reached[b] = true;
            edges.push((a, b));
        } else {
            reached[next] = true;
        }
    }
    let loops = sites.len().div_ceil(if key & 2 == 0 { 5 } else { 6 });
    // If the only detour closes a triangle, try a second shortcut so
    // routes can branch beyond that one junction.
    for attempt in 0..loops.max(2) {
        if candidates.is_empty() {
            break;
        }
        let mut longest = 0;
        let mut best = 0;
        for start in 0..sites.len() {
            let mut dist = vec![usize::MAX; sites.len()];
            dist[start] = 0;
            let mut queue = std::collections::VecDeque::from([start]);
            while let Some(p) = queue.pop_front() {
                for &(a, b) in &edges {
                    let q = if a == p {
                        b
                    } else if b == p {
                        a
                    } else {
                        continue;
                    };
                    if dist[q] == usize::MAX {
                        dist[q] = dist[p] + 1;
                        queue.push_back(q);
                    }
                }
            }
            for (k, &(a, b)) in candidates.iter().enumerate() {
                if a == start && dist[b] > longest {
                    longest = dist[b];
                    best = k;
                }
            }
        }
        edges.push(candidates.remove(best));
        if attempt == 0 && loops == 1 && longest > 2 {
            break;
        }
    }
    edges
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn seeds_change_connections_even_when_room_sizes_are_fixed() {
        let sites: Vec<_> = (0..3)
            .flat_map(|y| {
                (0..4).map(move |x| Site {
                    x: x * 8,
                    y: y * 8,
                    w: 8,
                    h: 8,
                })
            })
            .collect();
        let mut variants = std::collections::BTreeSet::new();
        for seed in 0..32 {
            let mut edges = links(&sites, 5, seed);
            let mut degree = [0; 12];
            let mut joined = [false; 12];
            joined[0] = true;
            for &(a, b) in &edges {
                degree[a] += 1;
                degree[b] += 1;
            }
            for _ in 0..sites.len() {
                for &(a, b) in &edges {
                    if joined[a] || joined[b] {
                        joined[a] = true;
                        joined[b] = true;
                    }
                }
            }
            assert!(joined.into_iter().all(|v| v));
            assert!(degree.into_iter().any(|d| d >= 3));
            assert!(edges.len() >= sites.len());
            edges.sort_unstable();
            variants.insert(edges);
        }
        assert!(variants.len() >= 16);
    }
}
