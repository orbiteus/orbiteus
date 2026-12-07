//! Action registry, jsonschema, built-in handlers (T13).

#![forbid(unsafe_code)]

mod builtin;
mod connector;
mod effects;
mod error;
mod handlers;
mod inbound;
mod invoke;
mod mail;
mod sample_okmod;
mod schema;
mod scope;
mod subst;
mod write;

pub use builtin::{Ctx as BuiltinCtx, get as builtin_get, search as builtin_search};
pub use error::ActionError;
pub use handlers::{HandlerRegistry, ModuleCall, ModuleFn};
pub use invoke::{InvokeContext, InvokeOk, can_invoke, invoke, list_invocable};

#[cfg(test)]
mod tests {
    use crate::subst::subst;
    use serde_json::json;

    #[test]
    fn crate_links() {
        let v = subst(&json!("$input.a"), &json!({"a": 1}));
        assert_eq!(v, json!(1));
    }
}
