/*
 * Licensed under the Apache License, Version 2.0 -- see the repository's LICENSE.
 */
package org.lucenerust.opensearch;

/** Bounded reasons for returning a search to the ordinary action, independent of query text and index names. */
enum DirectFallback {
    REQUEST, PREFERENCE, INDEX, ALIAS, PIPELINE, WINDOW, ROUTING, PLANNING_FAILURE,
    EXECUTOR_REJECTED, SHARD_DECLINED, SHARD_FAILURE, MERGE
}
