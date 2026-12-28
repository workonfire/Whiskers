use std::sync::mpsc::Sender;
#[cfg(target_os = "linux")]
use std::sync::{Arc, Mutex};

use whiskers_core::{ActionGroupStyle, Language, MonitorInfo, PetSettings, PetSimulation};
#[cfg(target_os = "linux")]
use whiskers_core::{TextKey, tr};

use crate::DaemonCommand;

#[derive(Clone, PartialEq, Eq)]
pub struct TrayActionItem {
    pub id: String,
    pub label: String,
    pub enabled: bool,
}

#[derive(Clone, PartialEq, Eq)]
pub struct TrayActionGroup {
    pub title: String,
    pub as_submenu: bool,
    pub items: Vec<TrayActionItem>,
}

#[derive(Clone, PartialEq, Eq)]
pub struct TraySharedView {
    pub language: Language,
    pub custom_name: Option<String>,
    pub hidden: bool,
    pub action_groups: Vec<TrayActionGroup>,
    pub laser_active: bool,
    pub ball_active: bool,
    pub box_active: bool,
    pub focusing: bool,
    pub monitors: Vec<MonitorInfo>,
    pub selected_monitor: Option<String>,
}

impl TraySharedView {
    pub fn from_daemon(
        sim: &PetSimulation,
        settings: &PetSettings,
        hidden: bool,
        monitors: Vec<MonitorInfo>,
    ) -> Self {
        let lang = settings.resolved_language();
        let schema = sim.care_schema();
        let active_sustained = sim.active_sustained_action();

        let action_groups: Vec<TrayActionGroup> = schema
            .action_groups
            .iter()
            .filter_map(|group| {
                let items: Vec<TrayActionItem> = schema
                    .actions_in_group(&group.id)
                    .map(|act| {
                        let is_active = active_sustained == Some(act.id.as_str());
                        let label = if is_active {
                            act.display_active_name(lang).to_string()
                        } else {
                            act.name.resolve(lang).to_string()
                        };
                        let enabled = is_active
                            || (sim.action_cooldowns.remaining_secs(&act.id) == 0
                                && !sim.is_action_need_full(&act.id));
                        TrayActionItem {
                            id: act.id.clone(),
                            label,
                            enabled,
                        }
                    })
                    .collect();
                if items.is_empty() {
                    return None;
                }
                let as_submenu = group.style == ActionGroupStyle::Strip || items.len() > 4;
                Some(TrayActionGroup {
                    title: group.title.resolve(lang).to_string(),
                    as_submenu,
                    items,
                })
            })
            .collect();

        Self {
            language: lang,
            custom_name: settings
                .custom_name(&settings.character_id)
                .map(str::to_string),
            hidden,
            action_groups,
            laser_active: sim.toys.laser_active,
            ball_active: sim.toys.ball.is_some(),
            box_active: sim.toys.box_active,
            focusing: sim.pomodoro.is_working() || sim.pomodoro.is_break(),
            monitors,
            selected_monitor: settings.monitor.clone(),
        }
    }
}

#[cfg(target_os = "linux")]
pub struct TrayController {
    handle: ksni::blocking::Handle<WhiskersTray>,
    view: Arc<Mutex<TraySharedView>>,
}

#[cfg(target_os = "linux")]
struct WhiskersTray {
    tx: Sender<DaemonCommand>,
    view: Arc<Mutex<TraySharedView>>,
    icon_theme_path: String,
    icon_pixmaps: Vec<(i32, i32, Vec<u8>)>,
}

#[cfg(target_os = "linux")]
impl ksni::Tray for WhiskersTray {
    fn id(&self) -> String {
        "eu.wzium.Whiskers".into()
    }

    fn title(&self) -> String {
        if let Ok(view) = self.view.lock()
            && let Some(name) = view.custom_name.as_deref()
        {
            return format!("Whiskers — {name}");
        }
        "Whiskers".into()
    }

    fn icon_name(&self) -> String {
        whiskers_assets::APP_ICON_SYMBOLIC_NAME.into()
    }

    fn icon_theme_path(&self) -> String {
        self.icon_theme_path.clone()
    }

    fn icon_pixmap(&self) -> Vec<ksni::Icon> {
        self.icon_pixmaps
            .iter()
            .map(|(width, height, data)| ksni::Icon {
                width: *width,
                height: *height,
                data: data.clone(),
            })
            .collect()
    }

    fn activate(&mut self, _x: i32, _y: i32) {
        let _ = self.tx.send(DaemonCommand::OpenPanel);
    }

