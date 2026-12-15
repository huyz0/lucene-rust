/*
 * Licensed under the Apache License, Version 2.0 -- see the repository's LICENSE.
 */
package org.lucenerust.opensearch.ml;

import static org.mockito.ArgumentMatchers.*;
import static org.mockito.Mockito.*;

import java.util.LinkedHashMap;
import java.util.List;
import java.util.Map;
import java.util.Objects;
import org.opensearch.action.get.GetResponse;
import org.opensearch.action.support.PlainActionFuture;
import org.opensearch.action.update.UpdateRequest;
import org.opensearch.common.settings.Setting;
import org.opensearch.common.settings.Settings;
import org.opensearch.common.unit.TimeValue;
import org.opensearch.common.util.concurrent.ThreadContext;
import org.opensearch.core.action.ActionListener;
import org.opensearch.ml.action.tasks.StockBatchReply;
import org.opensearch.threadpool.ThreadPool;
import org.opensearch.transport.client.Client;

/** Exercise real batch task handlers. Only the provider response and task storage are simulated. */
public final class MlBatchReplyCheck {
    private static void check(Object expected, Object actual) {
        if (!Objects.equals(expected, actual)) throw new AssertionError(expected + " != " + actual);
    }

    private static Map<String, Object> run(Map<String, Object> job, String previous, Map<String, Object> data,
                                           boolean cancel, int status) throws Exception {
        return run(job, previous, data, cancel, status, false, false);
    }

    private static Map<String, Object> run(Map<String, Object> job, String previous, Map<String, Object> data,
                                           boolean cancel, int status, boolean scheduled, boolean conflict) throws Exception {
        return run(job, previous, data, cancel, status, scheduled, conflict, null, new ThreadContext(Settings.EMPTY));
    }

    private static Map<String, Object> run(Map<String, Object> job, String previous, Map<String, Object> data,
                                           boolean cancel, int status, boolean scheduled, boolean conflict,
                                           String tenant, ThreadContext context) throws Exception {
        var ml = mock(MlCommons.class);
        var client = mock(Client.class);
        var pool = mock(ThreadPool.class);
        Settings settings = Settings.builder().put("plugins.ml_commons.multi_tenancy_enabled", tenant != null).build();
        when(client.threadPool()).thenReturn(pool);
        when(pool.getThreadContext()).thenReturn(context);
        when(ml.client()).thenReturn(client);
        when(ml.setting(any())).thenAnswer(call -> call.<Setting<?>>getArgument(0).get(settings));
        var remote = mock(RemoteModels.class);
        when(ml.remote()).thenReturn(remote);
        when(remote.enabled()).thenReturn(true);
        var record = mock(GetResponse.class);
        when(record.isExists()).thenReturn(true);
        when(record.getId()).thenReturn("job-1");
        when(record.getSeqNo()).thenReturn(41L);
        when(record.getPrimaryTerm()).thenReturn(3L);
        when(record.getSourceAsMap()).thenReturn(Map.of("task_type", "BATCH_PREDICTION", "function_name", "REMOTE",
            "model_id", "provider", "state", previous, "remote_job", job));
        doAnswer(call -> {
            check(tenant, MlTenant.current(client));
            call.<ActionListener<GetResponse>>getArgument(2).onResponse(record);
            return null;
        }).when(ml).getDoc(eq(MlIndices.TASK), eq("job-1"), any());
        String action = cancel ? "cancel_batch_predict" : "batch_predict_status";
        var connector = Map.of("credential", Map.of("access_key", "synthetic", "secret_key", "synthetic"), "actions", List.of(Map.of("action_type", action, "request_body", "{}")));
        doAnswer(call -> {
            call.<ActionListener<Map<String, Object>>>getArgument(1).onResponse(Map.of("algorithm", "REMOTE", "connector", connector));
            return null;
        }).when(ml).getModel(eq("provider"), any());
        doAnswer(call -> {
            check(tenant, MlTenant.current(client));
            var model = call.<Map<String, Object>>getArgument(0);
            var source = (Map<?, ?>) model.get("connector");
            call.<ActionListener<Long>>getArgument(1).onResponse(source.containsKey("actions") ? 17L : 18L);
            return null;
        }).when(remote).open(anyMap(), any());
        doAnswer(call -> {
            call.<Runnable>getArgument(0).run();
            return null;
        }).when(ml).remoteWork(any());
        when(remote.predict(eq(17L), eq("REMOTE"), eq(action), anyMap())).thenAnswer(call -> {
            var input = call.<Map<String, Object>>getArgument(3);
            check("job-1", ((Map<?, ?>) input.get("parameters")).get("TransformJobName"));
            if (scheduled && status == 503) throw new IllegalArgumentException("offline");
            var tensor = Map.of("status_code", status, "output", List.of(Map.of("dataAsMap", data)));
            return Map.of("inference_results", List.of(tensor));
        });
        var persisted = new LinkedHashMap<String, Object>();
        doAnswer(call -> {
            UpdateRequest update = call.getArgument(0);
            check(41L, update.ifSeqNo());
            check(3L, update.ifPrimaryTerm());
            if (conflict) {
                call.<ActionListener<?>>getArgument(1).onFailure(new org.opensearch.OpenSearchStatusException(
                    "changed", org.opensearch.core.rest.RestStatus.CONFLICT));
                return null;
            }
            persisted.putAll(update.doc().sourceAsMap());
            call.<ActionListener<?>>getArgument(1).onResponse(null);
            return null;
        }).when(client).update(any(UpdateRequest.class), any());
        PlainActionFuture<MlActions.Response> answer = PlainActionFuture.newFuture();
        doAnswer(call -> {
            call.<ActionListener<Map<String, Object>>>getArgument(1).onResponse(Map.of("state", "COMPLETED"));
            return null;
        }).when(ml).getTask(eq("job-1"), any());
        if (scheduled) MlBatch.poll(ml, "job-1", tenant, ActionListener.wrap(response -> {
            check(null, MlTenant.current(client));
            answer.onResponse(response);
        }, answer::onFailure));
        else MlBatch.task(ml, "job-1", cancel, answer);
        verify(ml).closeConnector(17L);
        if (cancel) check(Map.of(), persisted);
        if (!scheduled || conflict) verify(remote, never()).putFailure(anyLong(), any());
        if (conflict) {
            check(Map.of(), persisted);
            return MlCommons.parse(answer.actionGet(TimeValue.timeValueSeconds(3)).json);
        }
        check(null, MlTenant.current(client));
        if (scheduled && tenant == null) {
            var failure = org.mockito.ArgumentCaptor.forClass(MlBatchFailure.class);
            verify(remote).putFailure(eq(18L), failure.capture());
            verify(ml).closeConnector(18L);
            check("test.bucket", failure.getValue().bucket());
            check("job-1", failure.getValue().job());
            if (status == 503) {
                check("UNREACHABLE", persisted.get("state"));
                check("Unable to reach the Job: job-1. Error Message: offline", failure.getValue().body());
                try {
                    answer.actionGet(TimeValue.timeValueSeconds(3));
                    throw new AssertionError("Expected poll failure");
                } catch (IllegalArgumentException expected) {
                    check("offline", expected.getMessage());
                }
                return persisted;
            }
            if (!failure.getValue().body().contains("TransformJobStatus=Failed")) throw new AssertionError("missing failure details");
        }
        var result = MlCommons.parse(answer.actionGet(TimeValue.timeValueSeconds(3)).json);
        if (cancel) return result;
        check(result.get("state"), persisted.get("state"));
        check(result.get("remote_job"), persisted.get("remote_job"));
        return Map.of("state", result.get("state"), "remote_job", result.get("remote_job"));
    }

