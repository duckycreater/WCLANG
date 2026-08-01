use serde::{Serialize, Deserialize};

/// Core safety rules for memory ownership and borrowing
#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize)]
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

    // Memory safety rules
    /// No-Dangling-Pointer: prove that no pointer outlives its referent
    NoDanglingPointer,
    /// No-Double-Free: prove that every allocation has exactly one deallocation
    NoDoubleFree,
    /// Borrow-Alias-Exclusive: prove that mutable borrows have no aliasing
    BorrowAliasExclusive,
    /// No-Use-After-Move: prove that moved values aren't used after move
    NoUseAfterMove,

    // Concurrency safety rules
    /// No-Data-Race: prove no two threads access the same memory concurrently without synchronization
    NoDataRace,
    /// Send-Sync consistency: prove that types are safe to transfer between threads
    SendSyncConsistency,
}

impl SafetyRule {
    pub fn description(&self) -> &'static str {
        match self {
            SafetyRule::LawOfExclusivity => "Mathematical Axiom 1: Exclusive(mutable) ∧ Active(shared) = ⊥ (Contradiction)",
            SafetyRule::LawOfMoveSemantics => "Mathematical Axiom 2: State(moved) ∧ Use(variable) = ⊥ (Contradiction)",
            SafetyRule::LawOfLifetimeBounds => "Mathematical Axiom 3: Lifetime(borrow) ⊆ Lifetime(owner)",
            SafetyRule::NoDanglingPointer => "No-Dangling-Pointer: A borrow's lifetime must not exceed its owner's lifetime",
            SafetyRule::NoDoubleFree => "No-Double-Free: Each allocation must have exactly one deallocation",
            SafetyRule::BorrowAliasExclusive => "Borrow-Alias-Exclusive: Mutable borrows must not have aliasing",
            SafetyRule::NoUseAfterMove => "No-Use-After-Move: Moved values must not be used after move",
            SafetyRule::NoDataRace => "No-Data-Race: Concurrent memory access requires synchronization",
            SafetyRule::SendSyncConsistency => "Send-Sync: Types must be safe for thread transfer and sharing",
        }
    }

    pub fn id(&self) -> &'static str {
        match self {
            SafetyRule::LawOfExclusivity => "AXIOM-1_EXCLUSIVITY",
            SafetyRule::LawOfMoveSemantics => "AXIOM-2_MOVE_SEMANTICS",
            SafetyRule::LawOfLifetimeBounds => "AXIOM-3_LIFETIME_BOUNDS",
            SafetyRule::NoDanglingPointer => "NO_DANGLING_POINTER",
            SafetyRule::NoDoubleFree => "NO_DOUBLE_FREE",
            SafetyRule::BorrowAliasExclusive => "BORROW_ALIAS_EXCLUSIVE",
            SafetyRule::NoUseAfterMove => "NO_USE_AFTER_MOVE",
            SafetyRule::NoDataRace => "NO_DATA_RACE",
            SafetyRule::SendSyncConsistency => "SEND_SYNC_CONSISTENCY",
        }
    }

    pub fn formatted(&self) -> String {
        format!("RULE {}:\n    {}", self.id(), self.description())
    }

    /// Get all memory safety rules
    pub fn all_memory_rules() -> Vec<Self> {
        vec![
            SafetyRule::LawOfExclusivity,
            SafetyRule::LawOfMoveSemantics,
            SafetyRule::LawOfLifetimeBounds,
            SafetyRule::NoDanglingPointer,
            SafetyRule::NoDoubleFree,
            SafetyRule::BorrowAliasExclusive,
            SafetyRule::NoUseAfterMove,
        ]
    }

    /// Get all concurrency safety rules
    pub fn all_concurrency_rules() -> Vec<Self> {
        vec![
            SafetyRule::NoDataRace,
            SafetyRule::SendSyncConsistency,
        ]
    }
}

/// Type safety rules for the type system
#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum TypeSafetyRule {
    /// Type Soundness: Progress + Preservation theorem
    TypeSoundness,
    /// Subtype Refinement: Subtype relationships preserve typing
    SubtypeRefinement,
    /// Trait Implementation: All required methods are implemented
    TraitImplementation,
    /// Type Correspondence: Expression types match context requirements
    TypeCorrespondence,
    /// Generic Instantiation: Type parameters are correctly substituted
    GenericInstantiation,
}

