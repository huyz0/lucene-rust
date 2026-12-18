#![cfg(test)]
use super::*;
use crate::jmap::{JMap, Order};

#[test]
fn array_names_keep_dimensions_and_distinguish_script_and_java_names() {
    for (descriptor, name) in [
        ("Z", "boolean"),
        ("B", "byte"),
        ("S", "short"),
        ("C", "char"),
        ("I", "int"),
        ("J", "long"),
        ("F", "float"),
        ("D", "double"),
    ] {
        let ty = format!("[[{descriptor}");
        assert_eq!(canonical(&ty), format!("{name}[][]"));
        assert_eq!(java_canonical(&ty), format!("{name}[][]"));
    }
    let entry = "[[Ljava.util.Map$Entry;";
    assert_eq!(canonical(entry), "Map.Entry[][]");
    assert_eq!(java_canonical(entry), "java.util.Map.Entry[][]");
    assert_eq!(canonical(&format!("[L{DEF};")), "def[]");
    assert_eq!(canonical("custom.Pair$Left"), "custom.Pair.Left");
}

#[test]
fn reference_arrays_are_covariant_but_primitive_arrays_are_not_boxed() {
    for (component, parent) in [
        ("java.lang.Integer", "java.lang.Number"),
        ("java.lang.String", "java.lang.CharSequence"),
        ("java.util.ArrayList", "java.util.List"),
        ("java.util.LinkedList", "java.lang.Iterable"),
        ("java.util.LinkedHashMap", "java.util.Map"),
        ("java.util.Set", "java.util.Collection"),
        (
            "java.lang.ClassNotFoundException",
            "java.lang.ReflectiveOperationException",
        ),
        ("java.lang.ArithmeticException", "java.lang.Throwable"),
    ] {
        let a = Value::array(component, vec![]);
        assert!(instance_of(&a, &format!("[L{parent};")));
        assert!(instance_of(&a, "[Ljava.lang.Object;"));
        assert!(instance_of(&a, &format!("[L{DEF};")));
        assert!(!instance_of(&a, "[Ljava.util.TreeMap;"));
    }
    let ints = Value::array("int", vec![]);
    assert!(instance_of(&ints, "[I"));
    assert!(!instance_of(&ints, "[J"));
    assert!(!instance_of(&ints, "[Ljava.lang.Object;"));
    assert!(!instance_of(&ints, &format!("[L{DEF};")));
    assert!(instance_of(
        &Value::array("[I", vec![]),
        "[Ljava.lang.Object;"
    ));
}

#[test]
fn collection_interfaces_follow_runtime_kinds() {
    for (kind, interface) in [
        (ListKind::FixedSize, "java.util.RandomAccess"),
        (ListKind::LinkedList, "java.util.Deque"),
    ] {
        assert!(instance_of(&Value::list(kind, vec![]), interface));
    }
    let tree = Value::map(MapKind::TreeMap, JMap::new(Order::Sorted));
    assert!(instance_of(&tree, "java.util.NavigableMap"));
    let linked = Value::map(MapKind::LinkedHashMap, JMap::new(Order::Insertion));
    assert!(instance_of(&linked, "java.util.HashMap"));
    for (kind, order, interface) in [
        (SetKind::HashSet, Order::Hash, "java.util.AbstractSet"),
        (
            SetKind::LinkedHashSet,
            Order::Insertion,
            "java.util.HashSet",
        ),
        (SetKind::TreeSet, Order::Sorted, "java.util.SortedSet"),
    ] {
        let set = Value::set(kind, JMap::new(order));
        assert!(instance_of(&set, interface));
        assert!(!instance_of(&set, "java.util.List"));
    }
}

#[test]
fn java_long_cast_truncates_fractions_and_saturates_infinities() {
    assert_eq!(as_i64(&Value::Float(-2.75)), Some(-2));
    assert_eq!(as_i64(&Value::Double(f64::INFINITY)), Some(i64::MAX));
    assert_eq!(as_i64(&Value::Double(f64::NAN)), Some(0));
    assert_eq!(as_i64(&Value::Bool(true)), None);
}

#[test]
fn nested_array_casts_preserve_primitive_and_reference_boundaries() {
    let doubles = Value::array("[Ljava.lang.Double;", vec![]);
    assert!(instance_of(&doubles, &format!("[[L{DEF};")));
    assert!(instance_of(&doubles, "[[Ljava.lang.Number;"));
    assert!(!instance_of(&doubles, "[[Ljava.lang.String;"));
    let ints = Value::array("[I", vec![]);
    assert!(instance_of(&ints, "[[I"));
    assert!(!instance_of(&ints, "[[J"));
    assert!(!instance_of(&ints, &format!("[[L{DEF};")));
    assert!(instance_of(&ints, &format!("[L{DEF};")));
    assert!(instance_of(&ints, "[Ljava.lang.Cloneable;"));
    assert!(instance_of(&ints, "[Ljava.io.Serializable;"));
    assert!(!instance_of(&ints, "[Ljava.lang.Number;"));
}

#[test]
fn array_casts_include_interfaces_from_the_java_allowlist() {
    for (class, interface) in [
        ("java.lang.Boolean", "java.lang.Comparable"),
        ("java.util.HashSet", "java.util.Set"),
    ] {
        let array = Value::array(class, vec![]);
        assert!(instance_of(&array, &format!("[L{interface};")));
        let nested = Value::array(&format!("[L{class};"), vec![array]);
        assert!(instance_of(&nested, &format!("[[L{interface};")));
        assert!(!instance_of(&nested, "[[Ljava.lang.Number;"));
    }
}
