use std::sync::atomic::Ordering;

use whiskers_assets::{ResolvedCharacter, discover_character_summaries, load_character_and_skin};
use whiskers_core::{ActionTriggerResult, PetSimulation};
use whiskers_ipc::{IpcResponse, PetSnapshot};

use crate::cli::{UiLaunchMode, launch_ui};
use crate::ipc_server::DaemonCommand;

use super::DaemonApp;

impl DaemonApp {
    pub(super) fn process_commands(&mut self) {
        while let Some(cmd) = self.pending_cmd.take().or_else(|| self.cmd_rx.try_recv().ok()) {
            self.handle_command(cmd);
        }
    }

    fn handle_command(&mut self, cmd: DaemonCommand) {
        match cmd {
            DaemonCommand::TriggerAction {
                action_id,
                launch_minigame_ui,
                reply,
            } => {
                let resp = match self.sim.trigger_action(&action_id) {
                    ActionTriggerResult::Triggered => {
                        if !self.sim.is_sleeping() {
                            self.manual_hidden = false;
                        }
                        self.dirty_save = true;
                        IpcResponse::Ok
                    }
                    ActionTriggerResult::StoppedSustained => {
                        self.dirty_save = true;
                        IpcResponse::Ok
                    }
                    ActionTriggerResult::OnCooldown { remaining_secs } => IpcResponse::Error {
                        message: format!("action on cooldown ({remaining_secs}s remaining)"),
                    },
                    ActionTriggerResult::UnknownAction => IpcResponse::Error {
                        message: format!("unknown action '{action_id}'"),
                    },
                    ActionTriggerResult::LaunchMinigame {
                        session_token,
                        action_id,
                        minigame_id,
                    } => {
                        self.manual_hidden = false;
                        self.dirty_save = true;
                        if launch_minigame_ui {
                            launch_ui(
                                UiLaunchMode::Minigame {
                                    session_token,
                                    action_id: action_id.clone(),
                                },
                                &mut self.ui_children,
                            );
                            IpcResponse::Ok
                        } else if let Some(minigame) =
                            self.sim.care_schema().find_minigame(&minigame_id).cloned()
                        {
                            IpcResponse::MinigameStarted {
                                session_token,
                                character_id: self.sim.active_character_id().to_string(),
                                action_id,
                                minigame,
                            }
                        } else {
                            IpcResponse::Error {
                                message: format!("unknown minigame '{minigame_id}'"),
                            }
                        }
                    }
                };
                if let Some(tx) = reply {
                    let _ = tx.send(resp);
                }
            }
            DaemonCommand::StopSustainedAction => {
                if self.sim.stop_sustained_action() {
                    self.dirty_save = true;
                }
            }
            DaemonCommand::CompleteMinigame {
                session_token,
                action_id,
                score,
                reply,
            } => {
                let resp = match self.sim.complete_minigame(session_token, &action_id, score) {
                    Ok(outcome) => {
                        self.manual_hidden = false;
                        self.dirty_save = true;
                        IpcResponse::MinigameCompleted {
                            action_id: outcome.action_id,
                            minigame_id: outcome.minigame_id,
                            score: outcome.score,
                            coins_earned: outcome.coins_earned,
                            applied_effects: outcome.applied_effects,
                        }
                    }
                    Err(err) => IpcResponse::Error {
                        message: err.to_string(),
                    },
                };
                let _ = reply.send(resp);
            }
            DaemonCommand::Feed(food) => {
                if self.sim.feed(food) {
                    self.manual_hidden = false;
                    self.dirty_save = true;
                }
            }
            DaemonCommand::Pet => {
                if self.sim.pet_now() {
                    self.manual_hidden = false;
                    self.dirty_save = true;
                }
            }
            DaemonCommand::Sleep => {
                if self.sim.put_to_sleep() {
                    self.dirty_save = true;
                }
            }
            DaemonCommand::Wake => {
                self.sim.wake_up();
                self.dirty_save = true;
            }
            DaemonCommand::Groom { bath } => {
                if self.sim.groom(bath) {
                    self.manual_hidden = false;
                    self.dirty_save = true;
                }
            }
            DaemonCommand::ToggleLaser => {
                self.manual_hidden = false;
                self.sim.toggle_laser();
                self.dirty_save = true;
            }
            DaemonCommand::SpawnBall => {
                self.manual_hidden = false;
                self.sim.toggle_ball();
                self.dirty_save = true;
            }
            DaemonCommand::ToggleBox => {
                self.manual_hidden = false;
                self.sim.toggle_box();
                self.dirty_save = true;
            }
            DaemonCommand::StartPomodoro {
                work_minutes,
                break_minutes,
            } => {
                self.manual_hidden = false;
                self.sim.start_pomodoro(work_minutes, break_minutes);
                self.dirty_save = true;
            }
            DaemonCommand::PausePomodoro => self.sim.pause_pomodoro(),
            DaemonCommand::ResumePomodoro => self.sim.resume_pomodoro(),
            DaemonCommand::ResetPomodoro => self.sim.reset_pomodoro(),
            DaemonCommand::SelectCharacter {
                character_id,
                skin_id,
            } => {
                let summaries = discover_character_summaries();
                let matched = summaries
                    .iter()
                    .find(|c| c.id == character_id)
                    .or_else(|| summaries.first());
                let resolved_char = matched
                    .map(|c| c.id.clone())
                    .unwrap_or_else(|| character_id.clone());
                let prev_char = self.settings.character_id.clone();
                let prev_skin = self.settings.skin_id.clone();
                self.settings.remember_skin(&prev_char, &prev_skin);

                let resolved_skin = skin_id
                    .filter(|s| !s.is_empty())
                    .or_else(|| {
                        self.settings
                            .remembered_skin(&resolved_char)
                            .filter(|saved| {
                                matched
                                    .map(|c| c.skins.iter().any(|s| s.id == *saved))
                                    .unwrap_or(true)
                            })
                            .map(str::to_string)
                    })
                    .or_else(|| matched.map(|c| c.default_skin.clone()))
                    .unwrap_or_else(|| self.settings.skin_id.clone());

                self.settings
                    .set_active_character_skin(resolved_char.clone(), resolved_skin.clone());
                if let Some(summary) = matched {
                    self.sim
                        .set_character_catalog(&resolved_char, summary.shop_catalog.clone());
                }

                self.spawn_character_load(resolved_char, resolved_skin);
                self.dirty_save = true;
            }
            DaemonCommand::SelectSkin(skin_id) => {
                let cur_char = self.settings.character_id.clone();
                self.settings
                    .set_active_character_skin(cur_char.clone(), skin_id.clone());
                self.spawn_character_load(cur_char, skin_id);
                self.dirty_save = true;
            }
            DaemonCommand::SetCharacterName { character_id, name } => {
                let target = if character_id.trim().is_empty() {
                    self.settings.character_id.clone()
                } else {
                    character_id
                };
                self.settings.set_custom_name(&target, name.as_deref());
                self.dirty_save = true;
            }
            DaemonCommand::CharacterLoaded {
                generation,
                character,
            } => {
                if generation == self.character_load_gen {
                    self.apply_active_character(*character);
                    self.last_render_at = None;
                    self.force_present = true;
                }
            }
            DaemonCommand::BuyItem {
                category,
                item_id,
                reply,
            } => {
                let res = self.sim.buy_item(category, &item_id).map_err(|e| e.to_string());
                if res.is_ok() {
                    self.dirty_save = true;
                }
                let _ = reply.send(res);
            }
            DaemonCommand::EquipItem {
                category,
                item_id,
                reply,
            } => {
                let res = self
                    .sim
                    .equip_item(category, &item_id)
                    .map_err(|e| e.to_string());
                if res.is_ok() {
                    self.dirty_save = true;
                }
                let _ = reply.send(res);
            }
            DaemonCommand::SetHidden(val) => {
                self.manual_hidden = val;
            }
            DaemonCommand::ToggleHidden => {
                self.manual_hidden = !self.manual_hidden;
            }
            DaemonCommand::SetLanguage(lang) => {
                self.settings.language = lang;
                self.renderer.set_language(lang);
                self.dirty_save = true;
            }
            DaemonCommand::SelectMonitor(monitor) => {
                self.settings.monitor = monitor;
                self.settings = self.settings.clone().sanitized();
                if self
                    .window
                    .set_preferred_monitor(self.settings.monitor.as_deref())
                {
                    self.sim.move_to_bounds(self.window.screen_bounds());
                    let (wx, wy) = self.sim.window_position();
                    self.window.set_position(wx, wy);
                    self.last_render_at = None;
                    self.force_present = true;
                }
                self.dirty_save = true;
            }
            DaemonCommand::UpdateSettings(new_settings) => {
                let mut sanitized = new_settings.sanitized();
                for (ch, sk) in &self.settings.character_skins {
                    sanitized
                        .character_skins
                        .entry(ch.clone())
                        .or_insert_with(|| sk.clone());
                }
                let active_char = sanitized.character_id.clone();
                let active_skin = sanitized.skin_id.clone();
                sanitized.remember_skin(&active_char, &active_skin);
                let scale_changed = (sanitized.scale - self.settings.scale).abs() > 1e-4;
                let monitor_changed = sanitized.monitor != self.settings.monitor;
                let appearance_changed = sanitized.character_id != self.settings.character_id
                    || sanitized.skin_id != self.settings.skin_id;
                self.settings = sanitized;
                self.sim.apply_settings(&self.settings);
                self.renderer.set_language(self.settings.language);
                self.audio
                    .set_volume(self.settings.volume, self.settings.muted);

                if appearance_changed {
                    self.spawn_character_load(
                        self.settings.character_id.clone(),
                        self.settings.skin_id.clone(),
                    );
                }
                if scale_changed {
                    let render_scale = self.settings.effective_render_scale();
                    let new_w = ((self.base_w as f32) * render_scale).round().max(1.0) as u32;
                    let new_h = ((self.base_h as f32) * render_scale).round().max(1.0) as u32;
                    self.renderer.set_scale(render_scale);
                    self.sim.set_size((new_w, new_h));
                    self.window.resize(new_w, new_h);
                    self.hidden_frame_presented = false;
                    self.last_render_at = None;
                    self.force_present = true;
                }
                if monitor_changed
                    && self
                        .window
                        .set_preferred_monitor(self.settings.monitor.as_deref())
                {
                    self.sim.move_to_bounds(self.window.screen_bounds());
                    let (wx, wy) = self.sim.window_position();
                    self.window.set_position(wx, wy);
                    self.last_render_at = None;
                    self.force_present = true;
                }
                self.dirty_save = true;
            }
            DaemonCommand::MoveTo(mx, my) => {
                self.sim.set_position(mx as f32, my as f32);
            }
            DaemonCommand::GetSnapshot { reply } => {
                let (sx, sy) = self.sim.window_position();
                let _ = reply.send(PetSnapshot {
                    x: sx,
                    y: sy,
                    width: self.renderer.width(),
                    height: self.renderer.height(),
                    state: self.sim.state.clone(),
                    facing: self.sim.facing,
                    stats: self.sim.stats,
                    care_cooldowns: self.sim.care_cooldowns,
                    care_schema: self.sim.care_schema().clone(),
                    needs: self.sim.need_values.values.clone(),
                    action_cooldowns: self.sim.action_cooldowns.remaining_map(),
                    active_sustained_action: self
                        .sim
                        .active_sustained_action()
                        .map(str::to_string),
                    settings: self.settings.clone(),
                    shop_catalog: self.sim.active_catalog().to_vec(),
                    hidden: self.manual_hidden,
                    auto_hidden_fullscreen: self.fullscreen_hidden,
                    pomodoro: self.sim.pomodoro.snapshot(),
                    toys: self.sim.toys.snapshot(),
                    economy: self.sim.economy.clone(),
                    backend: self.backend_kind.as_str().to_string(),
                    gnome_helper_active: self.window.gnome_helper_active(),
                    monitors: self.window.monitors(),
                    active_monitor_id: self.window.active_monitor_id(),
                });
            }
            DaemonCommand::OpenPanel => {
                launch_ui(UiLaunchMode::Panel, &mut self.ui_children);
            }
            DaemonCommand::OpenSettings => {
                launch_ui(UiLaunchMode::Settings, &mut self.ui_children);
            }
            DaemonCommand::OpenQuickMenu => {
                if self.quick_menu.is_open() {
                    self.window.close_popup();
                    self.quick_menu.mark_closed();
                    self.sim.set_anchored_for_menu(false);
                } else {
                    let model = crate::quick_menu::QuickMenuModel::from_sim(
                        &self.sim,
                        self.settings.language,
                        self.manual_hidden,
                    );
                    let cfg = self.quick_menu.begin_open(
                        self.renderer.width(),
                        self.renderer.height(),
                        self.window.popup_scale_factor(),
                        model.compute_card_height(),
                    );
                    if self.window.open_popup(cfg) {
                        self.sim.set_anchored_for_menu(true);
                    } else {
                        self.quick_menu.mark_closed();
                        launch_ui(UiLaunchMode::QuickMenu, &mut self.ui_children);
                    }
                }
            }
            DaemonCommand::Shutdown => {
                self.running.store(false, Ordering::Relaxed);
            }
        }
    }