impl TypeSafetyRule {
    pub fn id(&self) -> &'static str {
        match self {
            TypeSafetyRule::TypeSoundness => "TYPE_SOUNDNESS",
            TypeSafetyRule::SubtypeRefinement => "SUBTYPE_REFINEMENT",
            TypeSafetyRule::TraitImplementation => "TRAIT_IMPLEMENTATION",
            TypeSafetyRule::TypeCorrespondence => "TYPE_CORRESPONDENCE",
            TypeSafetyRule::GenericInstantiation => "GENERIC_INSTANTIATION",
        }
    }

    pub fn description(&self) -> &'static str {
        match self {
            TypeSafetyRule::TypeSoundness => "Progress: Well-typed terms can step. Preservation: Stepping maintains type.",
            TypeSafetyRule::SubtypeRefinement => "If S <: T and ⊢ e: S, then ⊢ e: T",
            TypeSafetyRule::TraitImplementation => "All required trait methods have concrete implementations",
            TypeSafetyRule::TypeCorrespondence => "Expression types match their context requirements",
            TypeSafetyRule::GenericInstantiation => "Type parameters are correctly substituted with concrete types",
        }
    }

    pub fn theorem(&self) -> &'static str {
        match self {
            TypeSafetyRule::TypeSoundness => "If ⊢ e: T, then either e is a value or ∃e' such that e → e'",
            TypeSafetyRule::SubtypeRefinement => "Subtyping preserves typing judgments",
            TypeSafetyRule::TraitImplementation => "For each trait method, implementation provides required signature",
            TypeSafetyRule::TypeCorrespondence => "The type of each expression matches expected type in context",
            TypeSafetyRule::GenericInstantiation => "∀α. T is well-typed implies T[α := U] is well-typed",
        }
    }
}

/// Concurrency safety rules
#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum ConcurrencySafetyRule {
    /// No-Data-Race: No two threads access the same memory concurrently without synchronization
    NoDataRace,
    /// Send-Sync consistency: Types safe to transfer between threads
    SendSync,
    /// ArcSafety: Arc<Mutex<T>> provides thread-safe shared ownership
    ArcSafety,
    /// ChannelSafety: Message passing provides safe communication
    ChannelSafety,
    /// LockOrdering: Lock acquisition follows consistent order to prevent deadlocks
    LockOrdering,
}

impl ConcurrencySafetyRule {
    pub fn id(&self) -> &'static str {
        match self {
            ConcurrencySafetyRule::NoDataRace => "NO_DATA_RACE",
            ConcurrencySafetyRule::SendSync => "SEND_SYNC",
            ConcurrencySafetyRule::ArcSafety => "ARC_SAFETY",
            ConcurrencySafetyRule::ChannelSafety => "CHANNEL_SAFETY",
            ConcurrencySafetyRule::LockOrdering => "LOCK_ORDERING",
        }
    }

    pub fn description(&self) -> &'static str {
        match self {
            ConcurrencySafetyRule::NoDataRace => "Concurrent access to same memory requires synchronization",
            ConcurrencySafetyRule::SendSync => "Send: T can move to another thread; Sync: &T can be shared",
            ConcurrencySafetyRule::ArcSafety => "Arc provides shared ownership; Mutex provides interior mutability",
            ConcurrencySafetyRule::ChannelSafety => "Channels provide ownership transfer between threads",
            ConcurrencySafetyRule::LockOrdering => "Consistent lock ordering prevents circular wait deadlocks",
        }
    }

    pub fn premise(&self) -> &'static str {
        match self {
            ConcurrencySafetyRule::NoDataRace => "If Thread₁ accesses M and Thread₂ accesses M, then synchronized(M) ∨ exclusive(Thread₁, M) ∨ exclusive(Thread₂, M)",
            ConcurrencySafetyRule::SendSync => "T: Send implies ownership can be transferred; T: Sync implies &T is shareable",
            ConcurrencySafetyRule::ArcSafety => "Arc<Mutex<T>>: Send iff T: Send + Sync",
            ConcurrencySafetyRule::ChannelSafety => "Sender transfers ownership; Receiver acquires ownership",
            ConcurrencySafetyRule::LockOrdering => "If lock(A) and lock(B) are acquired, order(A) < order(B)",
        }
    }
}

/// Safety rule verification result
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct RuleVerification {
    pub rule: String,
    pub holds: bool,
    pub details: String,
    pub counterexample: Option<String>,
}

impl RuleVerification {
    pub fn new(rule: &str, holds: bool, details: &str) -> Self {
        RuleVerification {
            rule: rule.to_string(),
            holds,
            details: details.to_string(),
            counterexample: None,
        }
    }

    pub fn with_counterexample(mut self, ce: &str) -> Self {
        self.counterexample = Some(ce.to_string());
        self
    }

    pub fn render(&self) -> String {
        let status = if self.holds { "✓" } else { "✗" };
        let mut out = format!("[{}] {}: {}", status, self.rule, self.details);
        if let Some(ce) = &self.counterexample {
            out.push_str(&format!("\n  Counterexample: {}", ce));
        }
        out
    }
}
