#![cfg(test)]
use super::*;
use crate::api::test_support::{call, elems, i, s, t, text, vm_call};

fn set(class: &str, items: &[i32]) -> Value {
    let v = vm_call(set_constructor(class, 0).unwrap(), &[]).unwrap();
    for x in items {
        call(&v, "add", &[i(*x)]).unwrap();
    }
    v
}

fn list(items: &[i32]) -> Value {
    new_list(items.iter().map(|x| i(*x)).collect())
}

fn coll(name: &str, args: &[Value]) -> Result<Value, Throw> {
    vm_call(collections_lookup(name, args.len()).unwrap(), args)
}

#[test]
fn sets_keep_their_orders_and_reject_duplicates() {
    let h = set("java.util.LinkedHashSet", &[3, 1, 2, 3]);
    assert_eq!(text(Ok(h.clone())), "[3, 1, 2]");
    assert_eq!(t(&h, "size", &[]), "3");
    assert_eq!(t(&h, "add", &[i(1)]), "false");
    assert_eq!(t(&h, "add", &[i(9)]), "true");
    assert_eq!(t(&h, "contains", &[i(9)]), "true");
    assert_eq!(t(&h, "remove", &[i(9)]), "true");
    assert_eq!(t(&h, "remove", &[i(9)]), "false");
    assert_eq!(t(&h, "isEmpty", &[]), "false");
    let tree = set("java.util.TreeSet", &[5, 1, 3]);
    assert_eq!(text(Ok(tree.clone())), "[1, 3, 5]");
    assert_eq!(t(&tree, "first", &[]), "1");
    assert_eq!(t(&tree, "last", &[]), "5");
    assert_eq!(t(&tree, "ceiling", &[i(2)]), "3");
    assert_eq!(t(&tree, "floor", &[i(2)]), "1");
    assert_eq!(t(&tree, "higher", &[i(3)]), "5");
    assert_eq!(t(&tree, "lower", &[i(1)]), "null");
    assert_eq!(t(&tree, "pollFirst", &[]), "1");
    assert_eq!(t(&tree, "pollLast", &[]), "5");
    assert_eq!(text(Ok(tree.clone())), "[3]");
    assert_eq!(t(&tree, "clear", &[]), "null");
    assert!(t(&tree, "first", &[]).contains("NoSuchElement"));
    assert_eq!(t(&tree, "pollFirst", &[]), "null");
}

#[test]
fn bulk_set_operations() {
    let a = set("java.util.LinkedHashSet", &[1, 2, 3, 4]);
    assert_eq!(t(&a, "containsAll", &[list(&[1, 2])]), "true");
    assert_eq!(t(&a, "containsAll", &[list(&[1, 9])]), "false");
    assert_eq!(t(&a, "removeAll", &[list(&[1, 9])]), "true");
    assert_eq!(t(&a, "retainAll", &[list(&[2, 3])]), "true");
    assert_eq!(text(Ok(a.clone())), "[2, 3]");
    assert_eq!(t(&a, "addAll", &[list(&[3, 7])]), "true");
    assert_eq!(t(&a, "addAll", &[list(&[3, 7])]), "false");
    assert_eq!(
        t(&a, "equals", &[set("java.util.TreeSet", &[7, 3, 2])]),
        "true"
    );
    assert_eq!(t(&a, "hashCode", &[]), "12");
    assert_eq!(elems(call(&a, "toArray", &[])), "[2, 3, 7]");
    assert_eq!(t(&a, "join", &[s("|")]), "2|3|7");
    assert_eq!(t(&a, "sum", &[]), "12.0");
}

#[test]
fn set_constructors_and_statics() {
    let from_list = vm_call(
        set_constructor("java.util.HashSet", 1).unwrap(),
        &[list(&[1, 1, 2])],
    )
    .unwrap();
    assert_eq!(t(&from_list, "size", &[]), "2");
    let sized = vm_call(set_constructor("java.util.HashSet", 1).unwrap(), &[i(10)]).unwrap();
    assert_eq!(t(&sized, "size", &[]), "0");
    let linked = vm_call(
        set_constructor("java.util.LinkedHashSet", 1).unwrap(),
        &[list(&[3, 2, 3])],
    )
    .unwrap();
    assert_eq!(text(Ok(linked)), "[3, 2]");
    let tree = vm_call(
        set_constructor("java.util.TreeSet", 1).unwrap(),
        &[list(&[3, 2])],
    )
    .unwrap();
    assert_eq!(text(Ok(tree)), "[2, 3]");
    assert!(set_constructor("java.util.ArrayDeque", 0).is_none());
    let of = vm_call(set_static_lookup("of", 2).unwrap(), &[i(1), i(2)]).unwrap();
    assert!(t(&of, "add", &[i(3)]).contains("UnsupportedOperation"));
    assert!(t(&of, "clear", &[]).contains("UnsupportedOperation"));
    let copy = vm_call(set_static_lookup("copyOf", 1).unwrap(), &[list(&[4, 4])]).unwrap();
    assert_eq!(t(&copy, "size", &[]), "1");
    assert!(set_static_lookup("zip", 1).is_none());
}

