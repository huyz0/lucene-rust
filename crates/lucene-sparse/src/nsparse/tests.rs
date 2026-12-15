use super::*;
use crate::SparseAnnQuery;
use lucene_store::codec_util::write_footer;
use lucene_util::fixed_bit_set::FixedBitSet;

macro_rules! fixture {
    ($name:literal) => {
        (
            include_bytes!(concat!(
                "../../../../fixtures/data/nsparse/",
                $name,
                ".nsparse"
            ))
            .as_slice(),
            include_str!(concat!("../../../../fixtures/data/nsparse/", $name, ".tsv")),
        )
    };
}
const FILES: [(&[u8], &str); 3] = [fixture!("inverted"), fixture!("shared"), fixture!("inline")];

fn query(s: &str) -> SparseAnnQuery {
    SparseAnnQuery {
        field: "emb".into(),
        tokens: s
            .split(',')
            .map(|pair| {
                let (id, v) = pair.split_once(':').unwrap();
                (id.parse().unwrap(), v.parse().unwrap())
            })
            .collect(),
        top_n: 10,
        k: 10,
        heap_factor: 1.0,
    }
}

#[test]
fn stock_scores() {
    for (bytes, answers) in FILES {
        let index = NativeIndex::open(bytes, 121).unwrap();
        assert_eq!(
            index.docs,
            (0..121).filter(|i| i % 11 != 0).collect::<Vec<_>>()
        );
        for line in answers.lines() {
            let mut parts = line.split('\t');
            let q = query(parts.next().unwrap());
            let mut hits = index.search(&q, 16., None, None).unwrap();
            hits.sort_by(|a, b| b.1.total_cmp(&a.1));
            assert_eq!(hits.len(), 10);
            let expected: Vec<_> = parts
                .map(|p| {
                    let (id, s) = p.split_once(':').unwrap();
                    (id.parse::<i32>().unwrap(), s.parse::<f32>().unwrap())
                })
                .collect();
            assert_eq!(expected.len(), hits.len());
            for ((doc, score), (id, want)) in hits.into_iter().zip(expected) {
                assert_eq!(score, want);
                // Equal scores at rank 10: shared and per-block stock themselves
                // select different documents with the same matching component.
                if doc != id {
                    assert_eq!(q.tokens, [(1, 1.25), (2, 0.5)]);
                    assert!([6, 84].contains(&doc) && [6, 84].contains(&id));
                }
            }
        }
    }
}

#[test]
fn stock_preprocesses_query_ids_but_keeps_native_postings_distinct() {
    use lucene_codecs::field_infos::FieldInfo;
    let info = FieldInfo::new("emb", 1).with_attributes(
        [
            ("sparse_vector_field", "true"),
            ("engine", "native"),
            ("approximate_threshold", "1000"),
        ]
        .map(|(k, v)| (k.to_string(), v.to_string()))
        .to_vec(),
    );
    let ids = [0u32, 32768, 32767, 65535];
    let mut builder = NativeBuilder::new(&info, 4).unwrap();
    for (doc, id) in ids.into_iter().enumerate() {
        let value = [id.to_be_bytes(), 1f32.to_be_bytes()].concat();
        builder.add(doc as i32, &value).unwrap();
    }
    let bytes = builder.finish(&[0; 16]).unwrap();
    let index = NativeIndex::open(&bytes, 4).unwrap();
    for (id, doc) in ids.into_iter().zip([0, 0, 2, 2]) {
        let q = query(&format!("{id}:1"));
        let hits = index.search(&q, 16., None, None).unwrap();
        assert_eq!(hits, [(doc, 1.)]);
    }
}

#[test]
fn live_and_explicit_filters() {
    let mut live = FixedBitSet::new(121);
    for i in 1..=80 {
        assert!(i < live.len());
        live.set(i);
    }
    let mut filter = FixedBitSet::new(121);
    for i in [1, 2, 120] {
        assert!(i < filter.len());
        filter.set(i);
    }
    for (bytes, _) in FILES {
        let index = NativeIndex::open(bytes, 121).unwrap();
        let mut q = query("0:1.0,32768:0.5,2:0.1");
        q.k = 0;
        q.top_n = 1;
        let hits = index.search(&q, 16., Some(&live), None).unwrap();
        assert_eq!(hits.len(), 10);
        assert_eq!(hits.last().unwrap().0, 80);
        assert_eq!(
            index
                .search(&q, 16., Some(&live), Some(&filter))
                .unwrap()
                .len(),
            2
        );
        q.k = 1;
        assert_eq!(
            index.search(&q, 16., None, Some(&filter)).unwrap()[0].0,
            120
        );
        assert!(index.search(&q, 0., None, None).is_err());
        assert!(index
            .search(&query("99:1"), 16., None, None)
            .unwrap()
            .is_empty());
    }
}

