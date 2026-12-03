use crate::history::{BoardAction, PuzzleSession};
use serde::Deserialize;

pub(crate) const MAX_WORKSPACE_BYTES: usize = 28 * 1024 * 1024;
pub(crate) const WORKSPACE_SIZE_ERROR: &str =
    "Workspace exceeds the size limit; delete an unused puzzle or branch";

#[derive(Debug, Deserialize)]
pub(crate) struct JumpStepReq {
    pub step_index: usize,
}

#[derive(Debug, Deserialize)]
pub(crate) struct ModesReq {
    lazy_mode: Option<bool>,
    conflict_mode: Option<bool>,
}

pub(crate) fn apply_action(session: &mut PuzzleSession, action: BoardAction) -> Result<(), String> {
    if let BoardAction::ApplySnapshot { board, .. } = &action {
        board.validate(&session.puzzle)?;
    }
    session.apply_action(action);
    Ok(())
}

pub(crate) fn update_modes(session: &mut PuzzleSession, req: ModesReq) {
    if let Some(lazy) = req.lazy_mode {
        session.set_lazy_mode(lazy);
    }
    if let Some(conflict) = req.conflict_mode {
        session.conflict_mode = conflict;
    }
}

#[cfg(target_arch = "wasm32")]
mod wasm {
    use super::*;
    use crate::{io::WorkspaceState, view::SessionView};
    use wasm_bindgen::prelude::*;

    #[wasm_bindgen]
    pub fn play(path: &str, body: &str, id: &str, snapshot: &str) -> Result<String, JsError> {
        run(path, body, id, snapshot).map_err(|error| JsError::new(&error))
    }

    fn run(path: &str, body: &str, id: &str, snapshot: &str) -> Result<String, String> {
        fn parse<T: serde::de::DeserializeOwned>(json: &str) -> Result<T, String> {
            serde_json::from_str(json).map_err(|error| error.to_string())
        }

        let mut workspace: WorkspaceState = parse(snapshot)?;
        workspace.validate()?;
        let session = workspace.active_session_mut();
        match path {
            "/api/action" => apply_action(session, parse(body)?)?,
            "/api/undo" => {
                session.undo();
            }
            "/api/redo" => {
                session.redo();
            }
            "/api/jump" => session.jump_to_step(parse::<JumpStepReq>(body)?.step_index)?,
            "/api/modes" => update_modes(session, parse(body)?),
            _ => return Err("Unsupported local play operation".to_string()),
        }

        let snapshot = serde_json::to_string(&workspace).map_err(|error| error.to_string())?;
        if snapshot.len() > MAX_WORKSPACE_BYTES {
            return Err(WORKSPACE_SIZE_ERROR.to_string());
        }
        let view = serde_json::to_string(&SessionView::new(&workspace, id))
            .map_err(|error| error.to_string())?;
        Ok(format!(r#"{{"data":{view},"workspace":{snapshot}}}"#))
    }
}
