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
    hands: [Vec<u8>; 2],
    picked: [Option<u8>; 2],
    last: [Option<u8>; 2],
    score: Score,
    round: u32,
}
impl Rules {
    fn new(_: usize, mut rng: Rng, _: usize) -> Self {
        let mut deck: Vec<u8> = (1..=10).collect();
        rng.shuffle(&mut deck);
        let other = deck.split_off(5);
        Self {
            hands: [deck, other],
            picked: [None; 2],
            last: [None; 2],
            score: Score::new(2),
            round: 0,
        }
    }
    fn begin(&mut self, _: u64) {}
    fn expire(&mut self, _: u64) -> Option<Value> {
        None
    }
    fn round(&self) -> u32 {
        self.round
    }
    fn scores(&self) -> [i32; 2] {
        [self.score.get(0).unwrap(), self.score.get(1).unwrap()]
    }
    fn choose(&mut self, i: usize, c: usize, _: u64) -> Option<Value> {
        if self.picked[i].is_some() {
            return None;
        }
        let k = self.hands[i].iter().position(|&v| usize::from(v) == c)?;
        self.picked[i] = Some(self.hands[i].remove(k));
        let [Some(a), Some(b)] = self.picked else {
            return None;
        };
        self.score.add(u32::from(b > a), 1);
        self.last = self.picked;
        self.picked = [None; 2];
        self.round += 1;
        (self.round==5).then(||json!({"winner":u32::from(self.scores()[1]>2),"score":self.scores(),"last":self.last}))
    }
    fn project(&self, i: usize, _: u64) -> Value {
        json!({"hand":self.hands[i],"picked":self.picked[i],"otherReady":self.picked[1-i].is_some(),"last":self.last,"score":self.scores()})
    }
}
#[test]
fn blind_choices() {
    use dg_match_sdk::Game;
    let mut s = session::live(2);
    let mut result = None;
    for _ in 0..5 {
        for i in 0..2 {
            let card = s.view(i).unwrap()["hand"][0].as_u64().unwrap();
            result = s.play(i as usize, card as usize);
            if i == 0 {
                assert_eq!(s.view(1).unwrap()["otherReady"], true);
                assert!(s.view(1).unwrap()["picked"].is_null())
            }
        }
    }
    assert!(result.unwrap()["winner"].is_number())
}

fn bot_choice(v: &Value, rng: &mut Rng) -> Option<usize> {
    if !v["picked"].is_null() {
        return None;
    }
    let hand = v["hand"].as_array()?;
    if hand.is_empty() {
        return None;
    }
    Some(hand[rng.below(hand.len() as u32) as usize].as_u64()? as usize)
}
