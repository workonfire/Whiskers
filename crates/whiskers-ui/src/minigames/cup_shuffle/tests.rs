use super::*;

#[test]
fn cup_shuffle_shuffles_and_scores_correct_and_wrong_guesses() {
    let params = CupShuffleParams {
        rounds: 2,
        cups: 3,
        swaps_base: 3,
        swap_duration_ms: 200,
        cup_emoji: Some("📦".into()),
        target_item: None,
    };
    let mut st = CupShuffleState::new(&params, Language::EN, 55);
    assert_eq!(st.phase, ShufflePhase::Reveal);

    // Tick through Reveal -> Cover -> Shuffling -> Guessing
    for _ in 0..200 {
        st.tick(0.05);
        if st.phase == ShufflePhase::Guessing {
            break;
        }
    }
    assert_eq!(st.phase, ShufflePhase::Guessing);

    // Round 1: pick the exact slot containing target_cup
    let winning_slot = st.cup_slots[st.target_cup];
    assert_eq!(st.guess_slot(winning_slot), Some(true));
    assert_eq!(st.phase, ShufflePhase::Result);
    assert_eq!(st.correct_guesses, 1);

    // Advance to Round 2 Guessing
    for _ in 0..300 {
        st.tick(0.05);
        if st.current_round == 1 && st.phase == ShufflePhase::Guessing {
            break;
        }
    }
    assert_eq!(st.current_round, 1);
    assert_eq!(st.phase, ShufflePhase::Guessing);

    // Round 2: intentionally pick a wrong slot
    let wrong_slot = (st.cup_slots[st.target_cup] + 1) % st.cup_count;
    assert_eq!(st.guess_slot(wrong_slot), Some(false));

    for _ in 0..40 {
        st.tick(0.05);
        if st.is_finished() {
            break;
        }
    }
    assert!(st.is_finished());
    assert!((st.final_score() - 0.5).abs() < 1e-4);
}
