//! Pure game simulation, independent of rendering.
//!
//! The PC host owns the authoritative `Sim`; remote players only send
//! `Command`s and receive `Sim` snapshots (see `net.rs`). Everything here is
//! serializable so a snapshot can go over the wire as-is.

use serde::{Deserialize, Serialize};

pub const MAP_W: f32 = 1600.0;
pub const MAP_H: f32 = 1000.0;
pub const INCOME_PER_SEC: f32 = 20.0;
pub const START_CREDITS: f32 = 400.0;

#[derive(Serialize, Deserialize, Clone, Copy, Debug, PartialEq, Default)]
pub struct Pos {
    pub x: f32,
    pub y: f32,
}

impl Pos {
    pub fn new(x: f32, y: f32) -> Self {
        Self { x, y }
    }
    pub fn dist(self, o: Pos) -> f32 {
        ((self.x - o.x).powi(2) + (self.y - o.y).powi(2)).sqrt()
    }
    /// Move toward `target` by at most `step`; returns true when arrived.
    pub fn step_toward(&mut self, target: Pos, step: f32) -> bool {
        let d = self.dist(target);
        if d <= step || d == 0.0 {
            *self = target;
            return true;
        }
        self.x += (target.x - self.x) / d * step;
        self.y += (target.y - self.y) / d * step;
        false
    }
}

#[derive(Serialize, Deserialize, Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    Hq,
    Infantry,
    Tank,
}

pub struct Stats {
    pub hp: f32,
    pub speed: f32,
    pub range: f32,
    pub sight: f32,
    pub damage: f32,
    pub cooldown: f32,
    pub cost: f32,
    pub size: f32,
}

impl Kind {
    pub fn stats(self) -> Stats {
        match self {
            Kind::Hq => Stats {
                hp: 1500.0,
                speed: 0.0,
                range: 0.0,
                sight: 0.0,
                damage: 0.0,
                cooldown: 0.0,
                cost: 0.0,
                size: 70.0,
            },
            Kind::Infantry => Stats {
                hp: 60.0,
                speed: 70.0,
                range: 90.0,
                sight: 180.0,
                damage: 8.0,
                cooldown: 0.6,
                cost: 100.0,
                size: 14.0,
            },
            Kind::Tank => Stats {
                hp: 260.0,
                speed: 50.0,
                range: 140.0,
                sight: 220.0,
                damage: 35.0,
                cooldown: 1.4,
                cost: 300.0,
                size: 26.0,
            },
        }
    }
}

#[derive(Serialize, Deserialize, Clone, Debug)]
pub struct Unit {
    pub id: u32,
    pub owner: u8,
    pub kind: Kind,
    pub pos: Pos,
    pub hp: f32,
    pub move_to: Option<Pos>,
    pub cooldown: f32,
    /// Last target fired at, used for drawing shots.
    pub firing_at: Option<Pos>,
}

/// Everything a player can ask the simulation to do.
#[derive(Serialize, Deserialize, Clone, Debug)]
pub enum Command {
    Move { ids: Vec<u32>, to: Pos },
    Train { kind: Kind },
}

#[derive(Serialize, Deserialize, Clone, Debug)]
pub struct Sim {
    pub units: Vec<Unit>,
    pub credits: [f32; 2],
    pub winner: Option<u8>,
    next_id: u32,
}

pub fn hq_pos(player: u8) -> Pos {
    if player == 0 {
        Pos::new(150.0, MAP_H / 2.0)
    } else {
        Pos::new(MAP_W - 150.0, MAP_H / 2.0)
    }
}

impl Default for Sim {
    fn default() -> Self {
        Self::new()
    }
}

impl Sim {
    pub fn new() -> Self {
        let mut s = Sim {
            units: vec![],
            credits: [START_CREDITS; 2],
            winner: None,
            next_id: 1,
        };
        for p in 0..2u8 {
            s.spawn(p, Kind::Hq, hq_pos(p));
            let dir = if p == 0 { 1.0 } else { -1.0 };
            for i in 0..3 {
                let h = hq_pos(p);
                s.spawn(
                    p,
                    Kind::Infantry,
                    Pos::new(h.x + dir * 80.0, h.y - 40.0 + i as f32 * 40.0),
                );
            }
        }
        s
    }

    fn spawn(&mut self, owner: u8, kind: Kind, pos: Pos) -> u32 {
        let id = self.next_id;
        self.next_id += 1;
        self.units.push(Unit {
            id,
            owner,
            kind,
            pos,
            hp: kind.stats().hp,
            move_to: None,
            cooldown: 0.0,
            firing_at: None,
        });
        id
    }

