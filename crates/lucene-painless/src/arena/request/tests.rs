use std::cell::RefCell;
use std::rc::Rc;

use crate::api::map::MapEntry;
use crate::arena::{self, with_request, RequestLimits};
use crate::jmap::{JMap, Order};
use crate::object::downcast;
use crate::value::{ListKind, MapKind, SetKind, Value};

#[test]
fn request_releases_mutable_edges_even_after_the_last_external_reference_is_gone() {
    let (list, map, set, array, entry) = with_request(RequestLimits::DEFAULT, || {
        let list = Value::list(ListKind::ArrayList, Vec::new());
        let map = Value::map(MapKind::HashMap, JMap::with_capacity(Order::Hash, 0));
        let set = Value::set(SetKind::HashSet, JMap::with_capacity(Order::Hash, 0));
        let array = Value::array("java.lang.Object", vec![Value::Null]);
        let entry = Value::object(MapEntry {
            key: Value::Null,
            value: RefCell::new(Value::Null),
            map: None,
        });
        let (Value::List(l), Value::Map(m), Value::Set(s), Value::Array(a), Value::Object(e)) =
            (&list, &map, &set, &array, &entry)
        else {
            panic!("value constructors must return their named variants")
        };
        l.borrow_mut().items.push(map.clone());
        m.borrow_mut().map.insert(Value::Int(1), set.clone());
        s.borrow_mut().map.insert(Value::Int(2), array.clone());
        a.borrow_mut().items[0] = entry.clone();
        downcast::<MapEntry>(&entry)
            .expect("entry type")
            .value
            .replace(list.clone());
        // None of these values can be freed by ordinary reference counting
        // until the scope has cleared its temporary objects' mutable links.
        (
            Rc::downgrade(l),
            Rc::downgrade(m),
            Rc::downgrade(s),
            Rc::downgrade(a),
            Rc::downgrade(e),
        )
    });

    assert!(list.upgrade().is_none());
    assert!(map.upgrade().is_none());
    assert!(set.upgrade().is_none());
    assert!(array.upgrade().is_none());
    assert!(entry.upgrade().is_none());
}

#[test]
fn request_limits_and_counters_survive_vm_begin_and_nested_requests() {
    let limits = RequestLimits {
        invocation_bytes: 513,
        value_bytes: 211,
        ir_nodes: 19,
        statements: 7,
        search_statements: 11,
    };
    let previous = RequestLimits::current();
    with_request(limits, || {
        assert_eq!(RequestLimits::current(), limits);
        arena::charge(200);
        arena::step(3).expect("within the statement limit");
        arena::begin();
        arena::begin_steps();
        assert_eq!(arena::used(), 200);
        assert_eq!(arena::steps(), 3);

        with_request(RequestLimits::DEFAULT, || {
            assert_eq!(RequestLimits::current(), RequestLimits::DEFAULT);
            assert_eq!(arena::steps(), 0);
            assert_eq!(arena::used(), 0);
            let _ = Value::list(ListKind::ArrayList, Vec::new());
            assert_ne!(arena::used(), 0, "tracking the allocation is charged");
        });
        assert_eq!(RequestLimits::current(), limits);
        assert_eq!(arena::steps(), 3);
        assert_eq!(arena::used(), 200);
        arena::charge(212);
        assert!(arena::check().is_err(), "the value limit did not increase");
        assert!(
            arena::step(5).is_err(),
            "the statement limit did not increase"
        );
    });
    assert_eq!(RequestLimits::current(), previous);
}

#[test]
fn nested_object_text_keeps_one_limit_and_does_not_append_oversized_values() {
    let regular = with_request(RequestLimits::DEFAULT, || {
        let values = Value::list(ListKind::ArrayList, vec![Value::Int(3), Value::str("test")]);
        let entry = Value::object(MapEntry {
            key: Value::str("items"),
            value: RefCell::new(values),
            map: None,
        });
        let actual = entry.java_to_string();
        arena::check().expect("rendered within the request budget");
        actual
    });
    assert_eq!(regular, "items=[3, test]");

    let limits = RequestLimits {
        value_bytes: 6,
        ..RequestLimits::DEFAULT
    };
    let value = Value::str("1234567");
    let actual = with_request(limits, || {
        let mut output = String::from("=");
        value.write_java(&mut output, 0);
        assert!(
            arena::check().is_err(),
            "the string exceeds the result limit"
        );
        output
    });
    assert_eq!(actual, "=");
}

