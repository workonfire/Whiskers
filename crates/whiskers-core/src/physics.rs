use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, PartialEq, Default, Serialize, Deserialize)]
pub struct Vec2 {
    pub x: f32,
    pub y: f32,
}

impl Vec2 {
    pub const ZERO: Self = Self { x: 0.0, y: 0.0 };

    pub const fn new(x: f32, y: f32) -> Self {
        Self { x, y }
    }

    pub fn length(self) -> f32 {
        (self.x * self.x + self.y * self.y).sqrt()
    }

    pub fn clamp_magnitude(self, max_len: f32) -> Self {
        let len = self.length();
        if len > max_len && len > f32::EPSILON {
            let scale = max_len / len;
            Self::new(self.x * scale, self.y * scale)
        } else {
            self
        }
    }
}

/// Work area bounds of the target monitor in global logical pixels.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct ScreenBounds {
    pub x: i32,
    pub y: i32,
    pub width: i32,
    pub height: i32,
}

impl Default for ScreenBounds {
    fn default() -> Self {
        Self {
            x: 0,
            y: 0,
            width: 1920,
            height: 1080,
        }
    }
}

impl ScreenBounds {
    pub const fn new(x: i32, y: i32, width: i32, height: i32) -> Self {
        Self {
            x,
            y,
            width,
            height,
        }
    }

    pub const fn left(self) -> f32 {
        self.x as f32
    }

    pub const fn top(self) -> f32 {
        self.y as f32
    }

    pub const fn right(self) -> f32 {
        (self.x + self.width) as f32
    }

    pub const fn bottom(self) -> f32 {
        (self.y + self.height) as f32
    }

    pub fn max_pet_x(self, pet_width: f32) -> f32 {
        (self.right() - pet_width).max(self.left())
    }

    pub fn floor_y(self, pet_height: f32) -> f32 {
        (self.bottom() - pet_height).max(self.top())
    }

    pub fn contains_point(self, x: f32, y: f32) -> bool {
        x >= self.left() && x < self.right() && y >= self.top() && y < self.bottom()
    }

    pub fn intersects(self, other: Self) -> bool {
        self.x < other.x + other.width
            && self.x + self.width > other.x
            && self.y < other.y + other.height
            && self.y + self.height > other.y
    }
}

fn default_scale_factor() -> u32 {
    1
}

/// Metadata describing one connected physical/logical display monitor.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct MonitorInfo {
    /// Stable monitor/connector identifier (e.g. "DP-1", "HDMI-A-1", "\\\\.\\DISPLAY1").
    pub id: String,
    /// Human-readable label shown in settings/tray (e.g. "DP-1 (2560×1440)").
    pub name: String,
    /// Logical bounds / work area in global desktop coordinates.
    pub bounds: ScreenBounds,
    /// Whether this display is the OS / compositor primary monitor.
    pub is_primary: bool,
    /// Integer HiDPI scale factor (1..=4).
    #[serde(default = "default_scale_factor")]
    pub scale_factor: u32,
}

impl MonitorInfo {
    pub fn display_label(&self, primary_tag: &str) -> String {
        if self.is_primary {
            format!("{} ({})", self.name, primary_tag)
        } else {
            self.name.clone()
        }
    }
}

/// Selects the target monitor according to user preference, always defaulting to the
/// primary monitor when no explicit monitor is requested (or the preferred one is disconnected).
pub fn select_monitor<'a>(
    monitors: &'a [MonitorInfo],
    preferred_id: Option<&str>,
) -> Option<&'a MonitorInfo> {
    if monitors.is_empty() {
        return None;
    }
    if let Some(pref) = preferred_id.map(str::trim).filter(|s| {
        !s.is_empty()
            && !s.eq_ignore_ascii_case("primary")
            && !s.eq_ignore_ascii_case("auto")
    }) {
        if let Some(exact) = monitors.iter().find(|m| m.id == pref) {
            return Some(exact);
        }
        if let Some(ci) = monitors.iter().find(|m| m.id.eq_ignore_ascii_case(pref)) {
            return Some(ci);
        }
    }
    if let Some(primary) = monitors.iter().find(|m| m.is_primary) {
        return Some(primary);
    }
    if let Some(origin) = monitors
        .iter()
        .find(|m| m.bounds.x == 0 && m.bounds.y == 0)
    {
        return Some(origin);
    }
    monitors.iter().min_by_key(|m| {
        let x = m.bounds.x as i64;
        let y = m.bounds.y as i64;
        (x * x + y * y, m.id.as_str())
    })
}

/// Finds the monitor whose bounds contain the global logical coordinate `(x, y)`.
pub fn monitor_at_point(monitors: &[MonitorInfo], x: f32, y: f32) -> Option<&MonitorInfo> {
    monitors.iter().find(|m| m.bounds.contains_point(x, y))
}

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct PhysicsConfig {
    /// Downward gravitational acceleration (logical px / s^2).
    pub gravity: f32,
    /// Terminal fall velocity (logical px / s).
    pub max_fall_speed: f32,
    /// Horizontal walking speed along the bottom edge (logical px / s).
    pub walk_speed: f32,
    /// Horizontal sprinting speed when chasing laser/ball (logical px / s).
    #[serde(default = "default_run_speed")]
    pub run_speed: f32,
    /// Horizontal restitution when bouncing off screen side edges while falling.
    pub wall_bounce: f32,
    /// Downward speed above which landing triggers a hard splat & small hop.
    pub hard_landing_speed: f32,
    /// Vertical restitution on a hard landing.
    pub floor_bounce: f32,
    /// Maximum velocity imparted when tossing the pet from a drag.
    pub max_throw_speed: f32,
    /// Horizontal friction applied on ground/landing.
    pub ground_friction: f32,
}

fn default_run_speed() -> f32 {
    195.0
}

impl Default for PhysicsConfig {
    fn default() -> Self {
        Self {
            gravity: 1700.0,
            max_fall_speed: 1450.0,
            walk_speed: 56.0,
            run_speed: default_run_speed(),
            wall_bounce: 0.45,
            hard_landing_speed: 620.0,
            floor_bounce: 0.22,
            max_throw_speed: 950.0,
            ground_friction: 8.0,
        }
    }
}

#[cfg(test)]
mod tests;
