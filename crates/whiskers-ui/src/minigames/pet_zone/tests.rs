use super::*;

#[test]
fn pet_zone_gains_progress_in_safe_and_loses_in_danger() {
    let params = PetZoneParams {
        duration_secs: 20.0,
        zone_radius: 50.0,
        zone_speed: 30.0,
        danger_chance: 0.0,
        target_progress: 50.0,
        zone_emoji: Some("✨".into()),
        danger_emoji: Some("💢".into()),
        safe_label: None,
        danger_label: None,
    };
    let mut st = PetZoneState::new(&params, Language::EN, 88);
    assert_eq!(st.mood, ZoneMood::Safe);

    // Gently pet inside the zone until filled.
    for _ in 0..80 {
        let zx = st.zone_x;
        let zy = st.zone_y;
        st.set_cursor_pos(zx, zy, 0.05);
        st.tick(0.05);
        if st.is_finished() {
            break;
        }
    }
    assert!(st.is_finished());
    assert!((st.final_score() - 1.0).abs() < 1e-4);

    // Danger mood penalizes progress when cursor stays inside.
    let mut st2 = PetZoneState::new(&params, Language::EN, 88);
    st2.progress = 30.0;
    st2.mood = ZoneMood::Danger;
    st2.mood_timer = 5.0;
    let zx = st2.zone_x;
    let zy = st2.zone_y;
    st2.set_cursor_pos(zx, zy, 0.05);
    st2.tick(0.5);
    assert!(st2.progress < 30.0);
    assert!(st2.danger_flash > 0.0);
}
