use lucene_security::{Policies, Policy, PolicyError, Realm, Search};

const RULE: &str = r#"{"realm":"basic","user":"alice","index":"logs","uuid":"a1"}"#;
const REQUEST: Search<'static> = Search {
    realm: Realm::Basic,
    user: "alice",
    index: "logs",
    uuid: "a1",
    action: "indices:data/read/search",
    generation: 1,
};

fn policy(generation: u64, rules: &str) -> Policy {
    Policy::parse(format!(r#"{{"generation":{generation},"grants":[{rules}]}}"#).as_bytes())
        .unwrap()
}

#[test]
fn only_exact_search_grants_are_accepted() {
    let proxy = RULE.replace("basic", "proxy").replace("alice", "bob");
    let p = Policies::new(policy(1, &format!("{proxy},{RULE}")));
    for realm in [Realm::Basic, Realm::Proxy] {
        for user in ["alice", "bob", "", "Alice"] {
            for index in ["logs", "*", "logs*", "logs,other", "remote:logs", "alias"] {
                for uuid in ["a1", "a2", ""] {
                    for action in [
                        "indices:data/read/search",
                        "indices:data/read/search[accelerated/direct]",
                        "indices:data/write/index",
                        "indices:data/read/search[other]",
                        "",
                    ] {
                        for generation in [0, 1, 2] {
                            let expected = matches!(
                                (realm, user),
                                (Realm::Basic, "alice") | (Realm::Proxy, "bob")
                            ) && index == "logs"
                                && uuid == "a1"
                                && generation == 1
                                && matches!(
                                    action,
                                    "indices:data/read/search"
                                        | "indices:data/read/search[accelerated/direct]"
                                );
                            assert_eq!(
                                p.permits(Search {
                                    realm,
                                    user,
                                    index,
                                    uuid,
                                    action,
                                    generation
                                }),
                                expected
                            );
                        }
                    }
                }
            }
        }
    }
}

#[test]
fn unsupported_policy_cannot_silently_widen_access() {
    let good = format!(r#"{{"generation":1,"grants":[{RULE}]}}"#);
    for bad in [
        format!("[1,[{RULE}]]"),
        good.replace(RULE, r#"["basic","alice","logs","a1"]"#),
        good.replace(r#""basic""#, r#"{"basic":null}"#),
        good.replace("logs", "*"),
        good.replace("logs", ".system"),
        good.replace("logs", "Logs"),
        good.replace("alice", ""),
        good.replace("alice", "alice admin"),
        good.replace("a1", "_na_"),
        good.replace("basic", "unknown"),
        good.replace(":1", ":0"),
        good.replace(":1", ":9223372036854775808"),
        good.replace(r#""generation":1"#, r#""generation":1,"generation":2"#),
        good.replace(r#""grants""#, r#""dls":{},"grants""#),
        good.replace(r#""user""#, r#""fls":[],"user""#),
        good.replace(r#""user""#, r#""masked_fields":[],"user""#),
        good.replace(RULE, &format!("{RULE},{RULE}")),
        format!("{good} null"),
    ] {
        assert!(matches!(
            Policy::parse(bad.as_bytes()),
            Err(PolicyError::Invalid)
        ));
    }
}

#[test]
fn revocation_wins_over_old_or_replayed_updates() {
    let p = Policies::new(policy(1, RULE));
    assert!(p.permits(REQUEST));
    std::thread::scope(|s| {
        for generation in 2..=8 {
            let p = &p;
            s.spawn(move || {
                let result = p.publish(policy(generation, if generation == 8 { "" } else { RULE }));
                if generation == 8 {
                    result.unwrap();
                }
            });
        }
    });
    for generation in [1, 7, 8] {
        assert_eq!(p.publish(policy(generation, RULE)), Err(PolicyError::Stale));
        assert!(!p.permits(Search {
            generation,
            ..REQUEST
        }));
    }
    p.publish(policy(9, RULE)).unwrap();
    assert!(!p.permits(REQUEST));
    assert!(p.permits(Search {
        generation: 9,
        ..REQUEST
    }));
}

#[test]
fn index_grants_are_explicit_and_do_not_confer_read_access() {
    let p = Policies::new(policy(1, RULE));
    assert!(!p.permits_index(Realm::Basic, "alice", "logs", "a1", 1));
    let writer = format!(r#"{{"generation":2,"grants":[],"index_grants":[{RULE}]}}"#);
    p.publish(Policy::parse(writer.as_bytes()).unwrap())
        .unwrap();
    assert!(!p.permits(Search {
        generation: 2,
        ..REQUEST
    }));
    assert!(p.permits_index(Realm::Basic, "alice", "logs", "a1", 2));
    assert!(!p.permits_index(Realm::Proxy, "alice", "logs", "a1", 2));
    assert!(!p.permits_index(Realm::Basic, "alice", "logs", "a1", 1));
    assert!(!p.permits_index(Realm::Basic, "alice", "logs", "a2", 2));
    assert!(!p.permits_index(Realm::Basic, "alice", "other", "a1", 2));
    assert!(Policy::parse(writer.replace("logs", "*").as_bytes()).is_err());
    assert!(Policy::parse(writer.replace("index_grants", "bulk").as_bytes()).is_err());
    p.publish(policy(3, RULE)).unwrap();
    assert!(!p.permits_index(Realm::Basic, "alice", "logs", "a1", 3));
}
