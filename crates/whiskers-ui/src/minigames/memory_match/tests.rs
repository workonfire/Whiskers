use super::*;

#[test]
fn memory_match_pairs_cards_handles_mismatch_and_scores_completion() {
    let params = MemoryMatchParams {
        pairs: 3,
        duration_secs: 30.0,
        cover_emoji: Some("📦".into()),
        items: vec![
            MinigameItemSpec {
                label: LocalizedText::plain("Fish"),
                icon: None,
                emoji: Some("🐟".into()),
                color: None,
            },
            MinigameItemSpec {
                label: LocalizedText::plain("Milk"),
                icon: None,
                emoji: Some("🥛".into()),
                color: None,
            },
            MinigameItemSpec {
                label: LocalizedText::plain("Yarn"),
                icon: None,
                emoji: Some("🧶".into()),
                color: None,
            },
        ],
    };
    let mut st = MemoryMatchState::new(&params, Language::EN, 77);
    assert_eq!(st.cards.len(), 6);
    assert_eq!(st.cols, 3);
    assert_eq!(st.cover_emoji, "📦");

    // Deliberately flip a mismatching pair first.
    let first_pair_id = st.cards[0].pair_id;
    let mismatch_idx = st
        .cards
        .iter()
        .position(|c| c.pair_id != first_pair_id)
        .unwrap();
    assert_eq!(st.flip(0), Some(MemoryFlipResult::OpenedFirst));
    assert_eq!(st.flip(mismatch_idx), Some(MemoryFlipResult::Mismatched));
    assert!(st.is_card_mismatched(0));
    assert!(st.is_card_mismatched(mismatch_idx));

    // After mismatch pause expires, both flip back face-down.
    st.tick(0.7);
    assert!(!st.is_card_revealed(0));
    assert!(!st.is_card_revealed(mismatch_idx));

    // Match all 3 pairs.
    for pair_id in 0..3 {
        let idxs: Vec<usize> = st
            .cards
            .iter()
            .enumerate()
            .filter_map(|(i, c)| (c.pair_id == pair_id).then_some(i))
            .collect();
        assert_eq!(idxs.len(), 2);
        assert_eq!(st.flip(idxs[0]), Some(MemoryFlipResult::OpenedFirst));
        assert_eq!(st.flip(idxs[1]), Some(MemoryFlipResult::Matched));
    }

    assert!(st.is_finished());
    assert_eq!(st.matched_pairs, 3);
    assert!((st.final_score() - 1.0).abs() < 1e-4);
}
