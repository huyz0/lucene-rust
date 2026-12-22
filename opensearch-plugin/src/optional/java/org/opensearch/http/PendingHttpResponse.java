/*
 * Licensed under the Apache License, Version 2.0 -- see the repository's LICENSE.
 */
package org.opensearch.http;

/** Compile-only marker for pre-send cleanup on capable transports. */
public interface PendingHttpResponse extends HttpResponse {
    void releaseBeforeSend();
}
