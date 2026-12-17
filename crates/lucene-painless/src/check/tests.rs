#![cfg(test)]
//! Driven by the registry of native classes: every entry must be coherent,
//! since the static check trusts it to say what the runtime serves.
use super::*;

#[test]
fn every_registered_class_names_and_serves_itself() {
    let mut env = NoEnv;
    for (name, sample) in NATIVE {
        let v = sample();
        assert_eq!(v.class_name(), *name, "the sample of {name}");
        let mut vm = probe_vm(&mut env);
        for (method, arity) in [("hashCode", 0), ("toString", 0), ("equals", 1)] {
            let args = vec![Value::Null; arity];
            let served = match dynamic::try_call(&mut vm, &v, method, &args) {
                None => false,
                Some(Err(t)) => t.class() != crate::api::UNSUPPORTED,
                Some(Ok(_)) => true,
            };
            assert!(served, "{name}.{method}/{arity} is served natively");
        }
    }
}

#[test]
fn the_registry_has_no_duplicates() {
    let mut seen = std::collections::HashSet::new();
    for c in native_classes() {
        assert!(seen.insert(c), "{c} is registered twice");
    }
}

#[test]
fn site_checks_reject_an_outdated_registry_and_wrong_member_claims() {
    let mut script = Script {
        functions: vec![],
        classes: ClassTable::default(),
        sites: vec![],
    };
    assert!(check_sites(&script)
        .unwrap_err()
        .to_string()
        .contains("other classes"));
    script.classes = ClassTable::of(native_classes());
    let mut admits = vec![false; NATIVE.len()];
    let string = native_classes()
        .position(|c| c == "java.lang.String")
        .unwrap();
    admits[string] = true;
    for (kind, name, description) in [
        (SiteKind::Getter, "absent", "field read .absent"),
        (SiteKind::Setter, "absent", "field write .absent"),
        (
            SiteKind::InstanceOf,
            "java.util.Map",
            "cast to java.util.Map",
        ),
    ] {
        script.sites = vec![Site {
            kind,
            name: name.into(),
            arity: 0,
            receiver: "java.lang.String".into(),
            admits: admits.clone(),
            resolves: admits.clone(),
        }];
        let error = check_sites(&script).unwrap_err().to_string();
        assert!(error.contains(description), "{error}");
        script.sites[0].resolves[string] = false;
        check_sites(&script).unwrap();
    }
}

#[test]
fn collection_view_casts_keep_only_the_public_interfaces() {
    for (method, interface) in [
        ("keySet", "java.util.Set"),
        ("entrySet", "java.util.Set"),
        ("values", "java.util.Collection"),
        ("subList", "java.util.List"),
        ("headMap", "java.util.Map"),
    ] {
        let view = view_of(method).unwrap();
        assert!(view_casts(view, interface));
        assert!(view_casts(view, "java.lang.Object"));
        assert!(!view_casts(view, "java.util.ArrayList"));
        assert_eq!(view_casts(view, "java.lang.Iterable"), method != "headMap");
    }
}

#[test]
fn incompatible_register_origins_stay_foreign() {
    let mut source = Some(Watched::Params);
    assert!(merge(&mut source, Some(Watched::Doc)));
    assert_eq!(source, Some(Watched::Foreign));
    assert!(!merge(&mut source, Some(Watched::Params)));
    assert_eq!(source, Some(Watched::Foreign));
    let mut env = NoEnv;
    assert_eq!(
        env.internal("getDoc", &[]).unwrap_err().class(),
        crate::api::UNSUPPORTED
    );
}

#[test]
fn script_lambdas_are_not_foreign_constants() {
    use crate::lambda::{Lambda, Target};
    let f = Value::object(Lambda {
        target: Target::Virtual("length".into()),
        captures: Vec::new(),
        iface: None,
        ret: Some("int".into()),
    });
    assert_eq!(watched_const(&f), None);
    assert_eq!(watched_const(&Value::object(DocLookup)), Some(Watched::Doc));
}
