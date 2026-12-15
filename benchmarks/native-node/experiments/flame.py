"""Generate an offline flame graph. Export only method names and aggregate weights."""
from pathlib import Path
import json,sys
symbols={}
stacks=[]
for line in Path(sys.argv[1]).read_text().splitlines():
    node,kind,row=line.split(',',2)
    stack,w=row.rsplit(' ',1)
    frames=[symbols.setdefault(m,len(symbols)) for m in stack.split(';') if m]
    stacks.append([int(node),kind,int(w),frames])
page="""<!doctype html><meta charset="utf-8"><title>Secured fetch · JVM profile</title>
<style>
body{font:15px system-ui;background:#f6f8fa;color:#132c41;max-width:1500px;margin:24px auto;padding:0 3%}
h1{font-size:27px;margin-bottom:4px} small{font-weight:700;letter-spacing:.12em;color:#266950}
button,select,input{padding:8px;border:1px solid #9caebc;border-radius:6px;background:white}
nav{position:sticky;top:0;background:#f6f8fa;padding:8px 0} #label{min-height:48px;font:13px monospace;overflow-wrap:anywhere;padding-top:8px}
canvas{cursor:pointer}p{max-width:100ch;line-height:1.5}
</style>
<small>OPENSEARCH 3.9  /  JAVA FLIGHT RECORDER</small>
<h1>Secured fetch under load</h1>
<p>32 clients · 256 sorted hits · immediate reads · DLS, FLS and masking. Width represents the selected sample weight, including descendants. Click a frame to zoom. The root is at the top. Java execution samples exclude most native work. Native-method samples can include waits. Allocation samples estimate traffic, not peak memory.</p>
<nav><select id="kind"><option>ExecutionSample</option><option value="bytes">Allocated bytes</option><option>NativeMethodSample</option></select>
<select id="node"><option value="-1">All JVMs</option><option value="0">Coordinator</option><option value="1">Data node 1</option><option value="2">Data node 2</option></select>
<input id="find" placeholder="Highlight method"><button id="reset">Reset zoom</button>
<div id="label"></div></nav><canvas id="graph"></canvas>
<script>
const [symbols,rows]=DATA;
const el=id=>document.getElementById(id), c=el('graph'), ctx=c.getContext('2d');
let root,current,frames=[],width;
function make(id){return {id,n:0,kids:new Map()}}
function init(){
 root=make(-1);
 for(const [node,kind,n,stack] of rows){
 if(kind!==el('kind').value||(+el('node').value>=0 && node!==+el('node').value))continue;
 let at=root;at.n+=n;
 for(const id of stack){if(!at.kids.has(id))at.kids.set(id,make(id));at=at.kids.get(id);at.n+=n}
 }
 current=root;draw();
}
function name(t){return symbols[t.id]||'All stacks'}
function describe(t){el('label').textContent=name(t)+'  ·  '+t.n.toLocaleString()+'  ·  '+(100*t.n/root.n).toFixed(2)+'% of total'}
function draw(){
 width=document.body.clientWidth-parseFloat(getComputedStyle(document.body).paddingLeft)*2;
 frames=[];let height=0;
 function walk(t,x,y,w){
   if(w<.4)return;
   frames.push({t,x,y,w});height=Math.max(height,y+21);
   for(const child of [...t.kids.values()].sort((a,b)=>b.n-a.n)){let cw=w*child.n/t.n;walk(child,x,y+21,cw);x+=cw}
 }
 walk(current,0,0,width);
 let scale=devicePixelRatio||1;c.width=width*scale;c.height=height*scale;
 c.style.width=width+'px';c.style.height=height+'px';ctx.scale(scale,scale);
 ctx.font='12px monospace';let term=el('find').value.toLowerCase();
 for(const {t,x,y,w} of frames){
 let text=name(t);ctx.fillStyle=term&&text.toLowerCase().includes(term)?'#ffb047':
 ['#97d4bc','#aed9e7','#efc3ac','#cfcaee','#bed5f2'][Math.abs(t.id)%5];
 ctx.fillRect(x,y,Math.max(.3,w-.7),20);
 if(w>24){ctx.fillStyle='#112934';ctx.fillText(text.split('.').slice(-2).join('.').slice(0,Math.floor((w-6)/7.3)),x+3,y+14)}
 }
 describe(current);
}
function hit(e){return frames.find(f=>e.offsetX>=f.x&&e.offsetX<f.x+f.w&&e.offsetY>=f.y&&e.offsetY<f.y+21)?.t}
c.onmousemove=e=>describe(hit(e)||current);
c.onclick=e=>{current=hit(e)||current;draw()};
el('reset').onclick=()=>{current=root;draw()};el('find').oninput=draw;
el('kind').onchange=el('node').onchange=init;window.onresize=draw;init();
</script>"""
print(page.replace("=DATA;",'='+json.dumps([list(symbols),stacks],separators=(',',':')).replace('<',r'\u003c')+';'))
