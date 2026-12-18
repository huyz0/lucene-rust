//! Unit tests, after `TestTaxonomyFacetLabels`.
#![allow(clippy::arithmetic_side_effects)]

use super::*;
use crate::test_index::{basic_config, basic_docs, build, doc, ff};
use crate::FacetsConfig;
use lucene_search::reader::IndexReader;

fn joined(l: Option<FacetLabel>) -> Option<String> {
    l.map(|l| l.components().join("/"))
}

#[test]
fn labels_of_each_document_in_order() {
    let index = build(&basic_config(), basic_docs(), &[], &[]);
    index.with(|_, reader, taxo| {
        let labels = TaxonomyFacetLabels::new(taxo, "$facets");
        let leaves = IndexReader::leaves(reader);
        assert_eq!(leaves.len(), 1);
        let mut r = labels.get_facet_label_reader(leaves[0]).unwrap();
        let mut doc0 = Vec::new();
        while let Some(l) = joined(r.next_facet_label(0).unwrap()) {
            doc0.push(l);
        }
        doc0.sort();
        assert_eq!(doc0, vec!["Author/Bob", "Publish Date/2010/10/15"]);
        // Skipping documents is fine; going back is not.
        assert_eq!(
            joined(r.next_facet_label_in(2, "Publish Date").unwrap()).as_deref(),
            Some("Publish Date/2012/1/1")
        );
        assert_eq!(r.next_facet_label_in(2, "Publish Date").unwrap(), None);
        match r.next_facet_label(1) {
            Err(Error::IllegalArgument(m)) => {
                assert_eq!(m, "docs out of order: previous docId=2 current docId=1")
            }
            other => panic!("{other:?}"),
        }
        match r.next_facet_label_in(3, "Nope") {
            Err(Error::IllegalArgument(m)) => {
                assert_eq!(m, "Category ordinal not found for facet dimension: Nope")
            }
            other => panic!("{other:?}"),
        }
        // A document of the dim's sibling only: nothing under `Author`
        // remains once `Author` was read.
        assert_eq!(
            joined(r.next_facet_label_in(4, "Author").unwrap()).as_deref(),
            Some("Author/Frank")
        );
        assert_eq!(r.next_facet_label_in(4, "Author").unwrap(), None);
    });
}

#[test]
fn a_document_without_the_field_has_no_label() {
    let config = FacetsConfig::new();
    let index = build(
        &config,
        vec![doc("d0", vec![ff("A", &["x"])]), doc("d1", vec![])],
        &[],
        &[],
    );
    index.with(|_, reader, taxo| {
        let leaf = IndexReader::leaves(reader)[0];
        let mut r = TaxonomyFacetLabels::new(taxo, "$facets")
            .get_facet_label_reader(leaf)
            .unwrap();
        assert_eq!(r.next_facet_label(1).unwrap(), None);
        assert_eq!(r.next_facet_label_in(1, "A").unwrap(), None);
        // A field never indexed reads nothing at all.
        let mut none = TaxonomyFacetLabels::new(taxo, "$nope")
            .get_facet_label_reader(leaf)
            .unwrap();
        assert_eq!(none.next_facet_label(0).unwrap(), None);
    });
}

#[test]
fn a_bad_ordinal_does_not_hide_the_next_label_or_poison_the_next_document() {
    use lucene_index::document::SortedNumericDocValuesField;
    // Root, A and A/x are the only categories. Put invalid ordinals before
    // and after the valid ordinal in a separate sorted numeric field.
    let mut first = doc("d0", vec![ff("A", &["x"])]);
    for ord in [-2, 2, 3] {
        first.1.add(SortedNumericDocValuesField::new("ord", ord));
    }
    let mut second = doc("d1", vec![]);
    second.1.add(SortedNumericDocValuesField::new("ord", 2));
    let index = build(&FacetsConfig::new(), vec![first, second], &[], &[]);
    index.with(|_, reader, taxo| {
        assert_eq!(taxo.get_size().unwrap(), 3);
        let leaf = IndexReader::leaves(reader)[0];
        let mut r = TaxonomyFacetLabels::new(taxo, "ord")
            .get_facet_label_reader(leaf)
            .unwrap();
        let next = |reader: &mut FacetLabelReader<'_, '_>| reader.next_facet_label_in(0, "A");
        assert!(matches!(next(&mut r), Err(Error::IllegalArgument(m))
            if m == "Index -2 out of bounds for length 3"));
        assert_eq!(joined(next(&mut r).unwrap()).as_deref(), Some("A/x"));
        assert!(matches!(next(&mut r), Err(Error::IllegalArgument(m))
            if m == "Index 3 out of bounds for length 3"));
        assert_eq!(next(&mut r).unwrap(), None);
        assert_eq!(
            joined(r.next_facet_label_in(1, "A").unwrap()).as_deref(),
            Some("A/x")
        );
        assert_eq!(r.next_facet_label(1).unwrap(), None);
    });
}
