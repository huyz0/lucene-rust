/*
 * Licensed under the Apache License, Version 2.0 -- see the repository's LICENSE.
 */
package org.lucenerust.opensearch.ml;

import java.io.ByteArrayInputStream;
import java.net.http.HttpClient;
import java.nio.charset.StandardCharsets;
import java.security.KeyFactory;
import java.security.KeyStore;
import java.security.PrivateKey;
import java.security.cert.CertificateFactory;
import java.security.cert.X509Certificate;
import java.security.spec.PKCS8EncodedKeySpec;
import java.util.Arrays;
import java.util.Base64;
import java.util.List;
import java.util.Locale;
import java.util.Map;
import javax.net.ssl.KeyManagerFactory;
import javax.net.ssl.SSLContext;
import javax.net.ssl.TrustManagerFactory;
import org.lucenerust.opensearch.NativeMl;
import org.opensearch.OpenSearchStatusException;
import org.opensearch.core.rest.RestStatus;

/** Per-connector TLS configuration. All certificate material comes from encrypted connector fields. */
final class MlMutualTls {
    private MlMutualTls() {}

    static boolean enabled(Map<String, Object> connector) {
        return connector.get("client_config") instanceof Map<?, ?> config
            && Boolean.parseBoolean(String.valueOf(config.get("mutual_tls_enabled")));
    }

    static void validate(Map<String, Object> body, Map<String, Object> prior, boolean allowed) {
        if (!enabled(body)) return;
        Object protocol = body.get("protocol");
        boolean existing = enabled(prior);
        if (!"http".equals(protocol) && !(existing && protocol.equals(prior.get("protocol")))) {
            throw new IllegalArgumentException("Mutual TLS is not supported for connector protocol [" + protocol
                + "]. mutual_tls_enabled is only applied to the non-streaming [http] protocol, so enabling it here would have no effect.");
        }
        if (!existing && !allowed) {
            throw new OpenSearchStatusException(MlSettings.ML_COMMONS_MUTUAL_TLS_DISABLED_MESSAGE, RestStatus.FORBIDDEN);
        }
        if (existing && java.util.Objects.equals(body.get("actions"), prior.get("actions"))
            && java.util.Objects.equals(body.get("parameters"), prior.get("parameters"))) return;
        if (body.get("actions") instanceof List<?> actions) {
            for (var entry : actions) {
                if (!(entry instanceof Map<?, ?> action)) continue;
                String url = RemoteModels.fill(String.valueOf(action.get("url")), RemoteModels.strings(body.get("parameters"))).trim();
                if (url.regionMatches(true, 0, "http://", 0, 7)) {
                    throw new IllegalArgumentException("Mutual TLS cannot be used with the cleartext endpoint [" + url
                        + "]. mutual_tls_enabled requires an https:// action URL: over http:// there is no TLS handshake, so the client "
                        + "certificate is never presented and the request is not encrypted.");
                }
            }
        }
    }

