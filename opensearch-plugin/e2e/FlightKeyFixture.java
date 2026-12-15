/*
 * Licensed under the Apache License, Version 2.0 -- see the repository's LICENSE.
 */
package fixture.flight;

import java.io.IOException;
import java.nio.ByteBuffer;
import java.nio.file.Files;
import java.nio.file.Path;
import java.security.GeneralSecurityException;
import java.util.Map;
import javax.crypto.Cipher;
import javax.crypto.KeyGenerator;
import javax.crypto.SecretKey;
import org.opensearch.cluster.metadata.CryptoMetadata;
import org.opensearch.common.crypto.DataKeyPair;
import org.opensearch.common.crypto.MasterKeyProvider;
import org.opensearch.common.settings.Settings;
import org.opensearch.plugins.CryptoKeyProviderPlugin;
import org.opensearch.plugins.Plugin;

/** Disposable test only. Keys never leave the test node and disappear at JVM exit. */
public final class FlightKeyFixture extends Plugin implements CryptoKeyProviderPlugin {
    private final Path mode;
    private final SecretKey[] versions = {freshKey(), freshKey()};

    public FlightKeyFixture(Settings settings, Path config) {
        mode = config.resolve("flight-fixture-mode");
    }

    private static SecretKey freshKey() {
        try {
            KeyGenerator generator = KeyGenerator.getInstance("AES");
            generator.init(256);
            return generator.generateKey();
        } catch (GeneralSecurityException e) {
            throw new IllegalStateException(e);
        }
    }

    private String state() {
        try {
            return switch (Files.readString(mode).strip()) {
                case "initial" -> "initial";
                case "rotated" -> "rotated";
                case "revoked" -> "revoked";
                default -> throw new IllegalStateException("invalid fixture state");
            };
        } catch (IOException e) {
            throw new IllegalStateException("unavailable fixture state", e);
        }
    }

    @Override public String type() { return "flight-fixture"; }

    @Override
    public MasterKeyProvider createKeyProvider(CryptoMetadata metadata) {
        if (!"flight-rotation".equals(metadata.keyProviderName())) throw new IllegalArgumentException();
        return new MasterKeyProvider() {
            @Override public String getKeyId() { return metadata.keyProviderName(); }
            @Override public Map<String, String> getEncryptionContext() { return Map.of(); }
            @Override public void close() {}

            @Override
            public DataKeyPair generateDataPair() {
                int version = state().equals("initial") ? 0 : 1;
                try {
                    Cipher cipher = Cipher.getInstance("AESWrap");
                    cipher.init(Cipher.WRAP_MODE, versions[version]);
                    SecretKey data = freshKey();
                    byte[] wrapped = cipher.wrap(data);
                    byte[] encoded = ByteBuffer.allocate(1 + wrapped.length).put((byte) version).put(wrapped).array();
                    return new DataKeyPair(data.getEncoded(), encoded);
                } catch (GeneralSecurityException e) {
                    throw new IllegalStateException(e);
                }
            }

            @Override
            public byte[] decryptKey(byte[] encoded) {
                int version = encoded[0];
                String current = state();
                if (version == 0 && current.equals("revoked")) {
                    org.apache.logging.log4j.LogManager.getLogger(FlightKeyFixture.class)
                        .warn("flight fixture revoked version zero");
                    throw new IllegalStateException("flight fixture revoked version zero");
                }
                try {
                    Cipher cipher = Cipher.getInstance("AESWrap");
                    cipher.init(Cipher.UNWRAP_MODE, versions[version]);
                    byte[] wrapped = java.util.Arrays.copyOfRange(encoded, 1, encoded.length);
                    return cipher.unwrap(wrapped, "AES", Cipher.SECRET_KEY).getEncoded();
                } catch (GeneralSecurityException e) {
                    throw new IllegalStateException(e);
                }
            }
        };
    }
}
