//! `/api/v2/admin/*` — `kernel.admin` or superadmin.

pub(crate) mod access;
pub(crate) mod audit;
pub(crate) mod connectors;
mod extract;
pub(crate) mod mail;
pub(crate) mod modules;
pub(crate) mod roles;
pub(crate) mod schedules;
pub(crate) mod sequences;
pub(crate) mod settings;
pub(crate) mod users;

pub use extract::AdminUser;
