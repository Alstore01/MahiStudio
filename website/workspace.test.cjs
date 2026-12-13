// Check rendered pixels, keyboard/touch, network races, and motion preferences.
const { chromium } = require('playwright-core');
const { strict: assert } = require('node:assert');
const { createHash } = require('node:crypto');
const base = new URL(process.argv[2] || 'http://127.0.0.1:8080/');
assert(['localhost','127.0.0.1','studio.mahicenter.cloud'].includes(base.hostname));
(async()=>{
  const browser = await chromium.launch({executablePath:process.env.CHROMIUM || '/usr/bin/chromium',args:['--disable-gpu']});
  try {
    const page = await browser.newPage({viewport:{width:1280,height:855},hasTouch:true,locale:'en-US'});
    page.setDefaultTimeout(base.protocol==='https:' ? 35000 : 6000);
    const errors=[];
    page.on('pageerror',err=>errors.push(err.message));
    let unblock;
    const waitForSlow = new Promise(resolve=>{unblock=resolve;});
    let delayed = false;
    await page.route('**/art/agen.png',async route=>{
      delayed = true;
      await waitForSlow;
      await route.continue().catch(()=>{});
    });
    await page.goto(base.href,{waitUntil:'domcontentloaded'});
    await page.locator('#tampilan').evaluate(el=>el.scrollIntoView({behavior:'instant'}));
    await page.waitForFunction(()=>document.getAnimations().some(a=>a.id==='studio-entrance'));
    await page.locator('[data-shot=model]').click();
    await page.waitForFunction(()=>document.querySelector('#screen').getAnimations().length);
    await page.locator('[data-shot=agen]').evaluate(b=>b.click());
    await page.waitForFunction(()=>document.querySelector('#screen').getAttribute('aria-busy')==='true');
    await page.locator('[data-shot=quota]').evaluate(b=>b.click());
    unblock();
    const verify = async name=>{
      const filename='art/'+name+'.png';
      await page.waitForFunction(path=>{
        const img=document.querySelector('#screen');
        return img.currentSrc.endsWith(path) && img.complete && img.naturalWidth>0 && !img.hasAttribute('aria-busy');
      },filename);
      assert.equal(await page.locator('[data-shot][aria-pressed=true]').getAttribute('data-shot'),name);
      assert.equal(await page.locator('#view-name').textContent(),await page.locator('[data-shot="'+name+'"]').textContent());
    };
    await verify('quota');
    assert(delayed);
    await page.waitForTimeout(430);
    if (process.env.MAHI_TOUR) await page.locator('#tampilan').screenshot({path:process.env.MAHI_TOUR});
    await page.locator('#forward-shot').click();
    await verify('bahasa');
    await page.locator('#back-shot').click();
    await verify('quota');
    await page.locator('#zoom').click();
    await page.keyboard.press('Home');
    await verify('desktop');
    await page.locator('#full').evaluate(img=>img.decode());
    assert((await page.locator('#full').getAttribute('src')).endsWith('desktop.png'));
    await page.keyboard.press('Escape');
    await page.emulateMedia({reducedMotion:'reduce'});
    await page.locator('html.paused').waitFor({state:'attached'});
    await page.setViewportSize({width:390,height:844});
    await page.locator('#zoom').evaluate(el=>el.scrollIntoView({block:'center'}));
    const box=await page.locator('#zoom').boundingBox();
    const session=await page.context().newCDPSession(page);
    for (const [type,x] of [['touchStart',300],['touchMove',170],['touchEnd',0]]) {
      await session.send('Input.dispatchTouchEvent',{type,touchPoints:x?[{x,y:box.y+100}]:[]});
    }
    await verify('compact');
    assert(!await page.locator('dialog').isVisible());
    const frames=new Set();
    for(const button of await page.locator('[data-shot]').all()){
      const name=await button.getAttribute('data-shot');
      await button.click();
      await verify(name);
      assert.equal(await page.locator('#screen').evaluate(el=>el.getAnimations().length),0);
      const pixels=await page.locator('#screen').screenshot();
      frames.add(createHash('sha256').update(pixels).digest('hex'));
    }
    assert.equal(frames.size,10);
    assert(await page.locator('#tour-track').evaluate(el=>Math.abs(el.clientWidth - el.firstElementChild.getBoundingClientRect().width)<1));
    if (process.env.MAHI_MOBILE) await page.locator('#tampilan').screenshot({path:process.env.MAHI_MOBILE});
    assert.deepEqual(errors,[]);
    console.log('OK · 10 distinct rendered images, delayed response, transitions, scroll, touch, dialog, keyboard, reduced motion');
  } finally {await browser.close();}
})().catch(e=>{console.error(e);process.exitCode=1;});