    fn spawn_character_load(&mut self, character_id: String, skin_id: String) {
        self.character_load_gen = self.character_load_gen.wrapping_add(1);
        let generation = self.character_load_gen;
        let cmd_tx = self.cmd_tx.clone();
        let _ = std::thread::Builder::new()
            .name("whiskers-char-load".into())
            .spawn(move || {
                let loaded = load_character_and_skin(&character_id, &skin_id);
                let _ = cmd_tx.send(DaemonCommand::CharacterLoaded {
                    generation,
                    character: Box::new(loaded),
                });
            });
    }

    fn apply_active_character(&mut self, next: ResolvedCharacter) {
        self.settings
            .set_active_character_skin(next.character_id(), next.skin_id());
        let (new_bw, new_bh) = next.base_size();
        let base_size_changed = new_bw != self.base_w || new_bh != self.base_h;
        self.base_w = new_bw;
        self.base_h = new_bh;

        let care_schema = next.manifest.resolved_care_schema();
        for warning in care_schema.validate() {
            tracing::warn!(
                character = %next.character_id(),
                "CareSchema validation warning: {warning}"
            );
        }
        self.sim
            .set_character_care_schema(next.character_id(), care_schema);
        self.sim
            .set_character_catalog(next.character_id(), next.shop_catalog());
        apply_character_geometry(&mut self.sim, &next);
        self.audio.set_character_audio(
            next.manifest.effective_voice_profile(),
            next.manifest.sounds.clone(),
            next.asset_roots(),
            next.sound_dirs(),
        );
        self.quick_menu.set_icons(next.icons.clone());
        self.renderer.set_character(next);

        if base_size_changed {
            let render_scale = self.settings.effective_render_scale();
            let new_w = ((self.base_w as f32) * render_scale).round().max(1.0) as u32;
            let new_h = ((self.base_h as f32) * render_scale).round().max(1.0) as u32;
            self.sim.set_size((new_w, new_h));
            self.window.resize(new_w, new_h);
            self.hidden_frame_presented = false;
        }
    }
}

pub(super) fn apply_character_geometry(sim: &mut PetSimulation, resolved: &ResolvedCharacter) {
    let base_size = resolved.base_size();
    let head_norm = resolved.manifest.normalized_head_hitbox();
    let perch_offset = resolved.manifest.effective_anchors().perch_foot_offset as f32;
    sim.set_character_geometry(base_size, head_norm, perch_offset);
}
