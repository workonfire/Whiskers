mod commands;
mod events;

use std::process::Child;
use std::sync::{
    Arc,
    atomic::{AtomicBool, Ordering},
    mpsc::{self, Receiver, Sender},
};
use std::time::{Duration, Instant};

use whiskers_assets::load_character_and_skin;
use whiskers_core::{PetSettings, PetSimulation, load_state, save_state};
#[cfg(target_os = "linux")]
use whiskers_core::{TextKey, tr};
use whiskers_platform::{
    BackendKind, MediaMonitor, MediaMonitorConfig, PetWindow, WindowConfig, WindowPerchAnchor,
    create_pet_window,
};

use crate::audio::AudioEngine;
use crate::cli::CliArgs;
use crate::ipc_server::{DaemonCommand, spawn_ipc_thread};
use crate::pacing::{
    DRAG_PERCH_PROBE_INTERVAL, GAZE_CURSOR_POLL_INTERVAL, MAX_FRAME_DT, MAX_SIM_SUBSTEP,
    advance_simulation, target_frame_interval,
};
use crate::quick_menu::{QuickMenuBubble, QuickMenuModel};
use crate::renderer::PetRenderer;
use crate::tray::{TrayController, TraySharedView};

use self::commands::apply_character_geometry;

const TRAY_SYNC_INTERVAL: Duration = Duration::from_millis(250);

pub(crate) struct DaemonApp {
    settings: PetSettings,
    base_w: u32,
    base_h: u32,
    backend_kind: BackendKind,
    max_frames: Option<u64>,
    window: Box<dyn PetWindow>,
    sim: PetSimulation,
    renderer: PetRenderer,
    quick_menu: QuickMenuBubble,
    audio: AudioEngine,
    media_monitor: MediaMonitor,
    tray_controller: Option<TrayController>,
    cmd_tx: Sender<DaemonCommand>,
    cmd_rx: Receiver<DaemonCommand>,
    running: Arc<AtomicBool>,

    manual_hidden: bool,
    fullscreen_hidden: bool,
    dirty_save: bool,
    tray_dirty: bool,
    hidden_frame_presented: bool,
    force_present: bool,
    frame_count: u64,
    character_load_gen: u64,

    last_tick: Instant,
    last_save: Instant,
    last_tray_sync: Instant,
    last_fs_check: Instant,
    last_child_reap: Instant,
    last_win_check: Instant,
    last_cursor_poll: Instant,
    last_perch_probe: Instant,
    last_render_at: Option<Instant>,
    pending_cmd: Option<DaemonCommand>,
    ui_children: Vec<Child>,
    last_perch_anchor_key: Option<(i32, i32, u32, u32)>,
}

