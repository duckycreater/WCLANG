#[derive(Debug, Clone)]
pub enum SafetyRule {
    /// Axiom 1: Law of Exclusivity
    /// At any given CFG node, Memory state `S` can have either exactly 1 Mutable reference or N Shared references.
    LawOfExclusivity,
    
    /// Axiom 2: Law of Move Semantics
    /// An entity `X` can only have one Owner. Once moved, any subsequent Read/Write triggers a violation.
    LawOfMoveSemantics,
    
    /// Axiom 3: Law of Lifetime Bounds
    /// A borrow `B` from `X` cannot outlive the lexical scope of `X`.
    LawOfLifetimeBounds,
}

impl SafetyRule {
    pub fn description(&self) -> &'static str {
        match self {
            SafetyRule::LawOfExclusivity => "Mathematical Axiom 1: Exclusive(mutable) ∧ Active(shared) = ⊥ (Contradiction)",
            SafetyRule::LawOfMoveSemantics => "Mathematical Axiom 2: State(moved) ∧ Use(variable) = ⊥ (Contradiction)",
            SafetyRule::LawOfLifetimeBounds => "Mathematical Axiom 3: Lifetime(borrow) ⊆ Lifetime(owner)",
        }
    }

    pub fn id(&self) -> &'static str {
        match self {
            SafetyRule::LawOfExclusivity => "AXIOM-1_EXCLUSIVITY",
            SafetyRule::LawOfMoveSemantics => "AXIOM-2_MOVE_SEMANTICS",
            SafetyRule::LawOfLifetimeBounds => "AXIOM-3_LIFETIME_BOUNDS",
        }
    }

    pub fn formatted(&self) -> String {
        format!("RULE {}:\n    {}", self.id(), self.description())
    }
}
