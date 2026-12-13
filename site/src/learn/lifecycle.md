# Segments and reader lifetimes

![Writer → Refresh → Search. Merge → Reopen → Last old reader closes](../img/flow-lifecycle.svg)

A segment is an immutable set of files plus associated update and deletion state. A reader sees a particular set of segment generations. A later reader can see added documents and a replacement segment while an older search still holds the previous view.

| Event | What changes | What to check |
|---|---|---|
| Index or update | The writer accepts new work | Bulk item status and sequence numbers |
| Refresh | A searcher can see a newer view | Search by a unique field value |
| Flush or commit | A durable index point advances under engine control | Commit and recovery state |
| Merge | Live content is rewritten into fewer segments | Segment counts, free disk and merge work |
| Reader release | Old files can become reclaimable | Open search contexts and retained commits |

A refresh and a durable commit serve different purposes. Avoid forcing a flush to make a single test document visible. Use `refresh=wait_for` where appropriate, or evaluate [realtime visibility](../guides/realtime.md).

After a merge, compare logical IDs and scores rather than segment-local document numbers. Internal numbers can change. Do not delete old files by hand when disk usage temporarily includes both generations.
