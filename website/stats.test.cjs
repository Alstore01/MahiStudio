// Run against a local build, or verify the live aggregate with the official HTTPS URL.
const { chromium } = require('playwright-core');
const assert = require('node:assert/strict');
const base = new URL(process.argv[2] || 'http://127.0.0.1:8080/');
const live = base.href==='https://studio.mahicenter.cloud/';
assert(live || ['127.0.0.1','localhost','[::1]'].includes(base.hostname));
const contacts = {
  'nav-github': 'https://github.com/Alstore01/MahiStudio',
  github: 'https://github.com/Alstore01/MahiStudio',
  developer: 'https://wa.me/6285166958700',
  telegram: 'https://t.me/mahicenter',
  'wa-channel': 'https://whatsapp.com/channel/0029Vb7vOOyLY6cyTRQF1M06'
};
(async()=>{
  const browser=await chromium.launch({executablePath:process.env.CHROMIUM || '/usr/bin/chromium',headless:true,args:['--disable-gpu']});
  try {
    const page=await browser.newPage({locale:'id-ID',reducedMotion:'reduce'});
    const errors=[];
    page.on('pageerror',error=>errors.push(error.message));
    page.setDefaultTimeout(live ? 25000 : 5500);
    let stats={total:12345,platforms:{windows:12345,macos:0,linux:0},files:{'MahiStudio-0.1.5-windows-x86_64-Setup.exe':12345}};
    if (!live) await page.route('**/download-stats.json',r=>r.fulfill({json:stats}));
    const response=page.waitForResponse(r=>r.url()===new URL('download-stats.json',base).href);
    await page.goto(base.href,{waitUntil:'domcontentloaded'});
    stats=await (await response).json();
    await page.waitForSelector('#download-stats:not([hidden])');
    assert.equal(await page.locator('.package-count').count(),18);
    const manifest = await page.locator('.checksum').getAttribute('href');
    const version = manifest.match(/SHA256SUMS-(\d+\.\d+\.\d+)\.txt$/)[1];
    contacts['github-release']=contacts.github+'/releases/tag/v'+version;
    for(const [id,url] of Object.entries(contacts)){
      const a=page.locator('#'+id);
      assert.equal(await a.getAttribute('href'),url);
      assert.equal(await a.getAttribute('target'),'_blank');
      assert.equal(await a.getAttribute('rel'),'noopener noreferrer');
    }
    assert.match(await page.locator('#developer').textContent(),/\+62 851-6695-8700/);
    for(const code of (live ? ['id','en'] : ['id','en','ms','es','pt-BR','fr','de','ru','tr','zh-CN','ja','ko'])){
      if(code!=='id'){
        await page.click('#language');
        await page.click('[data-lang="'+code+'"]');
      }
      const formatted=new Intl.NumberFormat(code).format(stats.total);
      assert.deepEqual(await page.locator('[data-count=total]').allTextContents(),[formatted,formatted]);
      assert.equal(await page.locator('.package-count').count(),18);
      for(const width of [320,390,800,961,1024,1280]){
        await page.setViewportSize({width,height:850});
        if (width===390) {
          await page.click('#menu');
          assert(await page.locator('#nav-github').isVisible());
          await page.keyboard.press('Escape');
        }
        if(width>960) assert(await page.locator('#nav-github').isVisible());
        const bad=await page.evaluate(()=>[document.body,...document.querySelectorAll('.nav,#nav,.release-links,#kontak,#kontak a,#download-stats,#download-stats dd,.download-meter,.files,.package-count')].filter(e=>e.clientWidth && e.scrollWidth>e.clientWidth+1).map(e=>e.id||e.className||e.tagName));
        assert.deepEqual(bad,[],code+' '+width+' '+bad.join(','));
      }
    }
    if(!live) {
      stats={total:2,platforms:{windows:2,macos:0,linux:0},files:{}};
      await page.reload({waitUntil:'networkidle'});
      assert(await page.locator('#download-stats').isHidden());
      assert(await page.locator('.download-meter').isHidden());
      assert.equal(await page.locator('#packages a[download]').count(),18);
    }
    assert.deepEqual(errors,[]);
    console.log('OK • download summary, links, 18 packages, responsive layout'+(live?' (live)':' and invalid data'));
  } finally { await browser.close(); }
})().catch(error=>{console.error(error);process.exitCode=1;});
