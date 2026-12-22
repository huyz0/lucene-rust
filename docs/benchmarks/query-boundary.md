# Query and range copy costs

The accelerated unsorted collector reads IDs and scores from its native scratch
frame into owned ScoreDoc objects before releasing the frame. For an unfiltered
term shortcut on a deletion-free reader, an exact total already answers the
frequency question. A lower bound still requires a dictionary lookup. A count-only
term request uses just the dictionary lookup. The public array interface remains
available to other callers.

On a synthetic four-segment, 16,000-document index, seven JVMs compared both
paths with the same native library. Median JVM allocations fell by 8,008 bytes
for 1,000 dense hits. Two array copies totaling 8,000 bytes disappeared. The
median time for that page changed from 187.9 to 187.4 microseconds. The clearer
benefit was on pages with fewer hits than requested. A singleton at size 1,000
went from 7.89 to 6.31 microseconds. This excludes HTTP and stored-field fetch.

Mapped directory reads use a contiguous segment when available. The synchronous
copy to the destination still takes place. Heap and noncontiguous inputs use
the bounded staging buffer. Cross-chunk reads serialize cursor changes on the mapped input. Closing a mapped clone or a full-file slice can clear the original input’s segment array on Lucene 10.5. Both fixtures needed 12 range callbacks on open,
and no further range callbacks during the 48 measured searches per fixture.
This does not characterize cache misses on remote snapshots.

A count replay can use the total iterated count and the contribution of the
last leaf in document order. That removes a boxed sort. For 128 shuffled leaves
the local replay benchmark measured 3,020 ns before and 157 ns after. The
ordered case went from 345 ns to 220 ns. These figures measure the replay
alone. Existing differential tests check termination against the native
collector, including thresholds reached at a segment boundary.
