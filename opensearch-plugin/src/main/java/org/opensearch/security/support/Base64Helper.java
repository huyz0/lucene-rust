/*
 * Copyright 2015-2018 _floragunn_ GmbH
 * Licensed under the Apache License, Version 2.0 (the "License");
 * you may not use this file except in compliance with the License.
 * You may obtain a copy of the License at
 *
 * http://www.apache.org/licenses/LICENSE-2.0
 *
 * Unless required by applicable law or agreed to in writing, software
 * distributed under the License is distributed on an "AS IS" BASIS,
 * WITHOUT WARRANTIES OR CONDITIONS OF ANY KIND, either express or implied.
 * See the License for the specific language governing permissions and
 * limitations under the License.
 */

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

import java.io.ByteArrayInputStream;
import java.io.ByteArrayOutputStream;
import java.io.IOException;
import java.io.InputStream;
import java.io.InvalidClassException;
import java.io.ObjectInputFilter;
import java.io.ObjectInputStream;
import java.io.ObjectOutputStream;
import java.io.ObjectStreamClass;
import java.io.OutputStream;
import java.util.Base64;

import org.opensearch.OpenSearchException;
import org.opensearch.core.common.Strings;
import org.opensearch.security.user.User;

import static org.opensearch.security.support.SafeSerializationUtils.isSafeClass;

/**
 * Provides support for Serialization/Deserialization of objects of supported classes into/from Base64 encoded stream
 * using JDK's in-built serialization protocol implemented by the ObjectOutputStream and ObjectInputStream classes.
 */
public final class Base64Helper {
    private static final int MAX_BYTES = 49152;
    private static final int MAX_ENCODED = MAX_BYTES / 3 * 4;

    private Base64Helper() {}

    private final static class SafeObjectOutputStream extends ObjectOutputStream {

        static ObjectOutputStream create(ByteArrayOutputStream out) throws IOException {
            return new Base64Helper.SafeObjectOutputStream(out);
        }

        private SafeObjectOutputStream(OutputStream out) throws IOException {
            super(out);
            enableReplaceObject(true);
        }

        @Override
        protected Object replaceObject(Object obj) throws IOException {
            Class<?> clazz = obj.getClass();
            if (isSafeClass(clazz)) {
                return obj;
            }
            throw new IOException("Unauthorized serialization attempt " + clazz.getName());
        }
    }

    public static String serializeObject(final User object) {

        java.util.Objects.requireNonNull(object);

        final ByteArrayOutputStream bos = new ByteArrayOutputStream();
        try (final ObjectOutputStream out = Base64Helper.SafeObjectOutputStream.create(bos)) {
            out.writeObject(object);
        } catch (final Exception e) {
            throw new OpenSearchException("cannot serialize transport identity", e);
        }
        final byte[] bytes = bos.toByteArray();
        if (bytes.length > MAX_BYTES) throw new IllegalArgumentException("oversized identity");
        return Base64.getEncoder().encodeToString(bytes);
    }

    public static User deserializeObject(final String string) {

        if (Strings.isNullOrEmpty(string) || string.length() > MAX_ENCODED) throw new IllegalArgumentException("invalid identity size");

        final byte[] bytes = Base64.getDecoder().decode(string);
        final ByteArrayInputStream bis = new ByteArrayInputStream(bytes);
        try (Base64Helper.SafeObjectInputStream in = new Base64Helper.SafeObjectInputStream(bis)) {
            if (!(in.readObject() instanceof User user) || bis.available() != 0) {
                throw new InvalidClassException("expected one complete user identity");
            }
            return user;
        } catch (final Exception e) {
            throw new OpenSearchException(e);
        }
    }

    private final static class SafeObjectInputStream extends ObjectInputStream {
        public SafeObjectInputStream(InputStream in) throws IOException {
            super(in);
            setObjectInputFilter(ObjectInputFilter.Config.createFilter("maxdepth=10;maxrefs=1024;maxarray=1024;maxbytes=" + MAX_BYTES));
        }

        @Override
        protected Class<?> resolveProxyClass(String[] interfaces) throws IOException {
            throw new InvalidClassException("proxy classes are unsupported");
        }

        @Override
        protected Class<?> resolveClass(ObjectStreamClass desc) throws IOException, ClassNotFoundException {
            Class<?> clazz = super.resolveClass(desc);

            if (clazz.equals(User.class)) {
                return org.opensearch.security.user.serialized.User.class;
            }

            if (isSafeClass(clazz)) {
                return clazz;
            }

            throw new InvalidClassException("Unauthorized deserialization attempt ", clazz.getName());
        }
    }
}
