use super::*;

#[test]
fn sequence_repeat_plays_sequence_and_scores_correct_and_wrong_rounds() {
    let params = SequenceRepeatParams {
        rounds: 2,
        start_len: 2,
        step_ms: 300,
        pads: Vec::new(),
    };
    let mut st = SequenceRepeatState::new(&params, Language::EN, 123);
    assert_eq!(st.pads.len(), 4);
    assert_eq!(st.sequence.len(), 2);

    // Advance through PreWatch + Watching of 2 steps.
    for _ in 0..80 {
        st.tick(0.05);
        let _ = st.take_pending_sound();
        if st.phase == SequencePhase::Input {
            break;
        }
    }
    assert_eq!(st.phase, SequencePhase::Input);

    // Round 1: repeat exact sequence.
    let seq1 = st.sequence.clone();
    for pad in seq1 {
        assert_eq!(st.press_pad(pad), Some(true));
        assert!(st.take_pending_sound().is_some());
    }
    assert_eq!(st.phase, SequencePhase::FeedbackGood);

    // Advance into Round 2 Input (length grows to 3).
    for _ in 0..120 {
        st.tick(0.05);
        let _ = st.take_pending_sound();
        if st.phase == SequencePhase::Input {
            break;
        }
    }
    assert_eq!(st.current_round, 1);
    assert_eq!(st.sequence.len(), 3);

    // Round 2: get first step wrong immediately -> 0.0 for round 2.
    let wrong = (st.sequence[0] + 1) % 4;
    assert_eq!(st.press_pad(wrong), Some(false));
    assert_eq!(st.phase, SequencePhase::FeedbackWrong);

    for _ in 0..40 {
        st.tick(0.05);
        if st.is_finished() {
            break;
        }
    }
    assert!(st.is_finished());
    assert!((st.final_score() - 0.5).abs() < 1e-4);
}
