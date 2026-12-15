/*
 * Licensed under the Apache License, Version 2.0 -- see the repository's LICENSE.
 */
package org.lucenerust.opensearch.ml;

import java.net.URI;
import org.junit.Test;
import static org.junit.Assert.assertEquals;
import static org.junit.Assert.assertThrows;

public class MlMcpEndpointTest {
    @Test
    public void configuredAndAdvertisedPathsUseTheSameOrigin() {
        URI base = URI.create("https://localhost/sse");
        assertEquals(URI.create("https://localhost/message"), MlMcp.resolveEndpoint(base, "/message"));
        assertEquals(443, MlMcp.resolveEndpoint(base, "https://localhost:443/message").getPort());
        for (String path : new String[] { "http://localhost/message", "//example.invalid/message",
                "https://localhost:444/message", "https://user@localhost/message" }) {
            assertThrows(IllegalArgumentException.class, () -> MlMcp.resolveEndpoint(base, path));
        }
    }
}
