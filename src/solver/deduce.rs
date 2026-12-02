use crate::model::{Coord, PuzzleDef};
use serde::{Deserialize, Serialize};

/// Target logical difficulty tier for puzzle generation and grading.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Difficulty {
    Easy,
    Medium,
    Hard,
    VeryHard,
}

impl Difficulty {
    /// Returns a human-readable English label for the difficulty.
    pub const fn label(self) -> &'static str {
        match self {
            Difficulty::Easy => "Easy",
            Difficulty::Medium => "Medium",
            Difficulty::Hard => "Hard",
            Difficulty::VeryHard => "Very hard",
        }
    }
}

/// Summary of pure-logical (zero-guessing) solvability and rule tiers required.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct DeductionStats {
    pub solved: bool,
    pub max_tier_used: u8,
    pub tier1_houses_solved: usize,
    pub tier2_houses_solved: usize,
    pub tier3_houses_solved: usize,
    pub total_houses: usize,
    pub tier1_steps: usize,
    pub tier2_steps: usize,
    pub tier3_steps: usize,
    pub tier4_steps: usize,
    pub tier4_probes: usize,
    pub zero_clues: usize,
    pub suggested_difficulty: Option<Difficulty>,
}

/// Internal result used by both the analyzer and the puzzle generator.
pub(crate) struct DeductionOutcome {
    pub stats: DeductionStats,
    pub stuck_houses: Vec<Coord>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Domain {
    Unknown,
    Tank,
    Excluded,
}

#[derive(Debug, Clone)]
struct PuzzleTopology {
    width: usize,
    height: usize,
    total: usize,
    row_clues: Vec<usize>,
    col_clues: Vec<usize>,
    houses: Vec<Coord>,
    house_lookup: Vec<Option<usize>>,
    ortho: Vec<Vec<usize>>,
    king: Vec<Vec<usize>>,
}

impl PuzzleTopology {
    fn new(puzzle: &PuzzleDef) -> Self {
        let width = puzzle.width;
        let height = puzzle.height;
        let total = width * height;
        let houses: Vec<Coord> = puzzle.houses.iter().copied().collect();
        let mut house_lookup = vec![None; total];
        for (h_idx, &h) in houses.iter().enumerate() {
            house_lookup[puzzle.idx(h)] = Some(h_idx);
        }
        let mut ortho = Vec::with_capacity(total);
        let mut king = Vec::with_capacity(total);
        for idx in 0..total {
            let c = Coord::new(idx / width, idx % width);
            ortho.push(
                c.ortho_neighbors(width, height)
                    .into_iter()
                    .map(|n| n.row * width + n.col)
                    .collect(),
            );
            king.push(
                c.king_neighbors(width, height)
                    .into_iter()
                    .map(|n| n.row * width + n.col)
                    .collect(),
            );
        }
        Self {
            width,
            height,
            total,
            row_clues: puzzle.row_clues.clone(),
            col_clues: puzzle.col_clues.clone(),
            houses,
            house_lookup,
            ortho,
            king,
        }
    }

    fn is_king_adj(&self, a: usize, b: usize) -> bool {
        if a == b {
            return false;
        }
        let ar = a / self.width;
        let ac = a % self.width;
        let br = b / self.width;
        let bc = b % self.width;
        ar.abs_diff(br) <= 1 && ac.abs_diff(bc) <= 1
    }
}

#[derive(Debug, Clone)]
struct DeductiveState {
    cells: Vec<Domain>,
    house_assigned: Vec<Option<usize>>,
    cell_owner: Vec<Option<usize>>,
    house_candidates: Vec<Vec<usize>>,
    assigned_count: usize,
    tier1_steps: usize,
    tier2_steps: usize,
    tier3_steps: usize,
    tier4_steps: usize,
    tier4_probes: usize,
}

impl DeductiveState {
    fn new(topo: &PuzzleTopology) -> Result<Self, ()> {
        let mut cells = vec![Domain::Unknown; topo.total];
        for (idx, owner) in topo.house_lookup.iter().enumerate() {
            if owner.is_some() {
                cells[idx] = Domain::Excluded;
            }
        }
        let mut house_candidates = Vec::with_capacity(topo.houses.len());
        for &h in &topo.houses {
            let h_idx = h.row * topo.width + h.col;
            let cands: Vec<usize> = topo.ortho[h_idx]
                .iter()
                .copied()
                .filter(|&n| topo.house_lookup[n].is_none())
                .collect();
            if cands.is_empty() {
                return Err(());
            }
            house_candidates.push(cands);
        }
        Ok(Self {
            cells,
            house_assigned: vec![None; topo.houses.len()],
            cell_owner: vec![None; topo.total],
            house_candidates,
            assigned_count: 0,
            tier1_steps: 0,
            tier2_steps: 0,
            tier3_steps: 0,
            tier4_steps: 0,
            tier4_probes: 0,
        })
    }

