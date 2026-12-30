use super::*;

#[test]
fn timing_bar_perfect_hits_score_one_and_misses_score_zero() {
    let params = TimingBarParams {
        rounds: 2,
        speed: 1.0,
        target_width: 0.24,
        shrink_per_round: 0.02,
        labels: vec![
            LocalizedText::plain("pl.mirror"),
            LocalizedText::en_pl("Round 2 EN", "Runda 2 PL"),
        ],
    };
    let pl = Language::from_code("pl").unwrap();
    let mut st = TimingBarState::new(&params, pl, 42);
    assert_eq!(st.current_label(), Some("pl.mirror"));

    // Round 1: bullseye
    st.cursor_pos = st.target_center;
    assert_eq!(st.trigger_hit(), Some(TimingHitGrade::Perfect));
    st.tick(0.5);
    assert_eq!(st.current_round, 1);
    assert_eq!(st.current_label(), Some("Runda 2 PL"));

    // Round 2: deliberate miss far from center
    st.cursor_pos = if st.target_center > 0.5 { 0.0 } else { 1.0 };
    assert_eq!(st.trigger_hit(), Some(TimingHitGrade::Miss));
    st.tick(0.5);
    assert!(st.is_finished());
    assert!((st.final_score() - 0.5).abs() < 1e-4);

    // Same localized labels resolve to English under Language::EN.
    let mut en_st = TimingBarState::new(&params, Language::EN, 42);
    en_st.cursor_pos = en_st.target_center;
    en_st.trigger_hit();
    en_st.tick(0.5);
    assert_eq!(en_st.current_label(), Some("Round 2 EN"));
}
