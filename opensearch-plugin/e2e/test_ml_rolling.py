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