    fn set_excluded(&mut self, idx: usize) -> Result<bool, ()> {
        match self.cells[idx] {
            Domain::Tank => Err(()),
            Domain::Excluded => Ok(false),
            Domain::Unknown => {
                self.cells[idx] = Domain::Excluded;
                Ok(true)
            }
        }
    }

    fn set_tank(&mut self, topo: &PuzzleTopology, idx: usize) -> Result<bool, ()> {
        let mut changed = false;
        match self.cells[idx] {
            Domain::Excluded => return Err(()),
            Domain::Tank => {}
            Domain::Unknown => {
                self.cells[idx] = Domain::Tank;
                changed = true;
            }
        }
        for &n in &topo.king[idx] {
            if self.set_excluded(n)? {
                changed = true;
            }
        }
        Ok(changed)
    }

    fn assign_house(
        &mut self,
        topo: &PuzzleTopology,
        h_idx: usize,
        c_idx: usize,
    ) -> Result<bool, ()> {
        if let Some(existing) = self.house_assigned[h_idx] {
            return if existing == c_idx {
                Ok(false)
            } else {
                Err(())
            };
        }
        if let Some(owner) = self.cell_owner[c_idx] {
            return if owner == h_idx { Ok(false) } else { Err(()) };
        }
        self.set_tank(topo, c_idx)?;
        self.house_assigned[h_idx] = Some(c_idx);
        self.cell_owner[c_idx] = Some(h_idx);
        self.house_candidates[h_idx] = vec![c_idx];
        self.assigned_count += 1;
        Ok(true)
    }

    fn is_solved(&self, topo: &PuzzleTopology) -> bool {
        if self.assigned_count != topo.houses.len() {
            return false;
        }
        for (r, &clue) in topo.row_clues.iter().enumerate() {
            let base = r * topo.width;
            let count = (0..topo.width)
                .filter(|&c| self.cells[base + c] == Domain::Tank)
                .count();
            if count != clue {
                return false;
            }
        }
        for (c, &clue) in topo.col_clues.iter().enumerate() {
            let count = (0..topo.height)
                .filter(|&r| self.cells[r * topo.width + c] == Domain::Tank)
                .count();
            if count != clue {
                return false;
            }
        }
        true
    }

    fn propagate(&mut self, topo: &PuzzleTopology, max_tier: u8) -> Result<u8, ()> {
        let mut highest_tier = 0u8;
        loop {
            let mut changed = false;

            // Tier 1: basic local deductions.
            if self.propagate_tier1(topo)? {
                changed = true;
                highest_tier = highest_tier.max(1);
            }
            if changed {
                continue;
            }
            if max_tier < 2 {
                break;
            }

            // Tier 2: 1D line packing, domino flanking, and house-to-line commitments.
            if self.propagate_tier2(topo)? {
                changed = true;
                highest_tier = highest_tier.max(2);
            }
            if changed {
                continue;
            }
            if max_tier < 3 {
                break;
            }

            // Tier 3: bipartite matching / Hall subset deductions.
            if self.propagate_tier3(topo)? {
                changed = true;
                highest_tier = highest_tier.max(3);
            }
            if !changed {
                break;
            }
        }
        Ok(highest_tier)
    }

