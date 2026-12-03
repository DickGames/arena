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
    board: [u8; 9],
    turn: Turns,
    moves: u32,
    first: usize,
}
impl Rules {
    fn new(_: usize, _: Rng, first: usize) -> Self {
        let mut turn = Turns::new(2);
        if first == 1 {
            turn.next();
        }
        Self {
            board: [0; 9],
            turn,
            first,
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
        if self.turn.current() != i as u32 || self.board.get(c) != Some(&0) {
            return None;
        }
        self.board[c] = if i == self.first { 1 } else { 2 };
        self.moves += 1;
        let won = LINES
            .iter()
            .any(|line| line.iter().all(|&j| self.board[j] == self.board[c]));
        self.turn.next();
        if won {
            Some(json!({"winner":i,"board":self.board}))
        } else if self.moves == 9 {
            Some(json!({"winner":null,"board":self.board}))
        } else {
            None
        }
    }
    fn project(&self, _: usize, _: u64) -> Value {
        json!({"board":self.board,"turn":self.turn.current(),"firstSeat":self.first})
    }
}
#[test]
fn alternating() {
    let mut s = session::live(2);
    s.play(1, 8);
    s.play(0, 0);
    s.play(1, 0);
    s.play(1, 3);
    s.play(0, 1);
    s.play(1, 4);
    assert_eq!(s.play(0, 2).unwrap()["winner"], 0)
}
#[test]
fn draw() {
    let mut s = session::live(2);
    let mut r = None;
    for (i, c) in [0, 1, 2, 4, 3, 5, 7, 6, 8].iter().enumerate() {
        r = s.play(i % 2, *c)
    }
    assert!(r.unwrap()["winner"].is_null())
}

const LINES: [[usize; 3]; 8] = [
    [0, 1, 2],
    [3, 4, 5],
    [6, 7, 8],
    [0, 3, 6],
    [1, 4, 7],
    [2, 5, 8],
    [0, 4, 8],
    [2, 4, 6],
];

fn bot_choice(v: &Value, _: &mut Rng) -> Option<usize> {
    if v["turn"] != 1 {
        return None;
    }
    let board = v["board"].as_array()?;
    // Win first, then block, then prefer center and corners.
    for mark in if v["firstSeat"] == 1 { [1, 2] } else { [2, 1] } {
        for line in LINES {
            if line.iter().filter(|&&i| board[i] == mark).count() == 2 {
                if let Some(i) = line.into_iter().find(|&i| board[i] == 0) {
                    return Some(i);
                }
            }
        }
    }
    [4, 0, 2, 6, 8, 1, 3, 5, 7]
        .into_iter()
        .find(|&i| board[i] == 0)
}

#[test]
fn second_seat_owns_crosses() {
    let mut r = Rules::new(2, Rng::new(1), 1);
    r.choose(0, 0, 0);
    assert_eq!(r.board[0], 0);
    r.choose(1, 0, 0);
    r.choose(0, 1, 0);
    assert_eq!(&r.board[..2], &[1, 2]);
}
