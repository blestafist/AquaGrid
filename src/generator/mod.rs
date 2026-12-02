use crate::model::{Coord, PuzzleDef};
use crate::solver::deduce::{run_deductive_solver, DeductionStats, Difficulty};
use crate::solver::{solve_puzzle, SolveResult};
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet};
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::{SystemTime, UNIX_EPOCH};

static SEED_COUNTER: AtomicU64 = AtomicU64::new(1);

/// Configuration for generating a random, uniquely & logically solvable Architekt puzzle.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct GenerateConfig {
    pub width: usize,
    pub height: usize,
    pub difficulty: Difficulty,
    #[serde(default)]
    pub seed: Option<u64>,
    #[serde(default)]
    pub title: Option<String>,
}

/// Result of generating a verified zero-guessing puzzle.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct GeneratedPuzzle {
    pub puzzle: PuzzleDef,
    pub requested_difficulty: Difficulty,
    pub actual_difficulty: Difficulty,
    pub stats: DeductionStats,
    pub seed: u64,
    /// Number of random layouts tried, including those sampled after the returned fallback.
    pub attempts: usize,
}

/// Fast deterministic SplitMix64 PRNG (zero external crate dependencies).
struct Rng {
    state: u64,
}

impl Rng {
    fn from_seed(seed: u64) -> Self {
        Self { state: seed }
    }

    fn next_u64(&mut self) -> u64 {
        self.state = self.state.wrapping_add(0x9e37_79b9_7f4a_7c15);
        let mut z = self.state;
        z = (z ^ (z >> 30)).wrapping_mul(0xbf58_476d_1ce4_e5b9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94d0_49bb_1331_11eb);
        z ^ (z >> 31)
    }

    fn gen_range(&mut self, upper: usize) -> usize {
        if upper <= 1 {
            return 0;
        }
        ((u128::from(self.next_u64()) * upper as u128) >> 64) as usize
    }

    fn shuffle<T>(&mut self, items: &mut [T]) {
        for i in (1..items.len()).rev() {
            let j = self.gen_range(i + 1);
            items.swap(i, j);
        }
    }
}

fn fresh_random_seed() -> u64 {
    let nanos = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0x517c_c1b7_2722_0a95, |d| d.as_nanos() as u64);
    let seq = SEED_COUNTER.fetch_add(1, Ordering::Relaxed);
    nanos ^ seq.wrapping_mul(0x9e37_79b9_7f4a_7c15)
}

#[derive(Clone)]
struct SolutionLayout {
    width: usize,
    height: usize,
    tanks: BTreeSet<Coord>,
    houses: BTreeSet<Coord>,
    /// Maps each house back to its paired tank.
    house_to_tank: BTreeMap<Coord, Coord>,
}

impl SolutionLayout {
    fn to_puzzle(&self, id: &str, title: &str) -> PuzzleDef {
        let mut row_clues = vec![0usize; self.height];
        let mut col_clues = vec![0usize; self.width];
        for &t in &self.tanks {
            row_clues[t.row] += 1;
            col_clues[t.col] += 1;
        }
        PuzzleDef::new(
            id,
            title,
            self.width,
            self.height,
            col_clues,
            row_clues,
            self.houses.iter().copied(),
        )
    }

    fn remove_pair_by_house(&mut self, house: Coord) -> bool {
        let Some(tank) = self.house_to_tank.remove(&house) else {
            return false;
        };
        self.houses.remove(&house);
        self.tanks.remove(&tank);
        true
    }

    fn reorient_house(&mut self, house: Coord, rng: &mut Rng) -> bool {
        let Some(&tank) = self.house_to_tank.get(&house) else {
            return false;
        };
        let mut options: Vec<Coord> = tank
            .ortho_neighbors(self.width, self.height)
            .into_iter()
            .filter(|&n| n != house && !self.tanks.contains(&n) && !self.houses.contains(&n))
            .collect();
        if options.is_empty() {
            return false;
        }
        let next_house = options.swap_remove(rng.gen_range(options.len()));
        self.houses.remove(&house);
        self.houses.insert(next_house);
        self.house_to_tank.remove(&house);
        self.house_to_tank.insert(next_house, tank);
        true
    }
}

