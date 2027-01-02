/*
 * SPDX-License-Identifier: Apache-2.0
 *
 * The OpenSearch Contributors require contributions made to
 * this file be licensed under the Apache-2.0 license or a
 * compatible open source license.
 *
 * Modifications Copyright OpenSearch Contributors. See
 * GitHub history for details.
 */

// Adapted from OpenSearch Security 3.9.0.0 for the index-only transport adapter.
package org.opensearch.security.support;

import java.util.Set;

/** Exact JDK containers used by the pinned User serializer. No LDAP or arbitrary collection implementations. */
final class SafeSerializationUtils {
    private static final Set<Class<?>> SAFE = Set.of(
        String.class, org.opensearch.security.user.User.class, org.opensearch.security.user.serialized.User.class,
        java.util.HashMap.class, java.util.HashSet.class,
        java.util.Collections.synchronizedMap(new java.util.HashMap<>()).getClass(),
        java.util.Collections.synchronizedSet(new java.util.HashSet<>()).getClass(),
        java.util.Collections.synchronizedCollection(new java.util.HashSet<>()).getClass()
    );

    static boolean isSafeClass(Class<?> type) {
        return SAFE.contains(type);
    }
}