impl DaemonApp {
    pub(crate) fn init(cli: CliArgs) -> Self {
        let loaded_save = load_state();
        let mut settings = loaded_save
            .as_ref()
            .map(|s| s.settings.clone())
            .unwrap_or_default();

        if let Some(character_id) = cli.character {
            let switched = character_id != settings.character_id;
            settings.character_id = character_id;
            if cli.skin.is_none() && switched {
                if let Some(remembered) = settings.remembered_skin(&settings.character_id) {
                    settings.skin_id = remembered.to_string();
                }
            }
        }
        if let Some(skin_id) = cli.skin {
            settings.skin_id = skin_id;
        }
        if let Some(scale) = cli.scale {
            settings.scale = scale;
        }
        if let Some(lang) = cli.language {
            settings.language = lang;
        }
        if let Some(mon_override) = cli.monitor {
            settings.monitor = mon_override;
        }
        settings = settings.sanitized();

        let resolved = match load_character_and_skin(&settings.character_id, &settings.skin_id) {
            Ok(ch) => ch,
            Err(err) => {
                tracing::error!(
                    character = %settings.character_id,
                    skin = %settings.skin_id,
                    "Failed to load character pack: {err}"
                );
                std::process::exit(1);
            }
        };
        settings.set_active_character_skin(resolved.character_id(), resolved.skin_id());
        let (base_w, base_h) = resolved.base_size();
        let render_scale = settings.effective_render_scale();
        let win_w = ((base_w as f32) * render_scale).round().max(1.0) as u32;
        let win_h = ((base_h as f32) * render_scale).round().max(1.0) as u32;

        let resolved_lang = settings.resolved_language();
        tracing::info!(
            character = %resolved.manifest.character.name,
            skin = %resolved.skin.manifest.skin.name,
            width = win_w,
            height = win_h,
            lang_pref = settings.language.code(),
            lang = resolved_lang.code(),
            "Starting whiskers-pet daemon"
        );

        let mut window = match create_pet_window(WindowConfig {
            width: win_w,
            height: win_h,
            preferred_backend: cli.backend,
            preferred_monitor: settings.monitor.clone(),
            icon_rgba_premultiplied: whiskers_assets::embedded_app_icon_rgba_premultiplied(64),
        }) {
            Ok(win) => win,
            Err(err) => {
                tracing::error!("Failed to initialize platform window: {err}");
                std::process::exit(1);
            }
        };

        let backend_kind = window.backend_kind();
        let gnome_helper_active = window.gnome_helper_active();
        tracing::info!(
            backend = backend_kind.as_str(),
            gnome_helper_active,
            active_monitor = ?window.active_monitor_id(),
            monitor_count = window.monitors().len(),
            bounds = ?window.screen_bounds(),
            "Platform window initialized"
        );

        if backend_kind == BackendKind::GnomeWayland && !gnome_helper_active {
            tracing::warn!(
                "Detected GNOME Wayland without active whiskers-helper@wzium.eu extension. Run ./gnome-extension/install.sh and enable the extension for native positioning and always-on-top."
            );
        }

        let mut sim = PetSimulation::new(window.screen_bounds(), (win_w, win_h));
        let care_schema = resolved.manifest.resolved_care_schema();
        for warning in care_schema.validate() {
            tracing::warn!(
                character = %resolved.character_id(),
                "CareSchema validation warning: {warning}"
            );
        }
        let same_as_saved = loaded_save
            .as_ref()
            .map(|s| s.settings.character_id.as_str() == resolved.character_id())
            .unwrap_or(false);
        if same_as_saved {
            sim.set_character_care_schema(resolved.character_id(), care_schema);
            if let Some(save) = &loaded_save {
                sim.restore_from_save(save);
            }
        } else {
            if let Some(save) = &loaded_save {
                sim.restore_from_save(save);
            }
            sim.set_character_care_schema(resolved.character_id(), care_schema);
        }
        sim.apply_settings(&settings);
        sim.set_character_catalog(resolved.character_id(), resolved.shop_catalog());
        apply_character_geometry(&mut sim, &resolved);

        let voice_profile = resolved.manifest.character.voice_profile;
        let sounds_manifest = resolved.manifest.sounds.clone();
        let asset_roots = resolved.asset_roots();
        let char_icons = resolved.icons.clone();
        let mut renderer = PetRenderer::new(render_scale, resolved);
        renderer.set_language(resolved_lang);
        renderer.set_surface_scale(window.window_scale_factor());
        let mut quick_menu = QuickMenuBubble::new();
        quick_menu.set_icons(char_icons);
        let audio = AudioEngine::new(
            settings.volume,
            settings.muted,
            backend_kind == BackendKind::Headless,
            voice_profile,
            sounds_manifest,
            asset_roots,
        );
        let media_monitor = if backend_kind == BackendKind::Headless {
            MediaMonitor::disabled()
        } else {
            MediaMonitor::start(media_config_from_settings(&settings))
        };

        let (init_x, init_y) = sim.window_position();
        window.set_position(init_x, init_y);

        let (cmd_tx, cmd_rx) = mpsc::channel::<DaemonCommand>();
        let running = Arc::new(AtomicBool::new(true));
        spawn_ipc_thread(cmd_tx.clone(), Arc::clone(&running));

        #[cfg(target_os = "linux")]
        if backend_kind == BackendKind::GnomeWayland && !gnome_helper_active {
            let lang = resolved_lang;
            let notify_tx = cmd_tx.clone();
            whiskers_platform::gnome_dbus::notify_desktop_with_action(
                tr(lang, TextKey::GnomeNotificationTitle).to_string(),
                tr(lang, TextKey::GnomeNotificationBody).to_string(),
                tr(lang, TextKey::GnomeNotificationOpenSettings).to_string(),
                move || {
                    let _ = notify_tx.send(DaemonCommand::OpenSettings);
                },
            );
        }

        let tray_controller = if backend_kind != BackendKind::Headless {
            TrayController::spawn(
                cmd_tx.clone(),
                TraySharedView::from_daemon(&sim, &settings, false, window.monitors()),
            )
        } else {
            None
        };

        let now = Instant::now();
        Self {
            settings,
            base_w,
            base_h,
            backend_kind,
            max_frames: cli.max_frames,
            window,
            sim,
            renderer,
            quick_menu,
            audio,
            media_monitor,
            tray_controller,
            cmd_tx,
            cmd_rx,
            running,
            manual_hidden: false,
            fullscreen_hidden: false,
            dirty_save: false,
            tray_dirty: false,
            hidden_frame_presented: false,
            force_present: false,
            frame_count: 0,
            character_load_gen: 0,
            last_tick: now,
            last_save: now,
            last_tray_sync: now,
            last_fs_check: now,
            last_child_reap: now,
            last_win_check: now,
            last_cursor_poll: now - GAZE_CURSOR_POLL_INTERVAL,
            last_perch_probe: now - DRAG_PERCH_PROBE_INTERVAL,
            last_render_at: None,
            pending_cmd: None,
            ui_children: Vec::new(),
            last_perch_anchor_key: None,
        }
    }