    /// Apply a command from `player`. Invalid commands are silently ignored,
    /// so a remote client can never control the other side's units.
    pub fn apply(&mut self, player: u8, cmd: &Command) {
        if self.winner.is_some() {
            return;
        }
        match cmd {
            Command::Move { ids, to } => {
                let to = Pos::new(to.x.clamp(0.0, MAP_W), to.y.clamp(0.0, MAP_H));
                let n = ids.len().max(1) as f32;
                let cols = n.sqrt().ceil() as usize;
                for (slot, u) in self
                    .units
                    .iter_mut()
                    .filter(|u| u.owner == player && u.kind != Kind::Hq && ids.contains(&u.id))
                    .enumerate()
                {
                    // Spread units in a small grid so they don't stack.
                    let (cx, cy) = ((slot % cols) as f32, (slot / cols) as f32);
                    u.move_to = Some(Pos::new(
                        to.x + (cx - cols as f32 / 2.0) * 30.0,
                        to.y + (cy - cols as f32 / 2.0) * 30.0,
                    ));
                }
            }
            Command::Train { kind } => {
                if *kind == Kind::Hq {
                    return;
                }
                let cost = kind.stats().cost;
                let p = player as usize;
                if self.credits[p] >= cost {
                    self.credits[p] -= cost;
                    let h = hq_pos(player);
                    let dir = if player == 0 { 1.0 } else { -1.0 };
                    let jitter = (self.next_id % 7) as f32 * 15.0 - 45.0;
                    let id = self.spawn(player, *kind, Pos::new(h.x + dir * 60.0, h.y + jitter));
                    let _ = id;
                }
            }
        }
    }

    pub fn step(&mut self, dt: f32) {
        if self.winner.is_some() {
            return;
        }
        for c in self.credits.iter_mut() {
            *c += INCOME_PER_SEC * dt;
        }

        // Targeting is computed on a read-only copy of positions.
        let snapshot: Vec<(u32, u8, Pos, Kind)> = self
            .units
            .iter()
            .map(|u| (u.id, u.owner, u.pos, u.kind))
            .collect();
        let mut damage: Vec<(u32, f32)> = vec![];

        for u in self.units.iter_mut() {
            u.firing_at = None;
            if u.kind == Kind::Hq {
                continue;
            }
            let st = u.kind.stats();
            u.cooldown = (u.cooldown - dt).max(0.0);
            // Nearest visible enemy (edge distance, so big HQs are reachable).
            let target = snapshot
                .iter()
                .filter(|(_, o, _, _)| *o != u.owner)
                .map(|(id, _, p, k)| (*id, *p, u.pos.dist(*p) - k.stats().size / 2.0))
                .filter(|(_, _, d)| *d <= st.sight)
                .min_by(|a, b| a.2.total_cmp(&b.2));

            match (u.move_to, target) {
                // An explicit move order wins over fighting (lets players retreat).
                (Some(dest), _) => {
                    if u.pos.step_toward(dest, st.speed * dt) {
                        u.move_to = None;
                    }
                }
                (None, Some((tid, tpos, d))) => {
                    if d <= st.range {
                        if u.cooldown <= 0.0 {
                            damage.push((tid, st.damage));
                            u.cooldown = st.cooldown;
                            u.firing_at = Some(tpos);
                        }
                    } else {
                        u.pos.step_toward(tpos, st.speed * dt);
                    }
                }
                (None, None) => {}
            }
            u.pos.x = u.pos.x.clamp(0.0, MAP_W);
            u.pos.y = u.pos.y.clamp(0.0, MAP_H);
        }

        for (id, dmg) in damage {
            if let Some(t) = self.units.iter_mut().find(|t| t.id == id) {
                t.hp -= dmg;
            }
        }
        for u in self
            .units
            .iter()
            .filter(|u| u.hp <= 0.0 && u.kind == Kind::Hq)
        {
            self.winner = Some(1 - u.owner);
        }
        self.units.retain(|u| u.hp > 0.0);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn cannot_move_enemy_units() {
        let mut s = Sim::new();
        let enemy: Vec<u32> = s
            .units
            .iter()
            .filter(|u| u.owner == 1)
            .map(|u| u.id)
            .collect();
        s.apply(
            0,
            &Command::Move {
                ids: enemy,
                to: Pos::new(0.0, 0.0),
            },
        );
        assert!(s.units.iter().all(|u| u.move_to.is_none()));
    }

    #[test]
    fn training_costs_credits() {
        let mut s = Sim::new();
        let n = s.units.len();
        s.apply(0, &Command::Train { kind: Kind::Tank });
        assert_eq!(s.units.len(), n + 1);
        assert_eq!(s.credits[0], START_CREDITS - 300.0);
        s.apply(0, &Command::Train { kind: Kind::Tank }); // not enough money
        assert_eq!(s.units.len(), n + 1);
    }

    #[test]
    fn destroying_hq_ends_game() {
        let mut s = Sim::new();
        s.units
            .iter_mut()
            .find(|u| u.owner == 1 && u.kind == Kind::Hq)
            .unwrap()
            .hp = 0.0;
        s.step(0.016);
        assert_eq!(s.winner, Some(0));
    }
}
