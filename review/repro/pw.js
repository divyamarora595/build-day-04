const { chromium } = require('/opt/node-tools/node_modules/playwright');
const fs = require('fs');
(async () => {
  const exe = '/opt/pw-browsers/chromium-1243/chrome-linux/chrome';
  const browser = await chromium.launch({ args: ['--no-sandbox'] });
  const out = {};
  const dirs = ['ok','unknown','group','missed','seq','xss'];
  for (const d of dirs) {
    const page = await browser.newPage({ viewport: {width:1280,height:900} });
    const logs = [], dialogs = [], reqs = [];
    page.on('console', m => { if (['error','warning'].includes(m.type())) logs.push(m.type()+': '+m.text()); });
    page.on('pageerror', e => logs.push('pageerror: '+e.message));
    page.on('dialog', async dl => { dialogs.push(dl.message()); await dl.dismiss(); });
    page.on('request', r => reqs.push(r.url()));
    await page.goto('file:///tmp/rv/r/'+d+'/whykilled-report.html');
    await page.waitForTimeout(500);
    const xss = await page.evaluate(() => window.__xss);
    const imgs = await page.evaluate(() => document.querySelectorAll('img,svg[onload],[onerror]').length);
    const title = await page.title();
    await page.screenshot({ path: `/tmp/wk-review/review/shot-${d}.png`, fullPage: true });
    out[d] = { logs, dialogs, xss, injectedNodes: imgs, requests: reqs.filter(u=>!u.startsWith('file:')), title };
    await page.close();
  }
  // keyboard walk on seq
  const page = await browser.newPage({ viewport: {width:1280,height:900} });
  await page.goto('file:///tmp/rv/r/seq/whykilled-report.html');
  const stops = [];
  for (let i=0;i<12;i++){ await page.keyboard.press('Tab'); stops.push(await page.evaluate(()=>{const a=document.activeElement;const cs=getComputedStyle(a);return a.tagName+'#'+a.id+'.'+a.className+' "'+(a.getAttribute('aria-label')||a.textContent||'').trim().slice(0,40)+'" outline='+cs.outlineStyle+' '+cs.outlineWidth;})); }
  out.tabstops = stops;
  await page.focus('#chart');
  const vt = async()=>page.getAttribute('#chart','aria-valuetext');
  const k = {};
  k.start = await vt();
  for (const key of ['ArrowRight','ArrowRight','End','Home','PageDown','PageUp','ArrowLeft']) { await page.keyboard.press(key); k[key]=await page.getAttribute('#chart','aria-valuenow'); }
  out.chartKeys = k;
  const btn = await page.$('button[aria-expanded]');
  if (btn) { await btn.focus(); await page.keyboard.press('Enter'); out.expandAfterEnter = await btn.getAttribute('aria-expanded'); await page.keyboard.press('Space'); out.expandAfterSpace = await btn.getAttribute('aria-expanded'); }
  // mobile + reduced motion + forced colors + zoom
  await page.setViewportSize({width:320,height:700});
  out.hscroll320 = await page.evaluate(()=>document.documentElement.scrollWidth - document.documentElement.clientWidth);
  await page.screenshot({path:'/tmp/wk-review/review/shot-seq-320.png',fullPage:true});
  await browser.close();
  fs.writeFileSync('/tmp/wk-review/review/playwright-results.json', JSON.stringify(out,null,2));
  console.log(JSON.stringify(out,null,2));
})();
