#![cfg_attr(target_family = "wasm", no_std)]
extern crate alloc;
#[path = "../../tabletop/session.rs"]
pub mod session;
use alloc::vec::Vec;
use dg_match_sdk::mechanics::*;
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
dg_match_sdk::export_rules!(session::Session);
const MAX: u64 = 2;
#[derive(Serialize, Deserialize)]
struct Rules {
    ships: [[usize; 3]; 2],
    shots: [[u8; 16]; 2],
    turn: Turns,
    moves: u32,
}
impl Rules {
    fn new(_: usize, mut rng: Rng) -> Self {
        let mut fleet = || {
            let mut cells: Vec<_> = (0..16).collect();
            rng.shuffle(&mut cells);
            [cells[0], cells[1], cells[2]]
        };
        Self {
            ships: [fleet(), fleet()],
            shots: [[0; 16]; 2],
            turn: Turns::new(2),
            moves: 0,
        }
    }
    fn begin(&mut self, _: u64) {}
    fn expire(&mut self, _: u64) -> Option<Value> {
        None
    }
    fn round(&self) -> u32 {
        self.moves
    }
    fn choose(&mut self, i: usize, c: usize, _: u64) -> Option<Value> {
        let target = 1 - i;
        if self.turn.current() != i as u32 || self.shots[target].get(c) != Some(&0) {
            return None;
        }
        self.shots[target][c] = if self.ships[target].contains(&c) {
            2
        } else {
            1
        };
        self.moves += 1;
        self.turn.next();
        self.ships[target]
            .iter()
            .all(|&j| self.shots[target][j] == 2)
            .then(|| json!({"winner":i}))
    }
    fn project(&self, i: usize, _: u64) -> Value {
        json!({"fleet":self.ships[i],"home":self.shots[i],"target":self.shots[1-i],"turn":self.turn.current()})
    }
}
#[test]
fn private_fleet() {
    use dg_match_sdk::Game;
    let mut s = session::live(2);
    let v = s.view(0).unwrap();
    assert_eq!(v["target"], json!(alloc::vec![0;16]));
    assert_ne!(v["fleet"], s.view(1).unwrap()["fleet"]);
    let enemy = s.view(1).unwrap()["fleet"].clone();
    for j in 0..3 {
        let r = s.play(0, enemy[j].as_u64().unwrap() as usize);
        if j == 2 {
            assert_eq!(r.unwrap()["winner"], 0)
        } else {
            s.play(1, j);
        }
    }
}

fn bot_choice(v: &Value, rng: &mut Rng) -> Option<usize> {
    if v["turn"] != 1 {
        return None;
    }
    let cells: Vec<_> = v["target"]
        .as_array()?
        .iter()
        .enumerate()
        .filter_map(|(i, x)| (x == 0).then_some(i))
        .collect();
    if cells.is_empty() {
        return None;
    }
    Some(cells[rng.below(cells.len() as u32) as usize])
}
