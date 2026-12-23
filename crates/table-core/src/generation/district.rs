//! Allocate space to whole wings before fitting individual rooms.
//! All bounds are exclusive on the right and bottom. Two cells on each
//! side are kept for a wall and a passage shared by adjoining districts.
use super::terrain::{hash, noise_key};
use crate::grid::{CellPos, GridSize};

pub(super) const MIN: u32 = 8;

#[derive(Debug, Copy, Clone)]
pub(super) struct Site {
    pub x: u32,
    pub y: u32,
    pub w: u32,
    pub h: u32,
}

impl Site {
    fn cut(self, across: bool, at: u32) -> (Self, Self) {
        if across {
            (
                Self { w: at, ..self },
                Self {
                    x: self.x + at,
                    w: self.w - at,
                    ..self
                },
            )
        } else {
            (
                Self { h: at, ..self },
                Self {
                    y: self.y + at,
                    h: self.h - at,
                    ..self
                },
            )
        }
    }

    fn transpose(self) -> Self {
        Self {
            x: self.y,
            y: self.x,
            w: self.h,
            h: self.w,
        }
    }

    pub fn center(self) -> CellPos {
        CellPos::new(self.x + self.w / 2, self.y + self.h / 2)
    }

    // Choose how many rooms go on either side of the cut. The legal
    // interval for its position follows from their remaining capacity.
    fn divide(self, n: u32, key: u64, sites: &mut Vec<Self>) {
        if n == 1 {
            sites.push(self);
            return;
        }
        let vertical =
            self.w >= 2 * MIN && (self.h < 2 * MIN || self.w * (8 + sample(key, 6)) >= self.h * 10);
        let (length, depth) = if vertical {
            (self.w, self.h)
        } else {
            (self.h, self.w)
        };
        let lanes = depth / MIN;
        let share = if n <= 4 {
            50
        } else {
            30 + sample(hash(key), 41)
        };
        let first = (1..n)
            .filter(|&a| a.div_ceil(lanes) + (n - a).div_ceil(lanes) <= length / MIN)
            .min_by_key(|&a| (100 * a).abs_diff(share * n))
            .unwrap_or(1);
        let low = first.div_ceil(lanes) * MIN;
        let high = length - (n - first).div_ceil(lanes) * MIN;
        let at = (length * first / n).clamp(low, high);
        let margin = (length / 6).min((high - low) / 2);
        let start = at.saturating_sub(margin).max(low);
        let stop = (at + margin).min(high);
        let (a, b) = self.cut(vertical, start + sample(hash(!key), stop - start + 1));
        a.divide(first, hash(key ^ 1), sites);
        b.divide(n - first, hash(key ^ 2), sites);
    }

    // A processional axis and two wings. Mirror the wings in a formal
    // building or let each acquire its own side chambers.
    fn wings(self, n: u32, key: u64, sites: &mut Vec<Self>) -> bool {
        let rotate = self.h > self.w;
        let site = if rotate { self.transpose() } else { self };
        if site.h < 2 * MIN || site.w < 3 * MIN || n < 5 {
            return false;
        }
        let side_count = (n - 1) / 2;
        let side_min = side_count.div_ceil(site.h / MIN) * MIN;
        if site.w < side_min * 2 + MIN {
            return false;
        }
        let width = (site.w * 3 / 10).clamp(side_min, (site.w - MIN) / 2);
        let (west, rest) = site.cut(true, width);
        let (middle, east) = rest.cut(true, rest.w - width);
        west.divide(side_count, key, sites);
        let middle_count = n - side_count * 2;
        if middle_count == 2 {
            let (hall, vestibule) = middle.cut(false, (site.h * 2 / 3).min(site.h - MIN));
            sites.extend([hall, vestibule]);
        } else {
            sites.push(middle);
        }
        east.divide(
            side_count,
            if key & 1 == 0 { key } else { hash(key) },
            sites,
        );
        if rotate {
            for s in sites {
                *s = s.transpose();
            }
        }
        true
    }
}

pub(super) fn sample(key: u64, range: u32) -> u32 {
    u32::try_from(key % u64::from(range)).unwrap_or(0)
}

#[derive(Debug)]
pub(super) struct Plan {
    pub sites: Vec<Site>,
    pub river: Option<u32>,
    pub focal: usize,
    pub formal: bool,
}

