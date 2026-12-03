//! WebSocket frames for arena.protobuf.v1. Field numbers follow arena.proto.
use anyhow::{bail, ensure, Context, Result};
use prost::Message;
use serde_json::Value as Json;
use std::collections::BTreeMap;

pub const PROTOBUF: &str = "arena.protobuf.v1";
pub const JSON: &str = "arena.json.v1";
const KINDS: [&str; 10] = [
    "", "auth", "input", "leave", "state", "ack", "finished", "error", "signal", "reaction",
];

#[derive(Clone, PartialEq, Message)]
struct Value {
    #[prost(oneof = "Kind", tags = "1,2,3,4,5,6,7,8")]
    kind: Option<Kind>,
}
#[derive(Clone, PartialEq, prost::Oneof)]
enum Kind {
    #[prost(bool, tag = "1")]
    Null(bool),
    #[prost(bool, tag = "2")]
    Boolean(bool),
    #[prost(sint64, tag = "3")]
    Negative(i64),
    #[prost(uint64, tag = "4")]
    Unsigned(u64),
    #[prost(double, tag = "5")]
    Number(f64),
    #[prost(string, tag = "6")]
    Text(String),
    #[prost(message, tag = "7")]
    List(List),
    #[prost(message, tag = "8")]
    Object(Object),
}
#[derive(Clone, PartialEq, Message)]
struct List {
    #[prost(message, repeated, tag = "1")]
    values: Vec<Value>,
}
#[derive(Clone, PartialEq, Message)]
struct Object {
    #[prost(btree_map = "string,message", tag = "1")]
    fields: BTreeMap<String, Value>,
}
impl Value {
    fn from_json(v: &Json, depth: usize) -> Result<Self> {
        ensure!(depth <= 24, "value nested too deeply");
        let kind = match v {
            Json::Null => Kind::Null(true),
            Json::Bool(b) => Kind::Boolean(*b),
            Json::String(s) => Kind::Text(s.clone()),
            Json::Number(n) => {
                if let Some(u) = n.as_u64() {
                    Kind::Unsigned(u)
                } else if let Some(i) = n.as_i64() {
                    Kind::Negative(i)
                } else {
                    Kind::Number(n.as_f64().context("number")?)
                }
            }
            Json::Array(a) => Kind::List(List {
                values: a
                    .iter()
                    .map(|x| Self::from_json(x, depth + 1))
                    .collect::<Result<_>>()?,
            }),
            Json::Object(o) => Kind::Object(Object {
                fields: o
                    .iter()
                    .map(|(k, x)| Ok((k.clone(), Self::from_json(x, depth + 1)?)))
                    .collect::<Result<_>>()?,
            }),
        };
        Ok(Self { kind: Some(kind) })
    }
    fn json(self, depth: usize) -> Result<Json> {
        ensure!(depth <= 24, "value nested too deeply");
        Ok(match self.kind.context("missing value")? {
            Kind::Null(_) => Json::Null,
            Kind::Boolean(b) => b.into(),
            Kind::Text(s) => s.into(),
            Kind::Negative(i) => i.into(),
            Kind::Unsigned(u) => u.into(),
            Kind::Number(n) => serde_json::Number::from_f64(n)
                .context("non-finite")?
                .into(),
            Kind::List(a) => Json::Array(
                a.values
                    .into_iter()
                    .map(|v| v.json(depth + 1))
                    .collect::<Result<_>>()?,
            ),
            Kind::Object(o) => Json::Object(
                o.fields
                    .into_iter()
                    .map(|(k, v)| Ok((k, v.json(depth + 1)?)))
                    .collect::<Result<_>>()?,
            ),
        })
    }
}
trait Field: Sized {
    fn read(v: &Json) -> Result<Self>;
    fn write(self) -> Result<Json>;
}
impl Field for Value {
    fn read(v: &Json) -> Result<Self> {
        Self::from_json(v, 0)
    }
    fn write(self) -> Result<Json> {
        self.json(0)
    }
}
macro_rules! scalar {
    ($t:ty) => {
        impl Field for $t {
            fn read(v: &Json) -> Result<Self> {
                Ok(serde_json::from_value(v.clone())?)
            }
            fn write(self) -> Result<Json> {
                Ok(self.into())
            }
        }
    };
}
scalar!(String);
scalar!(bool);
scalar!(u64);
scalar!(u32);

macro_rules! frame {
 ($($field:ident:$ty:ty,$wire:ident,$tag:literal,$key:literal;)*)=>{
 #[derive(Clone,PartialEq,Message)]
 struct Frame{
 #[prost(int32,tag="1")] kind:i32,
 $(#[prost($wire,optional,tag=$tag)] $field:Option<$ty>,)*
 }
 pub fn encode(v:&Json)->Result<Vec<u8>>{
 let name=v["type"].as_str().context("missing frame type")?;
 let kind=KINDS.iter().position(|k|*k==name).context("unknown frame")? as i32;
 ensure!(kind>0,"unknown frame");
 Ok(Frame{kind,$($field:v.get($key).map(Field::read).transpose()?,)*}.encode_to_vec())
 }
 pub fn decode(bytes:&[u8])->Result<Json>{
 let frame=Frame::decode(bytes)?;
 let name=KINDS.get(frame.kind as usize).context("unknown frame")?;
 if name.is_empty(){bail!("unknown frame")}
 let mut v=serde_json::json!({"type":name});
 $(if let Some(field)=frame.$field{v[$key]=field.write()?;})*
 Ok(v)
 }
 }
}
frame! {
 match_id:String,string,"2","matchId";
 ticket:String,string,"3","ticket";
 protocol:u32,uint32,"4","protocol";
 seq:u64,uint64,"5","seq";
 payload:Value,message,"6","payload";
 tick:u64,uint64,"7","tick";
 ack:u64,uint64,"8","ack";
 view:Value,message,"9","view";
 result:Value,message,"10","result";
 status:String,string,"11","status";
 reason:String,string,"12","reason";
 game_id:String,string,"13","gameId";
 release:String,string,"14","release";
 score:Value,message,"15","score";
 code:String,string,"16","code";
 expected_seq:u64,uint64,"17","expectedSeq";
 seat:u32,uint32,"18","seat";
 team_only:bool,bool,"19","teamOnly";
 signal:String,string,"20","signal";
 emoji:String,string,"21","emoji";
}
