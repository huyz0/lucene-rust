// Small offline examples. Keep the inputs and explanations on their guide pages.
export function setupVectorTool() {
    const form = document.querySelector('.vector-tool');
    if (!form || form.dataset.ready || document.querySelectorAll('.vector-tool').length !== 1) return;
    form.dataset.ready = "true";
    const f = form.elements;
    const result = form.querySelector('output');
    const pq = {pq4_quality:4, pq4:6, pq4_compact:8};
    const graphs = ['rabitq', 'erq2', 'erq3', 'erq4', 'erq5', 'erq6', 'erq7', 'erq8', ...Object.keys(pq)];
    const fixed = ['bbq', 'osq2', 'osq4', 'osq7', ...graphs];
    function render() {
        if (f.engine) {
            const shared = f.engine.value === 'faiss/model_id';
            f.modelId.disabled = f.modelId.parentElement.hidden = !shared;
            for (const field of [f.dim, f.space, f.code, f.policy, f.encoding]) {
                field.disabled = field.parentElement.hidden = shared;
            }
            if (shared) {
                f.groups.disabled = f.bits.disabled = f.groups.parentElement.hidden = f.bits.parentElement.hidden = true;
                const model_id = f.modelId.value.trim();
                const emb = {type:'knn_vector', model_id};
                result.textContent = model_id ? JSON.stringify({settings:{'index.knn':true,'index.engine.accelerated':true},
                    mappings:{properties:{emb}}}, null, 2) : 'Enter a trained model ID.';
                return;
            }
            const pqSelected = !f.engine.value.startsWith('lucene/') && f.code.dataset.for === f.engine.value && f.code.value === 'pq';
            f.groups.disabled = !pqSelected;
            f.bits.disabled = !pqSelected || f.engine.value === 'faiss/hnsw';
            f.groups.parentElement.hidden = f.bits.parentElement.hidden = !pqSelected;
            if (pqSelected && f.bits.disabled) f.bits.value = '8';
        }
        if (f.rows) {
            const custom = f.profile.value === 'pq';
            f.groups.disabled = f.bits.disabled = f.groups.parentElement.hidden = f.bits.parentElement.hidden = !custom;
        }
        if (!form.checkValidity()) {
            result.textContent = 'Check the range and enter whole numbers.';
            return;
        }
        const dimension = Number(f.dim?.value);
        if (f.rows) {
            const count = Number(f.rows.value) * (1 + Number(f.replicas.value));
            const custom = f.profile.value === 'pq';
            if (custom && dimension % Number(f.groups.value) !== 0) {
                result.textContent = 'Choose an m that divides the dimension evenly.';
                return;
            }
            const code = custom ? Math.ceil(Number(f.groups.value) * Number(f.bits.value) / 8)
                : Math.ceil(dimension / (2 * pq[f.profile.value]));
            const bytes = {float:4*dimension, half_float:2*dimension, bfloat16:2*dimension, int8:dimension+8}[f.encoding.value];
            const payload = n => count * n < 1048576
                ? (count * n).toLocaleString() + ' B'
                : (count * n / 1073741824).toLocaleString(undefined, {maximumFractionDigits:4}) + ' GiB';
            result.textContent = 'Input f32 baseline: ' + payload(4*dimension) + '\nCodes: ' + code + ' B each, ' + payload(code)
                + '\nRerank: ' + bytes + ' B each, ' + payload(bytes) + '\nCodes + rerank: ' + payload(code+bytes);
        } else if (f.engine) {
            const [engine,name] = f.engine.value.split('/');
            const ivf = name === 'ivf';
            const extended = engine === 'extended';
            if (f.code.dataset.for !== f.engine.value) {
                const codes = engine === 'faiss' ? ['flat', 'pq'] : !extended ? ['default'] : ivf ? ['auto', ...fixed, 'pq'] : name === 'disk_hnsw' ? [...fixed, 'pq'] : ['erq2', ...graphs.filter(c => c !== 'erq2'), 'pq'];
                f.code.replaceChildren(...codes.map(c => new Option(c, c)));
                f.code.dataset.for = f.engine.value;
            }
            f.code.disabled = engine === 'lucene';
            f.policy.disabled = f.code.value !== 'auto';
            f.encoding.disabled = !extended || !ivf;
            const parameters = ivf ? (extended ? {target_cluster_size:384} : {nlist:4}) : {m:16, ef_construction:100};
            if (engine !== 'lucene' && f.code.value === 'pq') {
                const m = Number(f.groups.value);
                if (dimension % m !== 0) {
                    result.textContent = 'Choose a PQ group count that divides the dimension evenly.';
                    return;
                }
                parameters.encoder = {name:'pq', parameters:{m, code_size:Number(f.bits.value)}};
            }
            if (extended && f.code.value !== 'pq') parameters.quantizer = f.code.value;
            if (extended && ivf) parameters.rerank_encoding = f.encoding.value;
            const emb = {type:'knn_vector',dimension,method:{engine,name,space_type:f.space.value,parameters}};
            if (!f.policy.disabled) emb.mode = f.policy.value;
            result.textContent = JSON.stringify({settings:{'index.knn':true,'index.engine.accelerated':true},mappings:{properties:{emb}}},null,2);
        } else {
            const rows = document.querySelectorAll('main table tbody tr');
            let shown = 0;
            rows.forEach(row => {
                const cells = row.cells;
                const show = (!f.corpus.value || cells[0].textContent === f.corpus.value)
                    && Number(cells[2].textContent) >= Number(f.recall.value);
                row.style.display = show ? '' : 'none';
                if (show) shown++;
            });
            result.textContent = shown + ' measured runs meet the filter.';
        }
    }
    form.addEventListener('input', render);
    form.addEventListener('submit', event => event.preventDefault());
    render();
}