    fn propagate_tier1(&mut self, topo: &PuzzleTopology) -> Result<bool, ()> {
        let mut changed = false;

        // 1. Prune house candidates, singleton assignment, common-neighbor exclusion.
        for h_idx in 0..topo.houses.len() {
            if let Some(c_idx) = self.house_assigned[h_idx] {
                if self.cells[c_idx] == Domain::Excluded {
                    return Err(());
                }
                continue;
            }
            let prev_len = self.house_candidates[h_idx].len();
            self.house_candidates[h_idx].retain(|&c_idx| {
                self.cells[c_idx] != Domain::Excluded && self.cell_owner[c_idx].is_none()
            });
            if self.house_candidates[h_idx].len() != prev_len {
                changed = true;
            }
            if self.house_candidates[h_idx].is_empty() {
                return Err(());
            }
            if self.house_candidates[h_idx].len() == 1 {
                let c_idx = self.house_candidates[h_idx][0];
                if self.assign_house(topo, h_idx, c_idx)? {
                    changed = true;
                    self.tier1_steps += 1;
                }
            } else {
                let first = self.house_candidates[h_idx][0];
                let mut to_exclude = Vec::new();
                for &n in &topo.king[first] {
                    if self.cells[n] == Domain::Excluded
                        || self.house_candidates[h_idx].contains(&n)
                    {
                        continue;
                    }
                    if self.house_candidates[h_idx]
                        .iter()
                        .all(|&cand| topo.is_king_adj(cand, n))
                    {
                        to_exclude.push(n);
                    }
                }
                for n in to_exclude {
                    if self.set_excluded(n)? {
                        changed = true;
                        self.tier1_steps += 1;
                    }
                }
            }
        }

        // 2. Cells without an unassigned adjacent house cannot become a tank;
        //    unowned placed tanks with one adjacent house link immediately.
        let mut can_serve = vec![false; topo.total];
        for (h_idx, cands) in self.house_candidates.iter().enumerate() {
            if self.house_assigned[h_idx].is_none() {
                for &c_idx in cands {
                    can_serve[c_idx] = true;
                }
            }
        }
        for c_idx in 0..topo.total {
            match self.cells[c_idx] {
                Domain::Unknown if !can_serve[c_idx] => {
                    if self.set_excluded(c_idx)? {
                        changed = true;
                        self.tier1_steps += 1;
                    }
                }
                Domain::Tank if self.cell_owner[c_idx].is_none() => {
                    let mut valid = [0usize; 4];
                    let mut valid_len = 0usize;
                    for &n in &topo.ortho[c_idx] {
                        if let Some(h_idx) = topo.house_lookup[n] {
                            if self.house_assigned[h_idx].is_none()
                                && self.house_candidates[h_idx].contains(&c_idx)
                            {
                                valid[valid_len] = h_idx;
                                valid_len += 1;
                            }
                        }
                    }
                    if valid_len == 0 {
                        return Err(());
                    }
                    if valid_len == 1 && self.assign_house(topo, valid[0], c_idx)? {
                        changed = true;
                        self.tier1_steps += 1;
                    }
                }
                _ => {}
            }
        }

        // 3. Row clue saturation.
        for (r, &clue) in topo.row_clues.iter().enumerate() {
            let mut tanks = 0usize;
            let mut unknowns = Vec::new();
            for c in 0..topo.width {
                let idx = r * topo.width + c;
                match self.cells[idx] {
                    Domain::Tank => tanks += 1,
                    Domain::Unknown => unknowns.push(idx),
                    Domain::Excluded => {}
                }
            }
            if tanks > clue || tanks + unknowns.len() < clue {
                return Err(());
            }
            if tanks == clue && !unknowns.is_empty() {
                for idx in unknowns {
                    if self.set_excluded(idx)? {
                        changed = true;
                        self.tier1_steps += 1;
                    }
                }
            } else if tanks + unknowns.len() == clue && !unknowns.is_empty() {
                for idx in unknowns {
                    if self.set_tank(topo, idx)? {
                        changed = true;
                        self.tier1_steps += 1;
                    }
                }
            }
        }

        // 4. Column clue saturation.
        for (c, &clue) in topo.col_clues.iter().enumerate() {
            let mut tanks = 0usize;
            let mut unknowns = Vec::new();
            for r in 0..topo.height {
                let idx = r * topo.width + c;
                match self.cells[idx] {
                    Domain::Tank => tanks += 1,
                    Domain::Unknown => unknowns.push(idx),
                    Domain::Excluded => {}
                }
            }
            if tanks > clue || tanks + unknowns.len() < clue {
                return Err(());
            }
            if tanks == clue && !unknowns.is_empty() {
                for idx in unknowns {
                    if self.set_excluded(idx)? {
                        changed = true;
                        self.tier1_steps += 1;
                    }
                }
            } else if tanks + unknowns.len() == clue && !unknowns.is_empty() {
                for idx in unknowns {
                    if self.set_tank(topo, idx)? {
                        changed = true;
                        self.tier1_steps += 1;
                    }
                }
            }
        }

        Ok(changed)
    }