fn can_place_tank(width: usize, height: usize, tanks: &[bool], c: Coord) -> bool {
    let idx = c.row * width + c.col;
    if tanks[idx] {
        return false;
    }
    !c.king_neighbors(width, height)
        .into_iter()
        .any(|n| tanks[n.row * width + n.col])
}

fn fill_empty_line(
    width: usize,
    height: usize,
    tank_grid: &mut [bool],
    tanks_vec: &mut Vec<Coord>,
    line_idx: usize,
    is_row: bool,
    rng: &mut Rng,
) {
    // Filling the other axis may already have put a tank on this line.
    if tanks_vec.iter().any(|t| {
        let line = if is_row { t.row } else { t.col };
        line == line_idx
    }) {
        return;
    }
    let cross_len = if is_row { width } else { height };
    let mut positions: Vec<usize> = (0..cross_len).collect();
    rng.shuffle(&mut positions);

    let coord_at = |pos: usize| {
        if is_row {
            Coord::new(line_idx, pos)
        } else {
            Coord::new(pos, line_idx)
        }
    };

    for &pos in &positions {
        let cand = coord_at(pos);
        if can_place_tank(width, height, tank_grid, cand) {
            tank_grid[cand.row * width + cand.col] = true;
            tanks_vec.push(cand);
            return;
        }
    }

    let near: Vec<usize> = tanks_vec
        .iter()
        .enumerate()
        .filter_map(|(idx, t)| {
            let coord_val = if is_row { t.row } else { t.col };
            (coord_val.abs_diff(line_idx) <= 2).then_some(idx)
        })
        .collect();
    if near.is_empty() {
        return;
    }

    let idx = near[rng.gen_range(near.len())];
    let old = tanks_vec.swap_remove(idx);
    tank_grid[old.row * width + old.col] = false;
    for &pos in &positions {
        let cand = coord_at(pos);
        if can_place_tank(width, height, tank_grid, cand) {
            tank_grid[cand.row * width + cand.col] = true;
            tanks_vec.push(cand);
            return;
        }
    }
    tank_grid[old.row * width + old.col] = true;
    tanks_vec.push(old);
}

fn find_house(
    tank: Coord,
    width: usize,
    height: usize,
    house_to_tank: &mut BTreeMap<Coord, Coord>,
    visited: &mut BTreeSet<Coord>,
) -> bool {
    for house in tank.ortho_neighbors(width, height) {
        // Tanks never touch, so these neighbors cannot be tank cells.
        if !visited.insert(house) {
            continue;
        }
        if let Some(&other) = house_to_tank.get(&house) {
            if !find_house(other, width, height, house_to_tank, visited) {
                continue;
            }
        }
        house_to_tank.insert(house, tank);
        return true;
    }
    false
}

