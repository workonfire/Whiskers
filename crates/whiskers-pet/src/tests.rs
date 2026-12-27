use whiskers_core::{PetSimulation, ScreenBounds};

use crate::pacing::advance_simulation;

#[test]
fn advance_simulation_preserves_full_elapsed_time_at_low_fps() {
    let mut sim = PetSimulation::new(ScreenBounds::new(0, 0, 1920, 1080), (160, 160));
    let before = sim.total_time;
    advance_simulation(&mut sim, 0.25);
    assert!(
        (sim.total_time - before - 0.25).abs() < 0.001,
        "expected 0.25s advance, got {}",
        sim.total_time - before
    );
}