    public static void main(String[] args) throws Exception {
        Map<String, Object> job = Map.of("TransformJobArn", "local/job-1", "starting", "retained");
        var context = new ThreadContext(Settings.EMPTY);
        for (String tenant : List.of("blue", "red")) {
            Map<String, Object> data = Map.of("TransformJobStatus", "Completed", "label", tenant);
            var result = run(job, "RUNNING", data, false, 200, true, false, tenant, context);
            check("COMPLETED", result.get("state"));
            check(StockBatchReply.refresh(job, "RUNNING", data), result);
        }
        for (String step : List.of("InProgress", "Stopping", "Stopped", "PartiallyCompleted", "TIMEOUT", "Failed", "unknown")) {
            String previous = step.equals("Stopped") ? "CANCELLING" : "RUNNING";
            Map<String, Object> data = Map.of("TransformJobStatus", step, "count", 4);
            check(StockBatchReply.refresh(job, previous, data), run(job, previous, data, false, 200));
        }
        check(StockBatchReply.cancel(200), run(job, "RUNNING", Map.of(), true, 200).get("status"));
        for (int code : List.of(202, 204, 500)) {
            try {
                StockBatchReply.cancel(code);
                throw new AssertionError("Stock accepted cancellation with " + code);
            } catch (org.opensearch.OpenSearchException expected) {
                try {
                    run(job, "RUNNING", Map.of(), true, code);
                    throw new AssertionError("Accepted cancellation with " + code);
                } catch (org.opensearch.OpenSearchException actual) {
                    check(expected.getMessage(), actual.getMessage());
                }
            }
        }
        Map<String, Object> queued = Map.of("TransformJobArn", "local/job-1", "job_name", "job-1", "num_of_retries", 10,
            "dlq", Map.of("region", "us-east-1", "bucket", "test.bucket"));
        Map<String, Object> failed = Map.of("TransformJobStatus", "Failed", "dlq", Map.of("bucket", "unsolicited", "region", "us-east-1"));
        check("FAILED", run(queued, "RUNNING", failed, false, 200).get("state"));
        check("FAILED", run(queued, "RUNNING", failed, false, 200, true, false).get("state"));
        check("COMPLETED", run(queued, "RUNNING", failed, false, 200, true, true).get("state"));
        check("UNREACHABLE", run(queued, "RUNNING", Map.of(), false, 503, true, false).get("state"));
        System.out.println("Scheduled failure delivery, stale-poll conflict and manual refresh checked");
        System.out.println("Seven provider transitions and four cancellation replies matched the bundled handlers");
    }
}
