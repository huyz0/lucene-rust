#![cfg(test)]
use super::test_support::{call, vm_call};
use super::*;

#[test]
fn resolution_expands_known_names_only() {
    for (name, class) in [
        ("StrictMath", "java.lang.StrictMath"),
        ("Instant", "java.time.Instant"),
        ("ChronoUnit", "java.time.temporal.ChronoUnit"),
        ("Map", "java.util.Map"),
        ("example.Map", "example.Map"),
        ("UserClass", "UserClass"),
    ] {
        assert_eq!(resolve_class(name), class);
    }
    let identity = static_method("java.util.function.Function", "identity", 0).unwrap();
    let function = vm_call(identity, &[]).unwrap();
    assert!(matches!(
        call(&function, "apply", &[Value::Int(42)]).unwrap(),
        Value::Int(42)
    ));
}

#[test]
fn static_fields_preserve_java_types_and_extreme_values() {
    for (class, min, max) in [
        ("Byte", Value::Byte(i8::MIN), Value::Byte(i8::MAX)),
        ("Short", Value::Short(i16::MIN), Value::Short(i16::MAX)),
        ("Integer", Value::Int(i32::MIN), Value::Int(i32::MAX)),
        ("Long", Value::Long(i64::MIN), Value::Long(i64::MAX)),
        ("Character", Value::Char(0), Value::Char(u16::MAX)),
        (
            "Float",
            Value::Float(f32::from_bits(1)),
            Value::Float(f32::MAX),
        ),
        (
            "Double",
            Value::Double(f64::from_bits(1)),
            Value::Double(f64::MAX),
        ),
    ] {
        let class = resolve_class(class);
        for (field, expected) in [("MIN_VALUE", min), ("MAX_VALUE", max)] {
            assert!(
                static_field(&class, field).unwrap().java_equals(&expected),
                "{class}.{field}"
            );
        }
    }
    for class in ["java.lang.Float", "java.lang.Double"] {
        let field = |name| as_f64(&static_field(class, name).unwrap()).unwrap();
        assert!(field("NaN").is_nan());
        assert_eq!(field("POSITIVE_INFINITY"), f64::INFINITY);
        assert_eq!(field("NEGATIVE_INFINITY"), f64::NEG_INFINITY);
    }
    assert!(matches!(
        static_field("java.lang.Boolean", "FALSE"),
        Some(Value::Bool(false))
    ));
    assert_eq!(
        as_f64(&static_field("java.lang.Math", "PI").unwrap()),
        Some(std::f64::consts::PI)
    );
    assert_eq!(
        as_f64(&static_field("java.lang.Math", "E").unwrap()),
        Some(std::f64::consts::E)
    );
}

#[test]
fn argument_conversion_distinguishes_null_wrong_types_and_builders() {
    for e in [
        bool_arg(&Value::Null).unwrap_err(),
        double_arg(&Value::Null).unwrap_err(),
        str_arg(&Value::Null).unwrap_err(),
    ] {
        assert_eq!(e.class(), "java.lang.NullPointerException");
    }
    for e in [
        bool_arg(&Value::Int(1)).unwrap_err(),
        double_arg(&Value::Bool(true)).unwrap_err(),
        str_arg(&Value::Int(1)).unwrap_err(),
    ] {
        assert_eq!(e.class(), "java.lang.ClassCastException");
    }
    let builder = vm_call(
        constructor("java.lang.StringBuilder", 1).unwrap(),
        &[Value::str("before")],
    )
    .unwrap();
    let snapshot = str_arg(&builder).unwrap();
    call(&builder, "append", &[Value::str("!")]).unwrap();
    assert_eq!(&*snapshot, "before");
    assert_eq!(&*str_arg(&builder).unwrap(), "before!");
}

#[test]
fn empty_collection_constants_reject_mutation() {
    let list = static_field("java.util.Collections", "EMPTY_LIST").unwrap();
    let map = static_field("java.util.Collections", "EMPTY_MAP").unwrap();
    for e in [
        call(&list, "add", &[Value::Int(3)]).unwrap_err(),
        call(&map, "put", &[Value::Int(1), Value::Int(2)]).unwrap_err(),
    ] {
        assert_eq!(e.class(), "java.lang.UnsupportedOperationException");
    }
}

