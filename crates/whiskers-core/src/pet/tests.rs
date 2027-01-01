use super::*;

fn classic_sim(bounds: ScreenBounds, size: (u32, u32)) -> PetSimulation {
    let mut sim = PetSimulation::new(bounds, size);
    sim.set_character_care_schema("catboy", CareSchema::classic_pet_default());
    sim
}

fn trigger_ok(sim: &mut PetSimulation, action_id: &str) -> bool {
    matches!(sim.trigger_action(action_id), ActionTriggerResult::Triggered)
}

#[test]
fn drag_and_drop_triggers_dangle_and_fall() {
    let bounds = ScreenBounds::new(0, 0, 1920, 1080);
    let mut sim = PetSimulation::new(bounds, (160, 160));
    for _ in 0..120 {
        sim.tick(1.0 / 60.0);
    }

    let start_x = sim.pos.x;
    let start_y = sim.pos.y;
    sim.on_pointer_down(80.0, 50.0, start_x + 80.0, start_y + 50.0);
    assert_eq!(sim.state, PetState::Dragged);

    for step in 1..=10 {
        let gx = start_x + 80.0 + step as f32 * 20.0;
        let gy = start_y + 50.0 - step as f32 * 35.0;
        sim.on_pointer_move(gx, gy, 1.0 / 60.0);
        sim.tick(1.0 / 60.0);
    }
    assert!(sim.pos.y < start_y - 200.0);
    assert!(sim.animation_frame().dangle_angle.abs() > 0.01);

    sim.on_pointer_up();
    assert_eq!(sim.state, PetState::Falling);

    for _ in 0..240 {
        sim.tick(1.0 / 60.0);
    }
    assert!((sim.pos.y - bounds.floor_y(160.0)).abs() < 0.01);
}

#[test]
fn dragging_jitter_does_not_twitch_facing_but_deliberate_drag_turns() {
    let bounds = ScreenBounds::new(0, 0, 1920, 1080);
    let mut sim = PetSimulation::new(bounds, (160, 160));
    for _ in 0..120 {
        sim.tick(1.0 / 60.0);
    }
    sim.facing = Facing::Right;

    let start_x = sim.pos.x;
    let start_y = sim.pos.y;
    sim.on_pointer_down(80.0, 50.0, start_x + 80.0, start_y + 50.0);

    // Small horizontal micro-jitter (+/- 3px) while dragging vertically must not flip facing.
    for step in 0..30 {
        let jitter_x = if step % 2 == 0 { -3.0 } else { 3.0 };
        let gx = start_x + 80.0 + jitter_x;
        let gy = start_y + 50.0 - step as f32 * 4.0;
        sim.on_pointer_move(gx, gy, 1.0 / 60.0);
        sim.tick(1.0 / 60.0);
        assert_eq!(
            sim.facing,
            Facing::Right,
            "micro-jitter at step {step} should not flip facing"
        );
    }

    // Deliberate drag to the left smoothly turns to Facing::Left.
    let mut gx = sim.pos.x + 80.0;
    let gy = sim.pos.y + 50.0;
    for _ in 0..10 {
        gx -= 10.0;
        sim.on_pointer_move(gx, gy, 1.0 / 60.0);
        sim.tick(1.0 / 60.0);
    }
    assert_eq!(sim.facing, Facing::Left);

    // Immediate tiny reversal right after turning is held back by cooldown/hysteresis.
    gx += 6.0;
    sim.on_pointer_move(gx, gy, 1.0 / 60.0);
    sim.tick(1.0 / 60.0);
    assert_eq!(sim.facing, Facing::Left);

    // Sustained deliberate drag back to the right after cooldown turns back to Facing::Right.
    for _ in 0..20 {
        gx += 10.0;
        sim.on_pointer_move(gx, gy, 1.0 / 60.0);
        sim.tick(1.0 / 60.0);
    }
    assert_eq!(sim.facing, Facing::Right);
}

#[test]
fn walking_turns_around_at_screen_edges() {
    let bounds = ScreenBounds::new(0, 0, 500, 500);
    let mut sim = PetSimulation::new(bounds, (160, 160));
    sim.pos = Vec2::new(330.0, bounds.floor_y(160.0));
    sim.facing = Facing::Right;
    sim.enter_state(PetState::Walking, 10.0);

    for _ in 0..30 {
        sim.tick(1.0 / 60.0);
    }

    assert_eq!(sim.facing, Facing::Left);
    assert!(sim.pos.x <= bounds.max_pet_x(160.0));
}

#[test]
fn rubbing_head_triggers_petted_state_and_hearts() {
    let bounds = ScreenBounds::new(0, 0, 1920, 1080);
    let mut sim = classic_sim(bounds, (160, 160));
    for _ in 0..120 {
        sim.tick(1.0 / 60.0);
    }
    sim.set_need_value("mood", 50.0);

    let head_y = sim.pos.y + 50.0;
    for i in 0..12 {
        let offset_x = if i % 2 == 0 { 60.0 } else { 100.0 };
        sim.on_pointer_move(sim.pos.x + offset_x, head_y, 1.0 / 60.0);
    }

    assert_eq!(sim.state.animation_name(), "petted");
    assert_eq!(sim.state.active_action_id(), Some("head_rub"));
    assert!(sim.need_value("mood") > 50.0);
    assert_eq!(sim.animation_frame().bubble, Some(BubbleKind::Hearts));
}

#[test]
fn laser_ball_box_and_pomodoro_work_end_to_end() {
    let bounds = ScreenBounds::new(0, 0, 1920, 1080);
    let mut sim = PetSimulation::new(bounds, (160, 160));
    for _ in 0..120 {
        sim.tick(1.0 / 60.0);
    }

    // Laser chasing (free 2D across X and Y)
    sim.toggle_laser();
    assert_eq!(sim.state, PetState::ChasingLaser);
    sim.set_cursor_global(sim.pos.x + 300.0, sim.pos.y - 220.0);
    let before_x = sim.pos.x;
    let before_y = sim.pos.y;
    for _ in 0..30 {
        sim.tick(1.0 / 60.0);
    }
    assert!(sim.pos.x > before_x + 40.0);
    assert!(sim.pos.y < before_y - 40.0);

    // Turning off laser mid-air drops the pet back down to the floor.
    sim.toggle_laser();
    assert_eq!(sim.state, PetState::Falling);
    for _ in 0..120 {
        sim.tick(1.0 / 60.0);
    }
    assert!(!matches!(sim.state, PetState::Falling));

    // Yarn ball chasing
    sim.spawn_ball();
    assert_eq!(sim.state, PetState::ChasingBall);
    assert!(sim.toys.ball.is_some());

    // Cardboard box
    sim.toggle_box();
    assert_eq!(sim.state, PetState::InBox);

    // Pomodoro Study Buddy overrides toys & settles in corner
    sim.start_pomodoro(25, 5);
    assert_eq!(sim.state, PetState::FocusWorking);
    assert!(!sim.toys.box_active);
    assert_eq!(sim.animation_frame().bubble, Some(BubbleKind::MusicNotes));
}

#[test]
fn falling_onto_active_window_perches_catboy_on_top_edge() {
    let bounds = ScreenBounds::new(0, 0, 1920, 1080);
    let mut sim = PetSimulation::new(bounds, (160, 160));
    let active_win = ScreenBounds::new(400, 360, 900, 600);
    sim.set_active_window(Some(active_win));

    // Drop catboy right above the active window's titlebar.
    sim.pos = Vec2::new(750.0, 140.0);
    sim.vel = Vec2::new(0.0, 200.0);
    sim.enter_state(PetState::Falling, 0.0);

    for _ in 0..60 {
        sim.tick(1.0 / 60.0);
        if matches!(sim.state, PetState::PerchingOnWindow) {
            break;
        }
    }

    assert_eq!(sim.state, PetState::PerchingOnWindow);
    let initial_x = sim.pos.x;
    let initial_y = sim.pos.y;
    assert!(sim.window_perch_offset().is_some());

    // Moving the window horizontally and vertically moves the perched pet 1:1 with it.
    let moved_win = ScreenBounds::new(active_win.x + 120, active_win.y + 85, active_win.width, active_win.height);
    sim.set_active_window(Some(moved_win));
    sim.tick(1.0 / 60.0);
    assert_eq!(sim.state, PetState::PerchingOnWindow);
    assert!((sim.pos.x - (initial_x + 120.0)).abs() < 0.01);
    assert!((sim.pos.y - (initial_y + 85.0)).abs() < 0.01);

    // Moving the window back horizontally preserves the exact relative perch offset.
    let moved_back = ScreenBounds::new(active_win.x - 60, active_win.y + 40, active_win.width, active_win.height);
    sim.set_active_window(Some(moved_back));
    sim.tick(1.0 / 60.0);
    assert_eq!(sim.state, PetState::PerchingOnWindow);
    assert!((sim.pos.x - (initial_x - 60.0)).abs() < 0.01);
    assert!((sim.pos.y - (initial_y + 40.0)).abs() < 0.01);

    // If active window disappears, catboy gracefully falls back to the floor.
    sim.set_active_window(None);
    sim.tick(1.0 / 60.0);
    assert_eq!(sim.state, PetState::Falling);
    assert!(sim.window_perch_offset().is_none());
}

