/*
 * Licensed under the Apache License, Version 2.0 -- see the repository's LICENSE.
 */
package org.opensearch.ml.action.tasks;

import static org.mockito.ArgumentMatchers.any;
import static org.mockito.ArgumentMatchers.eq;
import static org.mockito.Mockito.CALLS_REAL_METHODS;
import static org.mockito.Mockito.doAnswer;
import static org.mockito.Mockito.mock;
import static org.opensearch.ml.common.settings.MLCommonsSettings.*;

import java.util.LinkedHashMap;
import java.util.List;
import java.util.Map;
import java.util.regex.Pattern;
import org.opensearch.action.support.PlainActionFuture;
import org.opensearch.common.settings.Settings;
import org.opensearch.common.unit.TimeValue;
import org.opensearch.core.action.ActionListener;
import org.opensearch.ml.common.MLTask;
import org.opensearch.ml.common.MLTaskState;
import org.opensearch.ml.common.MLTaskType;
import org.opensearch.ml.common.output.model.ModelTensor;
import org.opensearch.ml.common.output.model.ModelTensorOutput;
import org.opensearch.ml.common.output.model.ModelTensors;
import org.opensearch.ml.common.transport.MLTaskResponse;
import org.opensearch.ml.common.transport.task.MLCancelBatchJobResponse;
import org.opensearch.ml.common.transport.task.MLTaskGetResponse;
import org.opensearch.ml.task.MLTaskManager;

/** Feed deterministic provider responses into the bundled 3.9 handlers without a network call. */
public final class StockBatchReply {
    private static MLTaskResponse reply(int status, Map<String, Object> data) {
        var tensor = ModelTensor.builder().name("response").dataAsMap(data).build();
        var outputs = new ModelTensors(List.of(tensor));
        outputs.setStatusCode(status);
        return MLTaskResponse.builder().output(ModelTensorOutput.builder().mlModelOutputs(List.of(outputs)).build()).build();
    }

    public static String cancel(int code) throws Exception {
        var handler = mock(CancelBatchJobTransportAction.class, CALLS_REAL_METHODS);
        var method = CancelBatchJobTransportAction.class.getDeclaredMethod("processTaskResponse", MLTaskResponse.class, ActionListener.class);
        method.setAccessible(true);
        PlainActionFuture<MLCancelBatchJobResponse> result = PlainActionFuture.newFuture();
        method.invoke(handler, reply(code, Map.of()), result);
        return result.actionGet(TimeValue.timeValueSeconds(3)).getStatus().name();
    }

    public static Map<String, Object> refresh(Map<String, Object> job, String previous, Map<String, Object> data) {
        var handler = mock(GetTaskTransportAction.class, CALLS_REAL_METHODS);
        var settings = Settings.EMPTY;
        handler.remoteJobStatusFields = ML_COMMONS_REMOTE_JOB_STATUS_FIELD.get(settings);
        handler.remoteJobCompletedStatusRegexPattern = pattern(ML_COMMONS_REMOTE_JOB_STATUS_COMPLETED_REGEX.get(settings));
        handler.remoteJobCancelledStatusRegexPattern = pattern(ML_COMMONS_REMOTE_JOB_STATUS_CANCELLED_REGEX.get(settings));
        handler.remoteJobCancellingStatusRegexPattern = pattern(ML_COMMONS_REMOTE_JOB_STATUS_CANCELLING_REGEX.get(settings));
        handler.remoteJobExpiredStatusRegexPattern = pattern(ML_COMMONS_REMOTE_JOB_STATUS_EXPIRED_REGEX.get(settings));
        handler.remoteJobFailedStatusRegexPattern = pattern(ML_COMMONS_REMOTE_JOB_STATUS_FAILED_REGEX.get(settings));
        handler.mlTaskManager = mock(MLTaskManager.class);
        var persisted = new LinkedHashMap<String, Object>();
        doAnswer(call -> {
            persisted.putAll(call.<Map<String, Object>>getArgument(1));
            call.<ActionListener<?>>getArgument(2).onResponse(null);
            return null;
        }).when(handler.mlTaskManager).updateMLTaskDirectly(eq("job-1"), any(), any());
        var task = MLTask.builder().taskId("job-1").taskType(MLTaskType.BATCH_PREDICTION)
            .state(MLTaskState.valueOf(previous)).remoteJob(new LinkedHashMap<>(job)).build();
        PlainActionFuture<MLTaskGetResponse> result = PlainActionFuture.newFuture();
        handler.processTaskResponse(null, task, "job-1", true, reply(200, data), task.getRemoteJob(), Map.of(), result);
        var updated = result.actionGet(TimeValue.timeValueSeconds(3)).getMlTask();
        if (updated.getState() != persisted.getOrDefault("state", MLTaskState.valueOf(previous))
            || !updated.getRemoteJob().equals(persisted.get("remote_job"))) throw new AssertionError(persisted);
        return Map.of("state", updated.getState().name(), "remote_job", updated.getRemoteJob());
    }

    private static Pattern pattern(String value) {
        return Pattern.compile(value, Pattern.CASE_INSENSITIVE);
    }
}
