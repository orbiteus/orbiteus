#![forbid(unsafe_code)]

//! Axum routers, extractors, OpenAPI. Filled in T03+.

pub use axum;
pub use axum_extra;
pub use utoipa;
pub use utoipa_axum;

#[cfg(test)]
mod tests {
    #[test]
    fn crate_links() {
        assert_eq!(2 + 2, 4);
    }
}
