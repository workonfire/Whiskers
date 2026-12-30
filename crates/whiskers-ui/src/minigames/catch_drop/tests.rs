use super::*;

#[test]
fn catch_drop_catches_good_and_penalizes_bad_items() {
    let params = CatchDropParams {
        duration_secs: 10.0,
        player_label: Some(LocalizedText::plain("pacman")),
        fall_speed: 180.0,
        spawn_interval_ms: 1000,
        target_score: 2,
        good_items: vec![MinigameItemSpec {
            label: LocalizedText::plain("core"),
            icon: None,
            emoji: None,
            color: None,
        }],
        bad_items: vec![MinigameItemSpec {
            label: LocalizedText::plain("broken"),
            icon: None,
            emoji: None,
            color: None,
        }],
    };
    let mut st = CatchDropState::new(&params, Language::EN, 99);
    st.set_player_x(180.0);
    st.drops.push(FallingDrop {
        x: 180.0,
        y: PADDLE_Y - 2.0,
        speed: 120.0,
        is_good: true,
        label: "core".into(),
        emoji: Some("📦".into()),
    });
    assert_eq!(st.drops[0].display_text(), "📦 core");
    st.tick(0.05);
    assert_eq!(st.caught, 1);
    assert!((st.final_score() - 0.5).abs() < 1e-4);

    st.drops.push(FallingDrop {
        x: 180.0,
        y: PADDLE_Y - 2.0,
        speed: 120.0,
        is_good: false,
        label: "broken".into(),
        emoji: None,
    });
    assert_eq!(st.drops[0].display_text(), "broken");
    st.tick(0.05);
    assert_eq!(st.caught, 0);
}