    pub(crate) fn run(mut self) {
        while self.running.load(Ordering::Relaxed) {
            let frame_start = Instant::now();
            let raw_dt = self.last_tick.elapsed().as_secs_f32().clamp(0.001, MAX_FRAME_DT);
            let pointer_dt = raw_dt.min(MAX_SIM_SUBSTEP);
            self.last_tick = frame_start;

            self.poll_background_checks();
            let mut effectively_hidden = self.manual_hidden || self.fullscreen_hidden;

            let pending_drag_move = self.poll_platform_events(pointer_dt, effectively_hidden);
            self.update_cursor_and_perch_probe(pointer_dt, effectively_hidden, pending_drag_move);
            self.process_commands();

            // Recompute visibility immediately so hide/show commands take effect without delay.
            effectively_hidden = self.manual_hidden || self.fullscreen_hidden;
            if effectively_hidden && self.quick_menu.is_open() {
                self.window.close_popup();
                self.quick_menu.mark_closed();
            }

            self.advance_and_sync_world(raw_dt, effectively_hidden);

            let mut frame_budget = target_frame_interval(&self.sim, effectively_hidden);
            if self.quick_menu.is_open() {
                frame_budget = frame_budget.min(Duration::from_millis(16));
            }

            self.render_and_present(frame_start, effectively_hidden, frame_budget);
            self.sync_tray_and_save();

            self.frame_count += 1;
            if let Some(limit) = self.max_frames {
                if self.frame_count >= limit {
                    break;
                }
            }

            let elapsed = frame_start.elapsed();
            if let Some(remaining) = frame_budget.checked_sub(elapsed) {
                if let Ok(cmd) = self.cmd_rx.recv_timeout(remaining) {
                    self.pending_cmd = Some(cmd);
                }
            }
        }

        self.shutdown();
    }

    fn advance_and_sync_world(&mut self, raw_dt: f32, effectively_hidden: bool) {
        self.sim.set_anchored_for_menu(self.quick_menu.is_open());
        advance_simulation(&mut self.sim, raw_dt);

        if !effectively_hidden
            && !self.quick_menu.is_open()
            && let Some((probe_x, probe_y)) = self.sim.laser_monitor_crossing_probe()
        {
            let crossed = self.window.focus_monitor_at(probe_x, probe_y)
                || self
                    .sim
                    .last_cursor()
                    .map(|c| self.window.focus_monitor_at(c.x, c.y))
                    .unwrap_or(false);
            if crossed {
                self.sim
                    .cross_into_bounds_for_laser(self.window.screen_bounds());
                self.last_render_at = None;
                self.force_present = true;
            }
        }

        let laser_overlay_pos =
            if !effectively_hidden && self.sim.toys.laser_active && !self.quick_menu.is_open() {
                self.sim
                    .last_cursor()
                    .map(|c| (c.x.round() as i32, c.y.round() as i32))
            } else {
                None
            };
        self.window.set_laser_overlay(laser_overlay_pos);

        for sfx in self.sim.take_sound_ids() {
            if !effectively_hidden || sfx.as_str() == whiskers_core::SoundId::POMODORO_BELL {
                self.audio.play_sound_id(&sfx);
            }
        }
        self.audio.release_if_idle();

        let desired_anchor_key = if !effectively_hidden {
            self.sim
                .window_perch_offset()
                .map(|(offset_x, offset_y)| (offset_x, offset_y, self.sim.size.0, self.sim.size.1))
        } else {
            None
        };
        if desired_anchor_key != self.last_perch_anchor_key {
            let anchor =
                desired_anchor_key.and_then(|(offset_x, offset_y, pet_width, pet_height)| {
                    self.sim.active_window.map(|target_rect| WindowPerchAnchor {
                        offset_x,
                        offset_y,
                        pet_width,
                        pet_height,
                        target_rect,
                    })
                });
            self.window.set_window_perch_anchor(anchor);
            self.last_perch_anchor_key = if anchor.is_some() {
                desired_anchor_key
            } else {
                None
            };
        }

        let (wx, wy) = self.sim.window_position();
        if !effectively_hidden {
            self.window.set_position(wx, wy);
        }
    }