#[test]
fn dynamic_properties_use_map_keys_or_checked_list_indices() {
    use crate::jmap::{JMap, Order};
    use crate::value::{ListKind, MapKind};
    vm_call(
        |vm, _| {
            let map = Value::map(MapKind::LinkedHashMap, JMap::new(Order::Insertion));
            for name in [
                "",
                "étiquette",
                "a_property_name_longer_than_the_fixed_getter_buffer",
            ] {
                dynamic::store_dot(vm, &map, name, &Value::Int(42))?;
                assert!(matches!(
                    dynamic::load_field(vm, &map, name)?,
                    Value::Int(42)
                ));
            }
            let list = Value::list(ListKind::ArrayList, vec![Value::Null]);
            dynamic::store_dot(vm, &list, "0", &Value::Int(7))?;
            assert!(matches!(dynamic::load_dot(vm, &list, "0")?, Value::Int(7)));
            for (receiver, name) in [(list, "wrong"), (Value::Int(4), "unknown")] {
                for err in [
                    dynamic::load_dot(vm, &receiver, name).unwrap_err(),
                    dynamic::store_dot(vm, &receiver, name, &Value::Null).unwrap_err(),
                ] {
                    assert_eq!(err.class(), "java.lang.IllegalArgumentException");
                    assert!(err.message().unwrap().contains(name));
                }
            }
            Ok(Value::Null)
        },
        &[],
    )
    .unwrap();
}

#[test]
fn dynamic_access_rejects_null_and_scalar_receivers() {
    vm_call(
        |vm, _| {
            let null = Value::Null;
            for err in [
                dynamic::try_call(vm, &null, "size", &[])
                    .unwrap()
                    .unwrap_err(),
                dynamic::load_dot(vm, &null, "x").unwrap_err(),
                dynamic::store_dot(vm, &null, "x", &null).unwrap_err(),
            ] {
                assert_eq!(err.class(), "java.lang.NullPointerException");
            }
            for (recv, class) in [
                (null, "java.lang.NullPointerException"),
                (Value::Int(5), "java.lang.IllegalArgumentException"),
            ] {
                let args = [recv, Value::Int(0), Value::Int(1)];
                assert_eq!(
                    dynamic::brace_load(vm, &args[..2]).unwrap_err().class(),
                    class
                );
                assert_eq!(dynamic::brace_store(vm, &args).unwrap_err().class(), class);
            }
            Ok(Value::Null)
        },
        &[],
    )
    .unwrap();
}

#[test]
fn dynamic_doc_values_are_read_only_lists_with_negative_indices() {
    use doc::{DocKind, DocLookup, DocValues, DOC_LOOKUP_CLASS};
    let lookup = Value::object(DocLookup);
    assert_eq!(lookup.class_name(), DOC_LOOKUP_CLASS);
    assert!(crate::types::instance_of(&lookup, "java.util.Map"));
    for method in ["get", "containsKey"] {
        assert_eq!(
            call(&lookup, method, &[Value::Int(1)]).unwrap_err().class(),
            "java.lang.ClassCastException"
        );
    }
    assert_eq!(
        call(&lookup, "get", &[Value::Null]).unwrap_err().class(),
        "java.lang.NullPointerException"
    );
    assert_eq!(call(&lookup, "size", &[]).unwrap_err().class(), UNSUPPORTED);
    let vals = DocValues::with_stale(
        DocKind::Longs,
        vec![Value::Long(7), Value::Long(12)],
        vec![Value::Long(99)],
    );
    let same = DocValues::value(DocKind::Longs, vec![Value::Long(7), Value::Long(12)]);
    assert!(vals.java_equals(&same));
    assert_eq!(vals.java_hash(), same.java_hash());
    assert!(!vals.java_equals(&lookup));
    assert_eq!(vals.java_to_string(), "[7, 12]");
    assert_eq!(
        call(&vals, "clear", &[]).unwrap_err().class(),
        "java.lang.UnsupportedOperationException"
    );
    vm_call(
        |vm, a| {
            let vals = &a[0];
            let lookup = &a[1];
            let index = dynamic::flip_index(vm, &[vals.clone(), Value::Long(-1)])?;
            assert!(matches!(index, Value::Int(1)));
            assert!(matches!(
                dynamic::brace_load(vm, &[vals.clone(), index])?,
                Value::Long(12)
            ));
            assert!(matches!(dynamic::load_dot(vm, vals, "0")?, Value::Long(7)));
            for err in [
                dynamic::brace_store(vm, &[vals.clone(), Value::Int(0), Value::Long(3)])
                    .unwrap_err(),
                dynamic::store_dot(vm, vals, "1", &Value::Long(3)).unwrap_err(),
            ] {
                assert_eq!(err.class(), "java.lang.UnsupportedOperationException");
            }
            for err in [
                dynamic::brace_store(vm, &[lookup.clone(), Value::str("f"), Value::Long(3)])
                    .unwrap_err(),
                dynamic::store_dot(vm, lookup, "f", &Value::Long(3)).unwrap_err(),
                dynamic::load_dot(vm, lookup, "f").unwrap_err(),
            ] {
                assert_eq!(err.class(), UNSUPPORTED);
            }
            Ok(Value::Null)
        },
        &[vals, lookup],
    )
    .unwrap();
}

#[test]
fn dates_check_the_document_count_before_accessing_a_reused_slot() {
    use doc::{DocKind, DocValues};
    let dates = DocValues::with_stale(DocKind::Dates, vec![Value::Long(10)], vec![Value::Long(20)]);
    for (index, class) in [
        (-1, "java.lang.ArrayIndexOutOfBoundsException"),
        (1, "java.lang.IndexOutOfBoundsException"),
    ] {
        assert_eq!(
            call(&dates, "get", &[Value::Int(index)])
                .unwrap_err()
                .class(),
            class
        );
    }
}

