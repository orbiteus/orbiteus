//! UUIDv7 identifiers (D13).

use uuid::Uuid;

/// Allocate a new time-ordered UUIDv7.
pub fn new_id() -> Uuid {
    Uuid::now_v7()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn new_id_is_version_7() {
        let id = new_id();
        assert_eq!(id.get_version_num(), 7);
    }
}
