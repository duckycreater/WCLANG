use std::collections::HashMap;

#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct VarId(pub String);

impl std::fmt::Display for VarId {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{}", self.0)
    }
}

#[derive(Debug, Clone)]
pub enum OwnershipState {
    Unique,
    Moved,
    SharedBorrowed,
    MutBorrowed,
}

#[derive(Debug, Clone)]
pub struct VariableNode {
    pub id: VarId,
    pub state: OwnershipState,
}

#[derive(Debug, Default)]
pub struct OwnershipGraph {
    pub variables: HashMap<VarId, VariableNode>,
}

impl OwnershipGraph {
    pub fn new() -> Self {
        OwnershipGraph {
            variables: HashMap::new(),
        }
    }

    pub fn acquire(&mut self, id: String) {
        self.variables.insert(VarId(id.clone()), VariableNode {
            id: VarId(id),
            state: OwnershipState::Unique,
        });
    }

    pub fn move_var(&mut self, id: &str) -> Result<(), String> {
        let v = self.variables.get_mut(&VarId(id.to_string())).ok_or(format!("Variable {} not found", id))?;
        if matches!(v.state, OwnershipState::Moved) {
            return Err(format!("Use of moved value: {}", id));
        }
        v.state = OwnershipState::Moved;
        Ok(())
    }
}