#[test]
fn malformed() {
    let mut empty = Vec::new();
    write_footer(&mut empty);
    assert!(NativeIndex::open(&empty, 0).unwrap().docs.is_empty());
    for (bytes, _) in FILES {
        assert!(NativeIndex::open(&bytes[..7], 121).is_err());
        assert!(NativeIndex::open(bytes, 120).is_err());
        assert!(NativeIndex::open(bytes, -1).is_err());
        let mut copy = bytes.to_vec();
        copy[0] ^= 1;
        assert!(NativeIndex::open(&copy, 121).is_err());
        let payload = &bytes[..bytes.len() - FOOTER_LENGTH];
        for end in (0..payload.len()).step_by(17).chain([payload.len() - 1]) {
            assert!(
                NativeIndex::payload(&payload[..end], 121).is_err(),
                "cut at {end}"
            );
        }
        for pos in [0, 4, 12, 20, 460, 464, 468, 472, 481] {
            let mut copy = payload.to_vec();
            copy[pos..pos + 4].fill(0xff);
            assert!(NativeIndex::payload(&copy, 121).is_err(), "offset {pos}");
        }
        let mut extra = payload.to_vec();
        extra.push(0);
        assert!(NativeIndex::payload(&extra, 121).is_err());
    }
}

#[test]
fn stock_bytes_round_trip() {
    for (bytes, _) in FILES {
        let index = NativeIndex::open(bytes, 121).unwrap();
        let encoded = index.encode().unwrap();
        assert_eq!(encoded.len(), bytes.len());
        assert_eq!(encoded.iter().zip(bytes).position(|(a, b)| a != b), None);
    }
}

#[test]
fn from_binary_values() {
    use lucene_codecs::field_infos::FieldInfo;
    for ((bytes, answers), (threshold, layout)) in
        FILES
            .into_iter()
            .zip([("1000", "shared"), ("100", "shared"), ("100", "per_block")])
    {
        let info = FieldInfo::new("emb", 1).with_attributes(
            [
                ("sparse_vector_field", "true"),
                ("engine", "native"),
                ("forward_index", layout),
                ("n_postings", "150"),
                ("cluster_ratio", "0.007"),
                ("summary_prune_ratio", "1.0"),
                ("approximate_threshold", threshold),
            ]
            .map(|(k, v)| (k.to_string(), v.to_string()))
            .to_vec(),
        );
        let mut builder = NativeBuilder::new(&info, 121).unwrap();
        assert!(builder.add(0, &[1]).is_err());
        assert!(builder.add(0, &[255; 8]).is_err());
        for i in 0i32..121 {
            if i % 11 == 0 {
                continue;
            }
            let mut value = Vec::new();
            for (token, w) in [
                (0, 0.25 + i as f32 / 64.),
                (1 + i % 6, 0.5 + (i % 13) as f32 / 16.),
            ] {
                value.extend_from_slice(&token.to_be_bytes());
                value.extend_from_slice(&w.to_be_bytes());
            }
            builder.add(i, &value).unwrap();
            assert!(builder.add(i, &value).is_err());
        }
        let ours = builder.finish(&[1; 16]).unwrap();
        if threshold == "1000" {
            assert_eq!(ours, bytes);
        }
        let actual = NativeIndex::open(&ours, 121).unwrap();
        let stock = NativeIndex::open(bytes, 121).unwrap();
        for line in answers.lines() {
            let q = query(line.split_whitespace().next().unwrap());
            let scores = |index: &NativeIndex| {
                let mut hits: Vec<_> = index
                    .search(&q, 16., None, None)
                    .unwrap()
                    .into_iter()
                    .map(|(_, s)| s)
                    .collect();
                hits.sort_by(f32::total_cmp);
                hits
            };
            assert_eq!(scores(&actual), scores(&stock));
        }
    }
}

#[test]
fn pruning_preserves_filtered_remainder_and_batch_boundaries() {
    use lucene_codecs::field_infos::FieldInfo;
    for layout in ["shared", "per_block"] {
        let build = |batches: &str| {
            let attrs = [
                ("engine", "native"),
                ("sparse_vector_field", "true"),
                ("approximate_threshold", "0"),
                ("forward_index", layout),
                ("n_postings", "4"),
                ("cluster_ratio", "0.75"),
                ("clustering_batch_size", batches),
            ];
            let info = FieldInfo::new("v", 7)
                .with_attributes(attrs.map(|(k, v)| (k.to_string(), v.to_string())).to_vec());
            let mut builder = NativeBuilder::new(&info, 20).unwrap();
            for id in 0..20 {
                let mut value = Vec::new();
                for (token, w) in [(2u32, (id + 1) as f32 / 10.), (7, 0.1)] {
                    value.extend_from_slice(&token.to_be_bytes());
                    value.extend_from_slice(&w.to_be_bytes());
                }
                builder.add(id, &value).unwrap();
            }
            builder.finish(&[3; 16]).unwrap()
        };
        let bytes = build("1");
        assert_eq!(bytes, build("4"));
        let index = NativeIndex::open(&bytes, 20).unwrap();
        assert_eq!(index.encode().unwrap(), bytes);
        let q = query("2:1.5");
        let hits = index.search(&q, 16., None, None).unwrap();
        assert_eq!(
            hits.iter().map(|h| h.0).collect::<Vec<_>>(),
            [16, 17, 18, 19]
        );
        let mut filter = FixedBitSet::new(20);
        assert!(8 < filter.len());
        filter.set(8);
        let exact = index.search(&q, 16., None, Some(&filter)).unwrap();
        assert_eq!(exact.len(), 1);
        assert_eq!(exact[0].0, 8);
        assert!(exact[0].1 > 1.3 && exact[0].1 < 1.4);
        let mut limited = query("2:1.5,7:0.1");
        limited.heap_factor = 0.1;
        limited.k = 1;
        assert_eq!(index.search(&limited, 16., None, None).unwrap()[0].0, 19);
    }
}
