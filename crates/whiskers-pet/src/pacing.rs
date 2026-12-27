use std::time::Duration;

use whiskers_core::{PetSimulation, PetState};

pub(crate) const HIDDEN_POLL_INTERVAL: Duration = Duration::from_millis(250);
pub(crate) const ACTIVE_WINDOW_IDLE_POLL_INTERVAL: Duration = Duration::from_millis(250);
pub(crate) const DRAG_PERCH_PROBE_INTERVAL: Duration = Duration::from_millis(33);
pub(crate) const GAZE_CURSOR_POLL_INTERVAL: Duration = Duration::from_millis(125);
pub(crate) const MAX_SIM_SUBSTEP: f32 = 0.05;
pub(crate) const MAX_FRAME_DT: f32 = 0.5;

/// Determines how often to query the active desktop window rectangle:
/// - Disabled or hidden: `None`
/// - Perched on a window, falling toward a window, or dragged: `Some(Duration::ZERO)` (every tick)
/// - Grounded idle/walking/sleeping states: `Some(250 ms)` (4 Hz)
pub(crate) fn active_window_poll_interval(
    sim: &PetSimulation,
    sit_on_windows: bool,
    effectively_hidden: bool,
) -> Option<Duration> {
    if !sit_on_windows || effectively_hidden {
        return None;
    }
    if sim.is_dragging()
        || sim.is_perched_on_window()
        || matches!(sim.state, PetState::Falling)
    {
        Some(Duration::ZERO)
    } else {
        Some(ACTIVE_WINDOW_IDLE_POLL_INTERVAL)
    }
}

/// Determines how often to query the global OS cursor position (D-Bus on GNOME Wayland / X11 query):
/// - Hidden, sleeping, closed-eye states, or ball-tracking: `None` (0 Hz)
/// - Dragging or laser pointer active: `Some(Duration::ZERO)` (every tick)
/// - Other open-eye states: `Some(125 ms)` (~8 Hz for smooth eye gaze without IPC spam)
pub(crate) fn cursor_poll_interval(
    sim: &PetSimulation,
    effectively_hidden: bool,
) -> Option<Duration> {
    if effectively_hidden {
        return None;
    }
    if sim.is_dragging()
        || sim.toys.laser_active
        || matches!(sim.state, PetState::ChasingLaser)
    {
        return Some(Duration::ZERO);
    }
    match &sim.state {
        PetState::Sleeping
        | PetState::SustainedAction { .. }
        | PetState::Petted
        | PetState::Eating { .. }
        | PetState::Grooming { .. }
        | PetState::ActionPlaying { .. }
        | PetState::Stretching
        | PetState::FocusBreak
        | PetState::Sulking
        | PetState::Landing { .. } => None,

        PetState::ChasingBall if sim.toys.ball.is_some() => None,

        _ => Some(GAZE_CURSOR_POLL_INTERVAL),
    }
}

/// Selects an adaptive frame interval matching the pet's current activity level:
/// - Hidden / fullscreen auto-hide: 0 FPS rendering, 4 Hz background checks (250 ms)
/// - Dragging, falling, landing, perching on window, toys, mischief: 60 FPS
/// - Walking, petting, eating, grooming, stretching, focus break: 30 FPS
/// - Idle, sitting, sulking, focus studying, in box: 12 FPS
/// - Sleeping: 5 FPS
pub(crate) fn target_frame_interval(sim: &PetSimulation, effectively_hidden: bool) -> Duration {
    if effectively_hidden {
        return HIDDEN_POLL_INTERVAL;
    }
    if sim.toys.ball.is_some() || sim.toys.laser_active {
        return Duration::from_secs_f64(1.0 / 60.0);
    }
    let state_interval = match &sim.state {
        PetState::Dragged
        | PetState::Falling
        | PetState::Landing { .. }
        | PetState::PerchingOnWindow
        | PetState::ChasingLaser
        | PetState::ChasingBall
        | PetState::Mischief => Duration::from_secs_f64(1.0 / 60.0),

        PetState::Walking
        | PetState::Petted
        | PetState::Eating { .. }
        | PetState::Grooming { .. }
        | PetState::ActionPlaying { .. }
        | PetState::Stretching
        | PetState::FocusBreak => Duration::from_secs_f64(1.0 / 30.0),

        PetState::Idle
        | PetState::Sitting
        | PetState::Sulking
        | PetState::FocusWorking
        | PetState::InBox => Duration::from_secs_f64(1.0 / 12.0),

        PetState::Sleeping | PetState::SustainedAction { .. } => Duration::from_secs_f64(1.0 / 5.0),
    };
    if sim.has_active_coin_popup() {
        state_interval.min(Duration::from_secs_f64(1.0 / 30.0))
    } else {
        state_interval
    }
}

/// Advances the simulation in <=50 ms substeps so timers (Pomodoro, care needs, sleep)
/// stay real-time even at low FPS (5-12 FPS) or while hidden (250 ms poll).
pub(crate) fn advance_simulation(sim: &mut PetSimulation, raw_dt: f32) {
    let mut remaining = raw_dt.clamp(0.001, MAX_FRAME_DT);
    while remaining > 0.0 {
        let step = remaining.min(MAX_SIM_SUBSTEP);
        sim.tick(step);
        remaining -= step;
    }
}
