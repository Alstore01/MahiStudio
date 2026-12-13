// Run against a locally built copy only, in clean Chromium contexts.
const assert = require('node:assert/strict');
const languages = ['id','en','ms','es','pt-BR','fr','de','ru','tr','zh-CN','ja','ko'];
const browsers = ['id-ID','en-GB','ms-MY','es-MX','pt-PT','fr-CA','de-AT','ru-RU','tr-TR','zh-Hans-SG','ja-JP','ko-KR'];
const headline = ['Satu studio.','One studio.','Satu studio.','Un estudio.','Um estúdio.','Un studio.','Ein Studio.',
  'Одна студия.','Tek stüdyo.','一个工作室。','ひとつの場所に。','하나의 스튜디오.'];

module.exports = async function languagesTest(browser, base, sizes) {
  const problems = [];
  const create = async locale => {
    const page = await browser.newPage({locale,reducedMotion:'reduce'});
    page.setDefaultTimeout(5000);
    page.on('pageerror',error=>problems.push(error.message));
    page.on('console',msg=>{ if(msg.type()==='error') problems.push(msg.text()); });
    page.on('response',res=>{ if(res.status()>=400) problems.push(res.url()); });
    page.on('request',req=>{
      const url = new URL(req.url());
      if (url.origin !== base.origin || url.pathname.includes('/download/')) problems.push(url.href);
    });
    return page;
  };
  const check = async (page,expected) => {
    assert.equal(await page.locator('html').getAttribute('lang'),expected);
    assert.equal(await page.locator('#language span').textContent(),expected.slice(0,2).toUpperCase());
    assert(await page.locator('#language-list').isHidden());
    assert.equal(await page.locator('[data-lang][aria-pressed=true]').count(),1);
    assert.doesNotMatch(await page.locator('body').textContent(), /undefined|\{\{|\{os\}|@[A-Z]+@/);
  };
  const change = async (page,code) => {
    await page.click('#language');
    await page.click('[data-lang="'+code+'"]');
  };
  const layout = async (page,lang,width) => {
    await page.setViewportSize({width,height:845});
    const overflow=await page.evaluate(()=>[document.body,...document.querySelectorAll('.nav,.workbench,.section,.steps,.files,.hero,.estimate,.catalog,header,section,.shots,.language')].filter(el=>el.scrollWidth>el.clientWidth+1).map(el=>el.id||el.className||el.tagName));
    assert.deepEqual(overflow,[],lang+' '+width+'px '+overflow.join(','));
  };
  for (let i=0;i<languages.length;i++){
    const page = await create(browsers[i]);
    const lang=languages[i];
    await page.goto(base.href);
    await check(page,lang);
    assert.equal(await page.locator('h1 [data-t=studio]').textContent(),headline[i]);
    const urls = await page.locator('#packages a').evaluateAll(links=>links.map(a=>a.href));
    assert.equal(urls.length,18);
    await page.click('[data-step="1"]');
    await page.fill('#a','32');
    await page.fill('#b','7');
    await page.fill('#find-api','Claude');
    await page.click('[data-shot=bahasa]');
    await page.click('[data-os=macos]');
    for (const width of sizes) await layout(page,lang,width);
    await page.setViewportSize({width:320,height:700});
    await page.click('#language');
    const bounds=await page.locator('#language-list').boundingBox();
    assert(bounds.x>=-1 && bounds.x+bounds.width<=321 && bounds.y+bounds.height<=701,lang+' picker overflow');
    await page.keyboard.press('Escape');
    assert(await page.locator('#language').evaluate(el=>document.activeElement===el));
    const before = await page.locator('#caption').textContent();
    const next = languages[(i+1)%languages.length];
    await change(page,next);
    await check(page,next);
    assert.notEqual(await page.locator('#caption').textContent(),before);
    assert.equal(await page.locator('#find-api').inputValue(),'Claude');
    assert.equal(await page.locator('#presets li:visible').count(),1);
    assert.equal(await page.locator('[data-os=macos]').getAttribute('aria-pressed'),'true');
    assert.match(await page.locator('#result').textContent(),/25/);
    assert.deepEqual(await page.locator('#packages a').evaluateAll(links=>links.map(a=>a.href)),urls);
    await page.reload();
    await check(page,next);
    await page.click('a[href="art/icons/index.html"]');
    await page.waitForURL('**/art/icons/index.html');
    await check(page,next);
    await layout(page,next,320);
    assert.equal(await page.locator('a[download]').count(),97);
    await change(page,'');
    await check(page,lang);
    await page.goto(base.href);
    await check(page,lang);
    await page.close();
  }
  const page = await create('nl-NL');
  await page.goto(base.href);
  await check(page,'en');
  await page.click('#language');
  await page.keyboard.press('ArrowDown');
  await page.keyboard.press('Enter');
  await check(page,'id');
  await page.evaluate(()=>{
    Object.defineProperty(navigator,'languages',{configurable:true,value:['sv-SE','es-AR','de']});
    window.dispatchEvent(new Event('languagechange'));
  });
  await check(page,'id');
  await change(page,'');
  await check(page,'es');
  await page.evaluate(()=>{
    Object.defineProperty(navigator,'languages',{configurable:true,value:['ja']});
    window.dispatchEvent(new Event('languagechange'));
  });
  await check(page,'ja');
  await page.close();
  const limited = await create('pt-BR');
  await limited.addInitScript(()=>Object.defineProperty(window,'localStorage',{get(){throw new Error('unavailable')}}));
  await limited.goto(base.href);
  await check(limited,'pt-BR');
  await change(limited,'fr');
  await check(limited,'fr');
  await limited.reload();
  await check(limited,'pt-BR');
  await limited.close();
  assert.deepEqual(problems,[]);
  console.log('OK • 12 languages × '+sizes.length+' widths, live changes, regional fallback, persistence, keyboard, blocked storage, gallery');
};