    fn propagate_tier2(&mut self, topo: &PuzzleTopology) -> Result<bool, ()> {
        // Process rows, returning immediately after any row produces deductions
        // so Tier 1 cascades before stale run counts are reused.
        for (r, &clue) in topo.row_clues.iter().enumerate() {
            let mut tanks = 0usize;
            let mut runs: Vec<(usize, usize)> = Vec::new();
            let mut c = 0usize;
            while c < topo.width {
                let idx = r * topo.width + c;
                match self.cells[idx] {
                    Domain::Tank => {
                        tanks += 1;
                        c += 1;
                    }
                    Domain::Unknown => {
                        let start = c;
                        while c < topo.width && self.cells[r * topo.width + c] == Domain::Unknown {
                            c += 1;
                        }
                        runs.push((start, c));
                    }
                    Domain::Excluded => c += 1,
                }
            }
            if tanks > clue {
                return Err(());
            }
            let needed = clue - tanks;
            if needed == 0 {
                continue;
            }
            let max_cap: usize = runs.iter().map(|&(a, b)| (b - a).div_ceil(2)).sum();
            if max_cap < needed {
                return Err(());
            }

            let mut to_excl = Vec::new();
            let mut to_tank = Vec::new();
            for &(a, b) in &runs {
                let len = b - a;
                let base_cap = len.div_ceil(2);
                for i in 0..len {
                    let cell = r * topo.width + (a + i);
                    let with_tank = 1 + (i / 2) + ((len - 1 - i) / 2);
                    if max_cap - base_cap + with_tank < needed {
                        to_excl.push(cell);
                    }
                    let without_tank = i.div_ceil(2) + (len - i) / 2;
                    if max_cap - base_cap + without_tank < needed {
                        to_tank.push(cell);
                    }
                }
                for i in 0..len.saturating_sub(1) {
                    let without_pair = i.div_ceil(2) + (len - 1 - i) / 2;
                    if max_cap - base_cap + without_pair < needed {
                        for nr in [r.checked_sub(1), (r + 1 < topo.height).then_some(r + 1)]
                            .into_iter()
                            .flatten()
                        {
                            to_excl.push(nr * topo.width + (a + i));
                            to_excl.push(nr * topo.width + (a + i + 1));
                        }
                    }
                }
            }

            let mut line_changed = false;
            for idx in to_excl {
                if self.set_excluded(idx)? {
                    line_changed = true;
                    self.tier2_steps += 1;
                }
            }
            for idx in to_tank {
                if self.set_tank(topo, idx)? {
                    line_changed = true;
                    self.tier2_steps += 1;
                }
            }
            if line_changed {
                return Ok(true);
            }

            // House-to-row commitment: unassigned houses whose remaining Unknown
            // candidates all lie in row `r`.
            let mut committed_count = 0usize;
            let mut allowed = vec![false; topo.width];
            for h_idx in 0..topo.houses.len() {
                if self.house_assigned[h_idx].is_some() {
                    continue;
                }
                let cands = &self.house_candidates[h_idx];
                if !cands.is_empty()
                    && cands
                        .iter()
                        .all(|&idx| idx / topo.width == r && self.cells[idx] == Domain::Unknown)
                {
                    committed_count += 1;
                    for &idx in cands {
                        allowed[idx % topo.width] = true;
                    }
                }
            }
            if committed_count > needed {
                return Err(());
            }
            if committed_count == needed {
                let mut committed_changed = false;
                for (col, &is_allowed) in allowed.iter().enumerate() {
                    let idx = r * topo.width + col;
                    if self.cells[idx] == Domain::Unknown
                        && !is_allowed
                        && self.set_excluded(idx)?
                    {
                        committed_changed = true;
                        self.tier2_steps += 1;
                    }
                }
                if committed_changed {
                    return Ok(true);
                }
            }
        }

        // Process columns symmetrically.
        for (c, &clue) in topo.col_clues.iter().enumerate() {
            let mut tanks = 0usize;
            let mut runs: Vec<(usize, usize)> = Vec::new();
            let mut r = 0usize;
            while r < topo.height {
                let idx = r * topo.width + c;
                match self.cells[idx] {
                    Domain::Tank => {
                        tanks += 1;
                        r += 1;
                    }
                    Domain::Unknown => {
                        let start = r;
                        while r < topo.height && self.cells[r * topo.width + c] == Domain::Unknown {
                            r += 1;
                        }
                        runs.push((start, r));
                    }
                    Domain::Excluded => r += 1,
                }
            }
            if tanks > clue {
                return Err(());
            }
            let needed = clue - tanks;
            if needed == 0 {
                continue;
            }
            let max_cap: usize = runs.iter().map(|&(a, b)| (b - a).div_ceil(2)).sum();
            if max_cap < needed {
                return Err(());
            }

            let mut to_excl = Vec::new();
            let mut to_tank = Vec::new();
            for &(a, b) in &runs {
                let len = b - a;
                let base_cap = len.div_ceil(2);
                for i in 0..len {
                    let cell = (a + i) * topo.width + c;
                    let with_tank = 1 + (i / 2) + ((len - 1 - i) / 2);
                    if max_cap - base_cap + with_tank < needed {
                        to_excl.push(cell);
                    }
                    let without_tank = i.div_ceil(2) + (len - i) / 2;
                    if max_cap - base_cap + without_tank < needed {
                        to_tank.push(cell);
                    }
                }
                for i in 0..len.saturating_sub(1) {
                    let without_pair = i.div_ceil(2) + (len - 1 - i) / 2;
                    if max_cap - base_cap + without_pair < needed {
                        for nc in [c.checked_sub(1), (c + 1 < topo.width).then_some(c + 1)]
                            .into_iter()
                            .flatten()
                        {
                            to_excl.push((a + i) * topo.width + nc);
                            to_excl.push((a + i + 1) * topo.width + nc);
                        }
                    }
                }
            }

            let mut line_changed = false;
            for idx in to_excl {
                if self.set_excluded(idx)? {
                    line_changed = true;
                    self.tier2_steps += 1;
                }
            }
            for idx in to_tank {
                if self.set_tank(topo, idx)? {
                    line_changed = true;
                    self.tier2_steps += 1;
                }
            }
            if line_changed {
                return Ok(true);
            }

            let mut committed_count = 0usize;
            let mut allowed = vec![false; topo.height];
            for h_idx in 0..topo.houses.len() {
                if self.house_assigned[h_idx].is_some() {
                    continue;
                }
                let cands = &self.house_candidates[h_idx];
                if !cands.is_empty()
                    && cands
                        .iter()
                        .all(|&idx| idx % topo.width == c && self.cells[idx] == Domain::Unknown)
                {
                    committed_count += 1;
                    for &idx in cands {
                        allowed[idx / topo.width] = true;
                    }
                }
            }
            if committed_count > needed {
                return Err(());
            }
            if committed_count == needed {
                let mut committed_changed = false;
                for (row, &is_allowed) in allowed.iter().enumerate() {
                    let idx = row * topo.width + c;
                    if self.cells[idx] == Domain::Unknown
                        && !is_allowed
                        && self.set_excluded(idx)?
                    {
                        committed_changed = true;
                        self.tier2_steps += 1;
                    }
                }
                if committed_changed {
                    return Ok(true);
                }
            }
        }

        Ok(false)
    }

