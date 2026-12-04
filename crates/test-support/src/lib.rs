#![forbid(unsafe_code)]

//! Test app builder and fixtures. Filled from T02.

#[cfg(test)]
mod tests {
    #[test]
    fn crate_links() {
        assert_eq!(2 + 2, 4);
    }
}
