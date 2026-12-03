#![cfg_attr(target_family = "wasm", no_std)]
extern crate alloc;
use alloc::string::{String, ToString};
use dg_match_sdk::{Game, RulesResult, Value};
use serde_json::json;

const ROUND_MS: u64 = 90000;
const HEIGHT: f64 = 540.0;
const WIDTH: f64 = 960.0;
const RADIUS: f64 = 9.0;

pub struct Pong {
    id: String,
    phase: &'static str,
    reason: Option<&'static str>,
    score: [u8; 2],
    paddles: [f64; 2],
    targets: [f64; 2],
    ball: [f64; 4],
    online: [bool; 2],
    now: u64,
    started: Option<u64>,
    serve_at: u64,
    ended: Option<u64>,
}
impl Pong {
    fn serve(&mut self, direction: f64, now: u64, delay: u64) {
        let up = if (self.score[0] + self.score[1]) % 2 == 0 {
            1.0
        } else {
            -1.0
        };
        self.ball = [WIDTH / 2., HEIGHT / 2., direction * 430.0, up * 145.0];
        self.serve_at = now.saturating_add(delay);
    }
    fn finish(&mut self, reason: &'static str) {
        if self.ended.is_none() {
            self.phase = "finished";
            self.reason = Some(reason);
            self.ended = Some(self.now);
        }
    }
    fn step(&mut self, dt: f64) {
        if self.phase != "live" {
            return;
        }
        if self.now.saturating_sub(self.started.unwrap_or(self.now)) >= ROUND_MS {
            self.finish("timeout");
            return;
        }
        for i in 0..2 {
            let distance = self.targets[i] - self.paddles[i];
            self.paddles[i] += distance.signum() * distance.abs().min(1050. * dt);
        }
        if self.now < self.serve_at {
            return;
        }
        let [mut x, mut y, mut vx, mut vy] = self.ball;
        let old = x;
        x += vx * dt;
        y += vy * dt;
        if y <= RADIUS && vy < 0. {
            y = 2. * RADIUS - y;
            vy = -vy;
        }
        if y >= HEIGHT - RADIUS && vy > 0. {
            y = 2. * (HEIGHT - RADIUS) - y;
            vy = -vy;
        }
        let side = if vx < 0. { 0 } else { 1 };
        let contact = if side == 0 { 69. } else { WIDTH - 69. };
        let cross = if side == 0 {
            old >= contact && x <= contact
        } else {
            old <= contact && x >= contact
        };
        let offset = y - self.paddles[side];
        if cross && offset.abs() <= 50. + RADIUS {
            let angle = (offset / 50.).clamp(-1., 1.) * core::f64::consts::PI / 3.;
            let speed = (libm::hypot(vx, vy) * 1.08).min(910.);
            x = contact;
            vx = if side == 0 { 1. } else { -1. } * speed * libm::cos(angle);
            vy = speed * libm::sin(angle);
        }
        self.ball = [x, y, vx, vy];
        if x > WIDTH + RADIUS || x < -RADIUS {
            let scorer = if x > WIDTH { 0 } else { 1 };
            self.score[scorer] += 1;
            if self.score[scorer] >= 3 {
                self.finish("score")
            } else {
                self.serve(if scorer == 0 { 1. } else { -1. }, self.now, 950)
            }
        }
    }
}
impl Game for Pong {
    fn start(config: Value) -> RulesResult<Self> {
        if config["players"].as_u64() != Some(2) {
            return Err("two seats required".into());
        }
        Ok(Self {
            id: config["matchId"]
                .as_str()
                .ok_or("matchId required")?
                .to_string(),
            phase: "waiting",
            reason: None,
            score: [0; 2],
            paddles: [270.; 2],
            targets: [270.; 2],
            ball: [480., 270., 0., 0.],
            online: [false; 2],
            now: 0,
            started: None,
            serve_at: 0,
            ended: None,
        })
    }
    fn advance(&mut self, now: u64, dt_us: u32, events: &[Value]) -> RulesResult<Option<Value>> {
        let finished = self.ended.is_some();
        self.now = now;
        for event in events {
            let seat = event["seat"]
                .as_u64()
                .filter(|&x| x < 2)
                .map(|x| x as usize);
            match (event["type"].as_str(), seat) {
                (Some("presence"), Some(i)) => {
                    if let Some(online) = event["online"].as_bool() {
                        self.online[i] = online;
                        if self.phase == "waiting" && self.online == [true, true] {
                            self.phase = "live";
                            self.started = Some(now);
                            self.serve(1., now, 2000)
                        }
                    }
                }
                (Some("input"), Some(i))
                    if self.ended.is_none() && event["payload"]["type"] == "move" =>
                {
                    if let Some(y) = event["payload"]["y"].as_f64() {
                        self.targets[i] = y.clamp(50., 490.)
                    }
                }
                (Some("leave"), Some(_)) => self.finish("left"),
                (Some("abandon"), _) => self.finish("abandoned"),
                _ => {}
            }
        }
        self.step(f64::from(dt_us) / 1000000.);
        Ok(if !finished && self.ended.is_some() {
            Some(json!({"score":self.score,"reason":self.reason}))
        } else {
            None
        })
    }
    fn view(&self, seat: u32) -> RulesResult<Value> {
        if seat >= 2 {
            return Err("unknown seat".into());
        }
        let elapsed = self
            .started
            .map_or(0, |at| self.ended.unwrap_or(self.now).saturating_sub(at));
        let mut value = json!({"type":"state","matchId":self.id,"phase":self.phase,"score":self.score,
            "paddles":self.paddles,"ball":{"x":self.ball[0],"y":self.ball[1]},"remainingMs":ROUND_MS.saturating_sub(elapsed),
            "serveMs":self.serve_at.saturating_sub(self.now),"online":self.online});
        if let Some(reason) = self.reason {
            value["reason"] = json!(reason)
        }
        Ok(value)
    }
}
dg_match_sdk::export_rules!(Pong);

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn the_match_waits_for_both_seats_and_only_finishes_once() {
        let mut state = Pong::start(json!({"matchId":"author","players":2})).unwrap();
        state
            .advance(0, 0, &[json!({"type":"presence","seat":0,"online":true})])
            .unwrap();
        assert_eq!(state.phase, "waiting");
        state
            .advance(500, 0, &[json!({"type":"presence","seat":1,"online":true})])
            .unwrap();
        assert_eq!(state.phase, "live");
        state
            .advance(
                500,
                0,
                &[json!({"type":"input","seat":1,"payload":{"type":"move","y":999}})],
            )
            .unwrap();
        assert_eq!(state.targets, [270., 490.]);
        let drawn = state.advance(90500, 0, &[]).unwrap().unwrap();
        assert_eq!(drawn, json!({"reason":"timeout","score":[0,0]}));
        assert!(state
            .advance(91000, 0, &[json!({"type":"leave","seat":0})])
            .unwrap()
            .is_none());
    }
}
