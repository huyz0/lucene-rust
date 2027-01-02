/*
 * Licensed under the Apache License, Version 2.0 -- see the repository's LICENSE.
 */
package org.lucenerust.opensearch;

import java.nio.ByteBuffer;
import java.nio.charset.StandardCharsets;
import java.nio.file.Path;

import javax.crypto.SecretKeyFactory;
import javax.crypto.spec.PBEKeySpec;

import org.junit.BeforeClass;
import org.junit.Test;

import static org.junit.Assert.*;

public class NativeSearchSecurityTest {
    @BeforeClass
    public static void load() {
        NativeLibrary.load(Path.of("."));
    }

    private static byte[] bytes(String text) {
        return text.getBytes(StandardCharsets.UTF_8);
    }

    private static byte[] policy(String realm) {
        return bytes("""
            {"generation":1,"grants":[{"realm":"%s","user":"alice","index":"logs","uuid":"abc"}]}
            """.formatted(realm));
    }

    @Test
    public void basicVerifierMatchesJdkAndCredentialsAreCleared() throws Exception {
        byte[] salt = bytes("0123456789abcdef");
        var key = new PBEKeySpec("test:password".toCharArray(), salt, 600_000, 256);
        byte[] derived = SecretKeyFactory.getInstance("PBKDF2WithHmacSHA256").generateSecret(key).getEncoded();
        byte[] config = ByteBuffer.allocate(53).put(salt).put(derived).put(bytes("alice")).array();
        try (var service = NativeSearchSecurity.basic(config, policy("basic"))) {
            assertArrayEquals(new byte[config.length], config);
            assertNull(service.fromProxy(new byte[32], "alice"));
            assertNull(service.authenticate(new byte[NativeSearchSecurity.MAX_CREDENTIAL_BYTES + 1]));
            for (int i = 0; i < 2; i++) {
                byte[] input = bytes("alice:test:password");
                var principal = service.authenticate(input);
                assertArrayEquals(new byte[input.length], input);
                assertEquals("alice", principal.user());
                assertTrue(principal.permits("logs", "abc", 1, false));
                assertFalse(principal.permits("logs", "other", 1, false));
                byte[] rejected = bytes("alice:wrong");
                assertNull(service.authenticate(rejected));
                assertArrayEquals(new byte[rejected.length], rejected);
            }
        }
    }

    @Test
    public void proxyRechecksPolicyAndHandleAtEachShard() {
        byte[] fingerprint = new byte[32];
        fingerprint[0] = 1;
        NativeSearchSecurity.Subject subject;
        try (var service = NativeSearchSecurity.proxy(fingerprint.clone(), policy("proxy"))) {
            assertNull(service.authenticate(bytes("alice:password")));
            assertNull(service.fromProxy(new byte[32], "alice"));
            assertNull(service.authenticate(new byte[NativeSearchSecurity.MAX_CREDENTIAL_BYTES + 1]));
            assertNull(service.fromProxy(new byte[31], "alice"));
            assertNull(service.fromProxy(fingerprint, "alice,bob"));
            subject = service.fromProxy(fingerprint, "alice");
            assertTrue(subject.permits("logs", "abc", 1, true));
            assertFalse(subject.permitsIndex("logs", "abc", 1));
            assertFalse(subject.permits("logs\0", "abc", 1, true));
            assertFalse(subject.permits("logs", "abc", 0, true));
            assertFalse(service.publish(policy("proxy")));
            assertFalse(service.publish(bytes("{}")));
            assertTrue(service.publish(bytes("{\"generation\":2,\"grants\":[]}")));
            assertFalse(subject.permits("logs", "abc", 1, true));
            assertFalse(subject.permits("logs", "abc", 2, true));
            assertTrue(service.publish(bytes("""
                {"generation":3,"grants":[],"index_grants":[{"realm":"proxy","user":"alice","index":"logs","uuid":"abc"}]}
                """)));
            assertTrue(subject.permitsIndex("logs", "abc", 3));
            assertFalse(subject.permitsIndex("logs", "other", 3));
            assertFalse(subject.permits("logs", "abc", 3, false));
        }
        assertFalse(subject.permits("logs", "abc", 1, false));
    }

    @Test
    public void invalidConfigurationCannotCreateAService() {
        byte[] invalid = { 42 };
        assertThrows(IllegalArgumentException.class, () -> NativeSearchSecurity.basic(invalid, policy("basic")));
        assertArrayEquals(new byte[1], invalid);
        assertThrows(IllegalArgumentException.class, () -> NativeSearchSecurity.proxy(new byte[32], new byte[NativeSearchSecurity.MAX_POLICY_BYTES + 1]));
        assertThrows(IllegalArgumentException.class, () -> NativeSearchSecurity.proxy(new byte[32], bytes("{}")));
    }
}
