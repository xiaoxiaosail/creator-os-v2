//! Identifier helpers: UUID v4 strings (docs/06 §5.2: IDs are UUID, application-generated).

use uuid::Uuid;

/// Generates a new UUID v4 as a hyphenated lowercase string.
pub fn new_uuid() -> String {
    Uuid::new_v4().to_string()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn new_uuid_is_valid_uuid_string() {
        let id = new_uuid();
        assert!(Uuid::parse_str(&id).is_ok());
    }
}
