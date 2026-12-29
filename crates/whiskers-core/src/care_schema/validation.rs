use std::collections::{BTreeMap, HashSet};

use super::localized::{is_need_full, parse_hex_color_rgb};
use super::{ActionMode, ActionSpec, CareSchema, NeedSpec};

impl CareSchema {
    /// Returns the primary/target need IDs that `action` is meant to replenish.
    ///
    /// Resolution order:
    /// 1. Explicit `reward.if_any_below` keys (for `Instant` actions declaring their target needs,
    ///    e.g. all feeding items targeting `"hunger"`, including treats).
    /// 2. For `ToggleState` actions: `auto_exit_when.need` when it checks an upper threshold (`gte`),
    ///    otherwise the need with the largest positive `per_sec_effects` delta.
    /// 3. For `Minigame` actions: the need with the largest positive `max_effects` (or `min_effects`) delta.
    /// 4. For `Instant` actions without `if_any_below`: the need with the largest positive `effects` delta.
    pub fn action_target_needs<'a>(&'a self, action: &'a ActionSpec) -> Vec<&'a str> {
        let pick_strongest_positive = |effects: &BTreeMap<String, f32>| -> Vec<&'a str> {
            let mut best: Option<(&'a str, f32)> = None;
            for need in &self.needs {
                if let Some(&delta) = effects.get(&need.id)
                    && delta > 0.0
                    && best.map(|(_, b)| delta > b).unwrap_or(true)
                {
                    best = Some((need.id.as_str(), delta));
                }
            }
            best.map(|(id, _)| vec![id]).unwrap_or_default()
        };

        match action.mode {
            ActionMode::Instant => {
                if let Some(reward) = &action.reward
                    && !reward.if_any_below.is_empty()
                {
                    let targets: Vec<&'a str> = self
                        .needs
                        .iter()
                        .filter(|n| reward.if_any_below.contains_key(&n.id))
                        .map(|n| n.id.as_str())
                        .collect();
                    if !targets.is_empty() {
                        return targets;
                    }
                }
                pick_strongest_positive(&action.effects)
            }
            ActionMode::ToggleState => {
                if let Some(cond) = &action.auto_exit_when
                    && cond.gte.is_some()
                    && let Some(need) = self.find_need(&cond.need)
                {
                    return vec![need.id.as_str()];
                }
                pick_strongest_positive(&action.per_sec_effects)
            }
            ActionMode::Minigame => {
                let Some(mg) = action
                    .minigame
                    .as_deref()
                    .and_then(|id| self.find_minigame(id))
                else {
                    return Vec::new();
                };
                let primary = pick_strongest_positive(&mg.max_effects);
                if !primary.is_empty() {
                    primary
                } else {
                    pick_strongest_positive(&mg.min_effects)
                }
            }
        }
    }

    /// Returns `true` when `action` has at least one target need and every target need
    /// is already at 100% (display-rounded).
    pub fn is_action_blocked_by_full_needs(
        &self,
        action: &ActionSpec,
        needs: &BTreeMap<String, f32>,
    ) -> bool {
        !self.blocking_full_needs(action, needs).is_empty()
    }

