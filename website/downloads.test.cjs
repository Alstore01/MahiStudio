const assert = require('node:assert/strict');
const { createHash, createPublicKey, verify } = require('node:crypto');
const { readFileSync } = require('node:fs');
const { join } = require('node:path');
const { createReadStream } = require('node:fs');

const win = 'Windows NT 10.0; Win64; x64';
const mac = 'Macintosh; Intel Mac OS X 10_15_7';
const linux = 'X11; Linux x86_64';
const x64 = { architecture:'x86', bitness:'64' };
const arm = { architecture:'arm', bitness:'64' };

// [platform, legacy browser string, Client Hints, expected OS, preferred file, touch points]
const profiles = [
  ['Win32', win, x64, 'windows', 'windows-x86_64-Setup.exe'],
  ['Win32', win, arm, 'windows', 'windows-arm64-Setup.exe'],
  ['Win32', win, {architecture:'x86',bitness:'32',wow64:true}, 'windows', 'windows-x86_64-Setup.exe'],
  ['Win32', win, null, 'windows', 'windows-x86_64-Setup.exe'],
  ['Win32', 'Windows NT 10.0; ARM64', null, 'windows', 'windows-arm64-Setup.exe'],
  ['Win32', win, 'denied', 'windows', null],
  ['Win32', 'Windows NT 10.0', null, 'windows', null],
  ['Win32', win, {architecture:'x86',bitness:'32'}, 'windows', null],
  ['MacIntel', mac, arm, 'macos', 'macos-arm64.dmg'],
  ['MacIntel', mac, x64, 'macos', 'macos-x86_64.dmg'],
  ['MacIntel', mac, null, 'macos', 'macos-universal.dmg'],
  ['MacIntel', mac, 'denied', 'macos', 'macos-universal.dmg'],
  ['Linux x86_64', linux, arm, 'linux', 'linux-arm64.AppImage'],
  ['Linux x86_64', linux, x64, 'linux', 'linux-x86_64.AppImage'],
  ['Linux aarch64', 'X11; Linux aarch64', null, 'linux', 'linux-arm64.AppImage'],
  ['Linux x86_64', linux, null, 'linux', 'linux-x86_64.AppImage'],
  ['Linux x86_64', linux, {}, 'linux', null],
  ['Linux armv7l', 'Linux armv7l', null, 'linux', null],
  ['Linux aarch64', 'Linux; Android 14', arm, null, null],
  ['MacIntel', mac, null, null, null, 5],
  ['iPhone', 'iPhone; CPU iPhone OS 17 like Mac OS X', null, null, null],
  ['Linux x86_64', 'X11; CrOS x86_64', null, null, null],
  ['Unknown', 'Unknown', null, null, null],
];

async function checkDetection(browser, base, version) {
  const page = await browser.newPage({reducedMotion:'reduce', viewport:{width:390,height:850}});
  page.setDefaultTimeout(5000);
  const unexpected = [];
  page.on('pageerror', error=>unexpected.push(error.message));
  page.on('request', request=>{
    if (request.url().includes('/download/') || new URL(request.url()).origin !== base.origin)
      unexpected.push(request.url());
  });
  const cases = [...profiles,['Win32',win,'wait','windows','windows-arm64-Setup.exe']];
  await page.addInitScript(entries=>{
    const [platform,userAgent,hints,os,,maxTouchPoints=0] = entries[Number(location.hash.slice(1))];
    const userAgentData = hints ? {
      platform: {windows:'Windows',macos:'macOS',linux:'Linux'}[os],
      getHighEntropyValues: async () => {
        if (hints === 'denied') throw new Error('Denied');
        if (hints === 'wait') return new Promise(resolve=>{window.finishDetection = resolve});
        return hints;
      }
    } : undefined;
    for (const [key,value] of Object.entries({platform,userAgent,userAgentData,maxTouchPoints}))
      Object.defineProperty(navigator,key,{value});
  },cases);
  for (const [index,[platform,,hints,os,expected]] of cases.entries()) {
    // A distinct URL before the fragment forces a fresh document on each iteration.
    await page.goto(new URL('?case='+index+'#'+index, base).href);
    const button = page.locator('#download');
    const label = 'profile '+index+' '+platform;
    if (hints === 'wait') {
      await page.click('[data-os="linux"]');
      await page.evaluate(value => window.finishDetection(value),arm);
    }
    assert.equal(await button.getAttribute('href'), expected ? 'download/MahiStudio-'+version+'-'+expected : '#instalasi',label);
    assert.equal(await button.getAttribute('download'),expected ? '' : null,label);
    const recommended = page.locator('.recommended');
    assert.equal(await recommended.count(),expected ? 1 : 0,label);
    if (expected) {
      assert.equal(await recommended.getAttribute('href'),await button.getAttribute('href'),label);
      const meta = await page.locator('#package-info').textContent();
      for (const token of [await recommended.locator('span').textContent(), await recommended.locator('small').textContent(), await recommended.getAttribute('data-format')])
        assert(meta.includes(token),label);
    }
    const visible = await page.locator('[data-platform]:visible').evaluateAll(els=>els.map(el=>el.dataset.platform));
    assert.deepEqual(visible, hints === 'wait' ? ['linux'] : os ? [os] : ['windows','macos','linux'],label);
    if (!expected) {
      await button.click();
      assert(page.url().endsWith('#instalasi'));
    }
  }
  assert.deepEqual(unexpected,[]);
  await page.close();
  const plain = await browser.newPage({javaScriptEnabled:false,viewport:{width:320,height:700}});
  await plain.goto(base.href);
  assert.equal(await plain.locator('#download').getAttribute('href'),'#instalasi');
  assert.equal(await plain.locator('#packages a[download]:visible').count(),18);
  assert(await plain.evaluate(()=>document.body.scrollWidth<=innerWidth+1));
  await plain.close();
  return cases.length;
}