    fn propagate_tier3(&mut self, topo: &PuzzleTopology) -> Result<bool, ()> {
        let unassigned: Vec<usize> = (0..topo.houses.len())
            .filter(|&h| self.house_assigned[h].is_none())
            .collect();
        if unassigned.is_empty() {
            return Ok(false);
        }

        if !self.can_match(topo, &unassigned, None, None, None) {
            return Err(());
        }

        // 1. Any Unknown candidate cell essential to every complete house matching must be a Tank.
        let mut all_cands = Vec::new();
        let mut seen_cand = vec![false; topo.total];
        for &h_idx in &unassigned {
            for &c_idx in &self.house_candidates[h_idx] {
                if self.cells[c_idx] == Domain::Unknown && !seen_cand[c_idx] {
                    seen_cand[c_idx] = true;
                    all_cands.push(c_idx);
                }
            }
        }
        let mut forced_tanks = Vec::new();
        for &c_idx in &all_cands {
            if !self.can_match(topo, &unassigned, None, Some(c_idx), None) {
                forced_tanks.push(c_idx);
            }
        }
        if !forced_tanks.is_empty() {
            let mut changed = false;
            for c_idx in forced_tanks {
                if self.set_tank(topo, c_idx)? {
                    changed = true;
                    self.tier3_steps += 1;
                }
            }
            if changed {
                return Ok(true);
            }
        }

        // 2. Forced edges (removing edge breaks matching) and dead edges
        //    (forcing edge breaks matching).
        for &h_idx in &unassigned {
            let cands = self.house_candidates[h_idx].clone();
            for c_idx in cands {
                if !self.can_match(topo, &unassigned, None, None, Some((h_idx, c_idx))) {
                    if self.assign_house(topo, h_idx, c_idx)? {
                        self.tier3_steps += 1;
                        return Ok(true);
                    }
                } else if !self.can_match(topo, &unassigned, Some(h_idx), Some(c_idx), None) {
                    self.house_candidates[h_idx].retain(|&x| x != c_idx);
                    self.tier3_steps += 1;
                    return Ok(true);
                }
            }
        }

        Ok(false)
    }