fn build_random_layout(
    width: usize,
    height: usize,
    target_tanks: usize,
    avoid_zeros: bool,
    rng: &mut Rng,
) -> SolutionLayout {
    let total = width * height;
    let mut tank_grid = vec![false; total];
    let mut tanks_vec: Vec<Coord> = Vec::with_capacity(target_tanks + 4);

    let mut all_cells: Vec<Coord> = (0..total)
        .map(|i| Coord::new(i / width, i % width))
        .collect();
    rng.shuffle(&mut all_cells);

    for c in all_cells {
        if tanks_vec.len() >= target_tanks {
            break;
        }
        if can_place_tank(width, height, &tank_grid, c) {
            tank_grid[c.row * width + c.col] = true;
            tanks_vec.push(c);
        }
    }

    // Randomized local swap-and-pack to hit higher densities organically.
    let max_local_steps = total * 8;
    for _ in 0..max_local_steps {
        if tanks_vec.len() >= target_tanks || tanks_vec.is_empty() {
            break;
        }
        let pick_idx = rng.gen_range(tanks_vec.len());
        let removed = tanks_vec.swap_remove(pick_idx);
        tank_grid[removed.row * width + removed.col] = false;

        let r0 = removed.row.saturating_sub(2);
        let r1 = (removed.row + 3).min(height);
        let c0 = removed.col.saturating_sub(2);
        let c1 = (removed.col + 3).min(width);
        let mut local_cands = Vec::new();
        for r in r0..r1 {
            for c in c0..c1 {
                let coord = Coord::new(r, c);
                if coord != removed && can_place_tank(width, height, &tank_grid, coord) {
                    local_cands.push(coord);
                }
            }
        }
        rng.shuffle(&mut local_cands);

        let mut added = 0usize;
        for coord in local_cands {
            if can_place_tank(width, height, &tank_grid, coord) {
                tank_grid[coord.row * width + coord.col] = true;
                tanks_vec.push(coord);
                added += 1;
                if tanks_vec.len() >= target_tanks {
                    break;
                }
            }
        }
        if added == 0 && can_place_tank(width, height, &tank_grid, removed) {
            tank_grid[removed.row * width + removed.col] = true;
            tanks_vec.push(removed);
        }
    }

    // Eliminate empty clue lines on medium+ / hard / very hard boards.
    if avoid_zeros && width >= 7 && height >= 7 {
        for _ in 0..total {
            let mut row_counts = vec![0usize; height];
            let mut col_counts = vec![0usize; width];
            for &t in &tanks_vec {
                row_counts[t.row] += 1;
                col_counts[t.col] += 1;
            }
            let zero_rows: Vec<usize> = row_counts
                .iter()
                .enumerate()
                .filter_map(|(r, &cnt)| (cnt == 0).then_some(r))
                .collect();
            let zero_cols: Vec<usize> = col_counts
                .iter()
                .enumerate()
                .filter_map(|(c, &cnt)| (cnt == 0).then_some(c))
                .collect();
            if zero_rows.is_empty() && zero_cols.is_empty() {
                break;
            }
            if !zero_rows.is_empty() {
                let r = zero_rows[rng.gen_range(zero_rows.len())];
                fill_empty_line(width, height, &mut tank_grid, &mut tanks_vec, r, true, rng);
            }
            if !zero_cols.is_empty() {
                let c = zero_cols[rng.gen_range(zero_cols.len())];
                fill_empty_line(width, height, &mut tank_grid, &mut tanks_vec, c, false, rng);
            }
        }
    }

    // Pair each tank with an orthogonal house (most-constrained tanks first).
    rng.shuffle(&mut tanks_vec);
    tanks_vec.sort_by_key(|t| t.ortho_neighbors(width, height).len());

    let mut house_to_tank = BTreeMap::new();

    for tank in tanks_vec {
        let mut opts: Vec<Coord> = tank
            .ortho_neighbors(width, height)
            .into_iter()
            .filter(|n| !house_to_tank.contains_key(n))
            .collect();
        if opts.is_empty() {
            // Reassign existing pairs before giving up on a blocked tank.
            find_house(
                tank,
                width,
                height,
                &mut house_to_tank,
                &mut BTreeSet::new(),
            );
        } else {
            let house = opts.swap_remove(rng.gen_range(opts.len()));
            house_to_tank.insert(house, tank);
        }
    }

    SolutionLayout {
        width,
        height,
        tanks: house_to_tank.values().copied().collect(),
        houses: house_to_tank.keys().copied().collect(),
        house_to_tank,
    }
}

fn target_params(width: usize, height: usize, difficulty: Difficulty) -> (usize, bool, u8) {
    let cells = width * height;
    let max_packing = width.div_ceil(2) * height.div_ceil(2);
    let min_dim = width.min(height);

    match difficulty {
        Difficulty::Easy => {
            let lo = (min_dim / 2).max(2);
            let hi = (max_packing * 72 / 100).max(lo);
            let target = (cells * 17 / 100).clamp(lo, hi);
            (target, false, 1)
        }
        Difficulty::Medium => {
            let lo = (min_dim / 2).max(3);
            let hi = (max_packing * 79 / 100).max(lo);
            let target = (cells * 19 / 100).clamp(lo, hi);
            (target, width >= 8 && height >= 8, 2)
        }
        Difficulty::Hard => {
            let lo = (min_dim / 2).max(3);
            let hi = (max_packing * 84 / 100).max(lo);
            let target = (cells * 21 / 100).clamp(lo, hi);
            (target, width >= 8 && height >= 8, 3)
        }
        Difficulty::VeryHard => {
            let lo = (min_dim / 2).max(3);
            let hi = (max_packing * 87 / 100).max(lo);
            let target = (cells * 22 / 100).clamp(lo, hi);
            (target, width >= 7 && height >= 7, 4)
        }
    }
}

