use super::*;
use crate::care::CharacterNeedState;

#[test]
fn roundtrip_save_and_load_state_file() {
    let tmp_dir = std::env::temp_dir().join("whiskers_test_storage");
    let path = tmp_dir.join("state.json");
    let _ = std::fs::remove_dir_all(&tmp_dir);

    let mut data = SaveData::default();
    let mut needs = CharacterNeedState::default();
    needs.set("hunger", 72.5);
    needs.set("mood", 88.0);
    data.character_needs.insert("catboy".into(), needs);
    data.settings.scale = 1.5;
    data.settings.set_custom_name("catboy", Some("Mruczek"));
    data.total_time_spent_secs = 12_345;

    save_state_to_path(&path, &data).expect("save should succeed");
    let loaded = load_state_from_path(&path).expect("load should succeed");

    assert_eq!(loaded.version, SAVE_VERSION);
    let loaded_needs = loaded.character_needs.get("catboy").expect("catboy needs");
    assert!((loaded_needs.get("hunger") - 72.5).abs() < 0.01);
    assert!((loaded_needs.get("mood") - 88.0).abs() < 0.01);
    assert!((loaded.settings.scale - 1.5).abs() < 0.01);
    assert_eq!(loaded.settings.custom_name("catboy"), Some("Mruczek"));
    assert_eq!(loaded.total_time_spent_secs, 12_345);

    let _ = std::fs::remove_dir_all(&tmp_dir);
}

#[test]
fn missing_total_time_spent_field_defaults_to_zero() {
    let tmp_dir = std::env::temp_dir().join("whiskers_test_storage_missing_time");
    let path = tmp_dir.join("state.json");
    let _ = std::fs::remove_dir_all(&tmp_dir);
    std::fs::create_dir_all(&tmp_dir).unwrap();

    let legacy_json = r#"{"version": 1, "settings": {"language": "pl"}}"#;
    std::fs::write(&path, legacy_json).unwrap();

    let loaded = load_state_from_path(&path).expect("legacy save should load");
    assert_eq!(loaded.total_time_spent_secs, 0);

    let _ = std::fs::remove_dir_all(&tmp_dir);
}

#[test]
fn rejects_save_file_with_mismatched_version() {
    let tmp_dir = std::env::temp_dir().join("whiskers_test_storage_bad_version");
    let path = tmp_dir.join("state.json");
    let _ = std::fs::remove_dir_all(&tmp_dir);
    std::fs::create_dir_all(&tmp_dir).unwrap();

    let bad_json = r#"{"version": 99, "settings": {"language": "pl"}}"#;
    std::fs::write(&path, bad_json).unwrap();

    assert!(load_state_from_path(&path).is_none());

    let _ = std::fs::remove_dir_all(&tmp_dir);
}
