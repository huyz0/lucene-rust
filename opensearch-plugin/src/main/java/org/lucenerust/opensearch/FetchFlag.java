/*
 * Licensed under the Apache License, Version 2.0 -- see the repository's LICENSE.
 */
package org.lucenerust.opensearch;

/** {@link AcceleratedSearchPlugin#FETCH_ENABLED} for one index, updated by the index's settings consumer. */
final class FetchFlag {
    private volatile boolean enabled;

    FetchFlag(boolean enabled) {
        this.enabled = enabled;
    }

    void set(boolean enabled) {
        this.enabled = enabled;
    }

    boolean enabled() {
        return enabled;
    }
}
