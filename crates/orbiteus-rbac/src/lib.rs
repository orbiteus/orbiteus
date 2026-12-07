//! Compile and evaluate RBAC grants (chapter 21).

#![forbid(unsafe_code)]

mod cache;
mod error;
mod filter;
mod op;
mod policy;

pub use cache::{INVALIDATE_CHANNEL, RoleCache};
pub use error::RbacError;
pub use filter::{Filter, FilterOp, FilterValue, RowFilter, SqlFrag, SqlValue};
pub use op::{Op, OpSet, Scope};
pub use policy::PolicySet;
