/*
 * Licensed under the Apache License, Version 2.0 -- see the repository's LICENSE.
 */
package org.lucenerust.opensearch;

import java.nio.charset.StandardCharsets;
import java.util.Arrays;

import org.opensearch.core.common.bytes.BytesArray;
import org.opensearch.core.common.bytes.BytesReference;

/**
 * A growing UTF-8 buffer the direct search response is written into. Text is encoded once as it is
 * appended and a stored {@code _source} is copied in as it is, so the response never passes through a
 * {@code String}; the buffer then goes to the channel as it is.
 */
final class JsonOut {
    private byte[] buf;
    private int len;

    JsonOut(int capacity) {
        buf = new byte[Math.max(capacity, 64)];
    }

    int length() {
        return len;
    }

    /** The last byte written, as a char: the response is ASCII wherever this is asked. */
    char last() {
        return (char) buf[len - 1];
    }

    private void room(int n) {
        if (len + n > buf.length) {
            buf = Arrays.copyOf(buf, (int) Math.min(Integer.MAX_VALUE - 8L, Math.max((long) buf.length * 2, (long) len + n)));
        }
    }

    JsonOut append(char c) {
        if (c < 0x80) {
            room(1);
            buf[len++] = (byte) c;
            return this;
        }
        return append(String.valueOf(c));
    }

    JsonOut append(long v) {
        return append(Long.toString(v));
    }

    JsonOut append(String s) {
        int n = s.length();
        room(n);
        int i = 0;
        for (; i < n; i++) {
            char c = s.charAt(i);
            if (c >= 0x80) {
                break;
            }
            buf[len + i] = (byte) c;
        }
        if (i == n) {
            len += n;
            return this;
        }
        // Non-ASCII: the rest is encoded as UTF-8 (a surrogate pair stays whole, as the tail starts at i).
        byte[] tail = s.substring(i).getBytes(StandardCharsets.UTF_8);
        len += i;
        room(tail.length);
        System.arraycopy(tail, 0, buf, len, tail.length);
        len += tail.length;
        return this;
    }

    /** {@code bytes} as they are: a stored {@code _source}, already UTF-8 JSON. */
    JsonOut append(byte[] bytes, int offset, int length) {
        room(length);
        System.arraycopy(bytes, offset, buf, len, length);
        len += length;
        return this;
    }

    BytesReference toBytes() {
        return new BytesArray(buf, 0, len);
    }
}