#[test]
fn joining_collectors_keep_empty_prefixes_suffixes_and_delimiters() {
    let collectors = "java.util.stream.Collectors";
    for (args, expected) in [
        (vec![], "ab"),
        (vec![Value::str(",")], "a,b"),
        (
            vec![Value::str("|"), Value::str("<"), Value::str(">")],
            "<a|b>",
        ),
    ] {
        let collector = vm_call(
            static_method(collectors, "joining", args.len()).unwrap(),
            &args,
        )
        .unwrap();
        assert_eq!(collector.class_name(), "java.util.stream.Collector");
        let values = stream::of(vec![Value::str("a"), Value::str("b")]);
        assert_eq!(
            test_support::elems(call(&values, "collect", &[collector])),
            expected
        );
    }
    assert!(static_method(collectors, "joining", 2).is_none());
    assert!(stream::static_lookup("java.util.List", "joining", 0).is_none());
    let set = vm_call(static_method(collectors, "toSet", 0).unwrap(), &[]).unwrap();
    let values = stream::of(vec![Value::Int(3), Value::Int(3)]);
    assert_eq!(
        call(&values, "collect", &[set]).unwrap().java_to_string(),
        "[3]"
    );
}

#[test]
fn primitive_stream_widening_controls_array_component_and_sum() {
    let ints = || stream::of_ints(vec![Value::Int(i32::MAX), Value::Int(1)]);
    for (stage, descriptor, class) in [
        ("asLongStream", "[J", "java.util.stream.LongStream"),
        ("asDoubleStream", "[D", "java.util.stream.DoubleStream"),
    ] {
        let widened = call(&ints(), stage, &[]).unwrap();
        assert_eq!(widened.class_name(), class);
        assert_eq!(
            call(&widened, "toArray", &[]).unwrap().class_name(),
            descriptor
        );
        let widened = call(&ints(), stage, &[]).unwrap();
        assert_eq!(
            as_f64(&call(&widened, "sum", &[]).unwrap()),
            Some(2147483648.0)
        );
    }
    assert_eq!(call(&ints(), "toArray", &[]).unwrap().class_name(), "[I");
    let boxed = call(&ints(), "boxed", &[]).unwrap();
    assert_eq!(boxed.class_name(), "java.util.stream.Stream");
    assert_eq!(
        call(&boxed, "toArray", &[]).unwrap().class_name(),
        "[Ljava.lang.Object;"
    );
}

#[test]
fn invalid_stream_stages_leave_source_usable_and_null_results_throw() {
    let source = stream::of(vec![Value::Null]);
    for name in ["limit", "skip"] {
        assert_eq!(
            call(&source, name, &[Value::Int(-1)]).unwrap_err().class(),
            "java.lang.IllegalArgumentException"
        );
    }
    assert_eq!(
        call(&source, "findFirst", &[]).unwrap_err().class(),
        "java.lang.NullPointerException"
    );
    assert_eq!(
        call(&stream::of(vec![]), "collect", &[Value::Null])
            .unwrap_err()
            .class(),
        "java.lang.NullPointerException"
    );
    let identity = vm_call(
        static_method("java.util.function.Function", "identity", 0).unwrap(),
        &[],
    )
    .unwrap();
    let source = stream::of(vec![Value::Int(2), Value::Int(3)]);
    let mapped = call(&source, "mapToDouble", std::slice::from_ref(&identity)).unwrap();
    let objects = call(&mapped, "mapToObj", std::slice::from_ref(&identity)).unwrap();
    assert!(call(&objects, "forEach", &[identity]).unwrap().is_null());
}

#[test]
fn collectors_use_object_identity_and_default_request_text() {
    use crate::arena::{with_request, RequestLimits};
    use crate::object::downcast_rc;
    with_request(RequestLimits::DEFAULT, || {
        let make = || {
            vm_call(
                static_method("java.util.stream.Collectors", "toList", 0).unwrap(),
                &[],
            )
            .unwrap()
        };
        let collector = make();
        let other = make();
        assert!(!collector.java_equals(&other));
        assert!(crate::types::instance_of(
            &collector,
            "java.util.stream.Collector"
        ));
        assert_eq!(crate::compare::natural(&collector, &other), None);
        assert_eq!(
            collector.java_to_string(),
            format!("java.util.stream.Collector@{:x}", collector.java_hash())
        );
        assert_eq!(
            call(&collector, "collect", &[]).unwrap_err().class(),
            "java.lang.IllegalArgumentException"
        );
        assert!(downcast_rc::<doc::DocLookup>(&collector).is_none());
        let lookup = Value::object(doc::DocLookup);
        let host = downcast_rc::<doc::DocLookup>(&lookup).unwrap();
        assert!(Value::Object(host).java_equals(&lookup));
    });
}
