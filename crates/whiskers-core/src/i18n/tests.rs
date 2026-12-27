use super::*;

#[test]
fn parses_language_codes() {
    assert_eq!(Language::default(), Language::En);
    assert_eq!(Language::from_code("pl"), Some(Language::Pl));
    assert_eq!(Language::from_code("PL_PL"), Some(Language::Pl));
    assert_eq!(Language::from_code("en-US"), Some(Language::En));
    assert_eq!(Language::from_code("de"), None);
}
