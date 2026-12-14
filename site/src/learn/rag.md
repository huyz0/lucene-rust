# Rerank and assemble context

When a user asks how to upgrade a service, a language model needs the relevant instructions from a revision the user can access. Retrieval-augmented generation (RAG) finds those passages before the model writes an answer.

![Retrieve → Rerank → Context](../img/flow-rag.svg)

For a knowledge base, store stable page IDs, revision IDs, chunk positions and access metadata. Keep the text used to build an embedding alongside a reference to the authoritative revision. Indexing only a page title makes it hard to retrieve a specific procedure.

## Trace a question

For “how do I move an index?”, retrieve exact product names lexically and related terms such as migration semantically. Combine the results with [hybrid retrieval](hybrid.md). [Group chunks by page](../vectors/pages.md) when several overlap. Enforce permission and revision checks before sending any passage to a model.

A cross-encoder scores the query and each candidate together. Restrict its window and measure the incremental latency. A field-based rerank can instead use an existing signal. [MaxSim](../vectors/tokens.md) is another option where token vectors are available. Keep the initial retrieval and rerank evaluations separate.

For generation, select passages within the context budget, retain source URLs and revision IDs, and return an explicit no-evidence result when none qualify. The [response processor](../guides/neural-and-sparse.md#model-backed-pipelines) accepts context fields. Test a deleted page, a revoked permission, a question with no answer and two revisions containing contradictory steps. Measure accessible source recall, reranked position and citation accuracy separately.