    static void configure(HttpClient.Builder client, Map<String, Object> connector, String key) {
        if (!enabled(connector)) return;
        var config = (Map<?, ?>) connector.get("client_config");
        if (!"http".equals(connector.get("protocol")) || Boolean.parseBoolean(String.valueOf(config.get("skip_ssl_verification")))) {
            throw new IllegalArgumentException("Mutual TLS requires an HTTP connector with server certificate verification");
        }
        if (!(connector.get("credential") instanceof Map<?, ?> encrypted)) {
            throw new IllegalArgumentException("Credentials are required when mutual TLS is enabled");
        }
        if (!read(key, encrypted, "api_key", "").isBlank()) {
            throw new IllegalArgumentException("Mixed authentication methods are not allowed.");
        }
        String type = config.get("keystore_type") instanceof String s ? s.trim().toUpperCase(Locale.ROOT) : "PEM";
        char[] password = read(key, encrypted, "keystore_password", "").toCharArray();
        try {
            var store = KeyStore.getInstance("PKCS12");
            if (type.equals("PKCS12")) {
                byte[] data = Base64.getDecoder().decode(read(key, encrypted, "client_cert_pkcs12", null));
                try {
                    store.load(new ByteArrayInputStream(data), password);
                } finally {
                    Arrays.fill(data, (byte) 0);
                }
                if (java.util.Collections.list(store.aliases()).stream().noneMatch(a -> hasKey(store, a))) {
                    throw new IllegalArgumentException("Client key is required");
                }
            } else if (type.equals("PEM")) {
                store.load(null, null);
                var chain = certificates(read(key, encrypted, "client_cert_pem", null));
                for (int i = 1; i < chain.length; i++) chain[i - 1].verify(chain[i].getPublicKey());
                var clientKey = privateKey(read(key, encrypted, "client_key_pem", null), chain[0].getPublicKey().getAlgorithm());
                store.setKeyEntry("client", clientKey, password, chain);
            } else {
                throw new IllegalArgumentException("Unsupported keystore type. Supported types are: PEM, PKCS12");
            }
            var keys = KeyManagerFactory.getInstance(KeyManagerFactory.getDefaultAlgorithm());
            keys.init(store, password);
            var trust = TrustManagerFactory.getInstance(TrustManagerFactory.getDefaultAlgorithm());
            KeyStore authorities = null;
            if (encrypted.containsKey("ca_cert_pem")) {
                authorities = KeyStore.getInstance("PKCS12");
                authorities.load(null, null);
                int i = 0;
                for (var ca : certificates(read(key, encrypted, "ca_cert_pem", null))) authorities.setCertificateEntry("ca-" + i++, ca);
            }
            trust.init(authorities);
            var context = SSLContext.getInstance("TLS");
            context.init(keys.getKeyManagers(), trust.getTrustManagers(), null);
            client.sslContext(context);
        } catch (java.security.GeneralSecurityException | java.io.IOException e) {
            throw new IllegalArgumentException("Unable to initialize connector mutual TLS", e);
        } finally {
            Arrays.fill(password, '\0');
        }
    }

    private static boolean hasKey(KeyStore store, String alias) {
        try {
            return store.entryInstanceOf(alias, KeyStore.PrivateKeyEntry.class);
        } catch (java.security.KeyStoreException e) {
            throw new IllegalArgumentException("Could not read client keystore", e);
        }
    }

    private static String read(String key, Map<?, ?> encrypted, String name, String fallback) {
        if (!encrypted.containsKey(name) && fallback != null) return fallback;
        if (!(encrypted.get(name) instanceof String value)) throw new IllegalArgumentException("Missing " + name);
        String clear = NativeMl.mlCredentialDecrypt(key, value);
        if (clear == null) throw new IllegalArgumentException("Failed to decrypt " + name);
        return clear;
    }

    private static String pem(String input) {
        return input.contains("-----BEGIN") ? input : new String(Base64.getDecoder().decode(input.trim()), StandardCharsets.US_ASCII);
    }

    private static X509Certificate[] certificates(String input) throws java.security.cert.CertificateException {
        String chain = pem(input).trim();
        if (!chain.startsWith("-----BEGIN CERTIFICATE-----")) throw new IllegalArgumentException("Invalid PEM certificate");
        var parsed = CertificateFactory.getInstance("X.509")
            .generateCertificates(new ByteArrayInputStream(chain.getBytes(StandardCharsets.US_ASCII)));
        if (parsed.isEmpty()) throw new IllegalArgumentException("Empty certificate chain");
        return parsed.toArray(X509Certificate[]::new);
    }

    private static PrivateKey privateKey(String input, String algorithm) throws java.security.GeneralSecurityException {
        String block = pem(input).trim();
        String start = "-----BEGIN PRIVATE KEY-----", end = "-----END PRIVATE KEY-----";
        if (!block.startsWith(start) || !block.endsWith(end)) throw new IllegalArgumentException("Expected a PKCS#8 private key");
        byte[] bytes = Base64.getDecoder().decode(block.substring(start.length(), block.length() - end.length()).replaceAll("\\s", ""));
        try {
            return KeyFactory.getInstance(algorithm).generatePrivate(new PKCS8EncodedKeySpec(bytes));
        } finally {
            Arrays.fill(bytes, (byte) 0);
        }
    }
}