#[test]
fn dragging_catboy_onto_window_edge_latches_and_stays_seated() {
    let bounds = ScreenBounds::new(0, 0, 1920, 1080);
    let mut sim = PetSimulation::new(bounds, (160, 160));
    for _ in 0..120 {
        sim.tick(1.0 / 60.0);
    }

    let target_win = ScreenBounds::new(300, 320, 800, 500);
    sim.set_active_window(Some(target_win));

    // Grab catboy and carry him onto the window's titlebar (slightly overlapping top edge).
    let start_x = sim.pos.x;
    let start_y = sim.pos.y;
    sim.on_pointer_down(80.0, 80.0, start_x + 80.0, start_y + 80.0);
    // Move feet (`pos.y + 160`) to `target_win.top() + 36` (right on the titlebar).
    let drop_gx = 600.0 + 80.0;
    let drop_gy = (320.0 + 36.0 - 160.0) + 80.0;
    sim.on_pointer_move(drop_gx, drop_gy, 1.0 / 60.0);
    // Settle gently before releasing (like holding the mouse steady on the titlebar).
    for _ in 0..8 {
        sim.on_pointer_move(drop_gx, drop_gy, 1.0 / 60.0);
        sim.tick(1.0 / 60.0);
    }

    assert!(sim.is_hovering_perch_target());
    assert_eq!(sim.animation_frame().bubble, Some(BubbleKind::Sparkle));

    sim.on_pointer_up();
    assert_eq!(sim.state, PetState::PerchingOnWindow);
    assert_eq!(sim.state.animation_name(), "sit");
    let expected_y = target_win.top() + 14.0 - 160.0;
    assert!((sim.pos.y - expected_y).abs() < 0.01);

    // Manually placed catboy stays comfortably seated even after 20 seconds.
    for _ in 0..400 {
        sim.tick(0.05);
    }
    assert_eq!(sim.state, PetState::PerchingOnWindow);

    // Moving the window carries catboy along 1:1.
    let shifted = ScreenBounds::new(500, 410, 800, 500);
    sim.set_active_window(Some(shifted));
    sim.tick(1.0 / 60.0);
    assert_eq!(sim.state, PetState::PerchingOnWindow);
    assert!((sim.pos.y - (shifted.top() + 14.0 - 160.0)).abs() < 0.01);

    // Hard upward throw past a window does NOT accidentally latch.
    sim.on_pointer_down(80.0, 80.0, sim.pos.x + 80.0, sim.pos.y + 80.0);
    for step in 1..=6 {
        sim.on_pointer_move(
            680.0,
            drop_gy - step as f32 * 18.0,
            1.0 / 60.0,
        );
    }
    sim.on_pointer_up();
    assert_eq!(sim.state, PetState::Falling);
}

#[test]
fn walk_and_run_use_distinct_animations_and_speed_synced_phase() {
    assert_eq!(PetState::Walking.animation_name(), "walk");
    assert_eq!(PetState::ChasingLaser.animation_name(), "run");
    assert_eq!(PetState::ChasingBall.animation_name(), "run");

    let bounds = ScreenBounds::new(0, 0, 1920, 1080);
    let mut slow = PetSimulation::new(bounds, (160, 160));
    let mut fast = PetSimulation::new(bounds, (160, 160));
    slow.pos = Vec2::new(400.0, bounds.floor_y(160.0));
    fast.pos = Vec2::new(400.0, bounds.floor_y(160.0));
    slow.move_speed_multiplier = 0.5;
    fast.move_speed_multiplier = 1.8;
    slow.facing = Facing::Right;
    fast.facing = Facing::Right;
    slow.enter_state(PetState::Walking, 4.0);
    fast.enter_state(PetState::Walking, 4.0);

    for _ in 0..60 {
        slow.tick(1.0 / 60.0);
        fast.tick(1.0 / 60.0);
    }

    assert!(fast.animation_frame().state_time > slow.animation_frame().state_time * 2.0);
    assert!(fast.pos.x > slow.pos.x);
}

#[test]
fn walking_rests_after_finishing_instead_of_pacing_back_to_back() {
    let bounds = ScreenBounds::new(0, 0, 1920, 1080);
    for seed in 1..=25u64 {
        let mut sim = PetSimulation::new(bounds, (160, 160)).with_seed(seed);
        sim.sit_on_windows = false;
        sim.pos = Vec2::new(800.0, bounds.floor_y(160.0));
        sim.facing = Facing::Right;
        sim.enter_state(PetState::Walking, 0.5);

        for _ in 0..40 {
            sim.tick(1.0 / 60.0);
        }

        assert!(
            !matches!(sim.state, PetState::Walking),
            "seed {seed} should rest after walking instead of immediately walking again"
        );
    }
}

#[test]
fn move_to_bounds_preserves_horizontal_ratio_across_monitors() {
    let mon1 = ScreenBounds::new(0, 0, 1920, 1080);
    let mon2 = ScreenBounds::new(1920, 0, 2560, 1440);
    let mut sim = PetSimulation::new(mon1, (160, 160));
    sim.enter_state(PetState::Idle, 3.0);
    // Place pet dead-center horizontally on monitor 1.
    sim.pos = Vec2::new((1920.0 - 160.0) * 0.5, mon1.floor_y(160.0));

    sim.move_to_bounds(mon2);
    assert_eq!(sim.bounds, mon2);
    let expected_x = 1920.0 + (2560.0 - 160.0) * 0.5;
    assert!((sim.pos.x - expected_x).abs() < 1.0);
    assert!((sim.pos.y - mon2.floor_y(160.0)).abs() < 1.0);
}

#[test]
fn transfer_drag_to_bounds_moves_pet_under_cursor_on_second_monitor() {
    let mon1 = ScreenBounds::new(0, 0, 1920, 1080);
    let mon2 = ScreenBounds::new(1920, 0, 2560, 1440);
    let mut sim = PetSimulation::new(mon1, (160, 160));
    sim.on_pointer_down(80.0, 50.0, 1000.0, 800.0);

    sim.transfer_drag_to_bounds(mon2, 2300.0, 600.0);
    assert_eq!(sim.bounds, mon2);
    assert!((sim.pos.x - 2220.0).abs() < 0.5);
    assert!((sim.pos.y - 550.0).abs() < 0.5);
}

#[test]
fn set_size_preserves_bottom_center_and_clamps_to_screen_bounds() {
    let bounds = ScreenBounds::new(0, 0, 1920, 1080);
    let mut sim = PetSimulation::new(bounds, (80, 80));
    sim.enter_state(PetState::Idle, 3.0);
    sim.pos = Vec2::new(500.0, bounds.floor_y(80.0));

    // Growing from 80x80 to 160x160 keeps horizontal center (540) and floor contact.
    sim.set_size((160, 160));
    assert!((sim.pos.x - 460.0).abs() < 0.01);
    assert!((sim.pos.y - bounds.floor_y(160.0)).abs() < 0.01);

    // Growing near the right edge clamps inside screen bounds.
    sim.pos = Vec2::new(1920.0 - 80.0, bounds.floor_y(80.0));
    sim.size = (80, 80);
    sim.set_size((240, 240));
    assert!((sim.pos.x - bounds.max_pet_x(240.0)).abs() < 0.01);
    assert!((sim.pos.y - bounds.floor_y(240.0)).abs() < 0.01);
}

#[test]
fn toggle_ball_turns_yarn_ball_on_and_off_cleanly() {
    let bounds = ScreenBounds::new(0, 0, 1920, 1080);
    let mut sim = classic_sim(bounds, (80, 80));
    sim.pos = Vec2::new(500.0, bounds.floor_y(80.0));
    sim.enter_state(PetState::Idle, 3.0);

    sim.toggle_ball();
    assert!(sim.toys.ball.is_some());
    assert_eq!(sim.state, PetState::ChasingBall);

    // Toggling again puts away the yarn ball and returns to Idle.
    sim.toggle_ball();
    assert!(sim.toys.ball.is_none());
    assert_eq!(sim.state, PetState::Idle);

    // Activating laser or sleep while ball is active also clears the ball.
    sim.toggle_ball();
    assert!(sim.toys.ball.is_some());
    sim.toggle_laser();
    assert!(sim.toys.ball.is_none());
    assert!(sim.toys.laser_active);

    sim.toggle_ball();
    assert!(sim.toys.ball.is_some());
    assert!(!sim.toys.laser_active);
    assert!(trigger_ok(&mut sim, "sleep"));
    assert!(sim.toys.ball.is_none());
    assert!(sim.is_in_sustained_action());
    assert_eq!(sim.active_sustained_action(), Some("sleep"));
}

#[test]
fn anchored_for_menu_freezes_laser_and_ball_chase_and_resumes_after_close() {
    let bounds = ScreenBounds::new(0, 0, 1920, 1080);
    let mut sim = PetSimulation::new(bounds, (80, 80));
    sim.pos = Vec2::new(400.0, bounds.floor_y(80.0));
    sim.enter_state(PetState::Idle, 3.0);

    // Activate laser and move cursor far to the right.
    sim.toggle_laser();
    sim.set_cursor_global(1400.0, 600.0);
    assert_eq!(sim.state, PetState::ChasingLaser);

    // Opening the quick menu anchors the pet so it does not chase the cursor.
    sim.set_anchored_for_menu(true);
    let anchored_x = sim.pos.x;
    for _ in 0..180 {
        sim.tick(1.0 / 60.0);
    }
    assert!(
        (sim.pos.x - anchored_x).abs() < 0.01,
        "pet moved while quick menu was open"
    );
    assert_eq!(sim.state, PetState::Idle);

    // Closing the menu without disabling the laser resumes ChasingLaser.
    sim.set_anchored_for_menu(false);
    assert_eq!(sim.state, PetState::ChasingLaser);
    for _ in 0..30 {
        sim.tick(1.0 / 60.0);
    }
    assert!(sim.pos.x > anchored_x + 20.0);

    // Switching to yarn ball from mid-air laser chase drops to floor, then chases ball.
    sim.toggle_ball();
    assert_eq!(sim.state, PetState::Falling);
    for _ in 0..120 {
        sim.tick(1.0 / 60.0);
    }
    assert_eq!(sim.state, PetState::ChasingBall);
    sim.set_anchored_for_menu(true);
    let ball_anchored_x = sim.pos.x;
    for _ in 0..180 {
        sim.tick(1.0 / 60.0);
    }
    assert!((sim.pos.x - ball_anchored_x).abs() < 0.01);
}

