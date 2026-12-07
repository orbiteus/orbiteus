//! `/api/v2/admin/*` — `kernel.admin` or superadmin.

mod extract;
mod roles;
mod settings;
mod users;

pub use extract::AdminUser;
pub use roles::list_roles;
pub use settings::{get_settings, put_setting};
pub use users::{create_user, get_user, list_users, patch_user, put_roles};