    fn can_match(
        &self,
        topo: &PuzzleTopology,
        unassigned: &[usize],
        skip_house: Option<usize>,
        skip_cell: Option<usize>,
        ban_edge: Option<(usize, usize)>,
    ) -> bool {
        let mut match_cell = vec![None; topo.total];
        let mut seen_cell = vec![0usize; topo.total];
        let mut stamp = 0usize;
        let filter = (skip_cell, ban_edge);

        for &h_idx in unassigned {
            if Some(h_idx) == skip_house {
                continue;
            }
            stamp += 1;
            if !self.augment(h_idx, filter, &mut match_cell, &mut seen_cell, stamp) {
                return false;
            }
        }
        true
    }

    fn augment(
        &self,
        h_idx: usize,
        filter: (Option<usize>, Option<(usize, usize)>),
        match_cell: &mut [Option<usize>],
        seen_cell: &mut [usize],
        stamp: usize,
    ) -> bool {
        let (skip_cell, ban_edge) = filter;
        for &c_idx in &self.house_candidates[h_idx] {
            if Some(c_idx) == skip_cell
                || ban_edge == Some((h_idx, c_idx))
                || seen_cell[c_idx] == stamp
            {
                continue;
            }
            seen_cell[c_idx] = stamp;
            let can_use = match match_cell[c_idx] {
                None => true,
                Some(prev_h) => self.augment(prev_h, filter, match_cell, seen_cell, stamp),
            };
            if can_use {
                match_cell[c_idx] = Some(h_idx);
                return true;
            }
        }
        false
    }

    fn propagate_tier4(&mut self, topo: &PuzzleTopology, max_probes: usize) -> Result<bool, ()> {
        let mut made_progress = false;
        while self.assigned_count < topo.houses.len() && self.tier4_probes < max_probes {
            let candidates = self.prioritized_probe_cells(topo);
            if candidates.is_empty() {
                break;
            }
            let mut step_found = false;
            // First try fast Tier 2 probes; if none hit, try Tier 3 probes.
            for probe_tier in [2u8, 3u8] {
                for &c_idx in &candidates {
                    if self.tier4_probes >= max_probes {
                        break;
                    }
                    self.tier4_probes += 1;

                    let mut s_tank = self.clone();
                    let tank_ok = s_tank
                        .set_tank(topo, c_idx)
                        .and_then(|_| s_tank.propagate(topo, probe_tier))
                        .is_ok();
                    if !tank_ok {
                        self.set_excluded(c_idx)?;
                        self.propagate(topo, 3)?;
                        self.tier4_steps += 1;
                        made_progress = true;
                        step_found = true;
                        break;
                    }

                    let mut s_excl = self.clone();
                    let excl_ok = s_excl
                        .set_excluded(c_idx)
                        .and_then(|_| s_excl.propagate(topo, probe_tier))
                        .is_ok();
                    if !excl_ok {
                        self.set_tank(topo, c_idx)?;
                        self.propagate(topo, 3)?;
                        self.tier4_steps += 1;
                        made_progress = true;
                        step_found = true;
                        break;
                    }
                }
                if step_found {
                    break;
                }
            }
            if !step_found {
                break;
            }
        }
        Ok(made_progress)
    }

