//! Permission operations.

/// `read|create|update|delete`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Op {
    /// List/get.
    Read,
    /// Insert.
    Create,
    /// Patch.
    Update,
    /// Soft delete.
    Delete,
}

impl Op {
    /// Parse a grant op token.
    pub fn parse(s: &str) -> Option<Self> {
        match s {
            "read" => Some(Self::Read),
            "create" => Some(Self::Create),
            "update" => Some(Self::Update),
            "delete" => Some(Self::Delete),
            _ => None,
        }
    }

    /// Wire name.
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Read => "read",
            Self::Create => "create",
            Self::Update => "update",
            Self::Delete => "delete",
        }
    }

    /// All four ops (`kernel.admin`).
    pub fn all() -> [Self; 4] {
        [Self::Read, Self::Create, Self::Update, Self::Delete]
    }
}

/// Row visibility after `can`.
#[derive(Debug, Clone)]
pub enum Scope {
    /// Superadmin or a role with a bare grant.
    Unrestricted,
    /// No matching grant.
    Deny,
    /// OR of AND-clauses.
    Restricted(Vec<Vec<crate::filter::Filter>>),
}

/// Bitset of ops.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct OpSet(u8);

impl OpSet {
    /// Empty.
    pub fn empty() -> Self {
        Self(0)
    }

    /// Insert.
    pub fn insert(&mut self, op: Op) {
        self.0 |= bit(op);
    }

    /// Contains.
    pub fn contains(self, op: Op) -> bool {
        self.0 & bit(op) != 0
    }
}

fn bit(op: Op) -> u8 {
    match op {
        Op::Read => 1,
        Op::Create => 2,
        Op::Update => 4,
        Op::Delete => 8,
    }
}