#[test]
fn laser_chase_crosses_between_monitors_smoothly() {
    let mon1 = ScreenBounds::new(0, 0, 1920, 1080);
    let mon2 = ScreenBounds::new(1920, 0, 2560, 1440);
    let mut sim = PetSimulation::new(mon1, (80, 80));
    sim.pos = Vec2::new(1700.0, 500.0);
    sim.enter_state(PetState::Idle, 3.0);

    sim.toggle_laser();
    sim.set_cursor_global(2400.0, 420.0);

    // Sprint until reaching monitor 1's right edge.
    let mut probe = None;
    for _ in 0..120 {
        sim.tick(1.0 / 60.0);
        if let Some(p) = sim.laser_monitor_crossing_probe() {
            probe = Some(p);
            break;
        }
    }
    let (px, py) = probe.expect("pet should trigger monitor crossing probe at right edge");
    assert!(px > 1920.0);
    assert!((py - 460.0).abs() < 120.0);

    // Cross into monitor 2 and verify placement at left edge preserving vertical position.
    let prev_y = sim.pos.y;
    sim.cross_into_bounds_for_laser(mon2);
    assert_eq!(sim.bounds, mon2);
    assert!((sim.pos.x - 1920.0).abs() < 0.01);
    assert!((sim.pos.y - prev_y).abs() < 0.01);
    assert_eq!(sim.state, PetState::ChasingLaser);
}

#[test]
fn laser_detaches_from_window_and_yarn_ball_runs_smoothly_along_window() {
    let bounds = ScreenBounds::new(0, 0, 1920, 1080);
    let win = ScreenBounds::new(300, 320, 900, 600);
    let mut sim = PetSimulation::new(bounds, (80, 80));
    sim.set_active_window(Some(win));
    sim.pos = Vec2::new(600.0, 260.0);
    sim.latch_onto_window(win, true, 0.0);
    assert_eq!(sim.state, PetState::PerchingOnWindow);
    let perch_y = sim.pos.y;

    // 1. Turning on yarn ball (even while menu-anchored, then menu closes) runs smoothly
    //    along the window top edge with zero vertical twitching!
    sim.set_anchored_for_menu(true);
    sim.toggle_ball();
    sim.set_anchored_for_menu(false);
    assert_eq!(sim.state, PetState::ChasingBall);
    assert!(sim.is_perched_on_window());

    let mut moved_x = false;
    let start_x = sim.pos.x;
    for _ in 0..180 {
        sim.tick(1.0 / 60.0);
        assert_eq!(sim.state, PetState::ChasingBall);
        assert!(
            (sim.pos.y - perch_y).abs() < 0.01,
            "pet twitched vertically on window while chasing yarn ball: got {}, expected {}",
            sim.pos.y,
            perch_y
        );
        assert!(sim.pos.x >= win.left() + 9.5 && sim.pos.x <= win.right() - 80.0 - 9.5);
        if (sim.pos.x - start_x).abs() > 25.0 {
            moved_x = true;
        }
    }
    assert!(moved_x, "pet should move horizontally along the window chasing the ball");

    // Turning off yarn ball leaves the pet perched cleanly on the window.
    sim.toggle_ball();
    assert_eq!(sim.state, PetState::PerchingOnWindow);
    assert!((sim.pos.y - perch_y).abs() < 0.01);

    // 1b. Dragging the window while chasing the yarn ball carries BOTH the pet and ball
    //     synchronously with the window and keeps `window_perch_offset()` active!
    sim.toggle_ball();
    assert_eq!(sim.state, PetState::ChasingBall);
    assert!(sim.window_perch_offset().is_some());
    let before_drag_x = sim.pos.x;
    let before_drag_y = sim.pos.y;
    let before_ball = sim.toys.ball.as_ref().expect("ball active").pos;
    let moved_win = ScreenBounds::new(win.x + 260, win.y + 110, win.width, win.height);
    sim.set_active_window(Some(moved_win));
    sim.tick(1.0 / 60.0);
    assert!(
        (sim.pos.x - (before_drag_x + 260.0)).abs() < 15.0,
        "pet X should follow dragged window by +260 (before={before_drag_x}, after={})",
        sim.pos.x
    );
    assert!(
        (sim.pos.y - (before_drag_y + 110.0)).abs() < 0.01,
        "pet Y should follow dragged window by +110"
    );
    let after_ball = sim.toys.ball.as_ref().expect("ball active").pos;
    assert!((after_ball.x - (before_ball.x + 260.0)).abs() < 25.0);
    sim.toggle_ball();
    assert_eq!(sim.state, PetState::PerchingOnWindow);
    let perch_y = sim.pos.y;
    let win = moved_win;

    // 2. Enabling laser while perched (including via quick menu) immediately detaches
    //    from the window and follows the laser in 2D without re-latching!
    sim.set_cursor_global(1500.0, 700.0);
    sim.set_anchored_for_menu(true);
    sim.toggle_laser();
    sim.set_anchored_for_menu(false);
    assert_eq!(sim.state, PetState::ChasingLaser);
    assert!(!sim.is_perched_on_window());

    for _ in 0..90 {
        sim.tick(1.0 / 60.0);
        assert_eq!(sim.state, PetState::ChasingLaser);
    }
    assert!(sim.pos.x > win.right() - 100.0);
    assert!(sim.pos.y > perch_y + 80.0);
}

#[test]
fn feed_and_groom_coin_rewards_respect_need_threshold_and_cooldown() {
    let bounds = ScreenBounds::new(0, 0, 1920, 1080);
    let mut sim = classic_sim(bounds, (80, 80));
    let start_coins = sim.economy.fish_coins;

    // When hunger & hygiene are already >= 85%, feeding and grooming do not grant coins
    // and do not consume the reward cooldown.
    sim.set_need_value("hunger", 92.0);
    sim.set_need_value("hygiene", 95.0);
    assert!(trigger_ok(&mut sim, "fish"));
    assert!(trigger_ok(&mut sim, "brush"));
    assert_eq!(sim.economy.fish_coins, start_coins);
    assert_eq!(sim.animation_frame().coin_popup, None);

    // Wait for the 30s feed & brush action cooldowns to finish before using them again.
    for _ in 0..601 {
        sim.tick(0.05); // 30.05s
    }

    // Once needs drop below 85%, feeding and grooming immediately grant coins and accumulate popup.
    sim.set_need_value("hunger", 60.0);
    sim.set_need_value("hygiene", 60.0);
    assert!(trigger_ok(&mut sim, "fish"));
    assert_eq!(sim.economy.fish_coins, start_coins + 5);
    assert_eq!(sim.animation_frame().coin_popup.map(|p| p.amount), Some(5));

    assert!(trigger_ok(&mut sim, "brush"));
    assert_eq!(sim.economy.fish_coins, start_coins + 9);
    assert_eq!(sim.animation_frame().coin_popup.map(|p| p.amount), Some(9));

    // Rapid follow-ups: repeating Fish is blocked by its 30s per-food cooldown, while a different
    // food (Ramen) and bath execute but grant no extra coins during the 60s reward cooldown.
    sim.set_need_value("hunger", 40.0);
    sim.set_need_value("hygiene", 40.0);
    assert!(!trigger_ok(&mut sim, "fish"));
    assert!(trigger_ok(&mut sim, "ramen"));
    assert!(trigger_ok(&mut sim, "bath"));
    assert_eq!(sim.economy.fish_coins, start_coins + 9);

    // After 2 seconds, the coin popup finishes and disappears.
    for _ in 0..40 {
        sim.tick(0.05); // 2s
    }
    assert_eq!(sim.animation_frame().coin_popup, None);

    // Halfway through the 60s reward cooldown (after 30s action cooldown expires), still no coins.
    for _ in 0..561 {
        sim.tick(0.05); // +28.05s -> 30.05s total
    }
    sim.set_need_value("hunger", 40.0);
    sim.set_need_value("hygiene", 40.0);
    assert!(trigger_ok(&mut sim, "milk"));
    assert!(trigger_ok(&mut sim, "brush"));
    assert_eq!(sim.economy.fish_coins, start_coins + 9);

    // Once the 60s reward cooldown expires, both rewards become available again when needed.
    for _ in 0..620 {
        sim.tick(0.05); // +31s -> 61s total
    }
    sim.set_need_value("hunger", 40.0);
    sim.set_need_value("hygiene", 40.0);
    assert!(trigger_ok(&mut sim, "tuna"));
    assert!(trigger_ok(&mut sim, "bath"));
    assert_eq!(sim.economy.fish_coins, start_coins + 18);
    assert_eq!(sim.animation_frame().coin_popup.map(|p| p.amount), Some(9));
}

