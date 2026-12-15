"""Secured standard-engine fetch probes against one disposable clone."""
import json
import os
import sys
from fixture import cp
from layers import launch, stats
from paired_fetch import select
from screen import options, counters


def request(body, allow_error=False):
    return cp.call('/counts-pressure/_search?request_cache=false&allow_partial_search_results=false',
                   body, accept_error=allow_error)


def exercise(name):
    candidate = name == 'candidate'
    os.environ['LAYER_JVM'] = '' if candidate else options(name) + ' -Dfetch.profile=true'

    def snapshot():
        if not candidate:
            return counters()
        data = cp.call('/_plugins/accelerated/stats')
        batched = data['accelerated_batched_fetches']
        return {'fetch_framesRead': batched, 'fetch_singles': data['accelerated_fetches'] - batched}

    with launch('enhanced'):
        for query in ({'match_all': {}}, {'term': {'tag': 'a'}}, {'range': {'price': {'lt': 2048}}},
                      {'bool': {'filter': [{'term': {'tag': 'a'}}, {'range': {'price': {'lt': 32768}}}]}}):
            for source in (False, True, ['price','n']):
                for size in (1,10,100,1000):
                    body = dict(size=size, query=query, track_total_hits=True, _source=source, sort=[{'price':'desc'}])
                    select(False)
                    expected = request(body)['hits']
                    select(True)
                    before, old = snapshot(), stats('enhanced')
                    response = request(body)
                    q, f, errors = [b-a for a,b in zip(old,stats('enhanced'))]
                    counts = {k:v-before[k] for k,v in snapshot().items()}
                    assert response['hits'] == expected and not errors and not response['timed_out']
                    assert response['_shards']['failed'] == 0 and len(expected['hits']) == size
                    assert q == 1 and f == size, (name,query,size,q,f)
                    assert counts['fetch_framesRead'] + counts['fetch_singles'] == size
                    if candidate:
                        assert (counts['fetch_framesRead'] > 0) == (size > 1)
                    print(json.dumps(dict(variant=name, query=next(iter(query)), size=size, source=source,
                                          counters=counts)), flush=True)
        settings = '/_cluster/settings'
        key = 'indices.breaker.request.limit'
        initial = cp.call(settings+'?flat_settings=true')['transient'].get(key)
        try:
            cp.call(settings, {'transient':{key:'32kb'}}, method='PUT')
            refused = request(dict(size=100,track_total_hits=True), True)
            assert 'error' in refused and 'circuit_breaking_exception' in json.dumps(refused['error']), list(refused)
        finally:
            cp.call(settings, {'transient':{key:initial}}, method='PUT')
        assert len(request(dict(size=100))['hits']['hits']) == 100
        print(json.dumps(dict(variant=name, breaker='refused then recovered')))


if __name__ == '__main__':
    for variant in sys.argv[1:]:
        exercise(variant)
