use whiskers_core::{
    ActionGroupStyle, ActionMode, Language, PetSimulation, PomodoroPhase, PomodoroSnapshot,
};

/// Logical card dimensions (Adwaita Dark compact bubble card).
pub(super) const CARD_W: f32 = 300.0;
pub(super) const DEFAULT_CARD_H: f32 = 352.0;
pub(super) const MAX_CARD_H: f32 = 480.0;
pub(super) const CARD_RADIUS: f32 = 16.0;
pub(super) const TAIL_H: f32 = 11.0;
pub(super) const TAIL_HALF_W: f32 = 11.5;
pub(super) const SHADOW_PAD_X: f32 = 12.0;
pub(super) const SHADOW_PAD_Y: f32 = 16.0;

pub(super) const STRIP_GROUP_H: f32 = 59.0;
pub(super) const TILE_HEADER_H: f32 = 19.0;
pub(super) const TILE_ROW_H: f32 = 58.0;
pub(super) const TILE_ROW_GAP: f32 = 7.0;
pub(super) const GROUP_GAP: f32 = 7.0;
/// Fixed chrome height outside declarative action groups:
/// top pad (12) + mini-HUD (32) + divider (12) + toys row (58+8) + focus (44) + divider (9) + footer (36) + bottom pad (17)
pub(super) const FIXED_CHROME_H: f32 = 228.0;

pub const POPUP_LOGICAL_W: u32 = (CARD_W + SHADOW_PAD_X * 2.0) as u32; // 324
#[cfg(test)]
pub(crate) const POPUP_LOGICAL_H: u32 = (DEFAULT_CARD_H + SHADOW_PAD_Y * 2.0) as u32; // 384

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum QuickMenuAction {
    TriggerAction(String),
    ToggleLaser,
    ToggleBall,
    ToggleBox,
    StartPomodoro,
    PausePomodoro,
    ResumePomodoro,
    ResetPomodoro,
    ToggleHidden,
    OpenPanel,
    Shutdown,
}

