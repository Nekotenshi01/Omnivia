//! Noms acceptés par Windows, pour renommer sans surprise.

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum NameError {
    Empty,
    Forbidden,
    Reserved,
    TooLong,
}

/// Vérifie un nom complet, extension comprise. Les règles de Windows sont
/// appliquées partout : la bibliothèque doit rester utilisable sous Windows.
pub fn validate(name: &str) -> Result<(), NameError> {
    if name.is_empty() || name == "." || name == ".." {
        return Err(NameError::Empty);
    }
    if name.contains(['<', '>', ':', '"', '/', '\\', '|', '?', '*'])
        || name.chars().any(char::is_control)
        || name.ends_with([' ', '.'])
        || name.starts_with(".omnivia-")
    {
        return Err(NameError::Forbidden);
    }
    let stem = name.split('.').next().unwrap_or(name).trim_end();
    let upper = stem.to_ascii_uppercase();
    let numbered = ["COM", "LPT"].iter().any(|p| {
        upper
            .strip_prefix(p)
            .is_some_and(|n| n.len() == 1 && n.as_bytes()[0].is_ascii_digit() && n != "0")
    });
    if ["CON", "PRN", "AUX", "NUL"].contains(&upper.as_str()) || numbered {
        return Err(NameError::Reserved);
    }
    if name.encode_utf16().count() > 255 {
        return Err(NameError::TooLong);
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn noms_windows() {
        assert_eq!(validate("été 📷.jpg"), Ok(()));
        assert_eq!(validate("COM10.jpg"), Ok(()));
        assert_eq!(validate("con.jpg"), Err(NameError::Reserved));
        assert_eq!(validate("LPT1"), Err(NameError::Reserved));
        assert_eq!(validate("a:b.jpg"), Err(NameError::Forbidden));
        assert_eq!(validate("a."), Err(NameError::Forbidden));
        assert_eq!(validate(""), Err(NameError::Empty));
    }
}
