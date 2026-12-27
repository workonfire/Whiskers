use super::*;
use crate::care::FoodKind;

#[test]
fn roundtrip_save_and_load_state_file() {
    let tmp_dir = std::env::temp_dir().join("whiskers_test_storage");
    let path = tmp_dir.join("state.json");
    let _ = std::fs::remove_dir_all(&tmp_dir);

    let mut data = SaveData::default();
    data.stats.apply_food(FoodKind::Fish);
    data.settings.scale = 1.5;
    data.settings.set_custom_name("catboy", Some("Mruczek"));

    save_state_to_path(&path, &data).expect("save should succeed");
    let loaded = load_state_from_path(&path).expect("load should succeed");

    assert!((loaded.stats.hunger - data.stats.hunger).abs() < 0.01);
    assert!((loaded.settings.scale - 1.5).abs() < 0.01);
    assert_eq!(loaded.settings.custom_name("catboy"), Some("Mruczek"));

    let _ = std::fs::remove_dir_all(&tmp_dir);
}

#[test]
fn migrates_legacy_v5_save_file_into_v6_character_needs() {
    let tmp_dir = std::env::temp_dir().join("whiskers_test_storage_v5_migration");
    let path = tmp_dir.join("state.json");
    let _ = std::fs::remove_dir_all(&tmp_dir);
    std::fs::create_dir_all(&tmp_dir).unwrap();

    let v5_json = r#"{
  "version": 5,
  "stats": {
    "hunger": 42.5,
    "energy": 61.0,
    "mood": 73.0,
    "hygiene": 55.0
  },
  "settings": {
    "language": "pl",
    "character_id": "kitten",
    "skin_id": "calico"
  },
  "last_saved_unix": 1700000000,
  "pomodoro_completed": 3,
  "economy": {
    "fish_coins": 250,
    "owned_items": [],
    "loadouts": {}
  }
}"#;
    std::fs::write(&path, v5_json).unwrap();

    let loaded = load_state_from_path(&path).expect("v5 save should load and migrate");
    assert_eq!(loaded.version, crate::care::SAVE_VERSION);
    let kitten_needs = loaded
        .character_needs
        .get("kitten")
        .expect("kitten needs should be migrated from legacy stats");
    assert!((kitten_needs.get("hunger") - 42.5).abs() < 1e-4);
    assert!((kitten_needs.get("energy") - 61.0).abs() < 1e-4);
    assert!((kitten_needs.get("mood") - 73.0).abs() < 1e-4);
    assert!((kitten_needs.get("hygiene") - 55.0).abs() < 1e-4);
    assert_eq!(kitten_needs.last_active_unix, 1700000000);
    assert_eq!(loaded.economy.fish_coins, 250);

    let _ = std::fs::remove_dir_all(&tmp_dir);
}