    fn render_and_present(
        &mut self,
        frame_start: Instant,
        effectively_hidden: bool,
        frame_budget: Duration,
    ) {
        self.renderer.set_surface_scale(self.window.window_scale_factor());

        if effectively_hidden {
            if !self.hidden_frame_presented {
                self.renderer.clear_transparent();
                self.window.present(
                    self.renderer.width(),
                    self.renderer.height(),
                    self.renderer.buffer_width(),
                    self.renderer.buffer_height(),
                    self.renderer.data(),
                    &[],
                );
                self.hidden_frame_presented = true;
                self.last_render_at = None;
            }
            return;
        }

        let just_unhid = self.hidden_frame_presented;
        self.hidden_frame_presented = false;

        if just_unhid || self.window.ready_to_present() {
            let render_due = self
                .last_render_at
                .map(|t| t.elapsed() >= frame_budget.saturating_sub(Duration::from_millis(2)))
                .unwrap_or(true);
            let mut anim_frame = self.sim.animation_frame();
            if self.window.has_laser_overlay() {
                anim_frame.laser_dot_local = None;
            }
            if just_unhid
                || self.force_present
                || self.renderer.needs_render(&anim_frame, render_due)
            {
                self.renderer.render(&anim_frame);
                self.renderer.update_input_rects(&anim_frame);
                self.window.present(
                    self.renderer.width(),
                    self.renderer.height(),
                    self.renderer.buffer_width(),
                    self.renderer.buffer_height(),
                    self.renderer.data(),
                    self.renderer.input_rects(),
                );
                self.last_render_at = Some(frame_start);
                self.force_present = false;
            }
        }

        if self.quick_menu.is_open() && self.window.popup_ready_to_present() {
            let model = QuickMenuModel::from_sim(
                &self.sim,
                self.settings.resolved_language(),
                self.manual_hidden,
            );
            let scale = self.window.popup_scale_factor();
            if self.quick_menu.needs_render(&model, scale) {
                self.quick_menu.render(&model, scale);
                let (lw, lh) = self.quick_menu.logical_size();
                let (bw, bh) = self.quick_menu.buffer_size();
                self.window
                    .present_popup(lw, lh, bw, bh, self.quick_menu.data());
            }
        }
    }

    fn sync_tray_and_save(&mut self) {
        if let Some(tray) = &self.tray_controller
            && (self.tray_dirty || self.last_tray_sync.elapsed() >= TRAY_SYNC_INTERVAL)
        {
            tray.sync(TraySharedView::from_daemon(
                &self.sim,
                &self.settings,
                self.manual_hidden,
                self.window.monitors(),
            ));
            self.tray_dirty = false;
            self.last_tray_sync = Instant::now();
        }

        if self.backend_kind != BackendKind::Headless
            && ((self.dirty_save && self.last_save.elapsed() >= Duration::from_millis(500))
                || self.last_save.elapsed() >= Duration::from_secs(30))
        {
            let data = self.sim.to_save_data(&self.settings);
            if let Err(err) = save_state(&data) {
                tracing::warn!("Failed to save pet state: {err}");
            }
            self.dirty_save = false;
            self.last_save = Instant::now();
        }
    }

    fn shutdown(&mut self) {
        self.window.set_laser_overlay(None);

        if self.backend_kind != BackendKind::Headless {
            let data = self.sim.to_save_data(&self.settings);
            let _ = save_state(&data);
        }

        #[cfg(unix)]
        {
            let _ = std::fs::remove_file(whiskers_ipc::default_socket_path());
        }

        tracing::info!(frames = self.frame_count, "whiskers-pet stopped cleanly");
    }
}

pub(super) fn media_config_from_settings(settings: &PetSettings) -> MediaMonitorConfig {
    MediaMonitorConfig {
        enabled: settings.react_to_music,
        detect_players: settings.music_detect_players,
        detect_browsers: settings.music_detect_browsers,
    }
}
