use super::*;

#[test]
fn command_type_scores_typed_choice_and_timeout_rounds() {
    let params = CommandTypeParams {
        mode: CommandInputMode::TypeOrChoice,
        rounds: 3,
        time_per_round_secs: 8.0,
        prompts: vec![
            CommandPromptSpec {
                prompt: LocalizedText::plain("Update"),
                answer: "pacman -Syu".into(),
                distractors: vec!["pacman -Rns".into()],
            },
            CommandPromptSpec {
                prompt: LocalizedText::plain("Clean"),
                answer: "paccache -r".into(),
                distractors: vec!["rm -rf".into()],
            },
        ],
    };
    let mut st = CommandTypeState::new(&params, 123);
    // Round 1: typed exact match -> +1.0
    let ans1 = st.current_prompt().unwrap().answer.clone();
    assert!(st.submit_answer(&format!("  {ans1} "), true));
    // Round 2: choice click match -> +0.85
    let ans2 = st.current_prompt().unwrap().answer.clone();
    assert!(st.submit_answer(&ans2, false));
    // Round 3: timeout -> +0.0
    assert!(st.tick(8.5));
    assert!(st.is_finished());
    assert!((st.final_score() - (1.85 / 3.0)).abs() < 1e-4);
}