impl QuickMenuAction {
    /// Whether triggering this action should immediately dismiss the speech bubble.
    pub fn closes_menu(&self) -> bool {
        !matches!(
            self,
            Self::PausePomodoro | Self::ResumePomodoro | Self::ResetPomodoro
        )
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TailSide {
    Bottom,
    Top,
    Left,
    Right,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub(super) struct Rect {
    pub(super) x: f32,
    pub(super) y: f32,
    pub(super) w: f32,
    pub(super) h: f32,
}

impl Rect {
    pub(super) const fn new(x: f32, y: f32, w: f32, h: f32) -> Self {
        Self { x, y, w, h }
    }

    pub(super) fn contains(&self, px: f32, py: f32) -> bool {
        px >= self.x && px <= self.x + self.w && py >= self.y && py <= self.y + self.h
    }

    pub(super) fn cx(&self) -> f32 {
        self.x + self.w * 0.5
    }

    pub(super) fn cy(&self) -> f32 {
        self.y + self.h * 0.5
    }
}

#[derive(Debug, Clone, PartialEq)]
pub(super) struct HitZone {
    pub(super) rect: Rect,
    pub(super) action: QuickMenuAction,
}

#[derive(Debug, Clone, PartialEq)]
pub struct QuickMenuNeed {
    pub id: String,
    pub value: f32,
    pub warn_below: f32,
    pub color_rgb: [u8; 3],
    pub icon: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct QuickMenuActionItem {
    pub id: String,
    pub label: String,
    pub icon: Option<String>,
    pub active: bool,
    pub is_minigame: bool,
    pub cooldown_secs: u32,
    pub need_full: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct QuickMenuActionGroup {
    pub id: String,
    pub title: String,
    pub style: ActionGroupStyle,
    pub items: Vec<QuickMenuActionItem>,
    pub show_title: bool,
}

impl QuickMenuActionGroup {
    pub(super) fn layout_height(&self) -> f32 {
        match self.style {
            ActionGroupStyle::Strip => STRIP_GROUP_H,
            ActionGroupStyle::Tiles => {
                let rows = self.items.len().div_ceil(4).max(1) as f32;
                let header = if self.show_title { TILE_HEADER_H } else { 0.0 };
                header + rows * TILE_ROW_H + (rows - 1.0) * TILE_ROW_GAP + GROUP_GAP
            }
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct QuickMenuModel {
    pub language: Language,
    pub needs: Vec<QuickMenuNeed>,
    pub groups: Vec<QuickMenuActionGroup>,
    pub fish_coins: u32,
    pub hidden: bool,
    pub laser_active: bool,
    pub ball_active: bool,
    pub box_active: bool,
    pub pomodoro: PomodoroSnapshot,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) struct ModelFingerprint {
    language: Language,
    needs: Vec<(String, u8, [u8; 3])>,
    groups: Vec<(String, ActionGroupStyle, Vec<(String, bool, u32, bool)>)>,
    fish_coins: u32,
    hidden: bool,
    laser_active: bool,
    ball_active: bool,
    box_active: bool,
    pomodoro_phase: PomodoroPhase,
    pomodoro_remaining: u32,
}

impl QuickMenuModel {
    pub fn from_sim(sim: &PetSimulation, language: Language, hidden: bool) -> Self {
        let schema = sim.care_schema();
        let active_sustained = sim.active_sustained_action();

        let needs: Vec<QuickMenuNeed> = schema
            .needs
            .iter()
            .take(4)
            .map(|n| QuickMenuNeed {
                id: n.id.clone(),
                value: sim.need_value(&n.id),
                warn_below: n.warn_below,
                color_rgb: n.color_rgb(),
                icon: n.icon.clone(),
            })
            .collect();

        let candidate_groups: Vec<_> = schema
            .action_groups
            .iter()
            .filter(|g| g.show_in_quick_menu)
            .collect();
        let tile_group_count = candidate_groups
            .iter()
            .filter(|g| g.style == ActionGroupStyle::Tiles)
            .count();

        let mut groups = Vec::new();
        let mut used_height = FIXED_CHROME_H;

        for group in candidate_groups {
            let max_items = group.quick_menu_max_items.unwrap_or(match group.style {
                ActionGroupStyle::Strip => 5,
                ActionGroupStyle::Tiles => 8,
            });
            let items: Vec<QuickMenuActionItem> = schema
                .actions_in_group(&group.id)
                .take(max_items)
                .map(|act| {
                    let is_active = active_sustained == Some(act.id.as_str());
                    let label = if is_active {
                        act.display_active_short_name(language).to_string()
                    } else {
                        act.display_short_name(language).to_string()
                    };
                    let icon = if is_active {
                        act.active_icon.clone().or_else(|| act.icon.clone())
                    } else {
                        act.icon.clone()
                    };
                    let cooldown_secs = if is_active {
                        0
                    } else {
                        sim.action_cooldowns.remaining_secs(&act.id)
                    };
                    let need_full = !is_active && sim.is_action_need_full(&act.id);
                    QuickMenuActionItem {
                        id: act.id.clone(),
                        label,
                        icon,
                        active: is_active,
                        is_minigame: act.mode == ActionMode::Minigame,
                        cooldown_secs,
                        need_full,
                    }
                })
                .collect();

            if items.is_empty() {
                continue;
            }

            // Classic single `care` tiles group omits a redundant section header to keep
            // the popup compact (`338px`), while multiple or custom tile groups show their title.
            let show_title = match group.style {
                ActionGroupStyle::Strip => true,
                ActionGroupStyle::Tiles => tile_group_count > 1 || group.id != "care",
            };
            let built = QuickMenuActionGroup {
                id: group.id.clone(),
                title: group.title.resolve(language).to_string(),
                style: group.style,
                items,
                show_title,
            };
            let h = built.layout_height();
            // Always allow at least one group; respect MAX_CARD_H for subsequent groups.
            if !groups.is_empty() && used_height + h > MAX_CARD_H {
                break;
            }
            used_height += h;
            groups.push(built);
        }

        Self {
            language,
            needs,
            groups,
            fish_coins: sim.economy.fish_coins,
            hidden,
            laser_active: sim.toys.laser_active,
            ball_active: sim.toys.ball.is_some(),
            box_active: sim.toys.box_active,
            pomodoro: sim.pomodoro.snapshot(),
        }
    }

    pub fn compute_card_height(&self) -> f32 {
        let groups_h: f32 = self.groups.iter().map(|g| g.layout_height()).sum();
        (FIXED_CHROME_H + groups_h).clamp(240.0, MAX_CARD_H)
    }

    #[cfg(test)]
    pub fn popup_logical_height(&self) -> u32 {
        (self.compute_card_height() + SHADOW_PAD_Y * 2.0).round() as u32
    }

    pub(super) fn visual_fingerprint(&self) -> ModelFingerprint {
        ModelFingerprint {
            language: self.language,
            needs: self
                .needs
                .iter()
                .map(|n| (n.id.clone(), n.value.round() as u8, n.color_rgb))
                .collect(),
            groups: self
                .groups
                .iter()
                .map(|g| {
                    (
                        g.id.clone(),
                        g.style,
                        g.items
                            .iter()
                            .map(|it| (it.id.clone(), it.active, it.cooldown_secs, it.need_full))
                            .collect(),
                    )
                })
                .collect(),
            fish_coins: self.fish_coins,
            hidden: self.hidden,
            laser_active: self.laser_active,
            ball_active: self.ball_active,
            box_active: self.box_active,
            pomodoro_phase: self.pomodoro.phase,
            pomodoro_remaining: self.pomodoro.remaining_secs,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) struct RenderKey {
    pub(super) scale_q: u32,
    pub(super) logical_h: u32,
    pub(super) tail_side: TailSide,
    pub(super) tail_pos_q: i32,
    pub(super) hovered: Option<QuickMenuAction>,
    pub(super) pressed: Option<QuickMenuAction>,
    pub(super) model_fp: ModelFingerprint,
}

pub(super) fn quantize_scale(scale: f32) -> u32 {
    (scale.clamp(1.0, 4.0) * 120.0).round() as u32
}