    fn prioritized_probe_cells(&self, topo: &PuzzleTopology) -> Vec<usize> {
        // Score candidate Unknown cells: prefer cells belonging to houses with fewest
        // candidates (especially 2-candidate houses) and rows/cols with smallest slack.
        let mut best_deg = vec![usize::MAX; topo.total];
        for (h_idx, cands) in self.house_candidates.iter().enumerate() {
            if self.house_assigned[h_idx].is_some() {
                continue;
            }
            let deg = cands.len();
            for &c_idx in cands {
                if self.cells[c_idx] == Domain::Unknown && deg < best_deg[c_idx] {
                    best_deg[c_idx] = deg;
                }
            }
        }

        let mut list: Vec<(usize, usize)> = (0..topo.total)
            .filter(|&idx| best_deg[idx] < usize::MAX)
            .map(|idx| (best_deg[idx], idx))
            .collect();
        list.sort_unstable();
        list.into_iter().map(|(_, idx)| idx).collect()
    }
}

/// Classifies logical difficulty from observed deduction statistics.
pub fn classify_difficulty(stats: &DeductionStats) -> Option<Difficulty> {
    if !stats.solved {
        return None;
    }
    Some(match stats.max_tier_used {
        0 | 1 => Difficulty::Easy,
        // A packing bottleneck early in the solve is hard even on a small board.
        2 if stats.tier1_houses_solved * 2 >= stats.total_houses => Difficulty::Medium,
        2 | 3 => Difficulty::Hard,
        _ => Difficulty::VeryHard,
    })
}

/// Runs the pure-logical (zero-guessing) solver up to `max_tier` (1..=4).
pub(crate) fn run_deductive_solver(
    puzzle: &PuzzleDef,
    max_tier: u8,
) -> Result<DeductionOutcome, ()> {
    puzzle.validate().map_err(|_| ())?;
    let topo = PuzzleTopology::new(puzzle);
    let mut state = DeductiveState::new(&topo)?;

    let tier_cap = max_tier.clamp(1, 4);
    state.propagate(&topo, 1)?;
    let tier1_houses = state.assigned_count;

    let mut max_tier_used = 1u8;
    let mut tier2_houses = tier1_houses;
    let mut tier3_houses = tier1_houses;

    if !state.is_solved(&topo) && tier_cap >= 2 {
        let used = state.propagate(&topo, 2)?;
        if used >= 2 {
            max_tier_used = 2;
        }
        tier2_houses = state.assigned_count;
        tier3_houses = tier2_houses;
    }

    if !state.is_solved(&topo) && tier_cap >= 3 {
        let used = state.propagate(&topo, 3)?;
        if used >= 3 {
            max_tier_used = 3;
        }
        tier3_houses = state.assigned_count;
    }

    if !state.is_solved(&topo) && tier_cap >= 4 {
        let max_probes = (topo.total * 2).clamp(160, 700);
        if state.propagate_tier4(&topo, max_probes)? {
            max_tier_used = 4;
        }
    }

    let solved = state.is_solved(&topo);
    let stuck_houses: Vec<Coord> = (0..topo.houses.len())
        .filter(|&h| state.house_assigned[h].is_none())
        .map(|h| topo.houses[h])
        .collect();

    let zero_clues = puzzle.row_clues.iter().filter(|&&v| v == 0).count()
        + puzzle.col_clues.iter().filter(|&&v| v == 0).count();

    let mut stats = DeductionStats {
        solved,
        max_tier_used: if solved { max_tier_used } else { 0 },
        tier1_houses_solved: tier1_houses,
        tier2_houses_solved: tier2_houses,
        tier3_houses_solved: tier3_houses,
        total_houses: topo.houses.len(),
        tier1_steps: state.tier1_steps,
        tier2_steps: state.tier2_steps,
        tier3_steps: state.tier3_steps,
        tier4_steps: state.tier4_steps,
        tier4_probes: state.tier4_probes,
        zero_clues,
        suggested_difficulty: None,
    };
    stats.suggested_difficulty = classify_difficulty(&stats);

    Ok(DeductionOutcome {
        stats,
        stuck_houses,
    })
}

/// Analyzes whether `puzzle` is solvable using pure logical deductions (up to Tier 4, no guessing)
/// and reports its difficulty statistics.
#[cfg(test)]
pub fn analyze_puzzle(puzzle: &PuzzleDef) -> Result<DeductionStats, ()> {
    Ok(run_deductive_solver(puzzle, 4)?.stats)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::io::{builtin_puzzles, parse_puzzle_json};
    use crate::solver::{solve_puzzle, SolveResult};

    #[test]
    fn grades_by_deductions_instead_of_house_count() {
        let mut stats = analyze_puzzle(&builtin_puzzles()[0]).unwrap();
        for houses in [8, 40] {
            stats.total_houses = houses;
            stats.max_tier_used = 2;
            stats.tier1_houses_solved = houses / 2;
            stats.tier2_houses_solved = houses;
            stats.tier3_houses_solved = houses;
            assert_eq!(classify_difficulty(&stats), Some(Difficulty::Medium));
            stats.tier1_houses_solved -= 1;
            assert_eq!(classify_difficulty(&stats), Some(Difficulty::Hard));
            stats.tier1_houses_solved = houses - 2;
            stats.tier2_houses_solved = houses - 2;
            stats.max_tier_used = 3;
            assert_eq!(classify_difficulty(&stats), Some(Difficulty::Hard));
            stats.tier3_houses_solved = houses - 2;
            stats.max_tier_used = 4;
            stats.tier4_steps = 1;
            assert_eq!(classify_difficulty(&stats), Some(Difficulty::VeryHard));
        }
    }

    #[test]
    fn analyzes_6x6_starter_as_easy_zero_guessing() {
        let json = r#"{
          "version": 1,
          "title": "Przyklad 6x6",
          "width": 6,
          "height": 6,
          "col_clues": [1, 1, 2, 1, 1, 1],
          "row_clues": [1, 0, 2, 1, 2, 1],
          "rows": [
            ".H....",
            "......",
            "......",
            "..H.H.",
            "H...H.",
            "..H..H"
          ]
        }"#;
        let p = parse_puzzle_json(json, "starter").unwrap().puzzle;
        let stats = analyze_puzzle(&p).expect("must analyze cleanly");
        assert!(stats.solved);
        assert_eq!(stats.max_tier_used, 1);
        assert_eq!(stats.suggested_difficulty, Some(Difficulty::Easy));
    }

