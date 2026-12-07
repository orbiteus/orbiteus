//! Generic `/api/v2/objects` and `/schema/objects`.

mod aggregate;
mod expand;
mod handlers;
mod query;
mod semantic;
pub(crate) mod schema;
pub(crate) mod scope;
pub(crate) mod tenant;
mod validate;

pub use aggregate::{aggregate, run as aggregate_run};
pub use handlers::{create_object, delete_object, get_object, list_objects, patch_object};
pub use semantic::semantic_search;
pub use schema::schema_objects;
