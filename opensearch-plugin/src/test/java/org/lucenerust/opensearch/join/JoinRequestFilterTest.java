/*
 * Licensed under the Apache License, Version 2.0 -- see the repository's LICENSE.
 */
package org.lucenerust.opensearch.join;

import org.junit.Test;
import org.opensearch.cluster.node.DiscoveryNode;
import org.opensearch.cluster.node.DiscoveryNodeRole;
import org.opensearch.cluster.node.DiscoveryNodes;
import org.opensearch.core.common.transport.TransportAddress;

import java.net.InetAddress;
import java.util.Map;
import java.util.Set;

import static org.junit.Assert.assertFalse;
import static org.junit.Assert.assertTrue;

public class JoinRequestFilterTest {
    private static DiscoveryNode node(String id, boolean plugin, Set<DiscoveryNodeRole> roles) throws Exception {
        Map<String, String> attributes = plugin ? Map.of(JoinRequestFilter.NODE_ATTRIBUTE, "true") : Map.of();
        return new DiscoveryNode(
            id,
            id,
            new TransportAddress(InetAddress.getLoopbackAddress(), 9300 + id.hashCode() % 100 + 100),
            attributes,
            roles,
            org.opensearch.Version.CURRENT
        );
    }

    private static DiscoveryNodes nodes(DiscoveryNode... all) {
        DiscoveryNodes.Builder b = DiscoveryNodes.builder();
        for (DiscoveryNode n : all) {
            b.add(n);
        }
        return b.build();
    }

    @Test
    public void wrapsOnlyWhenEveryDataNodeRunsThePlugin() throws Exception {
        Set<DiscoveryNodeRole> data = Set.of(DiscoveryNodeRole.DATA_ROLE);
        assertTrue(JoinRequestFilter.everyDataNodeRuns(nodes(node("a", true, data), node("b", true, data))));
        assertFalse(JoinRequestFilter.everyDataNodeRuns(nodes(node("a", true, data), node("b", false, data))));
    }

    @Test
    public void aStockNodeWithoutDataDoesNotBlock() throws Exception {
        Set<DiscoveryNodeRole> data = Set.of(DiscoveryNodeRole.DATA_ROLE);
        Set<DiscoveryNodeRole> manager = Set.of(DiscoveryNodeRole.CLUSTER_MANAGER_ROLE);
        assertTrue(JoinRequestFilter.everyDataNodeRuns(nodes(node("a", true, data), node("m", false, manager))));
    }

    @Test
    public void unknownClusterIsNotWrapped() {
        assertFalse(JoinRequestFilter.everyDataNodeRuns((org.opensearch.cluster.service.ClusterService) null));
    }
}