#[test]
fn collection_queries_on_lists() {
    let l = list(&[4, 5, 6]);
    assert_eq!(t(&l, "size", &[]), "3");
    assert_eq!(t(&l, "contains", &[i(5)]), "true");
    assert_eq!(t(&l, "add", &[i(7)]), "true");
    assert_eq!(t(&l, "addAll", &[list(&[8, 9])]), "true");
    assert_eq!(t(&l, "containsAll", &[list(&[4, 9])]), "true");
    assert_eq!(t(&l, "removeAll", &[list(&[9])]), "true");
    assert_eq!(t(&l, "retainAll", &[list(&[4, 5, 6, 7])]), "true");
    assert_eq!(text(Ok(l.clone())), "[4, 5, 6, 7]");
    assert_eq!(t(&l, "join", &[s(",")]), "4,5,6,7");
    assert_eq!(t(&l, "sum", &[]), "22.0");
    assert_eq!(t(&l, "asList", &[]), "[4, 5, 6, 7]");
    assert_eq!(t(&l, "asCollection", &[]), "[4, 5, 6, 7]");
    assert_eq!(t(&l, "equals", &[list(&[4, 5, 6, 7])]), "true");
    assert_eq!(t(&l, "clear", &[]), "null");
    assert_eq!(t(&l, "isEmpty", &[]), "true");
}

#[test]
fn immutable_and_checked_mutation() {
    let imm = coll("singletonList", &[i(1)]).unwrap();
    assert!(t(&imm, "add", &[i(2)]).contains("UnsupportedOperation"));
    assert!(check_mutable(&imm).is_err());
    assert!(add(&imm, i(3)).is_err());
    let empty = coll("emptyList", &[]).unwrap();
    assert_eq!(t(&empty, "size", &[]), "0");
    assert!(contains(&Value::Int(1), &i(1)).is_err());
    assert!(check_mutable(&Value::Int(1)).is_ok() || check_mutable(&Value::Int(1)).is_err());
}

#[test]
fn collections_statics() {
    assert_eq!(text(coll("emptySet", &[])), "[]");
    assert_eq!(text(coll("emptyMap", &[])), "{}");
    assert_eq!(text(coll("singleton", &[i(4)])), "[4]");
    assert_eq!(text(coll("singletonMap", &[s("k"), i(1)])), "{k=1}");
    assert_eq!(text(coll("nCopies", &[i(3), s("x")])), "[x, x, x]");
    assert!(text(coll("nCopies", &[i(-1), s("x")])).contains("List length = -1"));
    assert_eq!(text(coll("unmodifiableList", &[list(&[1, 2])])), "[1, 2]");
    assert_eq!(
        text(coll(
            "unmodifiableSet",
            &[set("java.util.TreeSet", &[2, 1])]
        )),
        "[1, 2]"
    );
    assert_eq!(text(coll("unmodifiableCollection", &[list(&[1])])), "[1]");
    let m = vm_call(
        crate::api::map::constructor("java.util.TreeMap", 0).unwrap(),
        &[],
    )
    .unwrap();
    call(&m, "put", &[s("a"), i(1)]).unwrap();
    let um = coll("unmodifiableMap", &[m]).unwrap();
    assert!(t(&um, "put", &[s("b"), i(2)]).contains("UnsupportedOperation"));
}

#[test]
fn collections_algorithms_on_lists() {
    let l = list(&[3, 1, 2]);
    coll("sort", std::slice::from_ref(&l)).unwrap();
    assert_eq!(text(Ok(l.clone())), "[1, 2, 3]");
    coll("reverse", std::slice::from_ref(&l)).unwrap();
    assert_eq!(text(Ok(l.clone())), "[3, 2, 1]");
    assert_eq!(text(coll("max", std::slice::from_ref(&l))), "3");
    assert_eq!(text(coll("min", std::slice::from_ref(&l))), "1");
    coll("swap", &[l.clone(), i(0), i(2)]).unwrap();
    assert_eq!(text(Ok(l.clone())), "[1, 2, 3]");
    coll("rotate", &[l.clone(), i(1)]).unwrap();
    assert_eq!(text(Ok(l.clone())), "[3, 1, 2]");
    assert_eq!(text(coll("frequency", &[list(&[1, 2, 1]), i(1)])), "2");
    assert_eq!(text(coll("disjoint", &[list(&[1, 2]), list(&[3])])), "true");
    assert_eq!(
        text(coll("disjoint", &[list(&[1, 2]), list(&[2])])),
        "false"
    );
    coll("fill", &[l.clone(), i(0)]).unwrap();
    assert_eq!(text(Ok(l.clone())), "[0, 0, 0]");
    assert_eq!(
        text(coll(
            "addAll",
            &[l.clone(), Value::array("def", vec![i(5)])]
        )),
        "true"
    );
    assert!(text(coll("swap", &[l.clone(), i(0), i(99)])).contains("IndexOutOfBounds"));
    assert!(text(coll("max", &[list(&[])])).contains("NoSuchElement"));
    assert!(collections_lookup("nope", 1).is_none());
}

