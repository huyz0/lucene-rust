# BKD membership and packed IDs

A bitmap visitor can opt in to unordered IDs on fully contained cells. It consumes packed values in storage order and handles contiguous runs without writing and rereading a temporary list. Boundary cells still use the ordered decoder so points remain paired with their values. Packed 21-bit tails are checked before callbacks.

For repeated dense counts on complete single-valued fields with 131,072 through 1,048,576 documents, the segment can retain membership masks for 16 subtrees. Fully enclosed nodes reuse the masks. A boundary walk still compares values and visits individual documents. Eligibility depends on estimated work after choosing forward or inverse traversal.

The masks use 16 × ceil(maxDoc / 64) × 8 bytes per field, at most 2 MiB. The second eligible use can pay a full traversal to build them. They compete with sort columns under existing limits. Skip construction if the known size already exceeds a limit. The final reservation handles concurrent admissions. Temporary memory can still exceed the retention budget during concurrent builds.

## Evidence

The staged benchmark used the same [OpenSearch setup](boolean-count-pages.md) and a fixed Java plugin for both Rust versions. With four HTTP clients, the packed membership change improved four-of-eight throughput from 5,718 to 7,780 requests/s (stock Java 2,192). Eight-of-sixteen rose from 3,766 to 5,758 (Java 1,441).

At 1,048,576 documents, 82.45% of native samples were in the fully covered subtree routine, including scattered bitmap updates. The mask cache and packed tail changes improved warm dense two-range AND from 3,022 to 5,796 requests/s (Java 2,616). These are development measurements on 8af8e878. They exclude the cost of a cold cache and predate the early capacity check.

For the large fixture use the same multipliers as the two-range benchmark with modulus 1,048,576. Use a = (8,191 × request ordinal + 3,251) modulo 524,288, and filter on x >= a and y < a + 524,288.