    /// Returns the [`NeedSpec`]s blocking `action` when all of its target needs are at 100%.
    pub fn blocking_full_needs<'a>(
        &'a self,
        action: &'a ActionSpec,
        needs: &BTreeMap<String, f32>,
    ) -> Vec<&'a NeedSpec> {
        let targets = self.action_target_needs(action);
        if targets.is_empty() {
            return Vec::new();
        }
        let all_full = targets.iter().all(|need_id| {
            let val = needs
                .get(*need_id)
                .copied()
                .or_else(|| self.find_need(need_id).map(|n| n.initial))
                .unwrap_or(0.0);
            is_need_full(val)
        });
        if !all_full {
            return Vec::new();
        }
        targets
            .into_iter()
            .filter_map(|id| self.find_need(id))
            .collect()
    }

    /// Validates cross-references and colors, returning human-readable warning messages.
    pub fn validate(&self) -> Vec<String> {
        let mut warnings = Vec::new();

        let mut need_ids = HashSet::new();
        for n in &self.needs {
            if n.id.trim().is_empty() {
                warnings.push("need has empty id".to_string());
            } else if !need_ids.insert(n.id.as_str()) {
                warnings.push(format!("duplicate need id '{}'", n.id));
            }
            if parse_hex_color_rgb(&n.color).is_none() {
                warnings.push(format!("need '{}' has invalid hex color '{}'", n.id, n.color));
            }
        }

        let mut group_ids = HashSet::new();
        for g in &self.action_groups {
            if g.id.trim().is_empty() {
                warnings.push("action group has empty id".to_string());
            } else if !group_ids.insert(g.id.as_str()) {
                warnings.push(format!("duplicate action group id '{}'", g.id));
            }
        }

        let mut minigame_ids = HashSet::new();
        for m in &self.minigames {
            if m.id.trim().is_empty() {
                warnings.push("minigame has empty id".to_string());
            } else if !minigame_ids.insert(m.id.as_str()) {
                warnings.push(format!("duplicate minigame id '{}'", m.id));
            }
            if parse_hex_color_rgb(&m.accent_color).is_none() {
                warnings.push(format!(
                    "minigame '{}' has invalid accent_color '{}'",
                    m.id, m.accent_color
                ));
            }
            for need_id in m.min_effects.keys().chain(m.max_effects.keys()) {
                if !need_ids.contains(need_id.as_str()) {
                    warnings.push(format!(
                        "minigame '{}' references unknown need '{}'",
                        m.id, need_id
                    ));
                }
            }
        }

        let mut action_ids = HashSet::new();
        for a in &self.actions {
            if a.id.trim().is_empty() {
                warnings.push("action has empty id".to_string());
            } else if !action_ids.insert(a.id.as_str()) {
                warnings.push(format!("duplicate action id '{}'", a.id));
            }
            if !group_ids.contains(a.group.as_str()) {
                warnings.push(format!(
                    "action '{}' references unknown action group '{}'",
                    a.id, a.group
                ));
            }
            if a.mode == ActionMode::Minigame {
                match a.minigame.as_deref() {
                    Some(mg_id) if minigame_ids.contains(mg_id) => {}
                    Some(mg_id) => warnings.push(format!(
                        "action '{}' references unknown minigame '{}'",
                        a.id, mg_id
                    )),
                    None => warnings.push(format!(
                        "minigame action '{}' is missing 'minigame' id",
                        a.id
                    )),
                }
            }
            if let Some(col) = &a.particle_color
                && parse_hex_color_rgb(col).is_none()
            {
                warnings.push(format!(
                    "action '{}' has invalid particle_color '{}'",
                    a.id, col
                ));
            }
            for need_id in a.effects.keys().chain(a.per_sec_effects.keys()) {
                if !need_ids.contains(need_id.as_str()) {
                    warnings.push(format!(
                        "action '{}' references unknown need '{}'",
                        a.id, need_id
                    ));
                }
            }
            if let Some(reward) = &a.reward {
                for need_id in reward.if_any_below.keys() {
                    if !need_ids.contains(need_id.as_str()) {
                        warnings.push(format!(
                            "action '{}' reward references unknown need '{}'",
                            a.id, need_id
                        ));
                    }
                }
            }
            for (label, cond) in [
                ("auto_exit_when", &a.auto_exit_when),
                ("auto_enter_when", &a.auto_enter_when),
            ] {
                if let Some(c) = cond
                    && !need_ids.contains(c.need.as_str())
                {
                    warnings.push(format!(
                        "action '{}' {} references unknown need '{}'",
                        a.id, label, c.need
                    ));
                }
            }
        }

        let mut check_hook_effects = |hook_name: &str, effects: &BTreeMap<String, f32>| {
            for need_id in effects.keys() {
                if !need_ids.contains(need_id.as_str()) {
                    warnings.push(format!(
                        "hook '{}' references unknown need '{}'",
                        hook_name, need_id
                    ));
                }
            }
        };
        if let Some(h) = &self.hooks.head_rub {
            check_hook_effects("head_rub", &h.effects);
        }
        if let Some(h) = &self.hooks.laser_pounce {
            check_hook_effects("laser_pounce", &h.effects);
        }
        if let Some(h) = &self.hooks.ball_bat {
            check_hook_effects("ball_bat", &h.effects);
        }
        if let Some(h) = &self.hooks.in_box {
            check_hook_effects("in_box", &h.per_sec_effects);
        }
        if let Some(h) = &self.hooks.pomodoro_work_complete {
            check_hook_effects("pomodoro_work_complete", &h.effects);
        }

        warnings
    }
}
