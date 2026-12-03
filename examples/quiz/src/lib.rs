#![cfg_attr(target_family = "wasm", no_std)]
extern crate alloc;
#[path = "../../tabletop/session.rs"]
pub mod session;
use alloc::vec::Vec;
use dg_match_sdk::mechanics::*;
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
dg_match_sdk::export_rules!(session::Session);
const MAX: u64 = 8;
const QUESTIONS: [(&str, [&str; 3], usize); 5] = [
    (
        "На какой планете самый короткий год?",
        ["Марс", "Меркурий", "Венера"],
        1,
    ),
    ("Сколько сторон у шестиугольника?", ["6", "7", "8"], 0),
    (
        "Какой океан самый большой?",
        ["Индийский", "Атлантический", "Тихий"],
        2,
    ),
    (
        "Чему равен квадратный корень из 144?",
        ["14", "12", "16"],
        1,
    ),
    (
        "Кто из них млекопитающее?",
        ["Дельфин", "Акула", "Форель"],
        0,
    ),
];
#[derive(Serialize, Deserialize)]
struct Rules {
    order: [usize; 5],
    answers: Vec<Option<usize>>,
    score: Score,
    round: usize,
    deadline: u64,
    last: Option<usize>,
}
impl Rules {
    fn new(n: usize, mut rng: Rng) -> Self {
        let mut order = [0, 1, 2, 3, 4];
        rng.shuffle(&mut order);
        Self {
            order,
            answers: alloc::vec![None;n],
            score: Score::new(n as u32),
            round: 0,
            deadline: 0,
            last: None,
        }
    }
    fn begin(&mut self, now: u64) {
        self.deadline = now.saturating_add(15000)
    }
    fn expire(&mut self, now: u64) -> Option<Value> {
        if self.deadline > 0 && now >= self.deadline {
            self.resolve(now)
        } else {
            None
        }
    }
    fn round(&self) -> u32 {
        self.round as u32
    }
    fn scores(&self) -> Vec<i32> {
        (0..self.answers.len())
            .map(|i| self.score.get(i as u32).unwrap())
            .collect()
    }
    fn resolve(&mut self, now: u64) -> Option<Value> {
        let correct = QUESTIONS[self.order[self.round]].2;
        for (i, a) in self.answers.iter().enumerate() {
            if *a == Some(correct) {
                self.score.add(i as u32, 1);
            }
        }
        self.answers.fill(None);
        self.last = Some(self.order[self.round]);
        self.round += 1;
        self.begin(now);
        if self.round < QUESTIONS.len() {
            return None;
        }
        let score = self.scores();
        let best = *score.iter().max().unwrap();
        let winners: Vec<_> = (0..score.len()).filter(|&i| score[i] == best).collect();
        Some(json!({"score":score,"winners":winners,"answer":self.previous()}))
    }
    fn previous(&self) -> Option<&'static str> {
        self.last.map(|j| QUESTIONS[j].1[QUESTIONS[j].2])
    }
    fn choose(&mut self, i: usize, c: usize, now: u64) -> Option<Value> {
        if c >= 3 || self.answers[i].is_some() {
            return None;
        }
        self.answers[i] = Some(c);
        if self.answers.iter().all(Option::is_some) {
            self.resolve(now)
        } else {
            None
        }
    }
    fn project(&self, i: usize, now: u64) -> Value {
        let (prompt, choices, _) = QUESTIONS[self.order[self.round.min(4)]];
        json!({"prompt":prompt,"choices":choices,"picked":self.answers[i],"answer":self.previous(),"score":self.scores(),"seconds":self.deadline.saturating_sub(now).div_ceil(1000)})
    }
}
#[test]
fn timeout_and_privacy() {
    use dg_match_sdk::Game;
    let mut s = session::live(8);
    s.play(0, 1);
    s.play(0, 2);
    assert_eq!(s.view(0).unwrap()["picked"], 1);
    assert!(s.view(1).unwrap()["picked"].is_null());
    let mut result = None;
    for i in 1..=5 {
        result = s.advance(1 + 15000 * i, 0, &[]).unwrap()
    }
    assert!(result.unwrap()["winners"].is_array())
}

fn bot_choice(v: &Value, rng: &mut Rng) -> Option<usize> {
    if !v["picked"].is_null() {
        return None;
    }
    let choices = v["choices"].as_array()?;
    // A casual opponent recognizes some answers and guesses otherwise.
    if rng.below(2) == 0 {
        if let Some(i) = choices.iter().position(|x| {
            matches!(
                x.as_str(),
                Some("Меркурий" | "6" | "Тихий" | "12" | "Дельфин")
            )
        }) {
            return Some(i);
        }
    }
    Some(rng.below(choices.len() as u32) as usize)
}
