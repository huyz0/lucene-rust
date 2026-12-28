"""Path-based routing for coverage.tsv, never review credit or a parity verdict.

Subsystems describe primary ownership, not every dependency. Java module boundaries
are the default. Rust crates spanning modules have explicit path overrides below.
Port means a candidate for comparison to Lucene 10.6.1, not a proven counterpart.
Extension denotes extra functionality, integration an embedding or external
adapter. Test/example paths override library scope. Inline tests and mixed methods
cannot be distinguished by this API. Known mixed files need manual separation,
as does the third-party Spatial4j portion. Do not infer scope from review status.
Run directly to count declarations, optionally passing an alternate coverage.tsv.
"""
import csv
import sys
from collections import Counter
from pathlib import Path

EXTENSIONS = {
    'aggs': 'aggregations', 'disk-hnsw': 'vector-search', 'faiss': 'vector-search',
    'ivf': 'vector-search', 'mvcc': 'index', 'pattern-text': 'document',
    'sparse': 'vector-search', 'store-crypto': 'store', 'tensor': 'vector-search',
    'vector-quant': 'vector-search',
}
INTEGRATIONS = {
    'engine': 'engine', 'ffi': 'bindings', 'ml': 'inference', 'painless': 'scripting',
    'script-js': 'scripting', 'sql': 'sql', 'zstd': 'compression',
}
MODULES = set('''analysis analysis-icu analysis-kuromoji analysis-morfologik analysis-nori
analysis-opennlp analysis-phonetic analysis-smartcn analysis-stempel backward-codecs
classification codecs expressions facet grouping highlighter index join memory misc monitor
queries queryparser replicator sandbox search spatial-extras spatial3d store suggest util'''.split())

# Keys without a slash cover the root module and its children. Nested keys are
# more specific. Mixed paths are exact files, never entire module trees.
RUST = {
    'codecs': {
        'backward-codecs': 'backward_codecs', 'points': 'bkd_writer points points_writer',
        'fst': 'fst fst_compiler fst_util', 'automaton': 'automaton regexp',
        'packed': 'direct_monotonic direct_reader monotonic_block_packed block_packed packed_data packed_ints',
        'compression': 'lz4 deflate compression deflater lz4_hc', 'suggest': 'completion suggest',
        'sandbox': 'idversion', 'search': 'fuzzy wildcard',
        'vector-search': 'hnsw hnsw_util hnsw_concurrent hnsw_vectors scalar_quantized_vectors vectors per_field_knn_vectors',
    },
    'search': {
        'index': 'reader directory_reader reader_manager ordinal_map multi_bits multi_terms nrt_reader soft_deletes',
        'document': 'document', 'spatial3d': 'document/geo3d',
        'join': 'join exec/join exec/query_join',
        'queries': 'function intervals spans mlt common_terms near_spans span_search exec/function exec/spans exec/span exec/intervals',
        'memory': 'memory', 'facet': 'drill_sideways_query drill_sideways_scorer',
        'sandbox': 'fuzzy_like_this sandbox', 'queryparser': 'query_parser',
        'analysis': 'query_auto_stop_word_analyzer word2vec',
        'vector-search': 'knn_collectors vector_query knn_search knn_recall',
    },
    'index': {'document': 'document', 'spatial3d': 'document/geo3d'},
    'store': {'codecs': 'codec_util'},
    'util': {'geo': 'geo', 'automaton': 'automaton', 'packed': 'packed',
             'vector-search': 'quantization hnsw', 'vectorization': 'simd vector_util cpu',
             'points': 'bkd', 'compression': 'compress', 'fst': 'fst'},
}
ROUTES = {unit: {key: area for area, names in groups.items() for key in names.split()}
          for unit, groups in RUST.items()}
EXTRA = {
    'codecs': 'adaptive_values adaptive_zones substring term_ngram value_mask',
    'store': '''blob_directory cached_blob_directory open_bundle paged_fs_directory paged_input
                page_cache page_disk staged_ranges fetch_budget external_pager store_registry''',
    'index': '''adaptive_auto hot_tier ivf_vectors disk_hnsw_vectors faiss_vectors hnsw_quant_vectors
                live_timing concurrent_writer/live concurrent_writer/hot index_writer/segment_partitions''',
    'search': '''derived_source live_segment profile_search exec/profile exec/substring
                 directory_reader/disk_hnsw_files vector_query/disk_hnsw_leaf vector_query/faiss_leaf''',
}
MIXED = {
    'codecs': {'vectors'},
    'search': set('''exec/extended exec/ranges extended_query intervals/iterators join/query_time
                     knn_collectors knn_recall knn_search mlt rescorer segment_match terminate
                     top_field top_field/collapse vector_query vector_query/grouped'''.split()),
}


