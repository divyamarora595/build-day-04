const { chromium } = require('/opt/node-tools/node_modules/playwright');
const fs=require('fs'); const axeSrc=fs.readFileSync('node_modules/axe-core/axe.min.js','utf8');
(async()=>{
 const b=await chromium.launch({args:['--no-sandbox']}); const res={axeVersion:require('axe-core').version};
 for(const d of ['ok','unknown','group','missed','seq','xss']){
  const p=await b.newPage(); await p.goto('file:///tmp/rv/r/'+d+'/whykilled-report.html');
  await p.waitForTimeout(2500); await p.addScriptTag({content:axeSrc});
  const r=await p.evaluate(()=>axe.run(document,{runOnly:{type:'tag',values:['wcag2a','wcag2aa','wcag21a','wcag21aa','wcag22aa','best-practice']}}));
  res[d]={violations:r.violations.map(v=>({id:v.id,impact:v.impact,help:v.help,nodes:v.nodes.map(n=>n.target.join(' ')+' :: '+(n.failureSummary||'').slice(0,200))})),passes:r.passes.length,incomplete:r.incomplete.map(v=>({id:v.id,nodes:v.nodes.length}))};
  await p.close();
 }
 await b.close(); fs.writeFileSync('/tmp/wk-review/review/axe-results.json',JSON.stringify(res,null,2)); console.log(JSON.stringify(res,null,1).slice(0,3500));
})();
