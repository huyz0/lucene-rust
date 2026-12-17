#![cfg(test)]
use super::*;

#[test]
fn compacting_tombstones_preserves_cached_order_and_live_key_lookups() {
    let mut map = JMap::new(Order::Insertion);
    for i in 0..64 {
        map.insert(Value::Int(i), Value::Long(i64::from(i)));
    }
    for i in 0..48 {
        map.remove(&Value::Int(i));
    }
    assert_eq!(map.keys().len(), 16);
    map.insert(Value::Int(0), Value::Long(99));
    assert_eq!(map.order(), Order::Insertion);
    assert_eq!(map.entries.len(), map.len());
    let keys: Vec<_> = map.keys().iter().map(crate::types::as_i64).collect();
    assert_eq!(keys, (48..64).chain([0]).map(Some).collect::<Vec<_>>());
    assert!(matches!(map.get(&Value::Int(0)), Some(Value::Long(99))));
    assert!(matches!(map.get(&Value::Int(48)), Some(Value::Long(48))));
    assert!(map.get(&Value::Int(47)).is_none());
}
