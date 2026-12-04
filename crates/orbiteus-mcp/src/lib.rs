#![forbid(unsafe_code)]

//! MCP server (rmcp). Filled in T17.

pub use rmcp;

#[cfg(test)]
mod tests {
    #[test]
    fn crate_links() {
        assert_eq!(2 + 2, 4);
    }
}
