"""Compare retained deletes and point-in-time visibility on two dedicated nodes."""
import sys
import uuid

import verify_engine as api


def exercise(url, accelerated):
    api.BASE = url
    index = "/history-" + uuid.uuid4().hex
    settings = {"number_of_shards": 1, "number_of_replicas": 0, "refresh_interval": "-1"}
    # Keep the short history through merge even if the global checkpoint advances.
    settings["index.soft_deletes.retention.operations"] = 1000
    if accelerated:
        settings["index.engine.accelerated"] = True
    snapshots = {}
    results = {}

    def put(doc, value):
        api.must("PUT", f"{index}/_doc/{doc}", {"value": value})

    def read(pit=None):
        body = {"size": 20, "seq_no_primary_term": True, "version": True}
        if pit:
            body["pit"] = {"id": pit, "keep_alive": "5m"}
        response = api.must("POST", ("" if pit else index) + "/_search", body)
        if response["_shards"]["failed"]:
            raise AssertionError(response)
        return sorted((h["_id"], h["_source"]["value"], h["_seq_no"], h["_version"])
                      for h in response["hits"]["hits"])

    def check(stage, snapshot=False):
        hits = read()
        for pit, previous in snapshots.items():
            if read(pit) != previous:
                raise AssertionError((stage, "snapshot changed"))
        if snapshot:
            pit = api.must("POST", index + "/_search/point_in_time?keep_alive=5m")["pit_id"]
            snapshots[pit] = hits

        docs = api.must("GET", index + "/_stats/docs")["_all"]["primaries"]["docs"]
        info = api.must("GET", index + "/_segments?verbose=true")["indices"][index[1:]]
        segments = info["shards"]["0"][0]["segments"]
        counts = {name: (seg["num_docs"], seg["deleted_docs"]) for name, seg in segments.items()}
        cat = api.must("GET", "/_cat/segments" + index + "?format=json&h=segment,docs.count,docs.deleted")
        listed = {row["segment"]: (int(row["docs.count"]), int(row["docs.deleted"])) for row in cat}
        totals = (docs["count"], docs["deleted"])
        if counts != listed or tuple(map(sum, zip(*counts.values()))) != totals or len(hits) != totals[0]:
            raise AssertionError((stage, counts, listed, totals, hits))
        results[stage] = hits, totals

    api.must("PUT", index, {"settings": settings, "mappings": {"properties": {"value": {"type": "keyword"}}}})
    try:
        for doc in range(8):
            put(doc, "original")
        api.must("POST", index + "/_refresh")
        check("initial", snapshot=True)
        for doc in range(3):
            put(doc, "replacement")
        for doc in (3, 4):
            api.must("DELETE", f"{index}/_doc/{doc}")
        api.must("POST", index + "/_refresh")
        check("replaced", snapshot=True)
        api.must("POST", index + "/_flush")
        check("flushed")
        put(4, "restored")
        put(0, "again")
        api.must("DELETE", index + "/_doc/6?refresh=true")
        check("restored")
        api.must("POST", index + "/_forcemerge?max_num_segments=1")
        api.must("POST", index + "/_refresh")
        check("merged")
        return results
    finally:
        if snapshots:
            api.req("DELETE", "/_search/point_in_time", {"pit_id": list(snapshots)})
        api.must("DELETE", index)


if __name__ == "__main__":
    stock = exercise(sys.argv[1], False)
    accelerated = exercise(sys.argv[2], True)
    if stock != accelerated:
        raise AssertionError((stock, accelerated))
    print("Segment counts and snapshots matched stock at all five stages")
