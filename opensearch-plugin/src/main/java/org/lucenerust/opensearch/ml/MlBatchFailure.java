/*
 * Licensed under the Apache License, Version 2.0 -- see the repository's LICENSE.
 */
package org.lucenerust.opensearch.ml;

import java.util.LinkedHashMap;
import java.util.Map;
import org.apache.logging.log4j.LogManager;
import org.opensearch.core.action.ActionListener;

/** One best-effort S3 delivery after the scheduled poll wins its task update. */
record MlBatchFailure(String bucket, String region, String job, String body) {
    static MlBatchFailure prepare(Map<String, Object> job, String state, Exception failure) {
        if (!(job.get("dlq") instanceof Map<?, ?> queue) || !(queue.get("bucket") instanceof String bucket)
            || !(queue.get("region") instanceof String region)) return null;
        String name = String.valueOf(job.getOrDefault("TransformJobName", job.get("job_name")));
        Map<String, Object> details = new LinkedHashMap<>(job);
        details.remove("dlq");
        if ("UNREACHABLE".equals(state) && failure != null) {
            return new MlBatchFailure(bucket, region, name, "Unable to reach the Job: " + name + ". Error Message: " + failure.getMessage());
        }
        return "FAILED".equals(state) ? new MlBatchFailure(bucket, region, name, details.toString()) : null;
    }

    void deliver(MlCommons ml, Map<String, Object> model) {
        // Use only the stored connector credentials. The job cannot supply a URL,
        // headers, client certificate, template, or authentication material.
        if (!(model.get("connector") instanceof Map<?, ?> source) || !(source.get("credential") instanceof Map<?, ?> credentials)
            || !credentials.containsKey("access_key") || !credentials.containsKey("secret_key")) {
            warn();
            return;
        }
        var connector = Map.of("protocol", "aws_sigv4", "credential", credentials);
        try {
            ml.remote().open(Map.of("connector", connector), ActionListener.wrap(handle -> {
                try {
                    ml.remoteWork(() -> {
                        try {
                            ml.remote().putFailure(handle, this);
                        } catch (InterruptedException e) {
                            Thread.currentThread().interrupt();
                            warn();
                        } catch (Exception e) {
                            warn();
                        } finally {
                            ml.closeConnector(handle);
                        }
                    });
                } catch (RuntimeException e) {
                    ml.closeConnector(handle);
                    throw e;
                }
            }, e -> warn()));
        } catch (RuntimeException e) {
            warn();
        }
    }

    private static void warn() {
        LogManager.getLogger(MlBatchFailure.class).warn("Failed to deliver the batch failure record to S3");
    }
}
