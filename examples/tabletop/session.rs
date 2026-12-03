use super::*;
use alloc::vec;
use dg_match_sdk::{decode, encode, Game, RulesResult};

// Games with richer commands can override this scalar-choice adapter.
#[allow(dead_code)]
trait ScalarCommand {
    fn command(&mut self, i: usize, c: usize, now: u64, _: &Value) -> Option<Value>;
}
impl ScalarCommand for Rules {
    fn command(&mut self, i: usize, c: usize, now: u64, _: &Value) -> Option<Value> {
        self.choose(i, c, now)
    }
}
#[derive(Serialize, Deserialize)]
pub struct Session {
    rules: Rules,
    #[serde(default)]
    bot: Option<Rng>,
    online: Vec<bool>,
    started: bool,
    result: Option<Value>,
    now: u64,
}
impl Game for Session {
    fn start(config: Value) -> RulesResult<Self> {
        let n = config["players"]
            .as_u64()
            .filter(|n| (2..=MAX).contains(n))
            .ok_or("invalid seat count")? as usize;
        let bot = match &config["config"]["botSeat"] {
            Value::Null => None,
            seat if seat == 1 && n == 2 => Some(Rng::new(
                config["seed"].as_u64().unwrap_or(1) ^ 0xd1b54a32d192ed03,
            )),
            _ => return Err("expected bot in second seat".into()),
        };
        let first = match &config["config"]["firstSeat"] {
            Value::Null => 0,
            n if n == 0 => 0,
            n if n == 1 => 1,
            _ => return Err("invalid starting seat".into()),
        };
        Ok(Self {
            bot,
            rules: Rules::new(n, Rng::new(config["seed"].as_u64().unwrap_or(1)), first),
            online: vec![false; n],
            started: false,
            result: None,
            now: 0,
        })
    }
    fn advance(&mut self, now: u64, _dt: u32, events: &[Value]) -> RulesResult<Option<Value>> {
        if self.result.is_some() {
            return Ok(None);
        }
        self.now = now;
        if self.started {
            self.result = self.rules.expire(now);
        }
        for e in events {
            if self.result.is_some() {
                break;
            }
            if e["type"] == "abandon" {
                self.result = Some(json!({"reason":"abandoned"}));
                break;
            }
            let Some(i) = e["seat"]
                .as_u64()
                .filter(|&i| i < self.online.len() as u64)
                .map(|i| i as usize)
            else {
                continue;
            };
            match e["type"].as_str() {
                Some("presence") => {
                    self.online[i] = e["online"].as_bool().unwrap_or(false);
                    if !self.started && self.online.iter().all(|v| *v) {
                        self.started = true;
                        self.rules.begin(now)
                    }
                }
                Some("leave") => self.result = Some(json!({"reason":"left","seat":i})),
                Some("input")
                    if self.started && self.online[i] && !(i == 1 && self.bot.is_some()) =>
                {
                    let p = &e["payload"];
                    if p["round"].as_u64() != Some(self.rules.round() as u64) {
                        continue;
                    }
                    if let Some(choice) = p["choice"].as_u64().and_then(|v| usize::try_from(v).ok())
                    {
                        self.result = self.rules.command(i, choice, now, p);
                    }
                }
                _ => {}
            }
        }
        if let Some(rng) = &mut self.bot {
            // One reply can resolve a simultaneous round. Commit the next
            // blind choice before revealing the new round to the human.
            for _ in 0..128 {
                if !self.started || self.result.is_some() || !self.online[1] {
                    break;
                }
                let view = self.rules.project(1, now);
                let Some(choice) = bot_choice(&view, rng) else {
                    break;
                };
                let before = self.rules.round();
                self.result = self.rules.choose(1, choice, now);
                if self.result.is_none() && before == self.rules.round() {
                    break;
                }
            }
        }
        Ok(self.result.clone())
    }
    fn view(&self, seat: u32) -> RulesResult<Value> {
        if seat as usize >= self.online.len() {
            return Err("invalid seat".into());
        }
        let mut v = self.rules.project(seat as usize, self.now);
        v["botSeat"] = json!(self.bot.as_ref().map(|_| 1));
        v["seat"] = json!(seat);
        v["round"] = json!(self.rules.round());
        v["online"] = json!(self.online);
        v["phase"] = json!(if self.result.is_some() {
            "finished"
        } else if self.started {
            "live"
        } else {
            "waiting"
        });
        v["result"] = json!(self.result);
        if seat == 0 {
            // Explicit allowlist. New fields in a private projection stay private.
            let mut public = json!({"spectator":true});
            for key in [
                "phase",
                "online",
                "round",
                "turn",
                "board",
                "home",
                "target",
                "score",
                "last",
                "firstSeat",
                "placing",
                "ready",
                "lengths",
                "prompt",
                "choices",
                "seconds",
                "answer",
                "result",
            ] {
                if let Some(value) = v.get(key) {
                    public[key] = value.clone()
                }
            }
            v["spectatorView"] = public;
        }
        Ok(v)
    }
    fn save(&self) -> RulesResult<Vec<u8>> {
        encode(self)
    }
    fn restore(bytes: &[u8]) -> RulesResult<Self> {
        decode(bytes)
    }
}
#[cfg(test)]
pub fn live(n: usize) -> Session {
    let mut s = Session::start(json!({"players":n,"seed":42})).unwrap();
    for i in 0..n {
        s.advance(1, 0, &[json!({"type":"presence","seat":i,"online":true})])
            .unwrap();
    }
    s
}
#[cfg(test)]
impl Session {
    pub fn play(&mut self, i: usize, c: usize) -> Option<Value> {
        let round = self.rules.round();
        let r = self
            .advance(
                self.now,
                0,
                &[json!({"type":"input","seat":i,"payload":{"round":round,"choice":c}})],
            )
            .unwrap();
        let saved = Self::restore(&self.save().unwrap()).unwrap();
        for i in 0..self.online.len() {
            assert_eq!(self.view(i as u32), saved.view(i as u32))
        }
        *self = saved;
        r
    }
}

#[test]
fn spectator_never_receives_private_fields() {
    let mut s = live(2);
    for choice in 0..=10 {
        s.play(0, choice);
        let view = s.view(0).unwrap();
        let public = &view["spectatorView"];
        assert_eq!(public["spectator"], true);
        for key in [
            "seat",
            "picked",
            "hand",
            "fleet",
            "answers",
            "order",
            "ships",
            "otherReady",
        ] {
            assert!(public.get(key).is_none(), "private field {key}");
        }
    }
}

#[test]
fn bot_finishes_with_only_human_commands_across_restore() {
    for seed in 0..12 {
        let mut s =
            Session::start(json!({"players":2,"seed":seed,"config":{"botSeat":1}})).unwrap();
        s.advance(
            1,
            0,
            &[
                json!({"type":"presence","seat":1,"online":true}),
                json!({"type":"presence","seat":0,"online":true}),
            ],
        )
        .unwrap();
        assert_eq!(s.view(0).unwrap()["botSeat"], 1);
        for _ in 0..70 {
            let before = s.rules.round();
            let start = if s.rules.project(0, 0)["placing"] == true {
                64
            } else {
                0
            };
            for choice in start..=64 {
                s.play(0, choice);
                if s.result.is_some() || s.rules.round() != before {
                    break;
                }
            }
            if s.result.is_some() {
                break;
            }
            assert_ne!(before, s.rules.round(), "stalled game");
        }
        assert!(s.result.is_some());
    }
}
