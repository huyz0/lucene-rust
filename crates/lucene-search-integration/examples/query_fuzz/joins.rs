//! `FuzzJoins`' queries and sort.

use std::sync::Arc;

use lucene_search::index_searcher::IndexSearcher;
use lucene_search::join::{
    create_global_ordinals_join_query, create_join_query, create_numeric_join_query, ordinal_map,
    BitSetProducer, JoinMissing, JoinSortType, NumericType, ParentChildrenBlockJoinQuery,
    ParentsChildrenBlockJoinQuery, QueryBitSetProducer, ScoreMode, ToChildBlockJoinQuery,
    ToParentBlockJoinQuery, ToParentBlockJoinSortField,
};
use lucene_search::top_field::SortField;
use lucene_search::{BooleanQuery, Clause, TermQuery};

use super::extended_grammar::{parse, Ctx, Tokens};

pub fn kind(kind: &str) -> BooleanQuery {
    BooleanQuery::new().with_must([Clause::Term(TermQuery::new("kind", kind))])
}

fn documents(k: &str) -> Arc<dyn BitSetProducer> {
    Arc::new(QueryBitSetProducer::new(kind(k)))
}

fn mode(name: &str) -> ScoreMode {
    match name {
        "None" => ScoreMode::None,
        "Avg" => ScoreMode::Avg,
        "Max" => ScoreMode::Max,
        "Total" => ScoreMode::Total,
        "Min" => ScoreMode::Min,
        other => panic!("score mode {other}"),
    }
}

/// The join `op` starts, or `None` for another op.
pub fn clause(
    op: &str,
    tok: &mut Tokens<'_>,
    ctx: &Ctx<'_>,
    searcher: &IndexSearcher<'_, '_>,
) -> Option<Clause> {
    let mut next = || *tok.next().unwrap();
    Some(match op {
        "TP" => {
            let m = mode(next());
            ToParentBlockJoinQuery::new(parse(tok, ctx)?, documents("parent"), m).into()
        }
        "TC" => ToChildBlockJoinQuery::new(parse(tok, ctx)?, documents("parent")).into(),
        "PC" => {
            let doc = next().parse().unwrap();
            ParentChildrenBlockJoinQuery::new(documents("parent"), parse(tok, ctx)?, doc).into()
        }
        "PCS" => {
            let limit = next().parse().unwrap();
            let parent = parse(tok, ctx)?;
            let child = parse(tok, ctx)?;
            ParentsChildrenBlockJoinQuery::new(documents("parent"), parent, child, limit)
                .unwrap()
                .into()
        }
        "JT" => {
            let (from, many, to, m) = (next(), next() == "1", next(), mode(next()));
            create_join_query(from, many, to, &parse(tok, ctx)?, searcher, m).unwrap()
        }
        "JN" => {
            let (from, many, to) = (next(), next() == "1", next());
            let ty = match next() {
                "int" => NumericType::Int,
                _ => NumericType::Long,
            };
            let m = mode(next());
            create_numeric_join_query(from, many, to, ty, &parse(tok, ctx)?, searcher, m).unwrap()
        }
        "JG" => {
            let m = mode(next());
            let (min, max) = (next().parse().unwrap(), next().parse().unwrap());
            let from = parse(tok, ctx)?;
            let to = parse(tok, ctx)?;
            let map = (searcher.segments().len() > 1).then(|| ordinal_map(searcher, "kw").unwrap());
            create_global_ordinals_join_query("kw", &from, &to, searcher, m, map, min, max).unwrap()
        }
        _ => return None,
    })
}

/// The key after `join:`.
pub fn sort(spec: &str) -> SortField {
    let p: Vec<&str> = spec.split('~').collect();
    let ty = match p[1] {
        "long" => JoinSortType::Long,
        "int" => JoinSortType::Int,
        "string" => JoinSortType::String,
        other => panic!("sort type {other}"),
    };
    let missing = |s: &str| match (ty, s) {
        (_, "null") => None,
        (JoinSortType::String, "first") => Some(JoinMissing::StringFirst),
        (JoinSortType::String, _) => Some(JoinMissing::StringLast),
        (JoinSortType::Int, n) => Some(JoinMissing::Int(n.parse().unwrap())),
        (_, n) => Some(JoinMissing::Long(n.parse().unwrap())),
    };
    let field = ToParentBlockJoinSortField::new(
        p[0],
        ty,
        p[2] == "desc",
        p[3] == "desc",
        missing(p[4]),
        missing(p[5]),
        documents("parent"),
        documents("child"),
    )
    .unwrap();
    field.sort_field()
}
