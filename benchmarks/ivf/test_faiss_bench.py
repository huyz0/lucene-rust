import unittest

from faiss_bench import K, recall


class RecallTests(unittest.TestCase):
    def test_recall_requires_complete_rows(self):
        row = list(range(K))
        self.assertEqual(recall([row], [row[::-1]]), 1)
        for found, truth in [([], []), ([row, row], [row]), ([row], [row, row]),
                             ([row], [row[:-1]]), ([row[:-1]], [row])]:
            with self.subTest(found=found, truth=truth), self.assertRaises(ValueError):
                recall(found, truth)


if __name__ == "__main__":
    unittest.main()
