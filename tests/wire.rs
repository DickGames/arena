use arena_wire::Codec;
use serde_json::json;

#[test]
fn protoc_fixture_preserves_limits_and_reuses_round_until_reconnect() {
    let schema = json!({"type":"schema","matchId":"m","release":"r","wireSchema":serde_json::from_str::<serde_json::Value>(include_str!("../sdk/wire/fixture.json")).unwrap()});
    let mut sender = Codec::default();
    let mut receiver = Codec::default();
    let hello = sender.encode(&schema).unwrap();
    assert_eq!(receiver.decode(&hello).unwrap(), schema);
    assert!(sender.decode_client(&hello).is_err());
    let bytes = hex::decode(include_str!("../sdk/wire/state.hex").trim()).unwrap();
    let value = json!({"type":"state","matchId":"m","tick":u64::MAX,"ack":0,"view":{"low":i64::MIN,"high":u64::MAX,"speed":1.25,"cells":[null,0,300],"label":null,"ready":false,"scores":[0,1]}});
    assert_eq!(sender.encode(&value).unwrap(), bytes);
    assert_eq!(receiver.decode(&bytes).unwrap(), value);
    let motion = sender.encode(&value).unwrap();
    assert!(motion.len() < bytes.len());
    assert_eq!(receiver.decode(&motion).unwrap(), value);
    assert!(Codec::default().decode(&motion).is_err());
    assert!(receiver.decode(&bytes[..bytes.len() - 1]).is_err());
    sender.encode(&schema).unwrap();
    assert_eq!(sender.encode(&value).unwrap(), bytes);
    let input = json!({"type":"input","seq":1,"payload":{"choice":u64::MAX}});
    assert_eq!(
        sender
            .decode_client(&receiver.encode(&input).unwrap())
            .unwrap(),
        input
    );
}
#[test]
fn reject_inconsistent_release_schemas() {
    for bad in [
        json!({"a":[1,"uint32"],"b":[1,"bool"]}),
        json!({"x":[1,"Unknown"]}),
        json!({"x":[19000,"float"]}),
    ] {
        assert!(arena_wire::validate(&json!({"Input":bad,"View":{},"Result":{}})).is_err());
    }
}