#[test]
fn care_actions_have_independent_30s_cooldowns_and_wake_stays_available() {
    let bounds = ScreenBounds::new(0, 0, 1920, 1080);
    let mut sim = classic_sim(bounds, (80, 80));
    sim.pos = Vec2::new(400.0, bounds.floor_y(80.0));
    sim.enter_state(PetState::Idle, 3.0);
    sim.set_need_value("hunger", 50.0);
    sim.set_need_value("mood", 50.0);
    sim.set_need_value("hygiene", 50.0);

    // 1. Feeding starts a 30s cooldown only for the chosen food item, leaving other foods and care actions ready.
    assert!(trigger_ok(&mut sim, "fish"));
    assert_eq!(sim.action_cooldowns.remaining_secs("fish"), 30);
    assert_eq!(sim.action_cooldowns.remaining_secs("milk"), 0);
    assert_eq!(sim.action_cooldowns.remaining_secs("ramen"), 0);
    assert_eq!(sim.action_cooldowns.remaining_secs("pet"), 0);
    let _ = sim.take_sound_ids();
    let hunger_after_feed = sim.need_value("hunger");
    assert!(!trigger_ok(&mut sim, "fish"));
    assert!((sim.need_value("hunger") - hunger_after_feed).abs() < 1e-6);
    assert!(sim.take_sound_ids().is_empty());
    assert!(trigger_ok(&mut sim, "milk"));
    assert_eq!(sim.action_cooldowns.remaining_secs("milk"), 30);
    assert_eq!(sim.action_cooldowns.remaining_secs("ramen"), 0);

    // 2. Petting starts a 30s cooldown only for Pet; immediate repeat is ignored.
    assert!(trigger_ok(&mut sim, "pet"));
    assert_eq!(sim.action_cooldowns.remaining_secs("pet"), 30);
    assert_eq!(sim.action_cooldowns.remaining_secs("brush"), 0);
    assert_eq!(sim.action_cooldowns.remaining_secs("bath"), 0);
    assert_eq!(sim.action_cooldowns.remaining_secs("sleep"), 0);
    let _ = sim.take_sound_ids();
    let mood_after_pet = sim.need_value("mood");
    assert!(!trigger_ok(&mut sim, "pet"));
    assert!((sim.need_value("mood") - mood_after_pet).abs() < 1e-6);
    assert!(sim.take_sound_ids().is_empty());

    // 3. Brush and Bath have separate 30s cooldowns from each other and from Pet/Feed.
    assert!(trigger_ok(&mut sim, "brush"));
    assert_eq!(sim.action_cooldowns.remaining_secs("brush"), 30);
    assert_eq!(sim.action_cooldowns.remaining_secs("bath"), 0);
    assert!(!trigger_ok(&mut sim, "brush"));
    assert!(trigger_ok(&mut sim, "bath"));
    assert_eq!(sim.action_cooldowns.remaining_secs("bath"), 30);
    assert!(!trigger_ok(&mut sim, "bath"));

    // 4. Sleep starts its own 30s cooldown, Wake is immediately available, and re-sleeping is blocked until 30s pass.
    assert!(trigger_ok(&mut sim, "sleep"));
    assert!(sim.is_in_sustained_action());
    assert_eq!(sim.active_sustained_action(), Some("sleep"));
    assert_eq!(sim.action_cooldowns.remaining_secs("sleep"), 30);
    assert!(sim.stop_sustained_action());
    assert_eq!(sim.state, PetState::Stretching);
    assert!(!trigger_ok(&mut sim, "sleep"));
    assert!(!sim.is_in_sustained_action());

    // 5. After 29.5s, used foods and all four care actions are still cooling down; unused foods stay ready.
    for _ in 0..590 {
        sim.tick(0.05); // 29.5s
    }
    assert_eq!(sim.action_cooldowns.remaining_secs("fish"), 1);
    assert_eq!(sim.action_cooldowns.remaining_secs("milk"), 1);
    assert_eq!(sim.action_cooldowns.remaining_secs("ramen"), 0);
    assert_eq!(sim.action_cooldowns.remaining_secs("pet"), 1);
    assert_eq!(sim.action_cooldowns.remaining_secs("brush"), 1);
    assert_eq!(sim.action_cooldowns.remaining_secs("bath"), 1);
    assert_eq!(sim.action_cooldowns.remaining_secs("sleep"), 1);
    assert!(!trigger_ok(&mut sim, "fish"));
    assert!(!trigger_ok(&mut sim, "milk"));
    assert!(!trigger_ok(&mut sim, "pet"));
    assert!(!trigger_ok(&mut sim, "brush"));
    assert!(!trigger_ok(&mut sim, "bath"));
    assert!(!trigger_ok(&mut sim, "sleep"));

    for _ in 0..12 {
        sim.tick(0.05); // +0.6s -> 30.1s
    }
    assert_eq!(sim.action_cooldowns.remaining_secs("fish"), 0);
    assert_eq!(sim.action_cooldowns.remaining_secs("milk"), 0);
    assert_eq!(sim.action_cooldowns.remaining_secs("pet"), 0);
    assert_eq!(sim.action_cooldowns.remaining_secs("brush"), 0);
    assert_eq!(sim.action_cooldowns.remaining_secs("bath"), 0);
    assert_eq!(sim.action_cooldowns.remaining_secs("sleep"), 0);
    assert!(trigger_ok(&mut sim, "fish"));
    assert!(trigger_ok(&mut sim, "ramen"));
    assert!(trigger_ok(&mut sim, "pet"));
    assert!(trigger_ok(&mut sim, "brush"));
    assert!(trigger_ok(&mut sim, "bath"));
    assert!(trigger_ok(&mut sim, "sleep"));
}

#[test]
fn pomodoro_completion_grants_scaled_reward_and_popup() {
    let bounds = ScreenBounds::new(0, 0, 1920, 1080);
    let mut sim = PetSimulation::new(bounds, (80, 80));
    let start_coins = sim.economy.fish_coins;

    sim.start_pomodoro(25, 5);
    sim.pomodoro.remaining_secs = 0.02;
    sim.tick(0.05);

    // 25 min -> 25 + 10 bonus = 35 coins
    assert_eq!(sim.economy.fish_coins, start_coins + 35);
    assert_eq!(sim.animation_frame().coin_popup.map(|p| p.amount), Some(35));
}

#[test]
fn restore_from_save_before_catalog_load_preserves_all_character_loadouts() {
    use crate::economy::CharacterLoadout;

    let bounds = ScreenBounds::new(0, 0, 1920, 1080);
    let catboy_catalog = vec![
        ShopItemInfo {
            id: "hoodie".into(),
            category: ShopCategory::Outfit,
            name: "Hoodie".into(),
            price: 0,
            tier: None,
        },
        ShopItemInfo {
            id: "royal_cape".into(),
            category: ShopCategory::Outfit,
            name: "Royal Cape".into(),
            price: 2300,
            tier: None,
        },
        ShopItemInfo {
            id: "none".into(),
            category: ShopCategory::Accessory,
            name: "None".into(),
            price: 0,
            tier: None,
        },
        ShopItemInfo {
            id: "star_halo".into(),
            category: ShopCategory::Accessory,
            name: "Star Halo".into(),
            price: 2000,
            tier: None,
        },
        ShopItemInfo {
            id: "default".into(),
            category: ShopCategory::Color,
            name: "Default".into(),
            price: 0,
            tier: None,
        },
        ShopItemInfo {
            id: "prism_rainbow".into(),
            category: ShopCategory::Color,
            name: "Prism".into(),
            price: 950,
            tier: None,
        },
    ];
    let kitten_catalog = vec![
        ShopItemInfo {
            id: "none".into(),
            category: ShopCategory::Outfit,
            name: "None".into(),
            price: 0,
            tier: None,
        },
        ShopItemInfo {
            id: "sweater".into(),
            category: ShopCategory::Outfit,
            name: "Sweater".into(),
            price: 300,
            tier: None,
        },
        ShopItemInfo {
            id: "none".into(),
            category: ShopCategory::Accessory,
            name: "None".into(),
            price: 0,
            tier: None,
        },
        ShopItemInfo {
            id: "rainbow_scarf".into(),
            category: ShopCategory::Accessory,
            name: "Scarf".into(),
            price: 1050,
            tier: None,
        },
    ];

    let mut save = SaveData::default();
    save.settings.set_active_character_skin("kitten", "calico");
    save.economy.loadouts.insert(
        "catboy".into(),
        CharacterLoadout {
            outfit: "royal_cape".into(),
            accessory: "star_halo".into(),
            color: "prism_rainbow".into(),
        },
    );
    save.economy.loadouts.insert(
        "kitten".into(),
        CharacterLoadout {
            outfit: "sweater".into(),
            accessory: "rainbow_scarf".into(),
            color: "default".into(),
        },
    );

    // Reproduce daemon startup order: restore_from_save runs before set_character_catalog.
    let mut sim = PetSimulation::new(bounds, (80, 80));
    sim.restore_from_save(&save);
    sim.set_character_catalog("kitten", kitten_catalog.clone());

    assert_eq!(sim.economy.loadout("kitten").outfit, "sweater");
    assert_eq!(sim.economy.loadout("kitten").accessory, "rainbow_scarf");

    // Switching back to catboy must keep catboy's full saved loadout!
    sim.set_character_catalog("catboy", catboy_catalog.clone());
    let frame = sim.animation_frame();
    assert_eq!(frame.outfit, "royal_cape");
    assert_eq!(frame.accessory, "star_halo");
    assert_eq!(frame.color_variant, "prism_rainbow");

    // Switching back to kitten again still preserves kitten's loadout!
    sim.set_character_catalog("kitten", kitten_catalog);
    let frame = sim.animation_frame();
    assert_eq!(frame.outfit, "sweater");
    assert_eq!(frame.accessory, "rainbow_scarf");
}