    fn menu(&self) -> Vec<ksni::MenuItem<Self>> {
        use ksni::menu::*;

        let view = self
            .view
            .lock()
            .map(|v| v.clone())
            .unwrap_or(TraySharedView {
                language: Language::default(),
                custom_name: None,
                hidden: false,
                action_groups: Vec::new(),
                laser_active: false,
                ball_active: false,
                box_active: false,
                focusing: false,
                monitors: Vec::new(),
                selected_monitor: None,
            });
        let lang = view.language;

        let toy_items: Vec<MenuItem<Self>> = vec![
            StandardItem {
                label: tr(
                    lang,
                    if view.laser_active {
                        TextKey::ActionLaserOff
                    } else {
                        TextKey::ActionLaserOn
                    },
                )
                .into(),
                activate: Box::new(|tray: &mut Self| {
                    let _ = tray.tx.send(DaemonCommand::ToggleLaser);
                }),
                ..Default::default()
            }
            .into(),
            StandardItem {
                label: tr(
                    lang,
                    if view.ball_active {
                        TextKey::ActionRemoveBall
                    } else {
                        TextKey::ActionThrowBall
                    },
                )
                .into(),
                activate: Box::new(|tray: &mut Self| {
                    let _ = tray.tx.send(DaemonCommand::SpawnBall);
                }),
                ..Default::default()
            }
            .into(),
            StandardItem {
                label: tr(
                    lang,
                    if view.box_active {
                        TextKey::ActionBoxOff
                    } else {
                        TextKey::ActionBoxOn
                    },
                )
                .into(),
                activate: Box::new(|tray: &mut Self| {
                    let _ = tray.tx.send(DaemonCommand::ToggleBox);
                }),
                ..Default::default()
            }
            .into(),
        ];

        let hide_label = if view.hidden {
            tr(lang, TextKey::ActionShow)
        } else {
            tr(lang, TextKey::ActionHide)
        };
        let focus_label = if view.focusing {
            tr(lang, TextKey::ActionFocusReset)
        } else {
            tr(lang, TextKey::ActionFocusStart)
        };

        let mut items: Vec<MenuItem<Self>> = vec![
            StandardItem {
                label: tr(lang, TextKey::ActionOpenPanel).into(),
                activate: Box::new(|tray: &mut Self| {
                    let _ = tray.tx.send(DaemonCommand::OpenPanel);
                }),
                ..Default::default()
            }
            .into(),
            MenuItem::Separator,
        ];

        // Submenu-style action groups first (e.g., Feeding / Tools strip).
        for group in view.action_groups.iter().filter(|g| g.as_submenu) {
            let sub_items: Vec<MenuItem<Self>> = group
                .items
                .iter()
                .map(|act| {
                    let action_id = act.id.clone();
                    StandardItem {
                        label: act.label.clone(),
                        enabled: act.enabled,
                        activate: Box::new(move |tray: &mut Self| {
                            let _ = tray.tx.send(DaemonCommand::TriggerAction {
                                action_id: action_id.clone(),
                                launch_minigame_ui: true,
                                reply: None,
                            });
                        }),
                        ..Default::default()
                    }
                    .into()
                })
                .collect();
            items.push(
                SubMenu {
                    label: group.title.clone(),
                    enabled: group.items.iter().any(|it| it.enabled),
                    submenu: sub_items,
                    ..Default::default()
                }
                .into(),
            );
        }

        // Fixed Desktop Toys submenu (Laser, Yarn Ball, Cardboard Box).
        items.push(
            SubMenu {
                label: tr(lang, TextKey::SectionToys).into(),
                submenu: toy_items,
                ..Default::default()
            }
            .into(),
        );

        if view.monitors.len() > 1 {
            let primary_tag = tr(lang, TextKey::MonitorPrimaryTag);
            let mut monitor_items: Vec<MenuItem<Self>> = Vec::with_capacity(view.monitors.len() + 1);
            let auto_prefix = if view.selected_monitor.is_none() {
                "✓ "
            } else {
                ""
            };
            monitor_items.push(
                StandardItem {
                    label: format!("{auto_prefix}{}", tr(lang, TextKey::MonitorPrimaryAuto)),
                    activate: Box::new(|tray: &mut Self| {
                        let _ = tray.tx.send(DaemonCommand::SelectMonitor(None));
                    }),
                    ..Default::default()
                }
                .into(),
            );
            for mon in &view.monitors {
                let is_sel = view
                    .selected_monitor
                    .as_deref()
                    .map(|id| id.eq_ignore_ascii_case(&mon.id))
                    .unwrap_or(false);
                let prefix = if is_sel { "✓ " } else { "" };
                let mon_id = mon.id.clone();
                monitor_items.push(
                    StandardItem {
                        label: format!("{prefix}{}", mon.display_label(primary_tag)),
                        activate: Box::new(move |tray: &mut Self| {
                            let _ = tray
                                .tx
                                .send(DaemonCommand::SelectMonitor(Some(mon_id.clone())));
                        }),
                        ..Default::default()
                    }
                    .into(),
                );
            }
            items.push(
                SubMenu {
                    label: tr(lang, TextKey::LabelMonitor).into(),
                    submenu: monitor_items,
                    ..Default::default()
                }
                .into(),
            );
        }

        // Flat action groups (e.g. Care / Maintenance / Mini-games).
        let flat_groups: Vec<&TrayActionGroup> =
            view.action_groups.iter().filter(|g| !g.as_submenu).collect();
        for (idx, group) in flat_groups.iter().enumerate() {
            if idx > 0 {
                items.push(MenuItem::Separator);
            }
            for act in &group.items {
                let action_id = act.id.clone();
                items.push(
                    StandardItem {
                        label: act.label.clone(),
                        enabled: act.enabled,
                        activate: Box::new(move |tray: &mut Self| {
                            let _ = tray.tx.send(DaemonCommand::TriggerAction {
                                action_id: action_id.clone(),
                                launch_minigame_ui: true,
                                reply: None,
                            });
                        }),
                        ..Default::default()
                    }
                    .into(),
                );
            }
        }

        items.extend([
            StandardItem {
                label: focus_label.into(),
                activate: Box::new(move |tray: &mut Self| {
                    if view.focusing {
                        let _ = tray.tx.send(DaemonCommand::ResetPomodoro);
                    } else {
                        let _ = tray.tx.send(DaemonCommand::StartPomodoro {
                            work_minutes: 25,
                            break_minutes: 5,
                        });
                    }
                }),
                ..Default::default()
            }
            .into(),
            MenuItem::Separator,
            StandardItem {
                label: hide_label.into(),
                activate: Box::new(|tray: &mut Self| {
                    let _ = tray.tx.send(DaemonCommand::ToggleHidden);
                }),
                ..Default::default()
            }
            .into(),
            StandardItem {
                label: tr(lang, TextKey::ActionShutdownPet).into(),
                activate: Box::new(|tray: &mut Self| {
                    let _ = tray.tx.send(DaemonCommand::Shutdown);
                }),
                ..Default::default()
            }
            .into(),
        ]);
        items
    }
}

