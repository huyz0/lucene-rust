"""Offline regression tests for the ML lifecycle comparison."""
from pathlib import Path
import runpy
import unittest
from unittest.mock import Mock, call, patch

ml = runpy.run_path(str(Path(__file__).with_name("check-ml-plugin.py")))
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

    def test_partial_setup_restores_both_nodes(self):
        ours, stock = Mock(), Mock()
        ours.ok.side_effect = [{"transient": {SYNC: "5"}}, {}, {}]
        stock.ok.side_effect = [{"transient": {}}, RuntimeError("settings timeout"), {}]
        with self.assertRaisesRegex(RuntimeError, "settings timeout"):
            ml["models"](ml["Check"](), ours, stock, {})
        self.assertEqual(ours.ok.call_args, setting("5"))
        self.assertEqual(stock.ok.call_args, setting(None))


if __name__ == "__main__":
    unittest.main()