#[test]
fn expressive_character_sound_events_fire_for_actions_and_ambient_states() {
    let bounds = ScreenBounds::new(0, 0, 1920, 1080);
    let mut sim = classic_sim(bounds, (80, 80)).with_seed(42);
    sim.pos = Vec2::new(400.0, bounds.floor_y(80.0));
    sim.enter_state(PetState::Idle, 3.0);
    let _ = sim.take_sound_ids();

    // Milk triggers Slurp; solid food triggers Munch.
    assert!(trigger_ok(&mut sim, "milk"));
    assert_eq!(sim.take_sound_ids(), vec![SoundId::from(SoundId::SLURP)]);
    assert!(trigger_ok(&mut sim, "fish"));
    assert_eq!(sim.take_sound_ids(), vec![SoundId::from(SoundId::MUNCH)]);

    // Laser activation triggers playful Chirp.
    sim.toggle_laser();
    assert_eq!(sim.take_sound_ids(), vec![SoundId::from(SoundId::CHIRP)]);
    sim.toggle_laser();
    let _ = sim.take_sound_ids();

    // Put to sleep triggers Yawn; grabbing while asleep triggers Surprised.
    assert!(trigger_ok(&mut sim, "sleep"));
    assert_eq!(sim.take_sound_ids(), vec![SoundId::from(SoundId::YAWN)]);
    sim.on_pointer_down(40.0, 40.0, sim.pos.x + 40.0, sim.pos.y + 40.0);
    assert_eq!(sim.take_sound_ids(), vec![SoundId::from(SoundId::SURPRISED)]);

    // Fast upward toss triggers Surprised.
    for step in 1..=6 {
        sim.on_pointer_move(sim.pos.x + 40.0, sim.pos.y + 40.0 - step as f32 * 40.0, 1.0 / 60.0);
    }
    sim.on_pointer_up();
    assert!(sim.take_sound_ids().contains(&SoundId::from(SoundId::SURPRISED)));

    // Sleeping emits gentle sleep_ambient once ambient cooldown expires, never during Focus.
    sim.pos = Vec2::new(400.0, bounds.floor_y(80.0));
    sim.action_cooldowns.clear();
    assert!(trigger_ok(&mut sim, "sleep"));
    let _ = sim.take_sound_ids();
    sim.set_need_value("energy", 40.0);
    sim.ambient_sound_cooldown = 0.0;
    let mut saw_sleep_ambient = false;
    for _ in 0..120 {
        sim.tick(0.05);
        if sim.take_sound_ids().contains(&SoundId::from(SoundId::SLEEP_AMBIENT)) {
            saw_sleep_ambient = true;
            break;
        }
    }
    assert!(saw_sleep_ambient, "sleeping pet should emit gentle sleep_ambient");

    // Hungry/sulking pet emits sulking sound when ambient cooldown is ready.
    sim.enter_state(PetState::Idle, 0.02);
    sim.set_need_value("hunger", 12.0);
    sim.set_need_value("mood", 14.0);
    sim.set_need_value("energy", 80.0);
    sim.ambient_sound_cooldown = 0.0;
    let mut saw_sulking = false;
    for _ in 0..200 {
        sim.tick(0.05);
        if sim.take_sound_ids().contains(&SoundId::from(SoundId::SULKING)) {
            saw_sulking = true;
            break;
        }
    }
    assert!(saw_sulking, "hungry/sulking pet should emit sulking sound");

    // Focus/Pomodoro work mode stays silent for ambient chatter.
    sim.start_pomodoro(25, 5);
    let _ = sim.take_sound_ids();
    sim.ambient_sound_cooldown = 0.0;
    for _ in 0..120 {
        sim.tick(0.05);
    }
    assert!(
        sim.take_sound_ids().is_empty(),
        "pet should not emit ambient chatter during Pomodoro focus"
    );
}

#[test]
fn need_bubbles_reflect_all_four_needs_cycle_when_multiple_low_and_respect_states() {
    use crate::i18n::Language;
    let pl = Language::from_code("pl").unwrap();

    let bounds = ScreenBounds::new(0, 0, 1920, 1080);
    let mut sim = classic_sim(bounds, (80, 80));
    sim.pos = Vec2::new(400.0, bounds.floor_y(80.0));
    sim.enter_state(PetState::Idle, 10.0);
    sim.total_time = 1.0;

    let set_all = |sim: &mut PetSimulation, h: f32, e: f32, m: f32, hyg: f32| {
        sim.set_need_value("hunger", h);
        sim.set_need_value("energy", e);
        sim.set_need_value("mood", m);
        sim.set_need_value("hygiene", hyg);
    };

    // Healthy pet shows no need bubble.
    set_all(&mut sim, 80.0, 80.0, 80.0, 80.0);
    assert_eq!(sim.animation_frame().bubble, None);

    // Hunger -> "Jeść!" / "Food!"
    sim.set_need_value("hunger", 24.0);
    let b = sim.animation_frame().bubble.expect("hunger bubble");
    assert!(b.is_need_bubble());
    assert_eq!(b.need_message_text(pl), Some("Jeść!"));
    assert_eq!(b.need_message_text(Language::EN), Some("Food!"));

    // Outside the 3.2s visible portion of the 8s cycle, periodic bubble hides.
    sim.total_time = 5.0;
    assert_eq!(sim.animation_frame().bubble, None);
    sim.total_time = 1.0;

    // Energy -> "Spać!" / "Sleep!" before auto-sleep kicks in.
    set_all(&mut sim, 80.0, 30.0, 80.0, 80.0);
    let b = sim.animation_frame().bubble.expect("energy bubble");
    assert_eq!(b.need_message_text(pl), Some("Spać!"));
    assert_eq!(b.need_message_text(Language::EN), Some("Sleep!"));

    // While actually sleeping, Zzz takes precedence over Sleepy.
    assert!(trigger_ok(&mut sim, "sleep"));
    assert_eq!(sim.animation_frame().bubble, Some(BubbleKind::Zzz));
    sim.enter_state(PetState::Idle, 10.0);

    // Mood -> "Głaszcz!" / "Pet me!"
    set_all(&mut sim, 80.0, 80.0, 22.0, 80.0);
    let b = sim.animation_frame().bubble.expect("mood bubble");
    assert_eq!(b.need_message_text(pl), Some("Głaszcz!"));
    assert_eq!(b.need_message_text(Language::EN), Some("Pet me!"));

    // Sulking due to low mood (while well-fed) shows Lonely continuously, not Hungry.
    sim.set_need_value("mood", 14.0);
    sim.enter_state(PetState::Sulking, 5.0);
    sim.total_time = 6.0;
    let b = sim.animation_frame().bubble.expect("sulking mood bubble");
    assert_eq!(b.need_message_text(pl), Some("Głaszcz!"));
    sim.enter_state(PetState::Idle, 10.0);
    sim.total_time = 1.0;

    // Hygiene -> "Kąpiel!" / "Bath!"
    set_all(&mut sim, 80.0, 80.0, 80.0, 20.0);
    let b = sim.animation_frame().bubble.expect("hygiene bubble");
    assert_eq!(b.need_message_text(pl), Some("Kąpiel!"));
    assert_eq!(b.need_message_text(Language::EN), Some("Bath!"));

    // Multiple low needs alternate across 8-second windows starting with the most urgent.
    set_all(&mut sim, 18.0, 30.0, 80.0, 80.0);
    sim.total_time = 1.0;
    assert_eq!(
        sim.animation_frame()
            .bubble
            .as_ref()
            .and_then(|b| b.need_message_text(pl)),
        Some("Jeść!")
    );
    sim.total_time = 9.0;
    assert_eq!(
        sim.animation_frame()
            .bubble
            .as_ref()
            .and_then(|b| b.need_message_text(pl)),
        Some("Spać!")
    );

    // Falling / dragging does not show periodic need prompts.
    sim.total_time = 1.0;
    sim.enter_state(PetState::Falling, 0.0);
    assert_eq!(sim.animation_frame().bubble, None);
}

