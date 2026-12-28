//! A search in three steps, for a caller with several segments: it routes
//! in all of them, scans them all, then reranks. What each step will read
//! is asked for by the one before, so where files are read by page, all the
//! segments together wait for two rounds of reads.

use super::*;

/// Which clusters a search will scan: [`IvfReader::begin`].
#[derive(Debug, Clone)]
pub struct Probing {
    pub(super) field: i32,
    pub(super) query: Vec<f32>,
    pub(super) k: usize,
    pub(super) probes: Vec<usize>,
    /// The clusters scanned before it is asked whether to go on, and the
    /// hits that this is about.
    first: (usize, usize),
    pub(super) rerank: usize,
    /// Whether reranking stops once no candidate left can matter.
    pub(super) early_stop: bool,
    /// Whether what the scan reads was in memory a moment ago.
    there: bool,
}

/// What a search will rerank: [`IvfReader::shortlist`].
#[derive(Debug, Clone)]
pub struct Shortlisted {
    pub(super) probing: Probing,
    pub(super) candidates: Vec<Candidate>,
    pub(super) stats: SearchStats,
    /// Whether what the rerank reads was in memory a moment ago.
    there: bool,
}

impl IvfReader {
    /// Begins [`IvfReader::search_with`]: picks the clusters, and asks for
    /// what [`Self::shortlist`] reads of them.
    ///
    /// # Errors
    /// An unknown field, or a query of the wrong dimension.
    pub fn begin(&self, field: i32, query: &[f32], params: &SearchParams) -> Result<Probing> {
        let mut probing = self.route(field, query, params, None)?;
        let f = self.described(field)?;
        self.ask_for_docs(f);
        let probes = probing.probes.iter().take(probing.first.0);
        let held = probes.copied().filter(|&c| f.cluster_size(c) > 0);
        probing.there = if f.is_flat() {
            let lists: Vec<_> = held.map(|c| f.flat_range(c)).collect();
            self.vectors.ranges_there(&lists)
        } else {
            let lists: Vec<_> = held.map(|c| f.block_range(c)).collect();
            self.postings.ranges_there(&lists)
        };
        Ok(probing)
    }

    /// Asks for the doc table, where the open left it to be read.
    pub(super) fn ask_for_docs(&self, f: &IvfField) {
        if f.slot_docs.get().is_none() {
            let table = (f.doc_table_offset, f.doc_table_len());
            self.vectors.prefetch_ranges(&[table]);
        }
    }

    /// Scans the clusters for the documents `accept` lets through, and asks
    /// for the vectors that [`Self::rerank_shortlist`] reads.
    ///
    /// # Panics
    /// May panic for a `probing` another reader began.
    ///
    /// # Errors
    /// A read failure.
    pub fn shortlist(
        &self,
        probing: Probing,
        accept: Option<&dyn Fn(i32) -> bool>,
    ) -> Result<Shortlisted> {
        let mut found = self.scan(probing, 1, accept, None)?;
        let f = self.field_or_err(found.probing.field)?;
        if !f.is_flat() && found.probing.rerank > 0 {
            let ranges = f.vector_ranges(&found.candidates);
            found.there = self.vectors.ranges_there(&ranges);
        }
        Ok(found)
    }

    /// Ends the search: what [`IvfReader::search_with`] finds without a
    /// shared threshold.
    ///
    /// # Panics
    /// May panic for what another reader found.
    ///
    /// # Errors
    /// A read failure.
    pub fn rerank_shortlist(&self, found: Shortlisted) -> Result<SearchOutput> {
        self.finish(found, None, None)
    }