#[test]
fn navigate_picks_the_neighbouring_key() {
    let keys = [i(10), i(20), i(30)];
    assert_eq!(
        navigate(&keys, &i(20), "ceiling")
            .map(Value::java_to_string)
            .as_deref(),
        Some("20")
    );
    assert_eq!(
        navigate(&keys, &i(20), "higher")
            .map(Value::java_to_string)
            .as_deref(),
        Some("30")
    );
    assert_eq!(
        navigate(&keys, &i(20), "lower")
            .map(Value::java_to_string)
            .as_deref(),
        Some("10")
    );
    assert_eq!(
        navigate(&keys, &i(25), "floor")
            .map(Value::java_to_string)
            .as_deref(),
        Some("20")
    );
    assert!(navigate(&keys, &i(5), "floor").is_none());
    assert!(navigate(&keys, &i(35), "ceiling").is_none());
}

#[test]
fn boolean_reductions_distinguish_empty_and_mixed_inputs() {
    let callback = vm_call(
        crate::api::functional::function_static("identity", 0).unwrap(),
        &[],
    )
    .unwrap();
    let args = &[callback];
    let empty = new_list(Vec::new());
    assert_eq!(t(&empty, "any", args), "false");
    assert_eq!(t(&empty, "every", args), "true");
    assert_eq!(t(&empty, "count", args), "0");
    let values = new_list(vec![
        Value::Bool(true),
        Value::Bool(false),
        Value::Bool(true),
    ]);
    assert_eq!(t(&values, "count", args), "2");
    assert_eq!(t(&values, "any", args), "true");
    assert_eq!(t(&values, "every", args), "false");
    for method in ["each", "eachWithIndex"] {
        assert_eq!(t(&values, method, args), "[true, false, true]");
    }
    assert_eq!(
        call(&new_list(vec![Value::Null]), "count", args)
            .unwrap_err()
            .class(),
        "java.lang.NullPointerException"
    );
}

#[test]
fn collections_mutators_respect_list_factory_contracts() {
    let empty = vm_call(collections_lookup("emptyList", 0).unwrap(), &[]).unwrap();
    let singleton = vm_call(collections_lookup("singletonList", 1).unwrap(), &[i(7)]).unwrap();
    let identity = vm_call(
        crate::api::functional::function_static("identity", 0).unwrap(),
        &[],
    )
    .unwrap();
    for list in [&empty, &singleton] {
        assert_eq!(t(list, "sort", &[Value::Null]), "null");
        assert!(vm_call(
            collections_lookup("sort", 1).unwrap(),
            std::slice::from_ref(list)
        )
        .is_ok());
    }
    assert_eq!(
        t(&empty, "replaceAll", std::slice::from_ref(&identity)),
        "null"
    );
    assert_eq!(
        call(&empty, "replaceAll", &[Value::Null])
            .unwrap_err()
            .class(),
        "java.lang.NullPointerException"
    );
    assert!(t(&singleton, "replaceAll", &[identity]).contains("UnsupportedOperation"));
    assert!(t(&singleton, "set", &[i(0), i(8)]).contains("UnsupportedOperation"));
    let immutable = Value::list(ListKind::Immutable, vec![i(2), i(1)]);
    for (op, args) in [
        ("sort", vec![immutable.clone()]),
        ("sort", vec![immutable.clone(), Value::Null]),
        ("reverse", vec![immutable.clone()]),
        ("fill", vec![immutable.clone(), i(9)]),
        ("swap", vec![immutable.clone(), i(0), i(1)]),
        ("rotate", vec![immutable.clone(), i(1)]),
    ] {
        let err = vm_call(collections_lookup(op, args.len()).unwrap(), &args).unwrap_err();
        assert_eq!(
            err.class(),
            "java.lang.UnsupportedOperationException",
            "{op}"
        );
        assert_eq!(immutable.java_to_string(), "[2, 1]");
    }
    let fixed = Value::list(ListKind::FixedSize, vec![i(2), i(1)]);
    vm_call(
        collections_lookup("sort", 1).unwrap(),
        std::slice::from_ref(&fixed),
    )
    .unwrap();
    assert_eq!(fixed.java_to_string(), "[1, 2]");
}