fn sample_arch_care_schema() -> crate::CareSchema {
    use crate::care_schema::*;
    use std::collections::BTreeMap;

    let map = |pairs: &[(&str, f32)]| -> BTreeMap<String, f32> {
        pairs.iter().map(|&(k, v)| (k.to_string(), v)).collect()
    };

    CareSchema {
        needs: vec![
            NeedSpec {
                id: "freshness".into(),
                name: LocalizedText::en_pl("Freshness", "Aktualność"),
                short_name: None,
                icon: Some("update".into()),
                gtk_icon: None,
                emoji: Some("📦".into()),
                color: "#1793D1".into(),
                initial: 85.0,
                min_floor: 10.0,
                decay_per_sec: 0.02,
                focus_decay_scale: 0.5,
                offline_decay_per_sec: 0.008,
                offline_min_floor: 15.0,
                warn_below: 30.0,
                sulk_below: Some(18.0),
                bubble: Some(LocalizedText::plain("pacman -Syu!")),
                status_high: None,
                status_mid: None,
                status_low: None,
            },
            NeedSpec {
                id: "mirrors".into(),
                name: LocalizedText::en_pl("Mirrors", "Mirrory"),
                short_name: None,
                icon: Some("network".into()),
                gtk_icon: None,
                emoji: None,
                color: "#5CC8A4".into(),
                initial: 80.0,
                min_floor: 10.0,
                decay_per_sec: 0.01,
                focus_decay_scale: 0.5,
                offline_decay_per_sec: 0.005,
                offline_min_floor: 15.0,
                warn_below: 30.0,
                sulk_below: None,
                bubble: Some(LocalizedText::plain("Slow mirror!")),
                status_high: None,
                status_mid: None,
                status_low: None,
            },
            NeedSpec {
                id: "stability".into(),
                name: LocalizedText::en_pl("Stability", "Stabilność"),
                short_name: None,
                icon: Some("heart".into()),
                gtk_icon: None,
                emoji: None,
                color: "#9E84E4".into(),
                initial: 84.0,
                min_floor: 12.0,
                decay_per_sec: 0.015,
                focus_decay_scale: 0.5,
                offline_decay_per_sec: 0.005,
                offline_min_floor: 18.0,
                warn_below: 30.0,
                sulk_below: Some(18.0),
                bubble: Some(LocalizedText::plain("RTFM!")),
                status_high: None,
                status_mid: None,
                status_low: None,
            },
        ],
        action_groups: vec![ActionGroupSpec {
            id: "maintenance".into(),
            title: LocalizedText::en_pl("Maintenance", "Konserwacja"),
            style: ActionGroupStyle::Tiles,
            show_in_quick_menu: true,
            quick_menu_max_items: None,
        }],
        actions: vec![
            ActionSpec {
                id: "pacman_syu".into(),
                group: "maintenance".into(),
                mode: ActionMode::Instant,
                name: LocalizedText::plain("pacman -Syu"),
                short_name: None,
                active_name: None,
                active_short_name: None,
                subtitle: None,
                active_subtitle: None,
                tooltip: None,
                icon: Some("update".into()),
                active_icon: None,
                gtk_icon: None,
                active_gtk_icon: None,
                emoji: None,
                cooldown_secs: 30.0,
                duration_secs: 2.0,
                squash_y: Some(0.90),
                animation: Some("updating".into()),
                fallback_animations: vec!["eat".into(), "idle".into()],
                exit_animation: None,
                exit_duration_secs: 1.6,
                state_label: Some(LocalizedText::plain("Updating system...")),
                sound: Some(SoundId::from("pacman_sync")),
                exit_sound: None,
                ambient_sound: None,
                ambient_interval_secs: [24.0, 42.0],
                particle: ParticleKind::Code,
                particle_color: None,
                effects: map(&[("freshness", 24.0), ("stability", 3.0)]),
                per_sec_effects: BTreeMap::new(),
                decay_multiplier: 0.4,
                auto_exit_when: None,
                auto_enter_when: None,
                minigame: None,
                reward: Some(ActionRewardSpec {
                    coins: 5,
                    cooldown_secs: 60.0,
                    cooldown_group: None,
                    if_any_below: map(&[("freshness", 85.0)]),
                }),
            },
            ActionSpec {
                id: "read_wiki".into(),
                group: "maintenance".into(),
                mode: ActionMode::ToggleState,
                name: LocalizedText::plain("Arch Wiki"),
                short_name: None,
                active_name: Some(LocalizedText::plain("Close Wiki")),
                active_short_name: None,
                subtitle: None,
                active_subtitle: None,
                tooltip: None,
                icon: Some("book".into()),
                active_icon: Some("sun".into()),
                gtk_icon: None,
                active_gtk_icon: None,
                emoji: None,
                cooldown_secs: 30.0,
                duration_secs: 0.0,
                squash_y: None,
                animation: Some("sleep".into()),
                fallback_animations: vec!["idle".into()],
                exit_animation: Some("stretch".into()),
                exit_duration_secs: 1.6,
                state_label: Some(LocalizedText::plain("Reading Arch Wiki")),
                sound: Some(SoundId::from("page_flip")),
                exit_sound: Some(SoundId::from(SoundId::VOCAL)),
                ambient_sound: Some(SoundId::from("typing_soft")),
                ambient_interval_secs: [5.0, 6.0],
                particle: ParticleKind::Zzz,
                particle_color: None,
                effects: BTreeMap::new(),
                per_sec_effects: map(&[("stability", 2.0)]),
                decay_multiplier: 0.25,
                auto_exit_when: Some(NeedThresholdSpec {
                    need: "stability".into(),
                    gte: Some(98.0),
                    lt: None,
                }),
                auto_enter_when: None,
                minigame: None,
                reward: None,
            },
            ActionSpec {
                id: "reflector".into(),
                group: "maintenance".into(),
                mode: ActionMode::Minigame,
                name: LocalizedText::plain("Reflector"),
                short_name: None,
                active_name: None,
                active_short_name: None,
                subtitle: None,
                active_subtitle: None,
                tooltip: None,
                icon: Some("network".into()),
                active_icon: None,
                gtk_icon: None,
                active_gtk_icon: None,
                emoji: None,
                cooldown_secs: 45.0,
                duration_secs: 2.0,
                squash_y: None,
                animation: Some("petted".into()),
                fallback_animations: vec!["idle".into()],
                exit_animation: None,
                exit_duration_secs: 1.6,
                state_label: None,
                sound: Some(SoundId::from(SoundId::HAPPY)),
                exit_sound: None,
                ambient_sound: None,
                ambient_interval_secs: [24.0, 42.0],
                particle: ParticleKind::Sparkle,
                particle_color: None,
                effects: BTreeMap::new(),
                per_sec_effects: BTreeMap::new(),
                decay_multiplier: 0.4,
                auto_exit_when: None,
                auto_enter_when: None,
                minigame: Some("mirror_ping".into()),
                reward: None,
            },
        ],
        hooks: CharacterHooks {
            head_rub: Some(HeadRubHook {
                effects: map(&[("stability", 4.0)]),
                animation: Some("petted".into()),
                fallback_animations: vec!["idle".into()],
                duration_secs: 1.2,
                sound: Some(SoundId::from(SoundId::HAPPY)),
                particle: ParticleKind::Hearts,
                reward_coins: 3,
                reward_cooldown_secs: 20.0,
            }),
            laser_pounce: Some(EffectHook {
                effects: map(&[("stability", 2.5)]),
            }),
            ball_bat: Some(EffectHook {
                effects: map(&[("stability", 2.0)]),
            }),
            in_box: Some(SustainedHook {
                per_sec_effects: map(&[("stability", 1.0)]),
            }),
            pomodoro_work_complete: Some(EffectHook {
                effects: map(&[("stability", 6.0), ("freshness", 4.0)]),
            }),
        },
        minigames: vec![MinigameSpec {
            id: "mirror_ping".into(),
            title: LocalizedText::plain("Reflector"),
            instruction: None,
            accent_color: "#1793D1".into(),
            min_effects: map(&[("mirrors", 6.0)]),
            max_effects: map(&[("mirrors", 36.0), ("stability", 8.0)]),
            min_coins: 2,
            max_coins: 12,
            sound_win: Some(SoundId::from(SoundId::COIN)),
            sound_fail: Some(SoundId::from(SoundId::SURPRISED)),
            config: MinigameConfig::TimingBar {
                params: TimingBarParams::default(),
            },
        }],
    }
}

#[test]
fn switching_characters_freezes_inactive_needs_and_preserves_shared_coins() {
    let bounds = ScreenBounds::new(0, 0, 1920, 1080);
    let mut sim = classic_sim(bounds, (80, 80));
    sim.pos = Vec2::new(400.0, bounds.floor_y(80.0));
    sim.enter_state(PetState::Idle, 10.0);

    // Drain catboy's hunger to 55.0
    sim.set_need_value("hunger", 55.0);
    let coins_before = sim.economy.fish_coins;

    // Switch to Arch -> catboy's needs freeze at 55.0, Arch starts fresh.
    let arch_schema = sample_arch_care_schema();
    sim.set_character_care_schema("arch", arch_schema.clone());
    assert_eq!(sim.active_character_id(), "arch");
    assert!((sim.need_value("freshness") - 85.0).abs() < 1e-4);

    // Play with Arch for 100 seconds (2000 ticks of 0.05s) and trigger pacman_syu.
    sim.set_need_value("freshness", 40.0);
    assert_eq!(
        sim.trigger_action("pacman_syu"),
        ActionTriggerResult::Triggered
    );
    assert_eq!(sim.economy.fish_coins, coins_before + 5);
    assert_eq!(sim.take_sound_ids(), vec![SoundId::from("pacman_sync")]);
    assert_eq!(sim.animation_frame().bubble, Some(BubbleKind::Code));

    for _ in 0..2000 {
        sim.tick(0.05);
    }
    let arch_freshness_before_switch = sim.need_value("freshness");

    // Switch back to catboy: catboy's hunger is STILL frozen at 55.0, and shared coins stayed!
    sim.set_character_care_schema("catboy", crate::CareSchema::classic_pet_default());
    assert!((sim.need_value("hunger") - 55.0).abs() < 1e-4);
    assert_eq!(sim.economy.fish_coins, coins_before + 5);

    // Switch back to Arch: Arch was also frozen while catboy was active!
    sim.set_character_care_schema("arch", arch_schema);
    assert!((sim.need_value("freshness") - arch_freshness_before_switch).abs() < 1e-4);
}

