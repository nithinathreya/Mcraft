use crate::schema::CanvasElement;

const MAX_HISTORY_ENTRIES: usize = 100;

#[derive(Debug, Clone, Default)]
pub struct HistoryStack {
    undo_stack: Vec<Vec<CanvasElement>>,
    redo_stack: Vec<Vec<CanvasElement>>,
}

impl HistoryStack {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn push(&mut self, snapshot: &[CanvasElement]) {
        self.undo_stack.push(snapshot.to_vec());
        if self.undo_stack.len() > MAX_HISTORY_ENTRIES {
            self.undo_stack.remove(0);
        }
        self.redo_stack.clear();
    }

    pub fn undo(&mut self, current: &[CanvasElement]) -> Option<Vec<CanvasElement>> {
        let prev = self.undo_stack.pop()?;
        self.redo_stack.push(current.to_vec());
        Some(prev)
    }

    pub fn redo(&mut self, current: &[CanvasElement]) -> Option<Vec<CanvasElement>> {
        let next = self.redo_stack.pop()?;
        self.undo_stack.push(current.to_vec());
        Some(next)
    }

    pub fn can_undo(&self) -> bool {
        !self.undo_stack.is_empty()
    }

    pub fn can_redo(&self) -> bool {
        !self.redo_stack.is_empty()
    }

    pub fn clear(&mut self) {
        self.undo_stack.clear();
        self.redo_stack.clear();
    }
}