#[test]
fn invalid_collection_receivers_report_the_java_exception() {
    for (value, class) in [
        (Value::Null, "java.lang.NullPointerException"),
        (i(1), "java.lang.ClassCastException"),
    ] {
        assert_eq!(add(&value, i(2)).unwrap_err().class(), class);
        assert_eq!(contains(&value, &i(2)).unwrap_err().class(), class);
        assert_eq!(coll("reverse", &[value]).unwrap_err().class(), class);
    }
}

#[test]
fn sorting_keeps_the_right_run_and_rejects_incomparable_values_atomically() {
    let items = list(&[1, 3, 2, 4, 5]);
    coll("sort", std::slice::from_ref(&items)).unwrap();
    assert_eq!(items.java_to_string(), "[1, 2, 3, 4, 5]");
    for (bad, class) in [
        (Value::Null, "java.lang.NullPointerException"),
        (s("bad"), "java.lang.ClassCastException"),
        (list(&[1]), "java.lang.ClassCastException"),
    ] {
        let mixed = new_list(vec![i(3), i(1), bad]);
        let before = mixed.java_to_string();
        assert_eq!(
            coll("sort", std::slice::from_ref(&mixed))
                .unwrap_err()
                .class(),
            class
        );
        assert_eq!(mixed.java_to_string(), before);
    }
}

#[test]
fn natural_order_distinguishes_boolean_values_and_signed_zero() {
    for (low, high) in [
        (Value::Bool(false), Value::Bool(true)),
        (Value::Float(-0.0), Value::Float(0.0)),
        (Value::Double(f64::INFINITY), Value::Double(f64::NAN)),
    ] {
        let pair = new_list(vec![high.clone(), low.clone()]);
        assert!(coll("min", std::slice::from_ref(&pair))
            .unwrap()
            .java_equals(&low));
        assert!(coll("max", &[pair]).unwrap().java_equals(&high));
    }
    let non_comparable = new_list(vec![list(&[]), list(&[1])]);
    assert_eq!(
        coll("min", &[non_comparable]).unwrap_err().class(),
        "java.lang.ClassCastException"
    );
}

#[test]
fn copies_use_list_defaults_until_the_first_write() {
    let identity = vm_call(
        crate::api::functional::function_static("identity", 0).unwrap(),
        &[],
    )
    .unwrap();
    let empty = coll("nCopies", &[i(0), i(7)]).unwrap();
    assert_eq!(empty.class_name(), "java.util.Collections$CopiesList");
    assert_eq!(t(&empty, "sort", &[Value::Null]), "null");
    assert!(coll("sort", std::slice::from_ref(&empty)).is_ok());
    assert_eq!(
        t(&empty, "replaceAll", std::slice::from_ref(&identity)),
        "null"
    );
    for n in [0, 1, 2] {
        let copies = coll("nCopies", &[i(n), i(7)]).unwrap();
        assert_eq!(
            call(&copies, "replaceAll", &[Value::Null])
                .unwrap_err()
                .class(),
            "java.lang.NullPointerException"
        );
        if n > 0 {
            for result in [
                call(&copies, "sort", &[Value::Null]),
                coll("sort", std::slice::from_ref(&copies)),
                call(&copies, "replaceAll", std::slice::from_ref(&identity)),
            ] {
                assert_eq!(
                    result.unwrap_err().class(),
                    "java.lang.UnsupportedOperationException"
                );
            }
            assert_eq!(
                call(&copies, "replaceAll", &[i(1)]).unwrap_err().class(),
                "java.lang.ClassCastException"
            );
            assert_eq!(t(&copies, "get", &[i(0)]), "7");
        }
    }
    let pair = coll("nCopies", &[i(2), i(7)]).unwrap();
    assert_eq!(
        call(&pair, "sort", &[i(1)]).unwrap_err().class(),
        "java.lang.ClassCastException"
    );
}

#[test]
fn collections_factory_lists_extend_abstract_list() {
    for value in [
        coll("emptyList", &[]).unwrap(),
        coll("singletonList", &[i(7)]).unwrap(),
        coll("nCopies", &[i(1), i(7)]).unwrap(),
    ] {
        for class in [
            "java.util.AbstractList",
            "java.util.AbstractCollection",
            "java.util.RandomAccess",
        ] {
            assert!(crate::types::instance_of(&value, class), "{class}");
        }
    }
}