#[test]
fn minigame_cooldown_starts_immediately_and_session_token_is_one_shot() {
    let bounds = ScreenBounds::new(0, 0, 1920, 1080);
    let mut sim = PetSimulation::new(bounds, (80, 80));
    sim.pos = Vec2::new(400.0, bounds.floor_y(80.0));
    sim.enter_state(PetState::Idle, 10.0);
    sim.set_character_care_schema("arch", sample_arch_care_schema());
    sim.set_need_value("mirrors", 30.0);
    sim.set_need_value("stability", 50.0);
    let start_coins = sim.economy.fish_coins;

    // Launch mini-game: cooldown starts IMMEDIATELY (45s).
    let token = match sim.trigger_action("reflector") {
        ActionTriggerResult::LaunchMinigame {
            session_token,
            action_id,
            minigame_id,
        } => {
            assert_eq!(action_id, "reflector");
            assert_eq!(minigame_id, "mirror_ping");
            session_token
        }
        other => panic!("expected LaunchMinigame, got {other:?}"),
    };
    assert_eq!(sim.action_cooldowns.remaining_secs("reflector"), 45);
    assert_eq!(
        sim.trigger_action("reflector"),
        ActionTriggerResult::OnCooldown { remaining_secs: 45 }
    );

    // Wrong token is rejected without mutating needs or coins.
    assert!(sim.complete_minigame(token + 99, "reflector", 1.0).is_err());
    assert!((sim.need_value("mirrors") - 30.0).abs() < 1e-4);
    assert_eq!(sim.economy.fish_coins, start_coins);

    // Valid completion at score 0.5 interpolates effects & coins halfway.
    // mirrors: 6 + (36 - 6) * 0.5 = 21 -> 30 + 21 = 51
    // stability: 0 + 8 * 0.5 = 4 -> 50 + 4 = 54
    // coins: 2 + (12 - 2) * 0.5 = 7
    let outcome = sim.complete_minigame(token, "reflector", 0.5).unwrap();
    assert_eq!(outcome.coins_earned, 7);
    assert!((sim.need_value("mirrors") - 51.0).abs() < 0.01);
    assert!((sim.need_value("stability") - 54.0).abs() < 0.01);
    assert_eq!(sim.economy.fish_coins, start_coins + 7);
    assert_eq!(sim.take_sound_ids(), vec![SoundId::from(SoundId::COIN)]);

    // Replaying the same token is rejected!
    assert!(sim.complete_minigame(token, "reflector", 1.0).is_err());
    assert_eq!(sim.economy.fish_coins, start_coins + 7);
}

#[test]
fn declarative_hooks_and_sustained_toggle_action_work_for_custom_character() {
    let bounds = ScreenBounds::new(0, 0, 1920, 1080);
    let mut sim = PetSimulation::new(bounds, (80, 80));
    sim.pos = Vec2::new(400.0, bounds.floor_y(80.0));
    sim.enter_state(PetState::Idle, 10.0);
    sim.set_character_care_schema("arch", sample_arch_care_schema());

    // 1. Cardboard box hook (`[hooks.in_box]`) gently restores `stability`.
    sim.set_need_value("stability", 50.0);
    sim.toggle_box();
    assert_eq!(sim.state, PetState::InBox);
    for _ in 0..40 {
        sim.tick(0.05); // 2.0s -> +2.0 stability minus small decay
    }
    assert!(sim.need_value("stability") > 51.5);
    sim.toggle_box();

    // 2. Pomodoro work completion hook boosts both `stability` and `freshness`.
    sim.set_need_value("stability", 50.0);
    sim.set_need_value("freshness", 50.0);
    sim.start_pomodoro(25, 5);
    sim.pomodoro.remaining_secs = 0.02;
    sim.tick(0.05);
    assert!(sim.need_value("stability") > 55.5);
    assert!(sim.need_value("freshness") > 53.5);
    sim.reset_pomodoro();

    // 3. ToggleState (`read_wiki`) recovers stability per second and auto-exits at >= 98%.
    let _ = sim.take_sound_ids();
    sim.set_need_value("stability", 94.0);
    assert_eq!(
        sim.trigger_action("read_wiki"),
        ActionTriggerResult::Triggered
    );
    assert_eq!(sim.active_sustained_action(), Some("read_wiki"));
    assert_eq!(sim.take_sound_ids(), vec![SoundId::from("page_flip")]);
    for _ in 0..100 {
        sim.tick(0.05); // 5.0s -> reaches >= 98% and exits after 3s minimum
    }
    assert_eq!(sim.active_sustained_action(), None);
    assert!(sim.need_value("stability") >= 98.0);
}

#[test]
fn actions_are_blocked_when_target_need_is_at_100_percent() {
    let bounds = ScreenBounds::new(0, 0, 1920, 1080);
    let mut sim = classic_sim(bounds, (80, 80));
    sim.pos = Vec2::new(400.0, bounds.floor_y(80.0));
    sim.enter_state(PetState::Idle, 10.0);
    let _ = sim.take_sound_ids();

    // Hunger at 100% (including 99.6% which displays as 100%) blocks ALL feeding items
    // (including treat) without mutating hygiene, coins, cooldowns, or sounds.
    sim.set_need_value("hunger", 99.6);
    sim.set_need_value("mood", 50.0);
    sim.set_need_value("energy", 50.0);
    sim.set_need_value("hygiene", 50.0);
    let coins_before = sim.economy.fish_coins;
    for food in ["milk", "fish", "ramen", "tuna", "treat"] {
        assert_eq!(
            sim.trigger_action(food),
            ActionTriggerResult::NeedFull {
                need_ids: vec!["hunger".into()]
            },
            "food '{food}' should be blocked when hunger displays 100%"
        );
        assert_eq!(sim.action_cooldowns.remaining_secs(food), 0);
    }
    assert!((sim.need_value("hygiene") - 50.0).abs() < 1e-5);
    assert_eq!(sim.economy.fish_coins, coins_before);
    assert!(sim.take_sound_ids().is_empty());

    // Dropping below 99.5% (displays as 99%) re-enables feeding immediately.
    sim.set_need_value("hunger", 99.4);
    assert_eq!(sim.trigger_action("milk"), ActionTriggerResult::Triggered);

    // Mood at 100% blocks petting.
    sim.set_need_value("mood", 100.0);
    assert_eq!(
        sim.trigger_action("pet"),
        ActionTriggerResult::NeedFull {
            need_ids: vec!["mood".into()]
        }
    );
    assert_eq!(sim.action_cooldowns.remaining_secs("pet"), 0);

    // Hygiene at 100% blocks both brush and bath even while mood is low.
    sim.set_need_value("mood", 50.0);
    sim.set_need_value("hygiene", 100.0);
    assert_eq!(
        sim.trigger_action("brush"),
        ActionTriggerResult::NeedFull {
            need_ids: vec!["hygiene".into()]
        }
    );
    assert_eq!(
        sim.trigger_action("bath"),
        ActionTriggerResult::NeedFull {
            need_ids: vec!["hygiene".into()]
        }
    );

    // Energy at 100% blocks starting sleep, but waking up from active sleep still works.
    sim.set_need_value("energy", 100.0);
    assert_eq!(
        sim.trigger_action("sleep"),
        ActionTriggerResult::NeedFull {
            need_ids: vec!["energy".into()]
        }
    );
    sim.set_need_value("energy", 50.0);
    assert_eq!(sim.trigger_action("sleep"), ActionTriggerResult::Triggered);
    sim.set_need_value("energy", 100.0);
    assert!(!sim.is_action_need_full("sleep"));
    assert_eq!(
        sim.trigger_action("sleep"),
        ActionTriggerResult::StoppedSustained
    );

    // Custom character: instant, toggle_state, and minigame actions respect 100% target needs.
    sim.set_character_care_schema("arch", sample_arch_care_schema());
    sim.set_need_value("freshness", 100.0);
    sim.set_need_value("mirrors", 100.0);
    sim.set_need_value("stability", 100.0);
    assert_eq!(
        sim.trigger_action("pacman_syu"),
        ActionTriggerResult::NeedFull {
            need_ids: vec!["freshness".into()]
        }
    );
    assert_eq!(
        sim.trigger_action("read_wiki"),
        ActionTriggerResult::NeedFull {
            need_ids: vec!["stability".into()]
        }
    );
    assert_eq!(
        sim.trigger_action("reflector"),
        ActionTriggerResult::NeedFull {
            need_ids: vec!["mirrors".into()]
        }
    );
    assert_eq!(sim.action_cooldowns.remaining_secs("reflector"), 0);
}

#[test]
fn character_catalog_before_care_schema_still_freezes_and_restores_needs() {
    let bounds = ScreenBounds::new(0, 0, 1920, 1080);
    let mut sim = classic_sim(bounds, (80, 80));
    sim.pos = Vec2::new(400.0, bounds.floor_y(80.0));
    sim.enter_state(PetState::Idle, 10.0);

    sim.set_need_value("hunger", 42.0);
    let arch_schema = sample_arch_care_schema();

    // Even if `set_character_catalog` runs before `set_character_care_schema`,
    // outgoing catboy needs must still be frozen under "catboy" and Arch initialized fresh.
    sim.set_character_catalog("arch", Vec::new());
    let mid_save = sim.to_save_data(&PetSettings::default());
    assert!(
        (mid_save.character_needs["catboy"].get("hunger") - 42.0).abs() < 1e-4,
        "to_save_data must save current needs under their owning character"
    );

    sim.set_character_care_schema("arch", arch_schema.clone());
    assert_eq!(sim.active_character_id(), "arch");
    assert!((sim.need_value("freshness") - 85.0).abs() < 1e-4);

    // Modify Arch's freshness, then switch back atomically via `switch_character`.
    sim.set_need_value("freshness", 33.0);
    sim.switch_character("catboy", CareSchema::classic_pet_default(), Vec::new());
    assert_eq!(sim.active_character_id(), "catboy");
    assert!((sim.need_value("hunger") - 42.0).abs() < 1e-4);

    // Switching back to Arch restores Arch's frozen freshness.
    sim.switch_character("arch", arch_schema, Vec::new());
    assert!((sim.need_value("freshness") - 33.0).abs() < 1e-4);
}

