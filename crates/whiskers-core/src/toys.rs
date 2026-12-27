use serde::{Deserialize, Serialize};

use crate::physics::{ScreenBounds, Vec2};

#[derive(Debug, Clone, PartialEq)]
pub struct BallToy {
    pub pos: Vec2,
    pub vel: Vec2,
    pub radius: f32,
    pub spin: f32,
    /// Remaining lifetime in seconds before the ball fades out when idle.
    pub ttl: f32,
    pub bounces: u32,
}

impl BallToy {
    pub fn spawn(start: Vec2, initial_vel: Vec2) -> Self {
        Self {
            pos: start,
            vel: initial_vel,
            radius: 16.0,
            spin: 0.0,
            ttl: 28.0,
            bounces: 0,
        }
    }

    /// Advances 2D bouncing ball physics; returns `true` if a noticeable bounce happened.
    pub fn tick(&mut self, dt: f32, bounds: ScreenBounds) -> bool {
        self.ttl -= dt;
        self.vel.y = (self.vel.y + 1500.0 * dt).min(1200.0);
        self.pos.x += self.vel.x * dt;
        self.pos.y += self.vel.y * dt;
        self.spin += (self.vel.x / self.radius.max(1.0)) * dt;

        let min_x = bounds.left() + self.radius;
        let max_x = (bounds.right() - self.radius).max(min_x);
        let floor_y = (bounds.bottom() - self.radius).max(bounds.top() + self.radius);
        let mut bounced = false;

        if self.pos.x < min_x {
            self.pos.x = min_x;
            self.vel.x = self.vel.x.abs() * 0.78;
            bounced = true;
        } else if self.pos.x > max_x {
            self.pos.x = max_x;
            self.vel.x = -self.vel.x.abs() * 0.78;
            bounced = true;
        }

        if self.pos.y >= floor_y {
            self.pos.y = floor_y;
            if self.vel.y.abs() > 140.0 {
                self.vel.y = -self.vel.y * 0.68;
                bounced = true;
                self.bounces += 1;
            } else {
                self.vel.y = 0.0;
            }
            // Rolling ground friction.
            self.vel.x *= (1.0 - 1.35 * dt).max(0.0);
        }

        bounced
    }

    /// Catboy bats the yarn ball with his paw!
    pub fn bat(&mut self, dir_x: f32) {
        self.vel.x = dir_x * 420.0;
        self.vel.y = -460.0;
        self.ttl = 24.0;
    }
}

#[derive(Debug, Clone, Default)]
pub struct ToyState {
    pub laser_active: bool,
    pub ball: Option<BallToy>,
    pub box_active: bool,
}

#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize, Deserialize)]
pub struct ToySnapshot {
    pub laser_active: bool,
    pub ball_active: bool,
    pub box_active: bool,
}

impl ToyState {
    pub fn snapshot(&self) -> ToySnapshot {
        ToySnapshot {
            laser_active: self.laser_active,
            ball_active: self.ball.is_some(),
            box_active: self.box_active,
        }
    }
}
