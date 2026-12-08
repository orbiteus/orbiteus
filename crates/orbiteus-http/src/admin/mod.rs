//! `/api/v2/admin/*` — `kernel.admin` or superadmin.

mod access;
mod audit;
mod connectors;
mod extract;
mod mail;
mod modules;
mod roles;
mod schedules;
mod sequences;
mod settings;
mod users;

pub use access::{list_access, list_rules};
pub use audit::list_audit;
pub use connectors::{
    create_connector, delete_connector, get_connector, list_connectors, patch_connector,
    sync_connector, test_connector,
};
pub use extract::AdminUser;
pub use mail::{get as get_mail, put as put_mail, test_send as test_mail};
pub use modules::{list as list_modules, put as put_module};
pub use roles::list_roles;
pub use schedules::{list as list_schedules, patch as patch_schedule, run_now as run_schedule};
pub use sequences::list as list_sequences;
pub use settings::{get_settings, put_setting};
pub use users::{create_user, get_user, list_users, patch_user, put_roles};