    pub(super) fn route(
        &self,
        field: i32,
        query: &[f32],
        params: &SearchParams,
        among: Option<&[usize]>,
    ) -> Result<Probing> {
        let f = self.described(field)?;
        let query = self.prepare_query(f, query)?;
        let (rerank, early_stop) = match params.rerank {
            _ if f.is_flat() => (0, false),
            Rerank::Fixed(n) => (n, false),
            Rerank::Bounded { cap } => (cap, true),
            Rerank::Auto => (f.auto_rerank(params.k), true),
        };
        let mut hits = params.k;
        let (first, nprobe) = match params.nprobe {
            Probes::Fixed(n) => (n.max(1), n.max(1)),
            Probes::Auto => (f.auto_nprobe(), f.auto_nprobe()),
            Probes::Growing {
                least,
                most,
                hits: wanted,
            } => {
                hits = wanted.clamp(1, params.k.max(1));
                let first = f.auto_nprobe().max(least);
                let most = if f.is_flat() { first } else { most };
                (first, first.max(most.min(f.clusters())))
            }
        };
        let probes = match among {
            _ if params.k == 0 || f.count == 0 => Vec::new(),
            Some(clusters) => f
                .res
                .router
                .route_among(&f.res.centroids, &query, clusters, nprobe),
            None => f.probe_order(&query, nprobe),
        };
        Ok(Probing {
            field,
            query,
            k: params.k,
            probes,
            first: (first, hits),
            rerank,
            early_stop,
            there: false,
        })
    }

    /// Finds the candidates, `spread` times as many as without groups.
    pub(super) fn scan(
        &self,
        probing: Probing,
        spread: usize,
        accept: Option<&dyn Fn(i32) -> bool>,
        shared: Option<&SharedThreshold>,
    ) -> Result<Shortlisted> {
        let f = self.field_or_err(probing.field)?;
        let mut stats = SearchStats::default();
        let Probing {
            query,
            probes,
            first,
            k,
            rerank,
            early_stop,
            there,
            ..
        } = &probing;
        let size = k.max(rerank).saturating_mul(spread.max(1));
        let candidates = if *k == 0 || f.count == 0 {
            Vec::new()
        } else if f.is_flat() {
            self.scan_flat(f, query, probes, size, accept, *there, shared, &mut stats)?
        } else {
            f.scan(
                self.postings.as_ref(),
                query,
                probes,
                *first,
                size,
                accept,
                *early_stop && *rerank > 0,
                *there,
                shared,
                // A fixed rerank reads every candidate whatever the order.
                if *rerank > 0 && !early_stop {
                    Order::Slot
                } else {
                    Order::Score
                },
                &mut stats,
            )?
        };
        Ok(Shortlisted {
            probing,
            candidates,
            stats,
            there: false,
        })
    }

    pub(super) fn finish(
        &self,
        found: Shortlisted,
        shared: Option<&SharedThreshold>,
        grouping: Option<&Grouping<'_>>,
    ) -> Result<SearchOutput> {
        let Shortlisted {
            probing:
                Probing {
                    field,
                    query,
                    k,
                    rerank,
                    ..
                },
            candidates,
            mut stats,
            there,
        } = found;
        let f = self.field_or_err(field)?;
        let hits = match (grouping, rerank) {
            _ if k == 0 || f.count == 0 => Vec::new(),
            (Some(g), 0) => {
                let mut top = GroupTop::new(k, g.per_group, g.group);
                for c in candidates {
                    top.offer(c);
                }
                to_hits(top.into_sorted())
            }
            (Some(g), _) => self.rerank_grouped(f, &query, &candidates, k, g, &mut stats)?,
            (None, 0) => to_hits(candidates.into_iter().take(k).collect()),
            (None, _) => self.rerank(f, &query, &candidates, k, there, shared, &mut stats)?,
        };
        Ok(SearchOutput { hits, stats })
    }
}

impl IvfField {
    /// Where the vectors of `c`, a cluster of a codeless field, are.
    // ARITH: its slots are below the vector count, and the vectors lie
    // inside the region checked at open.
    #[allow(clippy::arithmetic_side_effects)]
    pub(super) fn flat_range(&self, c: usize) -> (usize, usize) {
        let len = self.cluster_size(c) * self.vector_len();
        (self.vector_offset(self.starts[c]), len)
    }

    /// Where the vectors of `candidates` are.
    fn vector_ranges(&self, candidates: &[Candidate]) -> Vec<(usize, usize)> {
        let slots = candidates.iter().map(|c| c.slot as usize);
        slots
            .map(|slot| (self.vector_offset(slot), self.vector_len()))
            .collect()
    }
}
