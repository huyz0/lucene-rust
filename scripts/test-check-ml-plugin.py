"""Offline regression tests for the ML lifecycle comparison."""
from pathlib import Path
import runpy
import unittest
from unittest.mock import Mock, call, patch

ml = runpy.run_path(str(Path(__file__).with_name("check-ml-plugin.py")))
recovery = runpy.run_path(str(Path(__file__).with_name("check-ml-deployment.py")))
SYNC = "plugins.ml_commons.sync_up_job_interval_in_seconds"


def setting(value):
    return call("PUT", "/_cluster/settings", {"transient": {SYNC: value}})


def lifecycle(prior, state):
    node = Mock()
    node.ok.side_effect = [
        {"transient": prior}, {}, {"task_id": "register"}, {"model_state": "REGISTERED"},
        {"task_id": "deploy"}, {"model_state": "DEPLOYED"}, {"worker": {"stats": {"mid": "ok"}}},
        {"model_state": state, "planning_worker_node_count": 0, "current_worker_node_count": 0}, {},
    ]
    node.task.side_effect = [{"model_id": "mid"}, {"state": "COMPLETED"}]
    node.call.side_effect = [(400, {}), (200, {}), (400, {}), (200, {}), (404, {"error": {"reason": "missing mid"}})]
    return node


class RecoveryChecks(unittest.TestCase):
    @patch("time.sleep")
    def test_orphan_cleanup_waits_for_task_and_predictor(self, sleep):
        node = Mock()
        node.ok.side_effect = [
            {"nodes": {"w": {"tasks": {"first": {}}}}},
            {"nodes": {"w": {"models": {"m": {"model_state": "DEPLOYED"}}}}},
            {}, {"nodes": {"w": {}}},
        ]
        recovery["wait_for_worker_cleanup"](node, "w", "m", "first")
        self.assertEqual(sleep.call_count, 2)
        node.ok.side_effect = [{}, {"nodes": {"other": {}}}]
        with self.assertRaisesRegex(AssertionError, "missing deployment worker"):
            recovery["wait_for_worker_cleanup"](node, "w", "m", "first")

    def test_prediction_requires_one_correct_holder_on_every_survivor(self):
        model = {"model_state": "DEPLOYED", "planning_worker_nodes": ["w"], "current_worker_node_count": 1}

        def profile(holders, state="DEPLOYED"):
            return {"models": {"m": {"nodes": {"w": {"model_state": state}}, "worker_nodes": holders}}}

        for invalid in (profile([]), profile(["other"]), profile(["w", "other"]), profile(["w"], "DEPLOYING")):
            nodes = [Mock() for _ in range(3)]
            for node in nodes:
                node.ok.side_effect = [model, profile(["w"])]
            nodes[-1].ok.side_effect = [model, invalid]
            with self.subTest(invalid=invalid), patch("time.monotonic", side_effect=[0, 61]), \
                    self.assertRaisesRegex(AssertionError, "deployment not visible"):
                recovery["wait_for_deployment"](nodes, "w", "m", False)


class LifecycleChecks(unittest.TestCase):
    def test_cron_is_paused_and_restored_without_normalizing_bad_states(self):
        for ours_state, stock_state in [("UNDEPLOYED", "UNDEPLOYED"), ("UNDEPLOYED", "DEPLOY_FAILED"),
                                         ("DEPLOY_FAILED", "DEPLOY_FAILED")]:
            ours = lifecycle({SYNC: "7"}, ours_state)
            stock = lifecycle({}, stock_state)
            c = ml["Check"]()
            with patch.multiple(ml["golden"], MODELS=[("tiny", "bert")], CASES=[("mean", True)], TEXTS=[]):
                ml["models"](c, ours, stock, {"tiny": b"model"})
            self.assertEqual(bool(c.failed), "DEPLOY_FAILED" in (ours_state, stock_state))
            for node, prior in [(ours, "7"), (stock, None)]:
                self.assertEqual(node.ok.call_args_list[1], setting(0))
                self.assertEqual(node.ok.call_args_list[-1], setting(prior))

    def test_live_updates_pause_sync_and_restore_settings_on_failure(self):
        ours, stock = Mock(), Mock()
        ours.ok.return_value = {"transient": {SYNC: "5"}}
        stock.ok.return_value = {"transient": {}}

        def compare(*args):
            self.assertEqual(ours.ok.call_args, setting(0))
            self.assertEqual(stock.ok.call_args, setting(0))
            raise AssertionError("disabled prediction succeeded")

        with patch.object(ml["modelops_check"], "modelops", side_effect=compare):
            with self.assertRaisesRegex(AssertionError, "disabled prediction succeeded"):
                ml["modelops"](ml["Check"](), ours, stock, {})
        self.assertEqual(ours.ok.call_args, setting("5"))
        self.assertEqual(stock.ok.call_args, setting(None))

    def test_partial_setup_restores_both_nodes(self):
        ours, stock = Mock(), Mock()
        ours.ok.side_effect = [{"transient": {SYNC: "5"}}, {}, {}]
        stock.ok.side_effect = [{"transient": {}}, RuntimeError("settings timeout"), {}]
        with self.assertRaisesRegex(RuntimeError, "settings timeout"):
            ml["models"](ml["Check"](), ours, stock, {})
        self.assertEqual(ours.ok.call_args, setting("5"))
        self.assertEqual(stock.ok.call_args, setting(None))


modelops = runpy.run_path(str(Path(__file__).with_name("ml-modelops-check.py")))


class DeploymentUpdateTests(unittest.TestCase):
    deploying = (409, {"error": {"type": "status_exception", "reason": "Model is deploying. Please wait."}})

    def put(self, responses):
        node = Mock()
        node.call.side_effect = responses
        body = {"rate_limiter": {"limit": "2", "unit": "MINUTES"}}
        with patch.object(modelops["time"], "sleep"):
            result = modelops["put_deployed"](node, "/model", body)
        self.assertEqual(node.call.call_args_list, [call("PUT", "/model", body)] * len(responses))
        return result

    def test_deployment_outlasts_three_attempts(self):
        self.assertEqual(self.put([self.deploying] * 4 + [(200, {})]), (200, {}))

    def test_permanent_deployment_failure_is_returned(self):
        with patch.object(modelops["time"], "monotonic", side_effect=[0, 0.2, 30]):
            self.assertEqual(self.put([self.deploying] * 2), self.deploying)

    def test_other_errors_are_not_retried_for_thirty_seconds(self):
        conflict = (409, {"error": "conflict"})
        self.assertEqual(self.put([conflict] * 3), conflict)
        self.assertEqual(self.put([(400, "invalid")]), (400, "invalid"))


if __name__ == "__main__":
    unittest.main()
