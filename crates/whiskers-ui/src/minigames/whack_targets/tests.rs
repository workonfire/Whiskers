use super::*;

#[test]
fn whack_targets_tracks_good_and_bad_clicks_and_scales_score() {
    let params = WhackTargetsParams {
        duration_secs: 10.0,
        grid_cols: 3,
        grid_rows: 3,
        spawn_interval_ms: 500,
        target_ttl_ms: 1500,
        target_score: 4,
        good_items: vec![MinigameItemSpec {
            label: LocalizedText::plain("pkg.zst"),
            icon: None,
            emoji: None,
            color: None,
        }],
        bad_items: vec![MinigameItemSpec {
            label: LocalizedText::plain("vmlinuz"),
            icon: None,
            emoji: None,
            color: None,
        }],
    };
    let mut st = WhackTargetsState::new(&params, Language::En, 7);
    st.cells[0] = Some(ActiveWhackCell {
        is_good: true,
        label: "pkg.zst".into(),
        remaining_secs: 1.0,
    });
    st.cells[1] = Some(ActiveWhackCell {
        is_good: true,
        label: "pkg.zst".into(),
        remaining_secs: 1.0,
    });
    st.cells[2] = Some(ActiveWhackCell {
        is_good: false,
        label: "vmlinuz".into(),
        remaining_secs: 1.0,
    });

    assert_eq!(st.click_cell(0), Some(true));
    assert_eq!(st.click_cell(1), Some(true));
    assert_eq!(st.click_cell(2), Some(false));
    assert_eq!(st.hits, 1);
    assert!((st.final_score() - 0.25).abs() < 1e-4);

    st.tick(10.5);
    assert!(st.is_finished());
}
