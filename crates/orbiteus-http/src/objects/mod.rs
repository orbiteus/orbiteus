//! Generic `/api/v2/objects` and `/schema/objects`.

mod handlers;
mod query;
mod schema;
mod scope;
mod validate;

pub use handlers::{create_object, delete_object, get_object, list_objects, patch_object};
pub use schema::schema_objects;
