#![cfg_attr(target_family = "wasm", no_std)]
extern crate alloc;
#[path = "../../tabletop/session.rs"]
pub mod session;
use alloc::{vec, vec::Vec};
use dg_match_sdk::mechanics::*;
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
dg_match_sdk::export_rules!(session::Session);
const MAX: u64 = 2;
const SIDE: usize = 8;
const CELLS: usize = SIDE * SIDE;
const LENGTHS: [usize; 6] = [4, 3, 3, 2, 2, 1];
const READY: usize = 64;
const SHUFFLE: usize = 65;

// Each ship is encoded by its bow index plus CELLS for a vertical ship.
fn cells(ship: usize, length: usize) -> Option<Vec<usize>> {
    if ship >= 2 * CELLS {
        return None;
    }
    let bow = ship % CELLS;
    let vertical = ship >= CELLS;
    let axis = if vertical { bow / SIDE } else { bow % SIDE };
    if axis + length > SIDE {
        return None;
    }
    Some(
        (0..length)
            .map(|k| bow + k * if vertical { SIDE } else { 1 })
            .collect(),
    )
}
fn near(a: usize, b: usize) -> bool {
    (a / SIDE).abs_diff(b / SIDE) <= 1 && (a % SIDE).abs_diff(b % SIDE) <= 1
}
fn layout(ships: &[usize]) -> Option<Vec<Vec<usize>>> {
    if ships.len() > LENGTHS.len() {
        return None;
    }
    let mut placed: Vec<Vec<usize>> = vec![];
    for (&ship, len) in ships.iter().zip(LENGTHS) {
        let next = cells(ship, len)?;
        if next
            .iter()
            .any(|&a| placed.iter().flatten().any(|&b| near(a, b)))
        {
            return None;
        }
        placed.push(next);
    }
    Some(placed)
}
fn random_fleet(rng: &mut Rng) -> Vec<usize> {
    fn place(ships: &mut Vec<usize>, rng: &mut Rng) -> bool {
        if ships.len() == LENGTHS.len() {
            return true;
        }
        let mut options: Vec<_> = (0..2 * CELLS).collect();
        rng.shuffle(&mut options);
        for s in options {
            ships.push(s);
            if layout(ships).is_some() && place(ships, rng) {
                return true;
            }
            ships.pop();
        }
        false
    }
    let mut ships = vec![];
    assert!(place(&mut ships, rng));
    ships
}
#[derive(Serialize, Deserialize)]
struct Rules {
    ships: [Vec<usize>; 2],
    shots: [Vec<u8>; 2],
    ready: [bool; 2],
    turn: Turns,
    first: usize,
    moves: u32,
    rng: Rng,
}
impl Rules {
    fn new(_: usize, mut rng: Rng, first: usize) -> Self {
        let mut turn = Turns::new(2);
        if first == 1 {
            turn.next();
        }
        Self {
            ships: [random_fleet(&mut rng), random_fleet(&mut rng)],
            shots: [vec![0; CELLS], vec![0; CELLS]],
            ready: [false; 2],
            turn,
            first,
            moves: 0,
            rng,
        }
    }
    fn begin(&mut self, _: u64) {}
    fn expire(&mut self, _: u64) -> Option<Value> {
        None
    }
    fn round(&self) -> u32 {
        self.moves
    }
    fn command(&mut self, i: usize, c: usize, now: u64, p: &Value) -> Option<Value> {
        if c == READY && !self.ready[i] {
            if let Some(raw) = p.get("fleet") {
                let ships: Vec<usize> = serde_json::from_value(raw.clone()).ok()?;
                if ships.len() != LENGTHS.len() || layout(&ships).is_none() {
                    return None;
                }
                self.ships[i] = ships;
            }
        }
        self.choose(i, c, now)
    }
    fn choose(&mut self, i: usize, c: usize, _: u64) -> Option<Value> {
        if self.ready != [true, true] {
            if self.ready[i] {
                return None;
            }
            match c {
                READY => self.ready[i] = true,
                SHUFFLE => self.ships[i] = random_fleet(&mut self.rng),
                _ => return None,
            }
            // Independent setup commands can arrive in either order in the same round.
            if self.ready == [true, true] {
                self.moves += 1
            }
            return None;
        }
        let target = 1 - i;
        if self.turn.current() != i as u32 || self.shots[target].get(c) != Some(&0) {
            return None;
        }
        self.moves += 1;
        let fleet = layout(&self.ships[target]).unwrap();
        let shots = &mut self.shots[target];
        if let Some(ship) = fleet.iter().find(|ship| ship.contains(&c)) {
            shots[c] = 2;
            if ship.iter().all(|&j| shots[j] == 2) {
                for &j in ship {
                    shots[j] = 3
                }
                for (k, mark) in shots.iter_mut().enumerate() {
                    if *mark == 0 && ship.iter().any(|&j| near(j, k)) {
                        *mark = 4
                    }
                }
            }
        } else {
            shots[c] = 1;
            self.turn.next();
        }
        fleet
            .iter()
            .flatten()
            .all(|&j| shots[j] == 3)
            .then(|| json!({"winner":i}))
    }
    fn project(&self, i: usize, _: u64) -> Value {
        json!({"lengths":LENGTHS,"placing":self.ready!=[true,true],"ready":self.ready,"firstSeat":self.first,"fleet":self.ships[i],"home":pack(&self.shots[i]),"target":pack(&self.shots[1-i]),"turn":self.turn.current()})
    }
}
// Each unsigned row stores eight three-bit marks, leftmost cell first.
fn pack(cells: &[u8]) -> [u32; SIDE] {
    core::array::from_fn(|y| {
        (0..SIDE).fold(0, |row, x| row | ((cells[y * SIDE + x] as u32) << (3 * x)))
    })
}
fn unpack(rows: &Value) -> Option<[u8; CELLS]> {
    let rows: [u32; SIDE] = serde_json::from_value(rows.clone()).ok()?;
    Some(core::array::from_fn(|i| {
        ((rows[i / SIDE] >> (3 * (i % SIDE))) & 7) as u8
    }))
}
fn bot_choice(v: &Value, rng: &mut Rng) -> Option<usize> {
    if v["placing"] == true {
        return (v["ready"][1] == false).then_some(READY);
    }
    if v["turn"] != 1 {
        return None;
    }
    let target = unpack(&v["target"])?;
    let mut candidates = vec![];
    let mut best = 0;
    for i in 0..CELLS {
        if target[i] != 0 {
            continue;
        }
        let adjacent = [
            i.checked_sub(SIDE),
            i.checked_sub(1).filter(|_| i % SIDE != 0),
            Some(i + 1).filter(|_| i % SIDE != SIDE - 1),
            Some(i + SIDE),
        ];
        let score = if adjacent
            .into_iter()
            .flatten()
            .any(|j| target.get(j).is_some_and(|v| *v == 2))
        {
            2
        } else {
            (i % SIDE + i / SIDE) % 2
        };
        if score > best {
            candidates.clear();
            best = score
        }
        if score == best {
            candidates.push(i)
        }
    }
    (!candidates.is_empty()).then(|| candidates[rng.below(candidates.len() as u32) as usize])
}
#[test]
fn validates_complete_fleets_and_rejects_wrapping_or_touching() {
    assert!(layout(&[6]).is_none());
    assert!(layout(&[0, 12]).is_none());
    assert!(layout(&[128]).is_none());
    for seed in 1..64 {
        let ships = random_fleet(&mut Rng::new(seed));
        assert_eq!(layout(&ships).unwrap().len(), 6)
    }
    let mut r = Rules::new(2, Rng::new(2), 1);
    r.command(0, READY, 0, &json!({"fleet":[0]}));
    assert!(!r.ready[0]);
    r.choose(0, 0, 0);
    assert_eq!(r.moves, 0);
}
#[test]
fn private_fleet_and_hits() {
    use dg_match_sdk::Game;
    let mut s = session::live(2);
    let enemy: Vec<usize> = serde_json::from_value(s.view(1).unwrap()["fleet"].clone()).unwrap();
    s.play(1, READY);
    s.play(0, READY);
    let mut result = None;
    for ship in layout(&enemy).unwrap() {
        for (k, &j) in ship.iter().enumerate() {
            result = s.play(0, j);
            let view = s.view(0).unwrap();
            assert_eq!(
                unpack(&view["target"]).unwrap()[j],
                if k + 1 == ship.len() { 3 } else { 2 }
            );
            assert!(view["spectatorView"].get("fleet").is_none());
        }
    }
    assert_eq!(result.unwrap()["winner"], 0)
}

#[test]
fn packed_rows_and_second_seat() {
    let marks: Vec<_> = (0..CELLS).map(|i| (i % 5) as u8).collect();
    assert_eq!(unpack(&json!(pack(&marks))).unwrap().as_slice(), marks);
    let mut r = Rules::new(2, Rng::new(7), 1);
    r.choose(0, READY, 0);
    r.choose(1, READY, 0);
    r.choose(0, 3, 0);
    assert_eq!(r.moves, 1);
    r.choose(1, 3, 0);
    assert_eq!(r.moves, 2);
}
