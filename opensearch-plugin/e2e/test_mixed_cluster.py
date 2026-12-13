"""Negative controls for mixed-cluster comparisons. No running nodes required."""
import unittest
from unittest.mock import patch

import mixed_cluster as mixed


class MixedChecks(unittest.TestCase):
    def test_sole_worker_on_every_coordinator(self):
        good = {"model_state": "DEPLOYED", "planning_worker_nodes": ["worker"], "current_worker_node_count": 1}
        for replacement in (good, dict(good, planning_worker_nodes=["other"]),
                            dict(good, current_worker_node_count=2), dict(good, model_state="DEPLOYING")):
            replies = [(200, good), (200, replacement), (200, good)]
            with patch.object(mixed, "req", side_effect=replies) as request, patch.object(mixed, "OUT", []):
                mixed.check_worker("m", "worker")
                self.assertEqual([call.args[0] for call in request.call_args_list], ["s1", "s2", "p1"])
                self.assertEqual(bool(mixed.OUT), replacement != good)

    def test_search_proof(self):
        good = {"timed_out": False, "_shards": {"successful": 1, "total": 1, "failed": 0},
                "hits": {"hits": [{"_id": "p1"}, {"_id": "s1"}]}}
        cases = [
            (200, good, False),
            (503, good, True),
            (200, dict(good, timed_out=True), True),
            (200, dict(good, _shards={"successful": 1, "total": 2, "failed": 1}), True),
            (200, dict(good, hits={"hits": [{"_id": "p1"}, {"_id": "p1"}]}), True),
            (200, {}, True),
        ]
        for status, body, failed in cases:
            with self.subTest(body=body, status=status), patch.object(mixed, "OUT", []):
                mixed.check_hits("search", (status, body), ["s1", "p1"])
                self.assertEqual(any("[DIFF]" in line for line in mixed.OUT), failed)

    @patch.object(mixed, "req", return_value=(200, {"task_id": "task"}))
    def test_registration_and_deployment_must_both_finish(self, request):
        registered = {"state": "COMPLETED", "model_id": "m"}
        for state in ("FAILED", "TIMEOUT", "COMPLETED_WITH_ERROR"):
            with self.subTest(state=state):
                request.reset_mock()
                with patch.object(mixed, "task", return_value=dict(registered, state=state)):
                    self.assertIsNone(mixed.register_deploy("p1", "test")[0])
                    self.assertEqual(request.call_count, 1)
                with patch.object(mixed, "task", side_effect=[registered, {"state": state}]):
                    self.assertIsNone(mixed.register_deploy("s1", "test")[0])
        with patch.object(mixed, "task", side_effect=[registered, {"state": "COMPLETED"}]):
            self.assertEqual(mixed.register_deploy("p1", "test")[0], "m")


if __name__ == "__main__":
    unittest.main()
