/*
 * Licensed under the Apache License, Version 2.0 -- see the repository's LICENSE.
 */
package org.lucenerust.opensearch.ml;

import java.net.Inet6Address;
import java.net.InetAddress;
import java.net.URI;
import java.net.UnknownHostException;
import java.util.List;
import java.util.regex.Pattern;

/** Address restrictions on a deployed remote connector, including each resolved address. */
record MlEndpointPolicy(boolean privateIp, List<Pattern> restricted, List<Pattern> trusted) {
    static final MlEndpointPolicy PUBLIC = new MlEndpointPolicy(false, List.of(), List.of());

    void check(URI endpoint) throws UnknownHostException {
        String host = endpoint.getHost();
        if (host == null || host.isBlank()) throw new IllegalArgumentException("Missing remote inference host");
        validate(endpoint, InetAddress.getAllByName(host));
    }

    void validate(URI endpoint, InetAddress... addresses) {
        boolean local = false;
        for (var address : addresses) {
            if (restricted.stream().anyMatch(pattern -> pattern.matcher(address.getHostAddress()).matches())) {
                throw new IllegalArgumentException("Remote inference host name has restricted ip address: " + endpoint.getHost());
            }
            boolean uniqueLocal = address instanceof Inet6Address && (address.getAddress()[0] & 0xfe) == 0xfc;
            local |= address.isLoopbackAddress() || address.isSiteLocalAddress() || address.isLinkLocalAddress()
                || address.isAnyLocalAddress() || uniqueLocal;
        }
        if (local && !privateIp) {
            throw new IllegalArgumentException("Remote inference host name has private ip address: " + endpoint.getHost());
        }
        if (local && !trusted.isEmpty() && trusted.stream().noneMatch(pattern -> pattern.matcher(endpoint.toString()).matches())) {
            throw new IllegalArgumentException("Connector URL is not matching the trusted connector private endpoint regex");
        }
    }
}
