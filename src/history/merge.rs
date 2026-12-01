use super::{BoardAction, PuzzleSession};
use crate::model::{BoardState, Coord, PuzzleDef};
use serde::{Deserialize, Serialize};
use std::collections::BTreeSet;

/// A previous merge's source position, recorded on the main timeline so undo rewinds it too.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct MergeBase {
    pub(crate) source_id: String,
    pub(crate) board: BoardState,
}

impl PuzzleSession {
    /// Brings a branch's changes into main without changing the source branch.
    pub fn merge_into_main(&mut self, source_id: &str) -> Result<bool, String> {
        if source_id == "main" {
            return Err("Choose a branch other than main.".to_string());
        }
        let find = |id: &str| self.branches.iter().find(|branch| branch.id == id);
        let main = find("main").ok_or("The main branch is unavailable.")?;
        let source = find(source_id).ok_or("The source branch is unavailable.")?;
        let previous = main.timeline[..=main.cursor]
            .iter()
            .rev()
            .flat_map(|entry| &entry.merges)
            .find(|entry| entry.source_id == source_id);
        let base = if let Some(previous) = previous {
            &previous.board
        } else {
            let mut ancestor = source;
            let mut visited = BTreeSet::new();
            loop {
                if !visited.insert(ancestor.id.as_str()) {
                    return Err("The branch has no recorded common base with main.".to_string());
                }
                let parent = ancestor.parent_branch_id.as_deref();
                if parent == Some("main") {
                    break ancestor
                        .fork_board
                        .as_ref()
                        .ok_or("The branch has no recorded common base with main.")?;
                }
                ancestor = parent
                    .and_then(find)
                    .ok_or("The branch has no recorded common base with main.")?;
            }
        };

        let board = merge_boards(
            &self.puzzle,
            base,
            main.current_board(),
            source.current_board(),
        )?;
        if board == *main.current_board() {
            return Ok(false);
        }
        let description = format!("Merged '{}' into main", source.name);
        let merge = MergeBase {
            source_id: source_id.to_string(),
            board: source.current_board().clone(),
        };
        self.active_branch_id = "main".to_string();
        self.apply_action(BoardAction::ApplySnapshot { description, board });
        let main = self.active_branch_mut();
        main.timeline[main.cursor].merges.push(merge);
        Ok(true)
    }
}

fn merge_value<T: Copy + Eq>(base: T, main: T, source: T) -> Option<T> {
    if main == base || main == source {
        Some(source)
    } else if source == base {
        Some(main)
    } else {
        None
    }
}

fn merge_boards(
    puzzle: &PuzzleDef,
    base: &BoardState,
    main: &BoardState,
    source: &BoardState,
) -> Result<BoardState, String> {
    let mut result = main.clone();
    for (i, mark) in result.cells.iter_mut().enumerate() {
        *mark = merge_value(base.cells[i], *mark, source.cells[i]).ok_or_else(|| {
            format!(
                "Merge conflict at row {}, column {}. Both branches marked this cell differently.",
                i / puzzle.width + 1,
                i % puzzle.width + 1
            )
        })?;
    }
    for (i, crossed) in result.crossed_rows.iter_mut().enumerate() {
        if *crossed == base.crossed_rows[i] {
            *crossed = source.crossed_rows[i];
        }
    }
    for (i, crossed) in result.crossed_cols.iter_mut().enumerate() {
        if *crossed == base.crossed_cols[i] {
            *crossed = source.crossed_cols[i];
        }
    }

    result.links.clear();
    let tanks: BTreeSet<Coord> = base
        .links
        .keys()
        .chain(main.links.keys())
        .chain(source.links.keys())
        .copied()
        .collect();
    let mut houses = BTreeSet::new();
    for tank in tanks {
        let house = merge_value(
            base.tank_linked_house(tank),
            main.tank_linked_house(tank),
            source.tank_linked_house(tank),
        )
        .ok_or("Merge conflict: the same tank has different links.")?;
        if let Some(house) = house {
            if !houses.insert(house) {
                return Err("Merge conflict: two tanks link to the same house.".to_string());
            }
            result.links.insert(tank, house);
        }
    }
    result
        .validate(puzzle)
        .map_err(|_| "Merge conflict: a link no longer has a tank.".to_string())?;
    Ok(result)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::io::builtin_puzzles;
    use crate::model::PlayerCell;

    fn mark(session: &mut PuzzleSession, coord: Coord, mark: PlayerCell) {
        assert!(session.apply_action(BoardAction::SetCell { coord, mark }));
    }

    #[test]
    fn melds_independent_changes_and_undoes_in_one_step() {
        let mut session = PuzzleSession::new("test", builtin_puzzles().remove(0));
        let branch = session.fork_branch(None, None, None).unwrap();
        let a = Coord::new(0, 0);
        let b = Coord::new(1, 0);
        mark(&mut session, a, PlayerCell::Note);
        session.switch_branch("main").unwrap();
        mark(&mut session, b, PlayerCell::Excluded);
        let before = session.current_board().clone();

        assert!(session.merge_into_main(&branch.id).unwrap());
        assert_eq!(
            session.current_board().get(&session.puzzle, a),
            PlayerCell::Note
        );
        assert_eq!(
            session.current_board().get(&session.puzzle, b),
            PlayerCell::Excluded
        );
        assert!(!session.merge_into_main(&branch.id).unwrap());
        assert!(session.undo());
        assert_eq!(session.current_board(), &before);
        assert!(session.redo());

        session.switch_branch(&branch.id).unwrap();
        assert_eq!(
            session.current_board().get(&session.puzzle, b),
            PlayerCell::Empty
        );
        mark(&mut session, a, PlayerCell::Excluded);
        assert!(session.merge_into_main(&branch.id).unwrap());
        assert_eq!(
            session.current_board().get(&session.puzzle, a),
            PlayerCell::Excluded
        );
    }

    #[test]
    fn rejects_different_marks_without_mutating_either_branch() {
        let mut session = PuzzleSession::new("test", builtin_puzzles().remove(0));
        let branch = session.fork_branch(None, None, None).unwrap();
        let cell = Coord::new(0, 0);
        mark(&mut session, cell, PlayerCell::Note);
        session.switch_branch("main").unwrap();
        mark(&mut session, cell, PlayerCell::Excluded);
        let before = session.clone();
        let error = session.merge_into_main(&branch.id).unwrap_err();
        assert!(error.contains("row 1, column 1"));
        assert_eq!(session, before);
    }
}
