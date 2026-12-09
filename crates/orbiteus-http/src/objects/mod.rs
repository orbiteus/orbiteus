//! Generic `/api/v2/objects` and `/schema/objects`.

pub(crate) mod aggregate;
mod expand;
pub(crate) mod handlers;
mod query;
pub(crate) mod schema;
pub(crate) mod scope;
pub(crate) mod semantic;
pub(crate) mod tenant;
mod validate;

pub use aggregate::run as aggregate_run;