#[test]
fn scopes_bound_recursive_equality_hashing_and_object_rendering() {
    fn cycle() -> Value {
        let entry = Value::object(MapEntry {
            key: Value::Null,
            value: RefCell::new(Value::Null),
            map: None,
        });
        downcast::<MapEntry>(&entry)
            .expect("entry type")
            .value
            .replace(entry.clone());
        entry
    }
    with_request(RequestLimits::DEFAULT, || {
        let value = cycle();
        let text = value.java_to_string();
        assert!(text.len() <= RequestLimits::DEFAULT.value_bytes);
        assert!(
            arena::check().is_err(),
            "recursive object formatting hit the shared depth bound"
        );
    });
    with_request(RequestLimits::DEFAULT, || {
        let value = cycle();
        let _ = value.java_hash();
        assert!(
            arena::check().is_err(),
            "recursive object hashing is bounded"
        );
    });
    with_request(RequestLimits::DEFAULT, || {
        let a = cycle();
        let b = cycle();
        assert!(!a.java_equals(&b));
        assert!(
            arena::check().is_err(),
            "recursive object equality is bounded"
        );
    });
}

#[test]
fn only_unlimited_request_caps_fall_back_to_defaults() {
    let limits = RequestLimits {
        invocation_bytes: usize::MAX,
        value_bytes: 11,
        ir_nodes: usize::MAX,
        statements: 7,
        search_statements: u64::MAX,
    };
    assert_eq!(
        limits.with_finite_defaults(),
        RequestLimits {
            value_bytes: 11,
            statements: 7,
            ..RequestLimits::DEFAULT
        },
    );
}

#[test]
fn an_unwind_releases_the_script_cycle_and_restores_the_outer_budget() {
    let outer = RequestLimits {
        value_bytes: 119,
        ..RequestLimits::DEFAULT
    };
    with_request(outer, || {
        arena::charge(11);
        let watched = RefCell::new(None);
        let unwound = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
            with_request(RequestLimits::DEFAULT, || {
                let value = Value::list(ListKind::ArrayList, Vec::new());
                let Value::List(list) = &value else {
                    panic!("list constructor returned another variant");
                };
                watched.replace(Some(Rc::downgrade(list)));
                list.borrow_mut().items.push(value.clone());
                panic!("unwind through the nested request");
            });
        }));
        assert!(unwound.is_err());
        assert!(watched.into_inner().expect("witness").upgrade().is_none());
        assert_eq!(RequestLimits::current(), outer);
        assert_eq!(arena::used(), 11);
    });
}

#[test]
fn request_text_keeps_java_formatting_for_nested_values() {
    use crate::api::doc::{DocKind, DocValues};
    with_request(RequestLimits::DEFAULT, || {
        let mut set = JMap::new(Order::Insertion);
        set.insert(Value::Byte(-1), Value::Null);
        set.insert(Value::Short(300), Value::Null);
        let mut map = JMap::new(Order::Insertion);
        map.insert(Value::str("ids"), Value::set(SetKind::LinkedHashSet, set));
        map.insert(
            Value::str("scores"),
            DocValues::value(
                DocKind::Doubles,
                vec![Value::Double(-0.0), Value::Double(2.5)],
            ),
        );
        let nested = Value::list(
            ListKind::FixedSize,
            vec![
                Value::Long(4),
                Value::Char(65),
                Value::Float(3.5),
                Value::map(MapKind::LinkedHashMap, map),
            ],
        );
        assert_eq!(
            nested.java_to_string(),
            "[4, A, 3.5, {ids=[-1, 300], scores=[-0.0, 2.5]}]"
        );
        let array = Value::array("int", vec![Value::Int(1)]);
        assert_eq!(
            array.java_to_string(),
            format!("[I@{:x}", array.java_hash())
        );
        arena::check().unwrap();
    });
}
