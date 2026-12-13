use glam::Vec2;
use std::collections::HashMap;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Role {
    Move,
    Look,
}

struct Pointer {
    role: Role,
    start: Vec2,
    last: Vec2,
}

pub const ACTION_DOWN: i32 = 0;
pub const ACTION_MOVE: i32 = 1;
pub const ACTION_UP: i32 = 2;

/// Left half of the screen = virtual move stick, right half = look drag.
#[derive(Default)]
pub struct TouchState {
    width: f32,
    pointers: HashMap<i32, Pointer>,
    look_accum: Vec2,
}

impl TouchState {
    const STICK_RADIUS: f32 = 150.0;

    pub fn set_width(&mut self, w: f32) {
        self.width = w;
    }

    pub fn event(&mut self, action: i32, id: i32, x: f32, y: f32) {
        let p = Vec2::new(x, y);
        match action {
            ACTION_DOWN => {
                let role = if p.x < self.width * 0.5 { Role::Move } else { Role::Look };
                self.pointers.insert(
                    id,
                    Pointer {
                        role,
                        start: p,
                        last: p,
                    },
                );
            }
            ACTION_MOVE => {
                if let Some(ptr) = self.pointers.get_mut(&id) {
                    if ptr.role == Role::Look {
                        self.look_accum += p - ptr.last;
                    }
                    ptr.last = p;
                }
            }
            ACTION_UP => {
                self.pointers.remove(&id);
            }
            _ => {}
        }
    }

    pub fn cancel_all(&mut self) {
        self.pointers.clear();
    }

    /// Movement vector: x = strafe right, y = forward, length <= 1.
    pub fn move_vec(&self) -> Vec2 {
        for ptr in self.pointers.values() {
            if ptr.role == Role::Move {
                let d = (ptr.last - ptr.start) / Self::STICK_RADIUS;
                let d = Vec2::new(d.x, -d.y);
                return if d.length() > 1.0 { d.normalize() } else { d };
            }
        }
        Vec2::ZERO
    }

    pub fn take_look(&mut self) -> Vec2 {
        std::mem::take(&mut self.look_accum)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn stick_up_moves_forward() {
        let mut t = TouchState::default();
        t.set_width(1000.0);
        t.event(ACTION_DOWN, 0, 100.0, 500.0);
        t.event(ACTION_MOVE, 0, 100.0, 400.0);
        assert!(t.move_vec().y > 0.0);
    }

    #[test]
    fn right_side_drag_looks() {
        let mut t = TouchState::default();
        t.set_width(1000.0);
        t.event(ACTION_DOWN, 1, 800.0, 500.0);
        t.event(ACTION_MOVE, 1, 830.0, 500.0);
        assert_eq!(t.take_look().x, 30.0);
        assert_eq!(t.take_look(), Vec2::ZERO);
    }
}
