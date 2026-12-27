use super::*;

#[test]
fn timing_bar_perfect_hits_score_one_and_misses_score_zero() {
    let params = TimingBarParams {
        rounds: 2,
        speed: 1.0,
        target_width: 0.24,
        shrink_per_round: 0.02,
        labels: vec!["pl.mirror".into(), "de.mirror".into()],
    };
    let mut st = TimingBarState::new(&params, 42);
    assert_eq!(st.current_label(), Some("pl.mirror"));

    // Round 1: bullseye
    st.cursor_pos = st.target_center;
    assert_eq!(st.trigger_hit(), Some(TimingHitGrade::Perfect));
    st.tick(0.5);
    assert_eq!(st.current_round, 1);
    assert_eq!(st.current_label(), Some("de.mirror"));

    // Round 2: deliberate miss far from center
    st.cursor_pos = if st.target_center > 0.5 { 0.0 } else { 1.0 };
    assert_eq!(st.trigger_hit(), Some(TimingHitGrade::Miss));
    st.tick(0.5);
    assert!(st.is_finished());
    assert!((st.final_score() - 0.5).abs() < 1e-4);
}
