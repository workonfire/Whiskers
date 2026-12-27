use serde::{Deserialize, Serialize};

/// Fish Coin reward for completing a Pomodoro work session:
/// `1` coin per work minute, plus a `+10` completion bonus for sessions >= 25 minutes.
pub fn work_reward_coins(work_minutes: u32) -> u32 {
    let mins = work_minutes.clamp(1, 180);
    let bonus = if mins >= 25 { 10 } else { 0 };
    mins + bonus
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum PomodoroPhase {
    #[default]
    Idle,
    Working,
    Break,
    Paused {
        was_working: bool,
    },
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PomodoroEvent {
    WorkCompleted,
    BreakCompleted,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct PomodoroSnapshot {
    pub phase: PomodoroPhase,
    pub work_minutes: u32,
    pub break_minutes: u32,
    pub remaining_secs: u32,
    pub completed_sessions: u32,
}

impl PomodoroSnapshot {
    pub fn formatted_remaining(&self) -> String {
        let mins = self.remaining_secs / 60;
        let secs = self.remaining_secs % 60;
        format!("{mins:02}:{secs:02}")
    }
}

#[derive(Debug, Clone)]
pub struct PomodoroTimer {
    pub phase: PomodoroPhase,
    pub work_minutes: u32,
    pub break_minutes: u32,
    pub remaining_secs: f32,
    pub completed_sessions: u32,
}

impl Default for PomodoroTimer {
    fn default() -> Self {
        Self {
            phase: PomodoroPhase::Idle,
            work_minutes: 25,
            break_minutes: 5,
            remaining_secs: 25.0 * 60.0,
            completed_sessions: 0,
        }
    }
}

impl PomodoroTimer {
    pub fn start(&mut self, work_minutes: u32, break_minutes: u32) {
        self.work_minutes = work_minutes.clamp(1, 180);
        self.break_minutes = break_minutes.clamp(1, 60);
        self.remaining_secs = (self.work_minutes * 60) as f32;
        self.phase = PomodoroPhase::Working;
    }

    pub fn pause(&mut self) {
        match self.phase {
            PomodoroPhase::Working => {
                self.phase = PomodoroPhase::Paused { was_working: true };
            }
            PomodoroPhase::Break => {
                self.phase = PomodoroPhase::Paused { was_working: false };
            }
            _ => {}
        }
    }

    pub fn resume(&mut self) {
        if let PomodoroPhase::Paused { was_working } = self.phase {
            self.phase = if was_working {
                PomodoroPhase::Working
            } else {
                PomodoroPhase::Break
            };
        }
    }

    pub fn reset(&mut self) {
        self.phase = PomodoroPhase::Idle;
        self.remaining_secs = (self.work_minutes * 60) as f32;
    }

    pub fn is_working(&self) -> bool {
        matches!(self.phase, PomodoroPhase::Working)
    }

    pub fn is_break(&self) -> bool {
        matches!(self.phase, PomodoroPhase::Break)
    }

    pub fn tick(&mut self, dt: f32) -> Option<PomodoroEvent> {
        match self.phase {
            PomodoroPhase::Working => {
                self.remaining_secs -= dt;
                if self.remaining_secs <= 0.0 {
                    self.completed_sessions += 1;
                    self.phase = PomodoroPhase::Break;
                    self.remaining_secs = (self.break_minutes * 60) as f32;
                    return Some(PomodoroEvent::WorkCompleted);
                }
            }
            PomodoroPhase::Break => {
                self.remaining_secs -= dt;
                if self.remaining_secs <= 0.0 {
                    self.phase = PomodoroPhase::Idle;
                    self.remaining_secs = (self.work_minutes * 60) as f32;
                    return Some(PomodoroEvent::BreakCompleted);
                }
            }
            PomodoroPhase::Idle | PomodoroPhase::Paused { .. } => {}
        }
        None
    }

    pub fn snapshot(&self) -> PomodoroSnapshot {
        PomodoroSnapshot {
            phase: self.phase,
            work_minutes: self.work_minutes,
            break_minutes: self.break_minutes,
            remaining_secs: self.remaining_secs.ceil().max(0.0) as u32,
            completed_sessions: self.completed_sessions,
        }
    }
}

#[cfg(test)]
mod tests;