impl Plan {
    pub fn new(grid: GridSize, count: u32, seed: u64, theme: &str) -> Self {
        let key = noise_key(seed, b"wings");
        let root = Site {
            x: 0,
            y: 0,
            w: grid.cols(),
            h: grid.rows(),
        };
        let mut sites = Vec::new();
        let mut river = None;
        let mut formal = false;
        let lanes = root.w / MIN;
        let north = count / 2;
        let low = north.div_ceil(lanes) * MIN;
        let south = (count - north).div_ceil(lanes) * MIN;
        let axial = match theme {
            "castle" | "crypt_cave" => key % 4 != 1,
            "stone_dungeon" | "starter_frost" | "tavern_house" => key & 1 == 0,
            _ => false,
        };
        if theme == "roads_crossings" && north > 0 && low + south + 6 <= root.h {
            let line = (root.h / 2).clamp(low + 3, root.h - south - 3);
            river = Some(line);
            let (a, rest) = root.cut(false, line - 3);
            let (_, b) = rest.cut(false, 6);
            a.divide(north, key, &mut sites);
            b.divide(count - north, hash(key), &mut sites);
        } else if axial && root.wings(count, key, &mut sites) {
            formal = true;
        } else if count == 4 && super::geometry::can_loop(grid) {
            // Preserve two independent routes even on a very wide table.
            let x = MIN + sample(key, root.w - 2 * MIN + 1);
            let y = MIN + sample(hash(key), root.h - 2 * MIN + 1);
            let (a, b) = root.cut(true, x);
            let (nw, sw) = a.cut(false, y);
            let (ne, se) = b.cut(false, y);
            sites.extend([nw, ne, sw, se]);
        } else {
            root.divide(count, key, &mut sites);
            // Keep a four-way junction when a long strip, or a pair of
            // offset wings with five rooms, would leave only short detours.
            if count >= 5
                && super::geometry::can_loop(grid)
                && (count == 5 || sites.iter().all(|s| s.x == 0) || sites.iter().all(|s| s.y == 0))
            {
                sites.clear();
                let across = root.w >= root.h;
                let length = root.w.max(root.h);
                let depth = root.w.min(root.h);
                let (head, rest) =
                    root.cut(across, (length * 2 / count).clamp(MIN, length - 2 * MIN));
                let (first, second) = head.cut(!across, depth / 2);
                let (left, right) = rest.cut(!across, depth / 2);
                sites.extend([first, second]);
                left.divide(count / 2 - 1, key, &mut sites);
                right.divide(count - count / 2 - 1, hash(key), &mut sites);
            }
        }
        // Give the party a top approach and an exit on the opposite bank.
        let first = sites
            .iter()
            .enumerate()
            .filter(|(_, s)| s.y == 0)
            .min_by_key(|(_, s)| hash(key ^ u64::from(s.x)))
            .map_or(0, |(i, _)| i);
        sites.swap(0, first);
        let entry = sites[0].center();
        let last = sites
            .iter()
            .enumerate()
            .filter(|(_, s)| s.y + s.h == root.h)
            .max_by_key(|(_, s)| s.center().x.abs_diff(entry.x))
            .map_or(0, |(i, _)| i);
        sites.swap(last, count as usize - 1);
        let focal = sites
            .iter()
            .enumerate()
            .max_by_key(|(_, s)| s.w * s.h)
            .map_or(0, |(i, _)| i);
        Self {
            sites,
            river,
            focal,
            formal,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn wings_and_banks_keep_the_entire_room_budget_even_at_capacity() {
        for (w, h) in [(8, 64), (32, 16), (24, 37), (41, 26), (63, 64), (64, 64)] {
            let Ok(grid) = GridSize::new(w, h) else {
                panic!()
            };
            for n in 1..=crate::generation::geometry::capacity(grid) {
                for seed in 0..8 {
                    for theme in ["stone_dungeon", "roads_crossings", "castle"] {
                        let plan = Plan::new(grid, n, seed, theme);
                        assert_eq!(plan.sites.len(), n as usize);
                        assert_eq!(plan.sites[0].y, 0);
                        let last = plan.sites[n as usize - 1];
                        assert_eq!(last.y + last.h, h);
                        for (i, a) in plan.sites.iter().enumerate() {
                            assert!(a.w >= MIN && a.h >= MIN && a.x + a.w <= w && a.y + a.h <= h);
                            if let Some(line) = plan.river {
                                assert!(a.y + a.h <= line - 3 || a.y >= line + 3);
                            }
                            for b in &plan.sites[..i] {
                                assert!(
                                    a.x + a.w <= b.x
                                        || b.x + b.w <= a.x
                                        || a.y + a.h <= b.y
                                        || b.y + b.h <= a.y
                                );
                            }
                        }
                    }
                }
            }
        }
    }
}
