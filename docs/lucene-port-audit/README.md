# Lucene port audit

Java 10.6.1 · Rust daf328d9e + local changes · static only

39907 scanned + 55732 open = 95639 · 1042 confirmed claims · 1448 pending

- scan/work.tsv — exact batch IDs and remaining IDs. Inclusive ranges, numeric 1 = M00001.
- scan/files.tsv — zip expanded IDs with comma-separated line spans. Check file SHA-256 before using line numbers.
- scan/groups.tsv — first reader, comparison, history and limits. Every listed ID is scan-only at method level.
- review/confirmed.tsv — independent reviewers and explicit sweep citations. Confirmation applies only to the claim.
- review/observations.tsv — check status. Promoted records point to confirmed claims in decision. Pending rows may overlap. Challenge progressively as source traces become ready. See [challenge log](paired/challenges.tsv). Record reviewer and decision before promotion.

Resume with [paired checkpoint](paired/checkpoint.md) and [reviewer instructions](paired/README.md). Method counts are scan-only. See [candidate inventory](paired/totals.tsv). Functional boundaries remain provisional. Keep stable IDs. Local database and source patches excluded.
