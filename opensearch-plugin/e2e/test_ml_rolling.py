"""Negative controls for rolling ML checks. No running nodes required."""
import unittest
from unittest.mock import Mock, patch

import ml_mapped
import ml_rolling


class RollingChecks(unittest.TestCase):
    def test_denied_rerank(self):
        for stock in (True, False):
            with self.subTest(stock=stock):
                denied = []
                requests = []

                def call(method, path, query, user, status=200):
                    self.assertEqual((method, user), ("POST", "other"))
                    ids = query["query"].get("ids", {}).get("values", ["1", "4", "9"])
                    if path == "ranked?x&search_pipeline=visible":
                        self.assertEqual(status, 403)
                        denied.append(ids)
                        return
                    return {"hits": {"hits": [{"_id": doc} for doc in ids if doc != "9"]}}

                ml_mapped.denied_rerank(call, "ranked?x", requests, 1, "node", stock)
                self.assertEqual(denied, [["1", "9"], ["4", "9"]] if stock else [["1", "4", "9"]])

    def test_denied_rerank_rejects_hidden_hit_or_provider_call(self):
        both = {"hits": {"hits": [{"_id": "1"}, {"_id": "4"}]}}
        one = {"hits": {"hits": [{"_id": "1"}]}}
        four = {"hits": {"hits": [{"_id": "4"}]}}
        call = Mock(side_effect=[both, {"hits": {"hits": [{"_id": "1"}, {"_id": "9"}]}}])
        with self.assertRaisesRegex(AssertionError, "single-hit denial precondition"):
            ml_mapped.denied_rerank(call, "ranked?x", [], 1, "node", True)
        requests = []
        replies = iter([both, one, four, None])

        def provider(*args):
            if args[-1] == 403:
                requests.append("rank-1")
            return next(replies)

        with self.assertRaisesRegex(AssertionError, "called provider"):
            ml_mapped.denied_rerank(provider, "ranked?x", requests, 1, "node", True)

    @patch.object(ml_rolling.nodectl, "logs")
    def test_only_fresh_stock_deployment_conflicts_qualify_for_rejoin(self, logs):
        log = ("[ERROR][o.o.m.a.d.TransportDeployModelAction] [stock] Failed to deploy model m\n"
               "OpenSearchStatusException[Document version conflict updating m in index .plugins-ml-model]; "
               "nested: VersionConflictEngineException[[m]: version conflict, required seqNo [3]]")
        plan = {"model_state": "PARTIALLY_DEPLOYED", "auto_redeploy_retry_times": 1, "deploy_to_all_nodes": True,
                "planning_worker_nodes": ["a", "b", "c"], "current_worker_node_count": 2}
        members = {"a", "b", "c"}
        error = ml_rolling.IncompleteDeployment(members, {"m": {"a", "b"}}, {"m": plan})
        logs.return_value = log
        self.assertTrue(error.stock_conflict("c", {"stock": 0}))
        self.assertFalse(error.stock_conflict("c", {"stock": len(log)}))
        self.assertFalse(error.stock_conflict("a", {"stock": 0}))
        self.assertFalse(error.stock_conflict("c", {"another": 0}))
        for field, value in (("model_state", "DEPLOY_FAILED"), ("auto_redeploy_retry_times", 0),
                             ("deploy_to_all_nodes", False), ("planning_worker_nodes", ["a", "b"]),
                             ("current_worker_node_count", 3)):
            with patch.dict(plan, {field: value}):
                self.assertFalse(error.stock_conflict("c", {"stock": 0}))
        for original in ("model m", "updating m", ".plugins-ml-model", "VersionConflictEngineException"):
            logs.return_value = log.replace(original, "other")
            self.assertFalse(error.stock_conflict("c", {"stock": 0}))

    @patch.object(ml_rolling.nodectl, "start")
    @patch.object(ml_rolling.nodectl, "stop")
    @patch.object(ml_rolling, "await_cluster")
    @patch.object(ml_rolling, "await_workers")
    def test_rejoin_once_and_require_every_profile(self, workers, cluster, stop, start):
        names = ["stock", "second", "joining"]
        nodes = {"c": {"name": "joining"}}
        calls = [Mock(side_effect=[{"nodes": nodes}, {"timed_out": False}]),
                 Mock(return_value={"timed_out": False}), Mock()]
        failure = ml_rolling.IncompleteDeployment({"a", "b", "c"}, {"m": {"a", "b"}}, {})
        workers.side_effect = [failure, None, None, None, None, failure]
        with patch.object(failure, "stock_conflict", return_value=True), self.assertRaises(type(failure)):
            ml_rolling.await_replacement(names, calls, 2, [("m", None)], {"stock": 0})
        stop.assert_called_once_with("joining")
        start.assert_called_once_with("joining", wait=False)
        self.assertEqual(cluster.call_count, 2)
        self.assertEqual([c.kwargs["members"] for c in workers.call_args_list],
                         [names, names[:2], names[:2], names, names, names])

    @patch.object(ml_rolling.time, "sleep")
    def test_deployment_convergence(self, sleep):
        nodes = {"nodes": {"a": {"name": "first"}, "b": {"name": "second"}}}
        members = ["first", "second"]
        local = [("model", None)]

        def profile(*ids):
            return {"models": {"model": {"worker_nodes": ids}}}

        call = Mock(side_effect=[nodes, profile("a", "b", "departed"), profile("b", "a")])
        ml_rolling.await_workers(call, local, members=members)
        sleep.assert_called_once_with(1)
        with self.assertRaisesRegex(AssertionError, "unexpected deployment membership"):
            ml_rolling.await_workers(Mock(return_value=nodes), local, members=[*members, "third"])
        call = Mock(side_effect=[nodes, *([profile("a")] * 90), {"model_state": "PARTIALLY_DEPLOYED"}])
        with self.assertRaisesRegex(AssertionError, "incomplete deployments"):
            ml_rolling.await_workers(call, local, members=members)


if __name__ == "__main__":
    unittest.main()
