"""Negative controls for the stock comparisons. No running nodes required."""
from contextlib import redirect_stdout
from io import StringIO
from pathlib import Path
import runpy
import tempfile
import unittest
from unittest.mock import Mock, patch

from check_reflect_fallbacks import require_clean
from direct_contract import check_reason
import fuzz_diff
import verify_api_stock as api
import verify_opensearch as vo
import yaml_results

ml = runpy.run_path(str(Path(__file__).resolve().parents[2] / "scripts/check-ml-plugin.py"))


def response(ids, total=4):
    return {"_shards": {"failed": 0}, "timed_out": False,
            "hits": {"total": {"value": total, "relation": "eq"}, "max_score": 1.0,
                     "hits": [{"_id": i, "_score": 1.0, "sort": [1.0, i]} for i in ids]}}


class SearchChecks(unittest.TestCase):
    def test_only_interchangeable_ties(self):
        def hits(ids):
            return {"total": 2, "max_score": 1.0, "hits": [(i, 1.0, None) for i in ids]}

        self.assertIsNone(vo.same(hits("ab"), hits("ba")))
        self.assertTrue(vo.same(hits("aa"), hits("ab")))
        self.assertTrue(vo.same(vo.shape(response("ba"), {}), vo.shape(response("ab"), {})))
        candidate = hits("ba")
        candidate["hits"][0] = ("b", float("nan"), None)
        self.assertTrue(vo.same(candidate, hits("ab")))

    def test_stock_validation_error_requires_identical_candidate(self):
        for name, reason in vo._REJECTIONS.items():
            failure = {"error": {"root_cause": [
                {"type": "illegal_argument_exception", "reason": reason}]}}
            for candidate, errors in [((400, failure), 0), ((200, response("ab")), 1),
                                      ((500, failure), 1), ((400, {"error": "different"}), 1)]:
                counters = {"accelerated_queries": 0, "direct_searches": 0}
                with self.subTest(name=name, candidate=candidate), \
                        patch.object(vo, "FAILURES", []), patch.object(vo, "CHECKS", [0]), \
                        patch.object(vo, "set_native"), patch.object(vo, "stats", return_value=counters), \
                        patch.object(vo, "raw_search", side_effect=[(400, failure), candidate]) as raw, \
                        redirect_stdout(StringIO()):
                    vo.run_matrix_rows("idx", 1, "stage", "all", False, [(name, {}, "native")])
                    self.assertEqual(raw.call_count, 2)
                    self.assertEqual(len(vo.FAILURES), errors)

    def test_intervals_wrapper_must_contain_the_compiler_error(self):
        name = "intervals script filter options"
        cause = {"type": "illegal_argument_exception", "reason": vo._COMPILER_OPTIONS}
        error = {"root_cause": [{"type": "x_content_parse_exception",
                                 "reason": "[1:161] [match] failed to parse field [filter]"}],
                 "caused_by": cause}
        rejected = {}
        with patch.object(vo, "raw_search", return_value=(400, {"error": error})):
            vo.matrix_reference("idx", name, {}, rejected)
            self.assertIn(name, rejected)
            cause["reason"] = "invalid field"
            with self.assertRaises(RuntimeError):
                vo.matrix_reference("idx", name, {}, {})

    def test_unexpected_stock_failure_is_never_a_reference(self):
        name = "sort wildcard"
        for status, reason in [(500, vo._WILDCARD_SORT), (400, "unrelated error")]:
            failure = {"error": {"root_cause": [
                {"type": "illegal_argument_exception", "reason": reason}]}}
            with patch.object(vo, "raw_search", return_value=(status, failure)), \
                    self.assertRaises(RuntimeError):
                vo.matrix_reference("idx", name, {}, {})

    def test_reference_failures_count_against_gate(self):
        for failure in (RuntimeError("HTTP 503"), {"_shards": {"total": 2, "failed": 1}}):
            counters = {"accelerated_queries": 0, "direct_searches": 0}
            with patch.object(vo, "FAILURES", []), patch.object(vo, "UNVERIFIABLE", []), \
                    patch.object(vo, "CHECKS", [0]), patch.object(vo, "set_native") as toggle, \
                    patch.object(vo, "stats", return_value=counters), redirect_stdout(StringIO()), \
                    patch.object(vo, "search", side_effect=[failure]) as search:
                vo.run_matrix_rows("idx", 2, "stage", "all", False, [("row", {}, "either")])
                self.assertIn("stage idx [row] reference failed", vo.FAILURES[0])
                self.assertEqual(search.call_count, 1)
                toggle.assert_called_with("idx", True)

    def test_reference_must_not_use_the_candidate(self):
        before = {"accelerated_queries": 0, "direct_searches": 0}
        for counter in before:
            after = {**before, counter: 1, "accelerated_errors": 0, "fallbacks": {}}
            with patch.object(vo, "FAILURES", []), patch.object(vo, "CHECKS", [0]), patch.object(vo, "set_native"), \
                    patch.object(vo, "stats", side_effect=[before, after, after, after]), redirect_stdout(StringIO()), \
                    patch.object(vo, "search", return_value=response("ab")):
                vo.run_matrix_rows("idx", 2, "stage", "all", False, [("row", {}, "either")])
                self.assertEqual(vo.FAILURES, [f"stage idx reference advanced {counter}"])

    def test_fallback_reasons(self):
        check_reason({"window": 2}, {"window": 3}, "window")
        check_reason({}, {}, True)
        with self.assertRaises(AssertionError):
            check_reason({}, {"planning_failure": 1}, "window")
        require_clean({"fallbacks": {"request": 2}})
        with self.assertRaises(KeyError):
            require_clean({})
        for reason in ("query_reflect", "fetch_reflection"):
            with self.assertRaises(AssertionError):
                require_clean({"fallbacks": {reason: 1}})

    def test_tied_partial_pages(self):
        for ordered in (True, False):
            for result in (response(""), response("aa"), dict(response("ab"), timed_out=True),
                           dict(response("ab"), _shards={"failed": 1})):
                self.assertTrue(fuzz_diff.cmp_search((200, result), (200, response("ab")), ordered))
        self.assertTrue(fuzz_diff.cmp_search((200, response("ac")), (200, response("ab")), True))

    def test_cursor(self):
        for ids in ("cd", "bc", "ce", ""):
            plugin, stock = Mock(), Mock()
            plugin.req.return_value = (200, response(ids))
            stock.req.side_effect = [(200, response(ids)), (200, response("abcd"))]
            error = fuzz_diff.next_page(plugin, stock, "idx", {"size": 2}, response("ab"))
            self.assertEqual(bool(error), ids != "cd")
            self.assertEqual(plugin.req.call_args.args[2]["search_after"], [1.0, "b"])

    def test_scroll_requires_exhaustion_and_follows_rotating_id(self):
        for last in ((503, {}), (200, response("a", 2)), (200, response("", 2)), (200, response("b", 2))):
            node = Mock()
            node.req.side_effect = [(200, dict(response("a", 2), _scroll_id="first")),
                                    (last[0], dict(last[1], _scroll_id="second")), (200, response("", 2)), (200, {})]
            if last == (200, response("b", 2)):
                self.assertEqual(api.scroll_ids(node), ["a", "b"])
                self.assertEqual(node.req.call_args_list[2].args[2]["scroll_id"], "second")
            else:
                with self.assertRaises(AssertionError):
                    api.scroll_ids(node)

    def test_yaml_summary(self):
        self.assertEqual(yaml_results.parse("OK (1 test)\n", 0), (1, []))
        failure = "1) failed\nTests run: 20,  Failures: 1"
        self.assertEqual(yaml_results.parse(failure, 1), (20, ["failed"]))
        for text, status in (("OK (0 tests)", 0), ("1) failed", 1), (failure, 0),
                             ("Tests run: 20,  Failures: 1", 1), ("OK (2 tests)\naborted", 1)):
            with self.assertRaises(ValueError):
                yaml_results.parse(text, status)
        with tempfile.TemporaryDirectory() as tmp:
            for count, side in enumerate(("stock", "rust"), 1):
                folder = Path(tmp) / side
                folder.mkdir()
                (folder / "out.txt").write_text(failure.replace("20", str(count)))
                (folder / "status").write_text("1")
            with self.assertRaises(ValueError), redirect_stdout(StringIO()):
                yaml_results.compare(Path(tmp))

    def test_ml_flags(self):
        for flag in (True, False):
            for name in ("is_async", "is_hidden"):
                a, b = [{name: flag}], [{name: int(flag)}]
                self.assertFalse(ml["approx"](a, b))
                check = ml["Check"]()
                check.same("flag", a, b)
                self.assertTrue(check.failed)

    def test_remote_duplicate_and_retry(self):
        good = {"state": "COMPLETED"}
        for error in ("Duplicate deploy model task", "unexpected"):
            node = Mock()
            node.call.side_effect = [(200, {"task_id": i}) for i in range(2)]
            node.ok.side_effect = [{"task_id": 2}, {"inference_results": [1]}]
            node.task.side_effect = [good, {"state": "FAILED", "worker_node": ["w"],
                                          "error": '{"w": "' + error + '"}'}, good]
            if error == "unexpected":
                with self.assertRaises(AssertionError):
                    ml["remote_deploy_pair"](node, "/model")
            else:
                ml["remote_deploy_pair"](node, "/model")
                self.assertEqual(node.task.call_count, 3)

    def test_duplicate_before_task_response(self):
        reason = '{"w":"Duplicate deploy model task"}'
        cause = {"type": "m_l_exception", "reason": reason}
        duplicate = (500, {"status": 500, "error": dict(cause, root_cause=[cause])})
        accepted = (200, {"task_id": "first"})
        good = {"state": "COMPLETED", "task_type": "DEPLOY_MODEL", "model_id": "model"}

        failed = {"model_id": "model", "state": "FAILED", "task_type": "DEPLOY_MODEL",
                  "worker_node": ["w"], "error": reason}

        def run(stock=True, worker="w", replies=(duplicate, accepted), winner=good, loser=failed):
            node = Mock()
            node.call.side_effect = replies
            recorded = [] if stock else [{"hits": {"hits": [{"_id": "loser", "_source": loser}]}}]
            node.ok.side_effect = [{"nodes": {worker: {}}}] * sum(status == 500 for status, _ in replies) + recorded + [
                {"task_id": "second"},
                {"task_id": "third"}, {"inference_results": [1]}]
            node.task.side_effect = [winner, good, good] if stock else [winner, loser, good, good]
            ml["remote_deploy_pair"](node, "/model", stock=stock)
            return node

        node = run()
        self.assertEqual([c.args[0] for c in node.task.call_args_list], ["first", "second", "third"])
        self.assertEqual(node.ok.call_args.args[1], "/model/_predict")
        wrong = dict(cause, reason="unrelated error")
        run(stock=False)
        for bad in (dict(stock=False, loser=dict(failed, model_id="other")),
                    dict(stock=False, winner=dict(good, model_id="other")),
                    dict(stock=False, loser=dict(failed, state="COMPLETED")),
                    dict(stock=False, loser=dict(failed, error="different")),
                    dict(worker="other"), dict(winner={"state": "FAILED"}),
                    dict(replies=(duplicate, duplicate)),
                    dict(replies=(accepted, (500, {"status": 500, "error": dict(wrong, root_cause=[cause])})))):
            with self.subTest(bad=bad), self.assertRaises(AssertionError):
                run(**bad)

    def test_remote_conflict_requires_stock_same_model_winner_and_distinct_retry(self):
        good = {"state": "COMPLETED"}
        failed = {"state": "FAILED"}
        cause = {"index": ".plugins-ml-model", "type": "version_conflict_engine_exception",
                 "reason": "[mid]: version conflict, required seqNo [641]"}
        error = {"type": "status_exception", "caused_by": cause,
                 "reason": "Document version conflict updating mid in index .plugins-ml-model"}
        conflict = (409, {"status": 409, "error": error})
        accepted = (200, {"task_id": "first"})

        def run(stock=True, replies=(accepted, conflict), tasks=(good, good, good), second="second"):
            node = Mock()
            node.call.side_effect = replies
            node.ok.side_effect = [{"task_id": second}, {"task_id": "third"}, {"inference_results": [1]}]
            node.task.side_effect = tasks
            ml["remote_deploy_pair"](node, "/_plugins/_ml/models/mid", stock=stock)
            return node

        node = run()
        self.assertEqual([c.args[0] for c in node.task.call_args_list], ["first", "second", "third"])
        self.assertEqual(node.ok.call_args.args[1], "/_plugins/_ml/models/mid/_predict")
        for bad in (dict(stock=False), dict(replies=(conflict, conflict)), dict(second="first"),
                    dict(tasks=(failed, good, good)), dict(tasks=(good, failed, good)),
                    dict(tasks=(good, good, failed)), dict(replies=(accepted, (409, {}))),
                    dict(replies=(accepted, (500, conflict[1])))):
            with self.subTest(bad=bad), self.assertRaises(AssertionError):
                run(**bad)
        for change in (dict(reason="[other]: version conflict,"), dict(index=".plugins-ml-task"),
                       dict(type="another_exception")):
            body = {"status": 409, "error": dict(error, caused_by=dict(cause, **change))}
            with self.subTest(change=change), self.assertRaises(AssertionError):
                run(replies=(accepted, (409, body)))


if __name__ == "__main__":
    unittest.main()
