#![cfg(test)]
use super::*;

fn push_string(bytes: &mut Vec<u8>, s: &str) {
    bytes.extend(i32::try_from(s.len()).unwrap().to_le_bytes());
    bytes.extend(s.as_bytes());
}

#[test]
fn member_store_and_load_keep_their_distinct_source_marks() {
    // A static int field assigned from an instance field.
    let mut bytes = vec![75];
    bytes.extend(21i32.to_le_bytes());
    for s in ["void", "int", "total"] {
        push_string(&mut bytes, s);
    }
    bytes.push(1);
    bytes.push(74);
    bytes.extend(15i32.to_le_bytes());
    push_string(&mut bytes, "int");
    push_string(&mut bytes, "count");
    bytes.push(0);

    let mut reader = Reader::new(&bytes);
    let load = Node::LoadFieldMember {
        ty: "int".into(),
        name: "count".into(),
        is_static: false,
    };
    let store = Node::StoreFieldMember {
        ty: "void".into(),
        store_ty: "int".into(),
        name: "total".into(),
        is_static: true,
        child: Box::new(Node::At(15, At::Before, Box::new(load))),
    };
    assert_eq!(
        reader.node(0).unwrap(),
        Some(Node::At(21, At::AfterChild, Box::new(store)))
    );
    assert!(reader.at_end());
    for i in 0..bytes.len() {
        assert!(
            Reader::new(&bytes[..i]).node(0).is_err(),
            "prefix of length {i}"
        );
    }
}

#[test]
fn invalid_constants_are_distinct_from_null() {
    for (bytes, reason) in [
        (&[1, 2][..], "bool 2"),
        (&[255], "constant tag 255"),
        (&[0, 0], "trailing bytes after a constant"),
    ] {
        assert!(matches!(decode_constant(bytes),Err(Error::Ir(msg)) if msg==reason));
    }
}
