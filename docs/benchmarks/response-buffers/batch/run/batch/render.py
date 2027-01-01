from pathlib import Path
import json,csv
root=Path('.')
def read(f):
 rows=list(csv.DictReader(f.open()))
 return [{k:(v if k in ['control','trial','mode','path'] else float(v)) for k,v in r.items()} for r in rows]
sets=[]
for d in [root,root/'pool']:
 if (d/'summary.csv').exists():sets.append(dict(rows=read(d/'summary.csv'),comparisons=read(d/'comparisons.csv')))
html="""<!doctype html><html lang="en"><meta charset="utf-8"><title>Who owns the response buffer?</title>
<meta name="viewport" content="width=device-width, initial-scale=1">
<style>
body{margin:0;background:#f6f7f9;color:#16293d;font:15px/1.45 system-ui,sans-serif}main{max-width:1080px;margin:auto;padding:30px 4vw}h1{font-size:clamp(25px,4vw,43px);letter-spacing:-.045em;margin:8px 0}h2{font-size:20px;margin:0 0 8px}small,.dim{color:#55647b}strong{color:#006659}section{background:white;border:1px solid #dce3eb;border-radius:12px;padding:21px;margin:16px 0}label{display:inline-flex;flex-direction:column;margin:4px 14px 5px 0;gap:5px;color:#546477;font-size:13px}select{font:600 14px system-ui;color:#173455;background:white;border:1px solid #bccad7;border-radius:6px;padding:8px}table{border-collapse:collapse;width:100%;font-variant-numeric:tabular-nums;font-size:14px;white-space:nowrap}th,td{text-align:right;padding:8px;border-bottom:1px solid #e8edf3}th:first-child,td:first-child{text-align:left}th{color:#465870;font-weight:600;font-size:12px}td.good{color:#006659;background:#e5f7f2}td.bad{color:#a13f1a;background:#fff2ed}.scroll{overflow:auto}#plot{min-width:610px}svg{display:block;width:100%;font:14px system-ui}a{color:#036870}p{margin:6px 0 12px}header{font-weight:700;letter-spacing:.12em;font-size:12px;color:#006659}.tag{font-weight:600;color:#007865}.warn{color:#ab481e}footer{font-size:13px;padding:10px}
</style><main>
<header>OPENSEARCH 3.9 &nbsp; / &nbsp; 5,000,000 DOCUMENTS &nbsp; / &nbsp; ONE SEGMENT</header>
<h1>Who owns the response buffer?</h1>
<p>Full-text search with complete source. Compare each implementation against a control in the same JVM.</p>
<label>Experiment<select id="exp"><option value="0">Original transport dependencies</option><option value="1">Netty pool · aligned dependencies</option></select></label>
<label>Connection<select id="path"><option value="secure">Read-only · HTTPS</option><option value="plain">Security absent · HTTP</option></select></label>
<label>Hits<select id="hits"><option>100</option><option>10</option></select></label>
<label>Response owner<select id="trial"></select></label>
<label>Compare with<select id="base"></select></label>
<section><h2>Change in mean client latency</h2><p class="dim">Percent change relative to the control. <span class="tag">Left is faster.</span> <span class="warn">Right is slower.</span> Lines show approximate 95% paired block bootstrap intervals for the time difference, scaled by the control mean.</p>
<div class="scroll"><div id="plot"></div></div><p id="note"></p></section>
<section><h2>Measurements by source size</h2>
<div class="scroll"><table><thead><tr><th>Source</th><th>Requests / mode</th><th>Control µs</th><th>Trial µs</th><th>Control p95 µs</th><th>Trial p95 µs</th><th>Control heap KiB</th><th>Trial heap KiB</th><th>Wins / 12</th></tr></thead><tbody id="details"></tbody></table></div>
<p><small>Heap includes all JVM threads. Native allocations are excluded. Timing includes the whole HTTP response and excludes client JSON parsing.</small></p></section>
<section><h2>Where the bytes go</h2><p id="trace"></p><p class="dim">The Rust decoder reads a compressed stored-field block and selects the document range. It emits framed fields for the page. JSON framing is separate. A direct Netty handoff can avoid a whole-response heap copy. HTTPS still encrypts the response.</p>
<div class="scroll"><table><thead><tr><th>Source</th><th>Document calls</th><th>Page calls</th><th>Direct handoffs</th><th>Heap gathers</th><th>Body KiB</th></tr></thead><tbody id="counts"></tbody></table></div><small>Counts per request. Heap gathers count materialization of native composite responses only.</small></section>
<footer>Seeded term queries, one persistent loopback client, request cache disabled. Size variants preserve IDs, indexed text and rankings using repetitive padding. Results do not establish a production threshold. Compare modes within an experiment, since connection, JVM state and packaging vary across experiments.</footer>
</main><script>
const sets=DATASET;
const el=id=>document.getElementById(id),fmt=(v,n=1)=>v.toLocaleString("en-US",{maximumFractionDigits:n,minimumFractionDigits:n}),sign=x=>(x>0?"+":"")+fmt(x)+"%",sz=k=>k?k+" KiB":"~400 B";
function options(){let i=+el('exp').value, t=el('trial'); t.innerHTML=(i?['Netty pool','native batch','batch then heap']:['native batch','per hit','batch then heap']).map(x=>'<option>'+x+'</option>').join('');controls()}
function controls(){
let names=[...new Set(sets[+el('exp').value].comparisons.filter(x=>x.trial==el('trial').value).map(x=>x.control))];
el('base').innerHTML=names.map(x=>'<option>'+x+'</option>').join('');draw()}
function draw(){
let i=+el('exp').value,p=el('path').value,n=+el('hits').value,m=el('trial').value,set=sets[i],pick=r=>r.path==p&&r.hits==n;
let rows=set.rows.filter(pick),a=rows.filter(r=>r.mode==el('base').value),b=rows.filter(r=>r.mode==m),c=set.comparisons.filter(r=>pick(r)&&r.trial==m&&r.control==el('base').value);
let l=c.map((v,j)=>100*v.lo_us/a[j].mean_us),h=c.map((v,j)=>100*v.hi_us/a[j].mean_us);
let max=Math.max(5,...l.map(Math.abs),...h.map(Math.abs)),x=v=>440+305*v/max;
let svg='<svg viewBox="0 0 900 250" role="img" aria-label="Latency change with confidence intervals"><path d="M440 16V221" stroke="#a4afbb"/><text x="440" y="243" text-anchor="middle">0%</text>';
let d='',q='';
c.forEach((r,j)=>{
 let y=30+j*42,v=r.mean_us_pct,color=v<0?'#058770':'#ba5226',good=h[j]<0,bad=l[j]>0;
 svg+='<text x="2" y="'+(y+5)+'">'+sz(r.kib)+'</text><line x1="'+x(l[j])+'" x2="'+x(h[j])+'" y1="'+y+'" y2="'+y+'" stroke="'+color+'" stroke-width="3" opacity=".6"/><circle cx="'+x(v)+'" cy="'+y+'" r="6" fill="'+color+'"/><text x="884" y="'+(y+5)+'" text-anchor="end" fill="'+color+'">'+sign(v)+'</text>';
 let u=a[j],w=b[j];
 d+='<tr><td>'+sz(r.kib)+'</td><td>'+fmt(u.requests,0)+'</td><td>'+fmt(u.mean_us)+'</td><td class="'+(good?'good':bad?'bad':'')+'">'+fmt(w.mean_us)+'</td><td>'+fmt(u.p95_us)+'</td><td>'+fmt(w.p95_us)+'</td><td>'+fmt(u.heap_kib)+'</td><td>'+fmt(w.heap_kib)+'</td><td>'+r.wins+'</td></tr>';
 q+='<tr><td>'+sz(r.kib)+'</td>'+[w.doc_calls,w.page_calls,w.transport_wrap,w.materialize,w.bytes_http/1024].map(v=>'<td>'+fmt(v)+'</td>').join('')+'</tr>'
});
el('plot').innerHTML=svg+'</svg>';el('details').innerHTML=d;el('counts').innerHTML=q;
let wins=c.filter((r,j)=>h[j]<0).map(r=>sz(r.kib));
el('note').textContent=wins.length?'Sizes with an interval entirely below zero include '+wins.join(', ')+'.':'No measured size has an interval entirely below zero.';
el('trace').textContent=m==='Netty pool'?'Netty lends a writable direct buffer → Rust fills it → the response holds slices → Netty releases the loan.':m==='native batch'?'Rust hands off one owned page → OpenSearch frames the response → the HTTP adapter consumes it.':m==='per hit'?'Rust transfers a separate allocation for every document.':'Rust hands off a page → the plugin copies source to heap → ordinary serialization.';
}
if(sets.length===1)el('exp').options[1].disabled=true;
el('exp').onchange=options;el('trial').onchange=controls;['path','hits','base'].forEach(id=>el(id).onchange=draw);if(sets.length>1)el('exp').value='1';options();
</script></html>"""
(root/'report.html').write_text(html.replace('DATASET',json.dumps(sets)))
