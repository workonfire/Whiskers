use super::*;

#[test]
fn pomodoro_transitions_from_work_to_break_and_counts_session() {
    let mut p = PomodoroTimer::default();
    p.start(1, 1);
    assert!(p.is_working());
    p.remaining_secs = 0.5;

    let ev = p.tick(0.6);
    assert_eq!(ev, Some(PomodoroEvent::WorkCompleted));
    assert_eq!(p.completed_sessions, 1);
    assert!(p.is_break());

    p.pause();
    assert_eq!(p.phase, PomodoroPhase::Paused { was_working: false });
    p.resume();
    assert!(p.is_break());

    p.remaining_secs = 0.2;
    assert_eq!(p.tick(0.3), Some(PomodoroEvent::BreakCompleted));
    assert_eq!(p.phase, PomodoroPhase::Idle);
}
