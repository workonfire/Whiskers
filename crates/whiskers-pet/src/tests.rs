use std::sync::mpsc;
use std::time::{Duration, Instant};

use whiskers_core::{PetSimulation, ScreenBounds};
use whiskers_ipc::IpcResponse;

use crate::ipc_server::{DaemonCommand, request_daemon};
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

#[test]
fn request_daemon_fails_immediately_when_daemon_channel_is_closed() {
    // 1. Receiver already dropped before send -> returns immediately without waiting for timeout.
    let (tx, rx) = mpsc::channel::<DaemonCommand>();
    drop(rx);
    let started = Instant::now();
    let resp = request_daemon(
        &tx,
        Duration::from_secs(2),
        |reply| DaemonCommand::BuyItem {
            category: None,
            item_id: "hat".into(),
            reply,
        },
        |res| match res {
            Ok(()) => IpcResponse::Ok,
            Err(message) => IpcResponse::Error { message },
        },
    );
    assert!(started.elapsed() < Duration::from_millis(200));
    assert!(matches!(
        resp,
        IpcResponse::Error { ref message } if message == "daemon shutting down"
    ));

    // 2. Receiver drops the command/reply sender mid-flight -> returns immediately.
    let (tx, rx) = mpsc::channel::<DaemonCommand>();
    let worker = std::thread::spawn(move || {
        let _cmd = rx.recv();
    });
    let started = Instant::now();
    let resp = request_daemon(
        &tx,
        Duration::from_secs(2),
        |reply| DaemonCommand::BuyItem {
            category: None,
            item_id: "hat".into(),
            reply,
        },
        |res| match res {
            Ok(()) => IpcResponse::Ok,
            Err(message) => IpcResponse::Error { message },
        },
    );
    worker.join().unwrap();
    assert!(started.elapsed() < Duration::from_millis(200));
    assert!(matches!(
        resp,
        IpcResponse::Error { ref message } if message == "daemon shutting down"
    ));
}
