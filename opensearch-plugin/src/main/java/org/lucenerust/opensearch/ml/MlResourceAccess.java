/*
 * Licensed under the Apache License, Version 2.0 -- see the repository's LICENSE.
 */
package org.lucenerust.opensearch.ml;

import java.util.Collections;
import java.util.LinkedHashMap;
import java.util.List;
import java.util.Locale;
import java.util.Map;

import org.apache.lucene.search.join.ScoreMode;
import org.opensearch.OpenSearchStatusException;
import org.opensearch.commons.authuser.User;
import org.opensearch.transport.client.Client;
import org.opensearch.core.rest.RestStatus;
import org.opensearch.index.query.BoolQueryBuilder;
import org.opensearch.index.query.QueryBuilders;
import org.opensearch.search.builder.SearchSourceBuilder;

/** Model group and connector permissions from the authenticated transport context, never request JSON. */
record MlResourceAccess(User user, boolean connector) {
    static MlResourceAccess current(MlCommons ml) {
        return from(ml.client(), ml.setting(MlSettings.ML_COMMONS_MODEL_ACCESS_CONTROL_ENABLED), false);
    }

    static MlResourceAccess connector(Client client, boolean enabled) {
        return from(client, enabled, true);
    }

    static User caller(Client client) {
        return from(client, true, false).user();
    }

    static String username(Client client) {
        User caller = caller(client);
        return caller == null ? null : caller.getName();
    }

    private static MlResourceAccess from(Client client, boolean enabled, boolean connector) {
        if (!enabled) {
            return new MlResourceAccess(null, connector);
        }
        String info = client.threadPool().getThreadContext().getTransient("_opendistro_security_user_info");
        User caller = User.parse(info);
        if (info != null && !info.isEmpty() && caller == null) {
            throw new OpenSearchStatusException("Invalid user context", RestStatus.FORBIDDEN);
        }
        return new MlResourceAccess(caller, connector);
    }

    private boolean admin() {
        return user != null && user.getRoles().contains("all_access");
    }

    boolean unrestricted() {
        return user == null || admin();
    }

    private boolean owns(Map<String, Object> group) {
        return group.get("owner") instanceof Map<?, ?> owner && user.getName().equals(owner.get("name"));
    }

    private boolean sharesRole(Map<String, Object> group) {
        return group.get("backend_roles") instanceof List<?> roles && !Collections.disjoint(user.getBackendRoles(), roles);
    }

    void check(Map<String, Object> group) {
        if (unrestricted() || group.get("owner") == null) {
            return;
        }
        boolean permitted = switch (String.valueOf(group.get("access"))) {
            case "public" -> true;
            case "private" -> owns(group);
            case "restricted" -> sharesRole(group);
            default -> false;
        };
        if (!permitted) {
            throw new OpenSearchStatusException(
                connector ? "You don't have permission to access this connector" : "You don't have permission to access this model group.",
                RestStatus.FORBIDDEN
            );
        }
    }

    void create(Map<String, Object> body, Map<String, Object> fields) {
        if (user != null) {
            Map<String, Object> owner = new LinkedHashMap<>();
            owner.put("name", user.getName());
            owner.put("backend_roles", user.getBackendRoles());
            owner.put("roles", user.getRoles());
            owner.put("custom_attribute_names", user.getCustomAttNames());
            owner.put("user_requested_tenant", user.getRequestedTenant());
            owner.put("user_requested_tenant_access", user.getRequestedTenantAccess());
            fields.put("owner", owner);
        }
        permissions(body, fields);
    }

    void update(Map<String, Object> group, Map<String, Object> body, Map<String, Object> fields) {
        boolean change = changesAccess(body);
        if (!connector && !unrestricted()) {
            if (change && !owns(group)) {
                throw new IllegalArgumentException("Only owner or admin can update access control data.");
            }
            if (!owns(group) && !sharesRole(group)) {
                throw new IllegalArgumentException("You don't have permission to update this model group.");
            }
        }
        if (change) {
            if ("restricted".equals(body.get("access_mode")) && "restricted".equals(group.get("access"))
                && body.get("backend_roles") == null && body.get("add_all_backend_roles") == null) {
                return;
            }
            permissions(body, fields);
            if (!fields.containsKey("backend_roles")) {
                fields.put("backend_roles", List.of());
            }
        }
    }

    private static boolean changesAccess(Map<String, Object> body) {
        return body.get("access_mode") != null || body.get("backend_roles") != null || body.get("add_all_backend_roles") != null;
    }

    private void permissions(Map<String, Object> body, Map<String, Object> fields) {
        if (user == null) {
            if (changesAccess(body)) {
                throw new IllegalArgumentException(
                    "You cannot specify model access control parameters because the Security plugin or model access control is disabled on your cluster."
                );
            }
            if (!connector) {
                fields.put("access", "public");
            }
            return;
        }
        if (!(body.getOrDefault("backend_roles", List.of()) instanceof List<?> roles)
            || roles.stream().anyMatch(role -> !(role instanceof String))) {
            throw new IllegalArgumentException("Expected a list of backend roles.");
        }
        boolean all = Boolean.TRUE.equals(body.get("add_all_backend_roles"));
        boolean shared = all || !roles.isEmpty();
        String mode = String.valueOf(body.getOrDefault("access_mode", shared ? "restricted" : "private")).toLowerCase(Locale.ROOT);
        switch (mode) {
            case "private", "public" -> {
                if (shared) {
                    throw new IllegalArgumentException("You can specify backend roles only for a model group with the restricted access mode.");
                }
            }
            case "restricted" -> fields.put("backend_roles", restrictedRoles(roles, all));
            default -> throw new IllegalArgumentException("Invalid access mode: " + mode);
        }
        fields.put("access", mode);
    }

    private List<?> restrictedRoles(List<?> roles, boolean all) {
        if (all && !roles.isEmpty()) {
            throw new IllegalArgumentException("You cannot specify backend roles and add all backend roles at the same time.");
        }
        if (all && admin()) {
            throw new IllegalArgumentException("Admin users cannot add all backend roles to a model group.");
        }
        if (!admin() && user.getBackendRoles().isEmpty()) {
            throw new IllegalArgumentException("You must have at least one backend role to register a restricted model group.");
        }
        if (!all && roles.isEmpty()) {
            throw new IllegalArgumentException("You must specify one or more backend roles or add all backend roles to register a restricted model group.");
        }
        if (!admin() && !user.getBackendRoles().containsAll(roles)) {
            throw new IllegalArgumentException("You don't have the backend roles specified.");
        }
        return all ? user.getBackendRoles() : roles;
    }

    void filter(SearchSourceBuilder source) {
        if (unrestricted()) {
            return;
        }
        var owner = QueryBuilders.nestedQuery("owner", QueryBuilders.termQuery("owner.name.keyword", user.getName()), ScoreMode.None);
        var visible = QueryBuilders.boolQuery()
            .should(QueryBuilders.termQuery("access", "public"))
            .should(QueryBuilders.termsQuery("backend_roles.keyword", user.getBackendRoles()))
            .should(QueryBuilders.boolQuery().must(owner).must(QueryBuilders.termQuery("access", "private")));
        if (source.query() == null) {
            source.query(visible);
        } else if (source.query() instanceof BoolQueryBuilder bool) {
            bool.filter(visible);
        } else {
            source.query(QueryBuilders.boolQuery().must(source.query()).filter(visible));
        }
    }
}