fn fallback_score(
    target: Difficulty,
    actual: Difficulty,
    stats: &DeductionStats,
) -> (u32, bool, usize, usize) {
    let distance = (target as u32).abs_diff(actual as u32);
    let tier1_pct = stats.tier1_houses_solved * 100 / stats.total_houses.max(1);
    let target_tier1 = match target {
        Difficulty::Easy => 100,
        Difficulty::Medium => 60,
        Difficulty::Hard => 20,
        Difficulty::VeryHard => 5,
    };
    // At equal distance, a puzzle that is easier than requested is the safer fallback.
    (
        distance,
        actual > target,
        tier1_pct.abs_diff(target_tier1),
        stats.zero_clues,
    )
}

fn default_title(width: usize, height: usize, difficulty: Difficulty) -> String {
    format!("AquaGrid {}×{} · {}", width, height, difficulty.label())
}

/// Generates a random Architekt puzzle verified to have a unique solution solvable
/// purely by logical deduction (without guessing).
pub fn generate_puzzle(config: &GenerateConfig) -> Result<GeneratedPuzzle, String> {
    if config.width < 4 || config.width > 30 || config.height < 4 || config.height > 30 {
        return Err("Grid width and height must be between 4 and 30".to_string());
    }

    let seed = config.seed.unwrap_or_else(fresh_random_seed);
    let mut rng = Rng::from_seed(seed);
    let (base_target, avoid_zeros, repair_tier) =
        target_params(config.width, config.height, config.difficulty);

    let custom_title = config
        .title
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty());

    let cells = config.width * config.height;
    let outer_attempts: usize = if cells >= 400 { 22 } else { 36 };
    let max_repairs = 28usize;

    let mut best_fallback: Option<GeneratedPuzzle> = None;
    let mut total_attempts = 0usize;

    for outer in 0..outer_attempts {
        total_attempts += 1;
        let jitter = rng.gen_range(5) as isize - 2;
        let target_tanks = (base_target as isize + jitter).max(2) as usize;
        let mut layout = build_random_layout(
            config.width,
            config.height,
            target_tanks,
            // Try both kinds of opening: zero clues can make basic progress easier.
            avoid_zeros && outer.is_multiple_of(2),
            &mut rng,
        );

        for repair_step in 0..=max_repairs {
            if layout.houses.len() < 2 {
                break;
            }
            let title = custom_title
                .map(str::to_string)
                .unwrap_or_else(|| default_title(config.width, config.height, config.difficulty));
            let candidate = layout.to_puzzle("generated", &title);

            let Ok(outcome) = run_deductive_solver(&candidate, repair_tier) else {
                break;
            };

            if outcome.stats.solved {
                if !matches!(solve_puzzle(&candidate, 2), SolveResult::Unique { .. }) {
                    break;
                }
                let actual = outcome
                    .stats
                    .suggested_difficulty
                    .unwrap_or(Difficulty::Easy);
                let final_title = custom_title
                    .map(str::to_string)
                    .unwrap_or_else(|| default_title(config.width, config.height, actual));
                let mut final_puzzle = candidate;
                final_puzzle.title = final_title;

                let result = GeneratedPuzzle {
                    puzzle: final_puzzle,
                    requested_difficulty: config.difficulty,
                    actual_difficulty: actual,
                    stats: outcome.stats,
                    seed,
                    attempts: total_attempts,
                };

                if actual == config.difficulty {
                    return Ok(result);
                }

                if best_fallback.as_ref().is_none_or(|best| {
                    fallback_score(config.difficulty, actual, &result.stats)
                        < fallback_score(config.difficulty, best.actual_difficulty, &best.stats)
                }) {
                    best_fallback = Some(result);
                }

                // Try a fresh layout if the difficulty didn't match.
                break;
            }

            if repair_step == max_repairs || outcome.stuck_houses.is_empty() {
                break;
            }

            let stuck_h = outcome.stuck_houses[rng.gen_range(outcome.stuck_houses.len())];
            let force_prune = repair_step % 6 == 5;
            if (force_prune || !layout.reorient_house(stuck_h, &mut rng))
                && (layout.houses.len() <= 2 || !layout.remove_pair_by_house(stuck_h))
            {
                break;
            }
        }
    }

    if let Some(mut best) = best_fallback {
        best.attempts = total_attempts;
        return Ok(best);
    }

    // Last attempts with all deduction tiers enabled.
    for _ in 0..8 {
        total_attempts += 1;
        let mut layout =
            build_random_layout(config.width, config.height, base_target, false, &mut rng);
        for _ in 0..64 {
            if layout.houses.len() < 2 {
                break;
            }
            let candidate = layout.to_puzzle("generated", "Generated");
            if let Ok(outcome) = run_deductive_solver(&candidate, 4) {
                if outcome.stats.solved
                    && matches!(solve_puzzle(&candidate, 2), SolveResult::Unique { .. })
                {
                    let actual = outcome
                        .stats
                        .suggested_difficulty
                        .unwrap_or(Difficulty::Easy);
                    let mut final_puzzle = candidate;
                    final_puzzle.title = custom_title
                        .map(str::to_string)
                        .unwrap_or_else(|| default_title(config.width, config.height, actual));
                    return Ok(GeneratedPuzzle {
                        puzzle: final_puzzle,
                        requested_difficulty: config.difficulty,
                        actual_difficulty: actual,
                        stats: outcome.stats,
                        seed,
                        attempts: total_attempts,
                    });
                }
                if let Some(&stuck_h) = outcome
                    .stuck_houses
                    .get(rng.gen_range(outcome.stuck_houses.len().max(1)))
                {
                    if !layout.reorient_house(stuck_h, &mut rng)
                        && !layout.remove_pair_by_house(stuck_h)
                    {
                        break;
                    }
                    continue;
                }
            }
            break;
        }
    }

    Err("Failed to generate a uniquely solvable puzzle within attempt budget".to_string())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::solver::deduce::analyze_puzzle;

    #[test]
    fn skips_a_line_already_filled_by_the_other_axis() {
        let tank = Coord::new(0, 0);
        let mut tanks = vec![tank];
        let mut grid = [false; 16];
        grid[0] = true;

        fill_empty_line(
            4,
            4,
            &mut grid,
            &mut tanks,
            0,
            false,
            &mut Rng::from_seed(1),
        );

        assert_eq!(tanks, vec![tank]);
    }

    #[test]
    fn reassigns_a_house_to_fit_a_blocked_tank() {
        let blocked = Coord::new(0, 0);
        let vertical = Coord::new(2, 0);
        let horizontal = Coord::new(0, 2);
        let mut pairs =
            BTreeMap::from([(Coord::new(1, 0), vertical), (Coord::new(0, 1), horizontal)]);

        assert!(find_house(blocked, 4, 4, &mut pairs, &mut BTreeSet::new()));
        assert_eq!(pairs.len(), 3);
        assert_eq!(
            pairs.values().copied().collect::<BTreeSet<_>>(),
            BTreeSet::from([blocked, vertical, horizontal])
        );
        assert!(pairs
            .iter()
            .all(|(house, tank)| tank.ortho_neighbors(4, 4).contains(house)));
    }

    #[test]
    fn generates_easy_medium_hard_8x8_with_zero_guessing_and_unique_solutions() {
        for difficulty in [Difficulty::Easy, Difficulty::Medium, Difficulty::Hard] {
            let res = generate_puzzle(&GenerateConfig {
                width: 8,
                height: 8,
                difficulty,
                seed: Some(100 + difficulty as u64),
                title: None,
            })
            .expect("8x8 generation must succeed");

            res.puzzle
                .validate()
                .expect("generated puzzle must validate");
            assert!(matches!(
                solve_puzzle(&res.puzzle, 2),
                SolveResult::Unique { .. }
            ));
            let stats = analyze_puzzle(&res.puzzle).expect("must analyze");
            assert!(stats.solved);
            assert_eq!(res.stats, stats);
            assert_eq!(stats.suggested_difficulty, Some(res.actual_difficulty));
        }
    }

    #[test]
    fn reports_all_layout_attempts_when_returning_a_fallback() {
        let fallback = (1..=4)
            .map(|seed| {
                generate_puzzle(&GenerateConfig {
                    width: 4,
                    height: 4,
                    difficulty: Difficulty::VeryHard,
                    seed: Some(seed),
                    title: None,
                })
                .unwrap()
            })
            .find(|res| res.actual_difficulty != res.requested_difficulty)
            .expect("a seed that returns a fallback on a 4x4");
        assert!(fallback.attempts >= 36);
        assert_eq!(
            fallback.puzzle.title,
            default_title(4, 4, fallback.actual_difficulty)
        );
    }

    #[test]
    fn prefers_easier_fallback_at_equal_distance() {
        use Difficulty::{Easy, Hard, Medium, VeryHard};

        let stats = analyze_puzzle(&crate::io::builtin_puzzles()[0]).unwrap();
        assert!(fallback_score(Medium, Easy, &stats) < fallback_score(Medium, Hard, &stats));
        assert!(fallback_score(Hard, VeryHard, &stats) < fallback_score(Hard, Easy, &stats));
    }

    #[test]
    #[ignore = "batch calibration; run in release mode via CI workflow dispatch"]
    fn generator_balance_report() {
        use std::time::Instant;

        // shortcut: fixed seeds measure generation, not player difficulty; tune with playtest feedback.
        const SAMPLES: usize = 8;
        println!("size,requested,easy,medium,hard,very_hard,no_result,avg_attempts,max_ms");
        for (width, height) in [
            (4, 4),
            (4, 12),
            (6, 6),
            (8, 8),
            (10, 10),
            (12, 12),
            (17, 16),
            (20, 16),
        ] {
            for difficulty in [
                Difficulty::Easy,
                Difficulty::Medium,
                Difficulty::Hard,
                Difficulty::VeryHard,
            ] {
                let mut results = [0; 4];
                let mut no_result = 0;
                let mut attempts = 0;
                let mut max_ms = 0;
                for seed in 1..=SAMPLES as u64 {
                    let start = Instant::now();
                    match generate_puzzle(&GenerateConfig {
                        width,
                        height,
                        difficulty,
                        seed: Some(seed),
                        title: None,
                    }) {
                        Ok(res) => {
                            results[res.actual_difficulty as usize] += 1;
                            attempts += res.attempts;
                        }
                        Err(_) => no_result += 1,
                    }
                    max_ms = max_ms.max(start.elapsed().as_millis());
                }
                let [easy, medium, hard, very_hard] = results;
                let avg_attempts = attempts as f64 / (SAMPLES - no_result).max(1) as f64;
                println!("{width}x{height},{difficulty:?},{easy},{medium},{hard},{very_hard},{no_result},{avg_attempts:.1},{max_ms}");
            }
        }
    }

    #[test]
    fn generates_hard_12x12_and_very_hard_14x14_deterministically() {
        let cfg = GenerateConfig {
            width: 12,
            height: 12,
            difficulty: Difficulty::Hard,
            seed: Some(42_4242),
            title: Some("Seeded 12x12".to_string()),
        };
        let a = generate_puzzle(&cfg).expect("first generation");
        let b = generate_puzzle(&cfg).expect("second generation");
        assert_eq!(a, b);
        assert_eq!(a.puzzle.title, "Seeded 12x12");
        assert!(matches!(
            solve_puzzle(&a.puzzle, 2),
            SolveResult::Unique { .. }
        ));
        assert!(analyze_puzzle(&a.puzzle).unwrap().solved);

        let vh = generate_puzzle(&GenerateConfig {
            width: 14,
            height: 14,
            difficulty: Difficulty::VeryHard,
            seed: Some(777),
            title: None,
        })
        .expect("14x14 very hard generation");
        assert!(matches!(
            solve_puzzle(&vh.puzzle, 2),
            SolveResult::Unique { .. }
        ));
        assert!(analyze_puzzle(&vh.puzzle).unwrap().solved);
    }

    #[test]
    fn rejects_out_of_range_dimensions() {
        let err = generate_puzzle(&GenerateConfig {
            width: 3,
            height: 8,
            difficulty: Difficulty::Easy,
            seed: Some(1),
            title: None,
        })
        .unwrap_err();
        assert!(err.contains("between 4 and 30"));
    }
}
