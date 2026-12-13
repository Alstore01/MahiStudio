// Usage: NODE_PATH=/path/to/node_modules node website/tests.cjs http://127.0.0.1:8080/
const { chromium } = require('playwright-core');
const assert = require('node:assert/strict');
const { join } = require('node:path');
const base = new URL(process.argv[2] || 'http://127.0.0.1:8080/');
assert(['127.0.0.1','localhost','[::1]'].includes(base.hostname), 'Use a local preview');
const errors = [];
const sizes = [320,360,390,420,540,768,800,801,900,1024,1280,1440,1920];
(async()=>{
  const browser = await chromium.launch({executablePath:process.env.CHROMIUM || '/usr/bin/chromium',headless:true,args:['--disable-gpu']});
  try{
    const page = await browser.newPage({reducedMotion:'reduce',locale:'id-ID'});
    page.setDefaultTimeout(4500);
    page.on('pageerror',error=>errors.push(error.message));
    page.on('response',res=>{if(res.status()>=400)errors.push(res.url())});
    await page.route('**/*',route=>{
      const url=route.request().url();
      if(new URL(url).origin!==base.origin){errors.push(url);return route.abort();}
      return route.continue();
    });
    const click = s => page.locator(s).click();
    const text = s => page.locator(s).textContent();
    await page.goto(base.href);
    assert.doesNotMatch(await text('body'), /@[A-Z]+@/);
    assert.equal(await text('#feed'),'https://studio.mahicenter.cloud/updates/');
    assert(await page.locator('html.paused').count());
    for(const width of sizes){
      await page.setViewportSize({width,height:width>800?900:844});
      await page.evaluate(()=>scrollTo(0,0));
      const overflow=await page.evaluate(()=>[document.body,...document.querySelectorAll('pre,.workbench,.section,.hero,.steps')].filter(el=>el.scrollWidth>el.clientWidth+1).map(el=>el.className||el.tagName));
      assert.deepEqual(overflow,[],'overflow '+width+' '+overflow);
      if([390,1440].includes(width)&&process.env.MAHI_CAPTURE){
        await page.screenshot({path:join(process.env.MAHI_CAPTURE,width===390?'website-mobile.png':'website.png')});
      }
    }
    await page.setViewportSize({width:390,height:844});
    await click('#menu');
    await page.keyboard.press('Escape');
    assert.equal(await page.locator('#menu').getAttribute('aria-expanded'),'false');
    await click('#menu');
    await click('nav a[href="#demo"]');
    assert(page.url().endsWith('#demo'));
    assert(!(await page.locator('nav').isVisible()));
    await click('#motion');
    assert.equal(await page.locator('html.paused').count(),0);
    await click('#motion');
    for(const theme of ['giok','ungu','jingga','biru']){
      await click('[data-color='+theme+']');
      assert.equal(await page.locator('html').getAttribute('data-theme'),theme);
      assert.equal(await page.locator('[data-color][aria-pressed=true]').count(),1);
    }
    await page.locator('#a').fill('3');
    await page.locator('#b').fill('7');
    assert.match(await text('#result'),/10 .*−?[-]4/);
    await click('[data-step="1"]');
    assert.match(await text('#result'),/-4 .*sesuai/);
    assert(await page.locator('#fix').isVisible());
    await click('[data-step="2"]');
    assert(await page.locator('#old').isHidden());
    await page.locator('#b').fill('1000');
    assert.match(await text('#result'),/bilangan bulat/);
    await page.locator('#b').fill('0');
    await click('[data-step="0"]');
    assert.match(await text('#result'),/selain nol/);
    await click('#play');
    await click('#play');
    assert.match(await text('#play'),/Putar/);
    await click('#play');
    await page.locator('[data-step="2"][aria-pressed="true"]').waitFor({timeout:8000});
    for(let n=0;n<=32;n++){
      await page.locator('#members').fill(String(n));
      assert.equal(Number(await text('#calls')),n+1+Math.ceil(n/8));
    }
    for(const name of ['desktop','compact','model','agen','skill-list','accounts','api-keys','quota','bahasa','warna']){
      await click('[data-shot="'+name+'"]');
      await page.locator('#screen').evaluate(img=>img.decode());
      assert.equal(await page.locator('#screen').getAttribute('src'),'art/'+name+'.png');
    }
    await click('#zoom');
    await page.keyboard.press('ArrowRight');
    assert.equal(await text('#shotname'),'Chat');
    await click('#prev');
    assert.equal(await text('#shotname'),'Palet');
    await page.keyboard.press('Escape');
    assert(await page.locator('dialog').isHidden());
    assert.equal(await page.locator('#presets li').count(),60);
    assert.equal(await page.locator('#presets li:visible').count(),6);
    await click('#more-api');
    assert.equal(await page.locator('#presets li:visible').count(),60);
    await page.locator('#presets img').evaluateAll(images=>Promise.all(images.map(i=>{i.loading='eager';return i.decode()})));
    const urls=await page.locator('#presets code').allTextContents();
    assert.equal(new Set(urls).size,60);
    assert(urls.every(url=>new URL(url).protocol==='https:'));
    for(const width of [320,390,900,1024,1440]){
      await page.setViewportSize({width,height:900});
      assert(await page.evaluate(()=>document.body.scrollWidth<=innerWidth+1),'preset overflow '+width);
    }
    await page.locator('#find-api').fill('Claude');
    assert.equal(await page.locator('#presets li:visible code').textContent(),'https://api.anthropic.com/v1');
    await click('#presets li:visible button');
    await page.locator('#presets li:visible button').filter({hasText:/Tersalin|Ctrl/}).waitFor();
    await page.locator('#find-api').fill('unlisted--provider');
    assert(await page.locator('#missing-api').isVisible());
    await page.locator('#find-api').fill('');
    if(process.env.MAHI_CAPTURE){
      await page.locator('#api-key').screenshot({path:join(process.env.MAHI_CAPTURE,'website-api.png')});
    }
    await click('.providers a');
    assert(await page.locator('#akun').evaluate(el=>el.open));
    assert.equal(await page.locator('.providers img').count(),9);
    await page.locator('.providers img').evaluateAll(images=>Promise.all(images.map(i=>i.decode())));
    await click('.tag');
    assert(await page.locator('#rilis').evaluate(el=>el.open));
    for(const name of ['commands','feed']){
      const link=page.locator('[data-copy='+name+']');
      await link.evaluate(el=>el.closest('details').open=true);
      await link.click();
      await link.filter({hasText:/Tersalin|Ctrl/}).waitFor();
      assert.match(await link.textContent(),/Tersalin|Ctrl\+C/);
    }
    await page.setViewportSize({width:1280,height:800});
    await click('nav a[href="#tampilan"]');
    await page.locator('[data-shot="compact"]').focus();
    await page.keyboard.press('ArrowRight');
    assert.equal(await page.locator('[data-shot="model"]').getAttribute('aria-pressed'),'true');
    await page.emulateMedia({reducedMotion:'no-preference'});
    await page.locator('html:not(.paused)').waitFor();
    await click('#motion');
    assert(await page.locator('html.paused').count());
    await require('./downloads.test.cjs')(browser,page,base,sizes);
    await require("./language.test.cjs")(browser,base,sizes);
    await page.goto(new URL('art/icons/index.html',base).href);
    assert.equal(await page.locator('a[download]').count(),97);
    await page.locator('input[type=search]').fill('plan');
    assert(await page.locator('a[download]:visible').count()>0);
    assert(await page.locator('a[download]:visible').count()<97);
    assert.deepEqual(errors,[]);
    console.log('OK • '+sizes.length+' viewport sizes, 4 palettes, 3 stages, 33 team sizes, 10 screenshots, 60 presets, keyboard, motion, links, 97 icons');
  } finally {await browser.close();}
})().catch(err=>{console.error(err);process.exitCode=1});