async function checkDownloads(browser, page, base, sizes) {
  const version = (await page.locator('.tag').textContent()).match(/v(\d+\.\d+\.\d+)/)[1];
  await page.click('#other-os');
  assert(page.url().endsWith('#instalasi'));
  await page.click('a[href="#prosesor"]');
  assert(await page.locator('#prosesor').evaluate(el=>el.open));
  for (const [os,count] of Object.entries({windows:4,macos:6,linux:8})) {
    const choice = page.locator('[data-os="'+os+'"]');
    await choice.focus();
    await page.keyboard.press('Enter');
    assert.equal(await choice.getAttribute('aria-pressed'),'true');
    assert.equal(await page.locator('#platforms [aria-pressed=true]').count(),1);
    assert.equal(await page.locator('#packages a:visible').count(),count);
    assert.equal(await page.locator('#packages-'+os+' a:visible').count(),count);
    for (const width of sizes) {
      await page.setViewportSize({width,height:850});
      const clipped = await page.locator('#instalasi,#platforms,.files:visible,.files a:visible').evaluateAll(els=>
        els.filter(el=>el.scrollWidth>el.clientWidth+1).map(el=>el.outerHTML.slice(0,80)));
      assert.deepEqual(clipped,[],os+' '+width+'px '+clipped);
    }
  }
  const files = await page.locator('#packages a[download]').evaluateAll(links=>links.map(link=>({
    url:link.href,size:link.querySelector('small').textContent,arch:link.dataset.cpu,
    os:link.closest('[data-platform]').dataset.platform
  })));
  assert.equal(new Set(files.map(f=>f.url)).size,18);
  const profiles = await checkDetection(browser,base,version);
  if (!process.env.PREVIEW) {
    const checksumURL = await page.locator('.checksum').getAttribute('href');
    const manifest = await page.request.get(new URL(checksumURL,base).href);
    assert(manifest.ok());
    const sums = new Map((await manifest.text()).trim().split('\n').map(line=>line.split('  ').reverse()));
    assert.equal(sums.size,18);
    for (const {url,size,arch,os} of files) {
      assert.equal(new URL(url).origin,base.origin);
      const name = url.split('/').pop();
      const prefix = name.endsWith('.pkg.tar.zst')
        ? 'mahistudio-'+version+'-1-'+(arch==='arm64'?'aarch64':arch)
        : 'MahiStudio-'+version+'-'+os+'-'+arch;
      assert(name.startsWith(prefix),name);
      assert.match(sums.get(name),/^[a-f0-9]{64}$/);
      const response = await page.request.head(url);
      assert.equal(response.status(),200);
      assert.equal((Number(response.headers()['content-length'])/1048576).toFixed(1).replace('.',',')+' MiB',size);
      const digest = await page.request.get(url+'.sha256');
      assert.equal((await digest.text()).trim(),sums.get(name)+'  '+name);
    }
    const raw=readFileSync(join(__dirname,'../packaging/linux/release.pub'),'utf8').trim();
    const pub=createPublicKey({key:Buffer.from('302a300506032b6570032100'+raw,'hex'),format:'der',type:'spki'});
    for (const channel of ['stable','stable-arm64','stable-windows-arm64','stable-windows-x86_64',
        'stable-macos-universal','stable-macos-arm64','stable-macos-x86_64']) {
      const url = new URL('updates/'+channel,base);
      const signature=await (await page.request.get(url+'.sig')).body();
      const data=await (await page.request.get(url+'.json')).body();
      assert(verify(null,data,pub,signature),channel+' signature');
      const feed=JSON.parse(data);
      assert.equal(feed.version,version);
      assert.equal(feed.channel,'mahistudio-stable-v1');
      const target=channel==='stable'?'linux-x86_64':channel==='stable-arm64'?'linux-aarch64':channel.slice(7);
      assert.equal(feed.target,target);
      const linux=target.startsWith('linux-');
      assert.deepEqual(Object.keys(feed.files).sort(),linux?['mahistudio','mahistudiod','mstudio']:['MahiStudio-'+version+'-'+target+'.zip']);
      for(const [name,info] of Object.entries(feed.files)){
        const folder=linux?'updates/'+version+'/'+target+'/':'download/';
        const binary = await page.request.head(new URL(folder+name,base).href);
        assert.equal(binary.status(),200);
        assert.equal(Number(binary.headers()['content-length']),info.bytes);
        if (!linux) assert.equal(sums.get(name),info.sha256);
      }
    }
    for (const selector of ['#download[download]','#packages-windows a[data-cpu=arm64]']) {
      if (selector.includes('windows')) await page.click('[data-os=windows]');
      const link = page.locator(selector).first();
      if (!await link.count()) continue;
      const [download] = await Promise.all([page.waitForEvent('download'), link.click()]);
      const name = download.suggestedFilename();
      assert((await link.getAttribute('href')).endsWith('/'+name));
      const hash = createHash('sha256');
      for await (const chunk of createReadStream(await download.path())) hash.update(chunk);
      assert.equal(hash.digest('hex'),sums.get(name));
      await download.delete();
    }
  }
  console.log('OK • '+profiles+' browser profiles, no JS, manual OS selection, 18 packages');
}
module.exports = checkDownloads;
