const { spawn } = require('child_process');
const http = require('http');
const chrome = '/Applications/Google Chrome.app/Contents/MacOS/Google Chrome';
const url = 'file:///Volumes/dev/work/hgoj/tools/hgoj-deploy/mockup/index.html?theme=light&view=judges&addjudge=1';
const proc = spawn(chrome, ['--headless=new','--disable-gpu','--no-sandbox','--remote-debugging-port=9334','--user-data-dir=/tmp/hgoj-cdp2','--window-size=1240,900', url], { stdio: 'ignore' });
function get(path) { return new Promise((resolve, reject) => { http.get({ host: '127.0.0.1', port: 9334, path }, (res) => { let s=''; res.on('data', d => s += d); res.on('end', () => resolve(s)); }).on('error', reject); }); }
(async () => {
  let list;
  for (let i=0;i<40;i++){ try { list=JSON.parse(await get('/json/list')); if(list.length) break; } catch(e){} await new Promise(r=>setTimeout(r,250)); }
  const page = list.find(t=>t.type==='page');
  const ws = new WebSocket(page.webSocketDebuggerUrl);
  await new Promise((res,rej)=>{ws.onopen=res;ws.onerror=rej;});
  await new Promise(r=>setTimeout(r,1500));
  const expr = "(() => { const m=document.querySelector('#modal'); const r=m.getBoundingClientRect(); const el=document.elementFromPoint(450,650); return JSON.stringify({rect:{x:r.x,y:r.y,w:r.width,h:r.height}, clientH:m.clientHeight, scrollH:m.scrollHeight, overflow:getComputedStyle(m).overflow, bg:getComputedStyle(m).backgroundColor, at650:{tag:el.tagName, id:el.id, cls:el.className, text:(el.textContent||'').slice(0,30)}, inModal:!!(el.closest && el.closest('#modal')), modalTop:document.elementFromPoint(450,300).id||document.elementFromPoint(450,300).className, buttons:Array.from(document.querySelectorAll('#modal .btn')).map(b=>b.textContent.trim())}); })()";
  await new Promise((resolve)=>{ ws.onmessage=(ev)=>{ const msg=JSON.parse(ev.data); if(msg.id===1){ console.log(msg.result.result.value); resolve(); } }; ws.send(JSON.stringify({id:1,method:'Runtime.evaluate',params:{expression:expr,returnByValue:true}})); });
  ws.close(); proc.kill(); process.exit(0);
})().catch(e=>{console.error(e);proc.kill();process.exit(1);});
