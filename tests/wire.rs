use arena_wire::{decode, encode};
use serde_json::json;

#[test]
fn protoc_fixture_is_lossless() {
    let bytes = hex::decode(include_str!("../sdk/wire/state.hex").trim()).unwrap();
    let value = json!({"type":"state","matchId":"m","tick":u64::MAX,"ack":0,"view":[i64::MIN,u64::MAX,1.25,null,false,{"x":"hi"}]});
    assert_eq!(decode(&bytes).unwrap(), value);
    assert_eq!(encode(&value).unwrap(), bytes);
    assert!(decode(&bytes[..bytes.len() - 1]).is_err());
    assert!(decode(&[]).is_err());
}