#[test]
fn total_time_spent_accumulates_and_persists_across_saves() {
    let bounds = ScreenBounds::new(0, 0, 1920, 1080);
    let mut sim = classic_sim(bounds, (80, 80));
    assert_eq!(sim.total_time_spent_secs(), 0);

    // 50 ticks of 0.05s = 2.50s -> 2 whole seconds accumulated.
    for _ in 0..50 {
        sim.tick(0.05);
    }
    assert_eq!(sim.total_time_spent_secs(), 2);

    // Another 10 ticks of 0.05s = +0.50s -> reaches 3 whole seconds.
    for _ in 0..10 {
        sim.tick(0.05);
    }
    assert_eq!(sim.total_time_spent_secs(), 3);

    let save = sim.to_save_data(&PetSettings::default());
    assert_eq!(save.total_time_spent_secs, 3);

    // Restoring into a new simulation continues counting from the saved total.
    let mut restored = classic_sim(bounds, (80, 80));
    restored.restore_from_save(&save);
    assert_eq!(restored.total_time_spent_secs(), 3);

    for _ in 0..40 {
        restored.tick(0.05);
    }
    assert_eq!(restored.total_time_spent_secs(), 5);
}

#[test]
fn laser_chase_stops_clear_of_cursor_across_directions_scales_and_edges() {
    let bounds = ScreenBounds::new(0, 0, 1920, 1080);
    let cases = [
        ((80, 80), (400.0, 500.0), (1200.0, 500.0)),   // horizontal right
        ((80, 80), (1200.0, 500.0), (400.0, 500.0)),   // horizontal left
        ((80, 80), (800.0, 900.0), (800.0, 200.0)),    // vertical up
        ((80, 80), (800.0, 200.0), (800.0, 900.0)),    // vertical down
        ((80, 80), (400.0, 800.0), (1100.0, 250.0)),   // diagonal
        ((160, 160), (300.0, 700.0), (1100.0, 400.0)), // 2x scale
        ((320, 320), (200.0, 700.0), (1400.0, 300.0)), // 4x scale
        ((80, 80), (900.0, 500.0), (1910.0, 10.0)),    // top-right screen corner
        ((80, 80), (900.0, 500.0), (1910.0, 1070.0)),  // bottom-right taskbar corner
    ];

    for (size, start, cursor) in cases {
        let mut sim = classic_sim(bounds, size);
        sim.pos = Vec2::new(start.0, start.1);
        sim.enter_state(PetState::Idle, 3.0);
        sim.toggle_laser();
        sim.set_cursor_global(cursor.0, cursor.1);
        let _ = sim.take_sound_ids();

        for _ in 0..360 {
            sim.tick(1.0 / 60.0);
        }

        let (wx, wy) = sim.window_position();
        let w = size.0 as f32;
        let h = size.1 as f32;
        let gap_x = (cursor.0 - (wx as f32 + w * 0.5)).abs() - w * 0.5;
        let gap_y = (cursor.1 - (wy as f32 + h * 0.5)).abs() - h * 0.5;
        assert!(
            gap_x >= 8.0 || gap_y >= 8.0,
            "pet window ({wx},{wy},{w}x{h}) overlapped cursor {cursor:?} (gap_x={gap_x:.1}, gap_y={gap_y:.1})"
        );
        // Should still be close enough to trigger excited laser pounce sounds!
        let sounds = sim.take_sound_ids();
        assert!(
            !sounds.is_empty(),
            "pet should still pounce near cursor {cursor:?} for size {size:?}"
        );
    }
}

#[test]
fn laser_monitor_crossing_does_not_jump_onto_cursor_near_seam() {
    let mon1 = ScreenBounds::new(0, 0, 1920, 1080);
    let mut sim = classic_sim(mon1, (80, 80));
    sim.pos = Vec2::new(1700.0, 500.0);
    sim.enter_state(PetState::Idle, 3.0);
    sim.toggle_laser();

    // Cursor only 20px onto the second monitor: crossing to x=1920 would land right on it.
    sim.set_cursor_global(1940.0, 540.0);
    for _ in 0..120 {
        sim.tick(1.0 / 60.0);
        assert!(
            sim.laser_monitor_crossing_probe().is_none(),
            "must not teleport onto cursor just past monitor seam"
        );
    }
    let (wx, _) = sim.window_position();
    assert!(
        (wx + 80) as f32 <= 1940.0 - 8.0,
        "pet window must remain clear of cursor near monitor seam"
    );
}


#[test]
fn listening_music_transitions_cleanly_on_floor_and_respects_priorities() {
    let bounds = ScreenBounds::new(0, 0, 1920, 1080);
    let mut sim = classic_sim(bounds, (80, 80));
    sim.pos = Vec2::new(600.0, bounds.floor_y(80.0));
    sim.enter_state(PetState::Idle, 5.0);

    // Turning music on moves Idle -> ListeningMusic with MusicNotes bubble and "music" animation.
    sim.set_music_playing(true);
    sim.tick(0.05);
    assert_eq!(sim.state, PetState::ListeningMusic);
    assert!(!sim.is_perched_on_window());
    let frame = sim.animation_frame();
    assert_eq!(frame.state.animation_name(), "music");
    assert_eq!(frame.bubble, Some(BubbleKind::MusicNotes));
    assert!(frame.grounded);

    // Higher-priority activities (e.g. Pomodoro or toys) interrupt music cleanly.
    sim.start_pomodoro(25, 5);
    sim.tick(0.05);
    assert_eq!(sim.state, PetState::FocusWorking);
    sim.reset_pomodoro();
    sim.tick(0.05);
    assert_eq!(sim.state, PetState::ListeningMusic);

    // Laser pointer also takes precedence over music, then returns to music when turned off.
    sim.toggle_laser();
    sim.tick(0.05);
    assert_eq!(sim.state, PetState::ChasingLaser);
    sim.toggle_laser();
    sim.tick(0.05);
    assert_eq!(sim.state, PetState::ListeningMusic);

    // Stopping music returns smoothly to Idle.
    sim.set_music_playing(false);
    sim.tick(0.05);
    assert_eq!(sim.state, PetState::Idle);
}

#[test]
fn listening_music_works_while_perched_on_window_and_tracks_window_moves() {
    let bounds = ScreenBounds::new(0, 0, 1920, 1080);
    let win = ScreenBounds::new(400, 300, 800, 500);
    let mut sim = classic_sim(bounds, (80, 80));
    sim.set_active_window(Some(win));
    sim.pos = Vec2::new(620.0, 230.0);
    sim.latch_onto_window(win, true, 0.0);
    assert_eq!(sim.state, PetState::PerchingOnWindow);
    let initial_y = sim.pos.y;

    // Starting music keeps the pet perched on the window while entering ListeningMusic.
    sim.set_music_playing(true);
    sim.tick(1.0 / 60.0);
    assert_eq!(sim.state, PetState::ListeningMusic);
    assert!(sim.is_perched_on_window());
    assert!(sim.window_perch_offset().is_some());
    assert!(!sim.animation_frame().grounded);
    assert_eq!(sim.animation_frame().bubble, Some(BubbleKind::MusicNotes));

    // Dragging the window carries the music-listening pet along with it.
    let moved_win = ScreenBounds::new(win.x + 180, win.y + 70, win.width, win.height);
    sim.set_active_window(Some(moved_win));
    sim.tick(1.0 / 60.0);
    assert_eq!(sim.state, PetState::ListeningMusic);
    assert!(sim.is_perched_on_window());
    assert!((sim.pos.x - (620.0 + 180.0)).abs() < 0.01);
    assert!((sim.pos.y - (initial_y + 70.0)).abs() < 0.01);

    // Stopping music returns smoothly to PerchingOnWindow (still perched!).
    sim.set_music_playing(false);
    sim.tick(1.0 / 60.0);
    assert_eq!(sim.state, PetState::PerchingOnWindow);
    assert!(sim.is_perched_on_window());

    // Starting music again then closing the window makes the pet fall and resume music on the floor.
    sim.set_music_playing(true);
    sim.tick(1.0 / 60.0);
    assert_eq!(sim.state, PetState::ListeningMusic);
    assert!(sim.is_perched_on_window());

    sim.set_active_window(None);
    sim.tick(1.0 / 60.0);
    assert_eq!(sim.state, PetState::Falling);
    assert!(!sim.is_perched_on_window());

    // Let gravity bring the pet to the floor and finish landing.
    for _ in 0..240 {
        sim.tick(0.02);
    }
    assert_eq!(sim.state, PetState::ListeningMusic);
    assert!(!sim.is_perched_on_window());
}

#[test]
fn music_settings_default_enabled_and_apply_settings_clears_active_music() {
    let parsed: PetSettings = serde_json::from_str("{}").unwrap();
    assert!(parsed.react_to_music);
    assert!(parsed.music_detect_players);
    assert!(parsed.music_detect_browsers);

    let bounds = ScreenBounds::new(0, 0, 1920, 1080);
    let mut sim = classic_sim(bounds, (80, 80));
    sim.pos = Vec2::new(600.0, bounds.floor_y(80.0));
    sim.enter_state(PetState::Idle, 5.0);
    sim.set_music_playing(true);
    sim.tick(0.05);
    assert_eq!(sim.state, PetState::ListeningMusic);

    let mut disabled = PetSettings::default();
    disabled.react_to_music = false;
    sim.apply_settings(&disabled);
    sim.tick(0.05);
    assert!(!sim.is_music_playing());
    assert_eq!(sim.state, PetState::Idle);
}
