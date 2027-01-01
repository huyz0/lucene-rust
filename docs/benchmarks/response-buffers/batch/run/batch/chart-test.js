const fs=require('fs'),vm=require('vm');
const doc=fs.readFileSync('./report.html','utf8');
const elements={};
function el(id){
 return elements[id]??={value:({exp:'0',path:'secure',hits:'100'})[id]||'',options:[{},{}],set innerHTML(html){this.html=html;if(html.startsWith('<option>'))this.value=html.split(/<\/?option>/)[1]}};
}
vm.runInNewContext(doc.split('<script>')[1].split('</script>')[0],{document:{getElementById:el}});
let n=0;
for(let i of ['0','1']){
 el('exp').value=i;el('exp').onchange();
 for(let p of ['secure','plain'])for(let hits of ['10','100'])for(let trial of el('trial').html.match(/[^<>]+(?=<\/option>)/g)){
  el('path').value=p;el('hits').value=hits;el('trial').value=trial;el('trial').onchange();
  for(let base of el('base').html.match(/[^<>]+(?=<\/option>)/g)){
   el('base').value=base;el('base').onchange();
   if(el('plot').html.includes('NaN')||el('plot').html.split('<circle').length!==6||el('details').html.split('<tr>').length!==6) throw Error([i,p,hits,trial,base]);
   n++;
  }
 }
}
console.log('chart states checked',n);