    #[test]
    fn analyzes_liga_a07321_17x16_as_hard_zero_guessing() {
        let json = r#"{
          "version": 1,
          "title": "Szkolna Liga Zadaniowa z Matematyki - GRUDZIEŃ (a07321)",
          "width": 17,
          "height": 16,
          "col_clues": [5, 3, 3, 3, 4, 2, 3, 3, 5, 1, 6, 2, 4, 1, 7, 0, 7],
          "row_clues": [6, 2, 3, 2, 5, 3, 4, 3, 3, 5, 3, 4, 4, 5, 0, 7],
          "rows": [
            ".H.......H.......",
            "H..H...H....H.H..",
            "..H........HH...H",
            ".........H....H..",
            ".H..H.H....H...H.",
            ".............HH..",
            ".H..H.H.HH.......",
            "................H",
            "HH.....H..H.H.HH.",
            "..H.........H...H",
            "....HH.H.........",
            "H.........H.H....",
            "H......HHH....HH.",
            ".....H...H...H...",
            "..H........H.....",
            ".H..H.HH.....H.H."
          ]
        }"#;
        let p = parse_puzzle_json(json, "a07321").unwrap().puzzle;
        let stats = analyze_puzzle(&p).expect("must analyze cleanly");
        assert!(stats.solved);
        assert_eq!(stats.max_tier_used, 2);
        assert!(stats.tier1_houses_solved < 20);
        assert_eq!(stats.suggested_difficulty, Some(Difficulty::Hard));
        assert!(matches!(solve_puzzle(&p, 2), SolveResult::Unique { .. }));
    }

    #[test]
    fn analyzes_liga_a07325_20x16_as_very_hard_zero_guessing() {
        let json = r#"{
          "version": 1,
          "title": "Szkolna Liga Zadaniowa z Matematyki - GRUDZIEŃ (a07325)",
          "width": 20,
          "height": 16,
          "col_clues": [7, 1, 6, 1, 5, 2, 5, 2, 2, 3, 3, 2, 4, 3, 4, 3, 2, 4, 3, 5],
          "row_clues": [7, 1, 6, 2, 5, 2, 6, 3, 4, 5, 3, 6, 3, 6, 3, 5],
          "rows": [
            "...H...........H..H.",
            "H.H...H.....H..HH.H.",
            "..........HHH.......",
            "HH.H..........H..H.H",
            "..H..HH.H...........",
            "............H...H.H.",
            ".H......H......H....",
            "...H.H.H............",
            "H.........H..H......",
            ".......H......H..H.H",
            ".H..H...H.......H...",
            ".H...H....H.HHH.....",
            ".H..HH..........H..H",
            "......H.....HH......",
            "HH...H...H......H..H",
            ".H......H..H.....H.."
          ]
        }"#;
        let p = parse_puzzle_json(json, "a07325").unwrap().puzzle;
        let stats = analyze_puzzle(&p).expect("must analyze cleanly");
        assert!(stats.solved);
        assert_eq!(stats.max_tier_used, 4);
        assert!(stats.tier3_houses_solved < stats.total_houses);
        assert_eq!(stats.suggested_difficulty, Some(Difficulty::VeryHard));
        assert!(matches!(solve_puzzle(&p, 2), SolveResult::Unique { .. }));
    }

    #[test]
    fn deductive_solver_does_not_solve_ambiguous_multi_solution_puzzle() {
        // Two 2x2-symmetric houses sharing the same candidates -> 2 valid solutions.
        let p = PuzzleDef::new(
            "ambig",
            "Ambiguous",
            4,
            3,
            vec![1, 0, 1, 0],
            vec![1, 0, 1],
            [Coord::new(1, 0), Coord::new(1, 2)],
        );
        let stats = analyze_puzzle(&p).expect("consistent board");
        assert!(!stats.solved);
        assert_eq!(stats.suggested_difficulty, None);
    }
}