#[cfg(target_os = "linux")]
impl TrayController {
    pub fn spawn(tx: Sender<DaemonCommand>, initial: TraySharedView) -> Option<Self> {
        use ksni::blocking::TrayMethods;

        let view = Arc::new(Mutex::new(initial));
        let icon_theme_path = whiskers_assets::tray_icon_theme_path()
            .map(|p| p.to_string_lossy().into_owned())
            .unwrap_or_default();
        let mut icon_pixmaps = whiskers_assets::embedded_tray_icons_argb32();
        if icon_pixmaps.is_empty() {
            icon_pixmaps.push(crate::renderer::render_tray_icon_argb32());
        }
        let tray = WhiskersTray {
            tx,
            view: Arc::clone(&view),
            icon_theme_path,
            icon_pixmaps,
        };
        match tray.spawn() {
            Ok(handle) => {
                tracing::info!("System tray icon registered via StatusNotifierItem (ksni)");
                Some(Self { handle, view })
            }
            Err(err) => {
                tracing::warn!("Could not register system tray icon: {err}");
                None
            }
        }
    }

    pub fn sync(&self, next: TraySharedView) {
        let changed = if let Ok(mut v) = self.view.lock() {
            if *v != next {
                *v = next;
                true
            } else {
                false
            }
        } else {
            false
        };
        if changed {
            self.handle.update(|_| {});
        }
    }
}

#[cfg(not(target_os = "linux"))]
pub struct TrayController;

#[cfg(not(target_os = "linux"))]
impl TrayController {
    pub fn spawn(_tx: Sender<DaemonCommand>, _initial: TraySharedView) -> Option<Self> {
        None
    }

    pub fn sync(&self, _next: TraySharedView) {}
}
