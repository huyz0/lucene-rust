/*
 * Licensed under the Apache License, Version 2.0 -- see the repository's LICENSE.
 */
package org.lucenerust.opensearch;

import java.net.URL;
import java.net.URLClassLoader;
import java.nio.file.Files;
import java.nio.file.Path;
import java.util.List;
import java.util.Map;

import org.junit.Test;
import org.opensearch.security.user.User;

import static org.junit.Assert.*;

public class SecurityIdentityTest {
    private static User identity() {
        User user = new User("reader").withRoles("analytics").withSecurityRoles(List.of("view"))
            .withAttributes(Map.of("region", "west")).withRequestedTenant("reports");
        user.setAuthenticatedBy("test-realm");
        return user;
    }

    private static void verify(User user) {
        assertEquals("reader", user.getName());
        assertEquals(identity().getRoles(), user.getRoles());
        assertEquals(identity().getSecurityRoles(), user.getSecurityRoles());
        assertEquals(identity().getCustomAttributesMap(), user.getCustomAttributesMap());
        assertEquals("reports", user.getRequestedTenant());
        assertFalse(user.isInjected());
        assertEquals("test-realm", user.getAuthenticatedBy());
    }

    @Test
    public void roundTrip() {
        User decoded = User.fromSerializedBase64(identity().toSerializedBase64());
        verify(decoded);
        decoded.setAuthenticatedBy("second-realm");
        assertEquals("second-realm", User.fromSerializedBase64(decoded.toSerializedBase64()).getAuthenticatedBy());
        assertEquals("second-realm", decoded.withRoles("other").getAuthenticatedBy());
        assertThrows(IllegalArgumentException.class, () -> new User("a".repeat(65537)).toSerializedBase64());
        assertThrows(IllegalArgumentException.class, () -> User.fromSerializedBase64(""));
        assertThrows(IllegalArgumentException.class, () -> User.fromSerializedBase64("a".repeat(65537)));
    }

    @Test
    public void stockRelease() throws Exception {
        String path = System.getProperty("tests.security.release");
        try (var jars = Files.list(Path.of(path))) {
            URL[] urls = jars.filter(file -> file.toString().endsWith(".jar")).map(Path::toUri)
                .map(uri -> { try { return uri.toURL(); } catch (java.net.MalformedURLException e) { throw new AssertionError(e); } }).toArray(URL[]::new);
            try (var loader = new URLClassLoader(urls, getClass().getClassLoader()) {
                @Override
                protected Class<?> loadClass(String name, boolean resolve) throws ClassNotFoundException {
                    if (!name.startsWith("org.opensearch.security.")) return super.loadClass(name, resolve);
                    Class<?> found = findLoadedClass(name);
                    if (found == null) found = findClass(name);
                    if (resolve) resolveClass(found);
                    return found;
                }
            }) {
                var stock = loader.loadClass(User.class.getName());
                assertNotSame(stock, User.class);
                var read = stock.getMethod("fromSerializedBase64", String.class);
                var write = stock.getMethod("toSerializedBase64");
                var decoded = read.invoke(null, identity().toSerializedBase64());
                assertEquals("reader", stock.getMethod("getName").invoke(decoded));
                assertEquals(identity().getRoles(), stock.getMethod("getRoles").invoke(decoded));
                assertEquals(identity().getSecurityRoles(), stock.getMethod("getSecurityRoles").invoke(decoded));
                assertEquals(identity().getCustomAttributesMap(), stock.getMethod("getCustomAttributesMap").invoke(decoded));
                assertEquals("test-realm", stock.getMethod("getAuthenticatedBy").invoke(decoded));
                assertEquals(false, stock.getMethod("isInjected").invoke(decoded));
                // Make stock encode a fresh object. Reading then immediately writing reuses its cached bytes.
                var changed = stock.getMethod("withRequestedTenant", String.class).invoke(decoded, "alternate");
                var restored = User.fromSerializedBase64((String) write.invoke(changed));
                assertEquals("alternate", restored.getRequestedTenant());
                verify(restored.withRequestedTenant("reports"));
            }
        }
    }
}
