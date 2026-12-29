# Bounded reranking

Reading another full vector only helps if it can displace one of the current winners. Some IVF scorers, including [BBQ](scalar.md) and [Extended RaBitQ](rotation.md#extended-rabitq), can estimate a margin around each approximate score. The search uses those margins to decide which candidates still have a chance. [PQ4](pq4.md) supplies no per-candidate margin, so the shortlist cap matters even when reranking is automatic.

Suppose k is 2. After exact scoring of two candidates the scores are 0.94 and 0.88. The second score is the current threshold. Consider the next estimates in descending order.

| Candidate | Estimate | Margin | Upper estimate | Action |
|---|---:|---:|---:|---|
| A | 0.84 | 0.02 | 0.86 | Skip this vector |
| B | 0.82 | 0.09 | 0.91 | Read the vector |
| C | 0.78 | 0.03 | 0.81 | Stop if all remaining upper estimates are also below the threshold |

An estimate alone does not justify stopping at A. B has a larger margin. The scorer accounts for the best remaining upper estimate. If B scores 0.90 on the rerank copy, the threshold rises to 0.90. These figures illustrate the decision rule.

The cap limits how many candidates can be considered. Calibration tests several multiples of k and can allow a deeper cap when early stopping keeps the measured work within 25% of the first qualifying depth. Candidate generation and lossy representations still limit recall. Compare with a full scan of the original inputs when validating quality.

[Calibration implementation](https://github.com/zeroio/lucene-rust/blob/main/crates/lucene-ivf/src/calibrate.rs)

To see how the writer chooses a shortlist limit when you leave it unset, [follow automatic selection](auto.md).