def _core(package):
    root, _, rest = package.partition('/')
    child = rest.split('/')[0]
    if root == 'internal':
        return {'hppc': 'util', 'vectorization': 'vectorization', 'tests': 'test-framework'}.get(child, 'unknown')
    if root == 'util':
        return {'packed': 'packed', 'fst': 'fst', 'automaton': 'automaton', 'bkd': 'points',
                'hnsw': 'vector-search', 'quantization': 'vector-search', 'compress': 'compression',
                'VectorUtil.java': 'vectorization'}.get(child, 'util')
    if root in ('search', 'codecs') and any(s in rest.lower() for s in ('knn', 'hnsw', 'quantized', 'flatvector')):
        return 'vector-search'
    return root if root in ('analysis', 'codecs', 'document', 'geo', 'index', 'search', 'store') else 'unknown'


def classify(path, unit, role):
    """Return (subsystem, scope) for inventory-relative POSIX paths."""
    if not unit or not path.startswith(unit + '/'):
        return 'unknown', 'unresolved'
    rel = path[len(unit)+1:]
    java = unit.startswith('java/')
    if not java and not unit.startswith('crates/lucene-'):
        return 'unknown', 'unresolved'
    name = unit.removeprefix('java/' if java else 'crates/lucene-')
    file = rel.removeprefix('src/').removesuffix('.rs')
    parts = file.split('/')
    scope = 'port' if role == 'Lucene source' else 'unresolved'
    if java and name == 'core':
        area = _core(rel.partition('/org/apache/lucene/')[2])
    elif java and name.startswith('analysis/'):
        area = 'analysis' if name == 'analysis/common' else name.replace('/', '-')
    elif name in MODULES:
        area = name
        if not java:
            routes = ROUTES.get(name, {})
            area = routes.get('/'.join(parts[:2]), routes.get(parts[0], name))
            if file in MIXED.get(name, ()):
                scope = 'unresolved'
            elif any(file == x or file.startswith(x + '/') for x in EXTRA.get(name, '').split()):
                scope = 'extension'
    elif not java and name in EXTENSIONS:
        area, scope = EXTENSIONS[name], 'extension'
    elif not java and name in INTEGRATIONS:
        area, scope = INTEGRATIONS[name], 'integration'
    elif name == 'spatial4j':
        area, scope = ('spatial-extras', 'port') if parts[0] == 'spatial_extras' else ('spatial4j', 'unresolved')
    elif name in ('demo', 'luke', 'tools'):
        area, scope = ('benchmark', 'harness') if parts[0] == 'benchmark' else ('tools', 'tool')
    elif name in ('benchmark', 'benchmark-jmh', 'test-framework', 'spatial-test-fixtures', 'core.tests'):
        area, scope = ('benchmark' if name.startswith('benchmark') else 'test-framework'), 'harness'
    else:
        area, scope = 'unknown', 'unresolved'
    if role in ('test or example path', 'harness or fixture') or area == 'test-framework' or (
            not java and any(p in ('test', 'tests') or p.startswith(('test_', 'tests_'))
                             or p.endswith('_tests') for p in parts)):
        scope = 'harness'
    if area == 'unknown' or role not in ('Lucene source', 'mixed library', 'extension or integration',
                                       'tool', 'test or example path', 'harness or fixture'):
        scope = 'unresolved'
    return area, scope


if __name__ == '__main__':
    source = Path(sys.argv[1]) if len(sys.argv) > 1 else Path(__file__).resolve().parents[2] / 'coverage.tsv'
    with source.open(encoding='utf-8', newline='') as stream:
        counts = Counter(classify(row['path'], row['unit'], row['role'])
                         for row in csv.DictReader(stream, delimiter='\t'))
    scopes = ('port', 'extension', 'integration', 'harness', 'tool', 'unresolved')
    print('subsystem', *scopes, sep='\t')
    areas = sorted({area for area, scope in counts})
    for area in areas:
        print(area, *(counts[area, scope] for scope in scopes), sep='\t')
    print('total', *(sum(counts[a, s] for a in areas) for s in scopes), sep='\t')
