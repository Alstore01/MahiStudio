'use strict';
const { t } = locale;
const $ = query => document.querySelector(query);
const all = query => Array.from(document.querySelectorAll(query));
const root = document.documentElement;
const select = (items, chosen) => items.forEach(el => el.setAttribute('aria-pressed', el === chosen));
function menu(show) {
  $('#nav').classList.toggle('open', show);
  $('#menu').setAttribute('aria-expanded', show);
}
$('#menu').onclick = () => menu(!$('#nav').classList.contains('open'));
$('#language').addEventListener('click', () => menu(false));
$('nav').onclick = () => menu(false);
$('.tag').onclick = () => { $('#rilis').open = true; };
if (location.hash === '#rilis') $('#rilis').open = true;
document.addEventListener('keydown', e => {
  if (e.key === 'Escape' && $('#nav').classList.contains('open')) {
    menu(false);
    $('#menu').focus();
  }
});

const colors = all('[data-color]');
function color(el) {
  select(colors, el);
  root.dataset.theme = el.dataset.color;
}
colors.forEach(el => {
  el.onclick = () => {
    color(el);
    try { localStorage.setItem('mahi.palette',el.dataset.color); } catch {}
  };
});
try { color(colors.find(el => el.dataset.color === localStorage.getItem('mahi.palette')) || colors[0]); } catch {}

const reduce = matchMedia('(prefers-reduced-motion: reduce)');
function pause(on) {
  root.classList.toggle('paused', on);
  if (on) {
    for (const a of document.getAnimations?.() || []) {
      if (a.id === 'studio-entrance' || a.effect?.target?.matches('#screen,#full')) a.cancel();
    }
    $('.tilt').style.transform = '';
  }
  root.classList.toggle('opt-in', !on && reduce.matches);
  const button = $('#motion');
  button.title = t(on ? 'resume' : 'pause');
  button.setAttribute('aria-label', button.title);
  button.querySelector('path').setAttribute('d',on ? 'M6 4v12l10-6Z' : 'M7 5v10m6-10v10');
}
pause(reduce.matches);
reduce.onchange = () => pause(reduce.matches);
$('#motion').onclick = () => { pause(!root.classList.contains('paused')); stop(); };
const stage = $('.stage');
stage.onpointermove = e => {
  if (e.pointerType !== 'mouse' || root.classList.contains('paused')) return;
  const r = stage.getBoundingClientRect();
  const x = ((e.clientX-r.left)/r.width-.5)*22;
  const y = ((e.clientY-r.top)/r.height-.5)*20;
  $('.tilt').style.transform = 'translate('+x+'px,'+y+'px) rotate('+x/3+'deg)';
};
stage.onpointerleave = () => { $('.tilt').style.transform = ''; };
if ('IntersectionObserver' in window) {
  new IntersectionObserver(([entry]) => stage.classList.toggle('offline-motion',!entry.isIntersecting)).observe(stage);
}

const steps = all('[data-step]');
let current = 0;
let timer;
function calculate() {
  const a = $('#a').valueAsNumber;
  const b = $('#b').valueAsNumber;
  const valid = [a,b].every(n => Number.isInteger(n) && Math.abs(n)<=999);
  const result = $('#result');
  result.classList.toggle('wrong', !valid || (!current && b !== 0));
  result.textContent = !valid ? t('invalid') :
    t('result')+' '+(current ? a-b : a+b)+' · '+
    (current ? t('match') : b === 0 ? t('zero') : t('expected')+' '+(a-b));
}
function step(n) {
  current = n;
  select(steps,steps[n]);
  $('#stageName').textContent = t(['first','second','third'][n]);
  $('#explain').textContent = t('hint'+(n+1));
  $('#old').hidden = n === 2;
  $('#old').classList.toggle('del', n === 1);
  $('#old b').textContent = n === 1 ? '−' : '2';
  $('#fix').hidden = n === 0;
  $('#fix b').textContent = n === 2 ? '2' : '+';
  calculate();
}
function stop(){
  clearInterval(timer);
  timer = undefined;
  $('#play span').textContent = t(current === 2 ? 'replay' : 'play');
}
steps.forEach((button,n) => { button.onclick = () => { step(n); stop(); }; });
$('#play').onclick = () => {
  if (timer) return stop();
  step(0);
  $('#play span').textContent = t('stop');
  timer = setInterval(() => {
    step(current+1);
    if (current === 2) stop();
  },2500);
};
document.addEventListener('visibilitychange',() => { if (document.hidden) stop(); });
$('#a').oninput = $('#b').oninput = calculate;
calculate();
$('#members').oninput = () => {
  const n = Number($('#members').value);
  $('#count').value = n;
  $('#calls').textContent = 1+n+Math.ceil(n/8);
};
$('#members').oninput();

const shots = all('[data-shot]');
const captions = ['shotDesktop','shotCompact','shotModel','shotAgen','shotSkill',
  'shotAccounts','shotApi','shotQuota','shotLanguage','shotPalette'];
const dialog = $('dialog');
const screenImage = $('#screen');
const frame = $('#zoom');
let active = 0;
const shotPath = i => 'art/'+shots[i].dataset.shot+'.png';
const wrap = n => (n + shots.length) % shots.length;
const paused = () => root.classList.contains('paused');
function preload(n) {
  if (navigator.connection?.saveData) return;
  const img = new Image();
  img.fetchPriority = 'low';
  img.src = shotPath(wrap(n));
}
// Keep the requested file, not the most recent network response, in charge.
// A slow or failed load must never leave the previous preview under a new title.
function picture(img, src, direction) {
  if (img.getAttribute('src') === src && (img.naturalWidth || !img.complete)) return;
  img.getAnimations?.().forEach(a=>a.cancel());
  img.loading = 'eager';
  img.setAttribute('aria-busy','true');
  img.classList.remove('unavailable');
  img.onerror = () => {
    img.removeAttribute('aria-busy');
    img.classList.add('unavailable');
    if (img === screenImage) $('#retry').hidden = false;
  };
  img.onload = () => {
    img.removeAttribute('aria-busy');
    if (img === screenImage) {
      $('#retry').hidden = true;
      preload(active+direction);
    }
    if (!paused() && img.animate) img.animate([
      {transform:'translateX('+(direction*3.5)+'%) scale(.976)',opacity:.18},
      {transform:'none',opacity:1}
    ], {duration:380,easing:'cubic-bezier(.19,.9,.25,1)'});
  };
  img.src = src;
}
function show(n) {
  const direction = n < active ? -1 : 1;
  active = wrap(n);
  const selected = shots[active];
  select(shots,selected);
  const name = selected.textContent.trim();
  const src = shotPath(active);
  screenImage.alt = $('#full').alt = 'MahiStudio · '+name;
  $('#shotname').textContent = $('#view-name').textContent = name;
  $('#position').textContent = String(active+1).padStart(2,'0')+' / '+shots.length;
  $('#tour-track i').style.transform = 'scaleX('+((active+1)/shots.length)+')';
  $('#caption').textContent = t(captions[active]);
  $('#retry').hidden = true;
  if (screenImage.getAttribute('src') !== src || screenImage.classList.contains('unavailable')) {
    picture(screenImage,src,direction);
  }
  if (dialog.open) picture($('#full'),src,direction);
}
function arrows(e) {
  if (!['ArrowLeft','ArrowRight','Home','End'].includes(e.key)) return;
  e.preventDefault();
  const from = shots.includes(e.target) ? shots.indexOf(e.target) : active;
  show(e.key === 'Home' ? 0 : e.key === 'End' ? shots.length-1 :
    from + (e.key==='ArrowRight'?1:-1));
  if (shots.includes(e.target)) shots[active].focus();
}
shots.forEach((el,n) => {
  el.onclick = () => show(n);
  el.onpointerenter = e => { if (e.pointerType==='mouse' && n!==active) preload(n); };
});
$('.shots').onkeydown = dialog.onkeydown = arrows;
$('#prev').onclick = $('#back-shot').onclick = () => show(active-1);
$('#next').onclick = $('#forward-shot').onclick = () => show(active+1);
$('#retry').onclick = () => show(active);
frame.onclick = () => {
  dialog.showModal();
  picture($('#full'),shotPath(active),1);
};
$('#close').onclick = () => dialog.close();
dialog.onclick = e => { if (e.target===dialog) dialog.close(); };
for (const el of [frame,$('#full')]) {
  let start;
  el.addEventListener('touchstart', e=>{
    start = e.touches.length===1 ? e.touches[0] : null;
  },{passive:true});
  el.addEventListener('touchcancel', ()=>{ start = null; });
  el.addEventListener('touchend', e=>{
    if (!start) return;
    const dx=e.changedTouches[0].clientX-start.clientX;
    const dy=e.changedTouches[0].clientY-start.clientY;
    start = null;
    if (Math.abs(dx)>44 && Math.abs(dx)>1.6*Math.abs(dy)) {
      if (e.cancelable) e.preventDefault();
      show(active+(dx<0?1:-1));
    }
  },{passive:false});
}
if ('IntersectionObserver' in window) {
  const near = new IntersectionObserver(([entry])=>{
    if (!entry.isIntersecting) return;
    near.disconnect();
    screenImage.loading = 'eager';
    preload(active+1);
  },{rootMargin:'360px'});
  near.observe(frame);
  const enter = new IntersectionObserver(entries=>{
    for (const entry of entries) {
      if (!entry.isIntersecting) continue;
      const el = entry.target;
      enter.unobserve(el);
      if (paused() || !el.animate || el.matches(':focus-within')) continue;
      const i = el.matches('article,.qualities>span') ?
        Array.from(el.parentElement.children).indexOf(el)%3 : 0;
      const animation = el.animate([
        {opacity:.15, transform:'translateY(23px)'},
        {opacity:1, transform:'none'}
      ],{duration:560,delay:i*70,easing:'cubic-bezier(.18,.8,.2,1)',fill:'backwards'});
      animation.id = 'studio-entrance';
    }
  },{rootMargin:'0px 0px -3% 0px'});
  all('.qualities>span,.section>h2,.workbench,.estimate,.featuregrid article,.providers,.catalog,.shots,.download-title,.installation,.guide')
    .forEach(el=>enter.observe(el));
}

$('#feed').textContent = 'https://studio.mahicenter.cloud/updates/';
$('[data-copy="feed"]').hidden = false;
all('[data-copy]').forEach(el => {
  let reset;
  el.onclick = async () => {
    const target = document.getElementById(el.dataset.copy);
    try {
      await navigator.clipboard.writeText(target.textContent);
      el.textContent = t('copied');
    } catch {
      const range = document.createRange();
      range.selectNodeContents(target);
      const selection = getSelection();
      selection.removeAllRanges();
      selection.addRange(range);
      el.textContent = desktopOS(navigator) === 'macos' ? '⌘C' : 'Ctrl+C';
    }
    clearTimeout(reset);
    reset = setTimeout(() => { el.textContent = t('Salin'); },1800);
  };
});

if (location.hash === '#akun') $('#akun').open = true;
$('.providers a').addEventListener('click',()=>{ $('#akun').open=true; });

const presets = all('#presets li').map(row => ({
  row, search: (row.querySelector('strong').textContent+' '+row.querySelector('code').textContent+' '+row.dataset.tags).toLowerCase()
}));
const more = $('#more-api');
function filterPresets(expand) {
  const query = $('#find-api').value.trim().toLowerCase();
  let found = 0;
  for (const {row,search} of presets) {
    const match = search.includes(query);
    if (match) found++;
    row.hidden = !match || (!expand && found>6);
  }
  $('#matches').textContent = String(found);
  $('#missing-api').hidden = found>0;
  more.hidden = found<=6;
  more.setAttribute('aria-expanded',expand);
  more.textContent = expand ? t('less') : t('more')+' ('+found+')';
}
$('#find-api').oninput = () => filterPresets(false);
more.onclick = () => {
  const wasOpen = more.getAttribute('aria-expanded')==='true';
  filterPresets(!wasOpen);
  if(wasOpen) $('#api-key').scrollIntoView({block:'start'});
};
filterPresets(false);

// Use only links already verified and rendered by the release build.
function desktopOS(nav) {
  const hints = nav.userAgentData;
  const platform = hints?.platform || nav.platform || '';
  const identity = [platform, nav.platform, nav.userAgent].join(' ');
  if (hints?.mobile || /Android|iPhone|iPad|iPod|CrOS|Chrome OS|Windows Phone|Mobile|\biOS\b/i.test(identity)
      || (/Mac/i.test(platform) && nav.maxTouchPoints > 1)) return null;
  for (const value of [platform, nav.userAgent]) {
    if (/^Win|Windows NT/i.test(value)) return 'windows';
    if (/^Mac|Mac OS X/i.test(value)) return 'macos';
    if (/Linux/i.test(value)) return 'linux';
  }
  return null;
}

async function desktopCPU(nav, os) {
  if (!os) return null;
  const hints = nav.userAgentData;
  const fallback = os === 'macos' ? 'universal' : null;
  if (hints?.getHighEntropyValues) {
    try {
      const { architecture, bitness, wow64 } = await hints.getHighEntropyValues(['architecture','bitness','wow64']);
      if (wow64 && os === 'windows') return 'x86_64';
      if (bitness === '32') return null;
      if (/^(arm64|aarch64)$/i.test(architecture) || (architecture === 'arm' && bitness === '64')) return 'arm64';
      if (/^(x86_64|amd64|x64)$/i.test(architecture) || (architecture === 'x86' && bitness === '64')) return 'x86_64';
    } catch { /* Reduced user agents may say x64 even on ARM. */ }
    return fallback;
  }
  const identity = [nav.platform, nav.userAgent].join(' ');
  if (/\b(arm64|aarch64)\b/i.test(identity)) return 'arm64';
  // Intel Mac tokens also occur on Apple Silicon. Use the dual-architecture package.
  if (os === 'macos') return fallback;
  if (/\b(armv\d+\w*|i[3-6]86|riscv\w*|ppc\w*|s390x)\b/i.test(identity)) return null;
  if (/\b(x86[_-]64|amd64|x64|Win64|WOW64)\b/i.test(identity)) return 'x86_64';
  return null;
}

// Read a server aggregate. Opening the page and clicking a link do not add a download.
function observeDownloads(onChange) {
  if (!['https:','http:'].includes(location.protocol)) return;
  const valid = n => Number.isSafeInteger(n) && n >= 0;
  let busy = false;
  let last = 0;
  async function refresh() {
    if (busy || document.hidden || Date.now()-last < 10000) return;
    busy = true;
    last = Date.now();
    const controller = new AbortController();
    const timeout = setTimeout(()=>controller.abort(),10000);
    try {
      const response = await fetch('download-stats.json',{
        signal:controller.signal, cache:'no-store',credentials:'omit',redirect:'error',mode:'same-origin'
      });
      if (!response.ok) return;
      const stats = await response.json();
      if (!valid(stats?.total) || !stats.platforms || !stats.files || Array.isArray(stats.files)
          || typeof stats.files !== 'object') return;
      const byOS = ['windows','macos','linux'].map(os=>stats.platforms[os]);
      const byFile = Object.values(stats.files);
      if (![byOS,byFile].every(ns=>ns.every(valid) && ns.reduce((a,b)=>a+b,0)===stats.total)) return;
      onChange(stats);
    } catch {
      // No counter on offline copies or static mirrors. Keep downloads available.
    } finally {
      clearTimeout(timeout);
      busy=false;
    }
  }
  refresh();
  setInterval(refresh,30000);
  document.addEventListener('visibilitychange',refresh);
  window.addEventListener('pageshow',refresh);
}

function applyCounts(stats,files) {
  const format = new Intl.NumberFormat(root.lang);
  for (const el of all('[data-count]')) {
    const key = el.dataset.count;
    el.textContent = format.format(key==='total' ? stats.total : stats.platforms[key]);
  }
  $('.download-meter').hidden = $('#download-stats').hidden = false;
  for (const link of files) {
    const name=link.getAttribute('href').split('/').pop();
    const n=format.format(stats.files[name] ?? 0);
    let count=link.querySelector('.package-count');
    if (!count) {
      count=document.createElement('span');
      count.className='package-count';
      count.setAttribute('aria-hidden','true');
      const pic=$('.download-meter svg').cloneNode(true);
      pic.setAttribute('width','13');
      pic.setAttribute('height','13');
      count.append(pic,document.createTextNode(''));
      link.append(count);
    }
    count.lastChild.nodeValue=n;
    count.title=t('dlFile')+' · '+n;
  }
}

function setupDownloads() {
  $('a[href="#prosesor"]').onclick = () => { $('#prosesor').open = true; };
  if (location.hash === '#prosesor') $('#prosesor').open = true;
  const os = desktopOS(navigator);
  const buttons = all('#platforms button');
  const panels = all('[data-platform]');
  const files = all('#packages a[data-cpu]');
  const note = $('#device-note');
  const main = $('#download');
  const system = os ? $('#packages-'+os).getAttribute('aria-label') : '';
  let chosen = os;
  let file;
  let stats;

  function render() {
    if (stats) applyCounts(stats,files);
    const sizes = new Intl.NumberFormat(root.lang,{minimumFractionDigits:1,maximumFractionDigits:1});
    for (const link of files) {
      const target = link.closest('[data-platform]').getAttribute('aria-label');
      const size = sizes.format(Number(link.dataset.bytes)/1048576)+' MiB';
      link.querySelector('small').textContent = size;
      const label = [t('getOS').replace('{os}', target),link.dataset.format,link.querySelector('span').textContent,size];
      if (stats) label.push(link.querySelector('.package-count').title);
      if (link === file) label.push(t('recommended'));
      link.setAttribute('aria-label',label.join(' · '));
    }
    const details = file ? [file.querySelector('span').textContent,file.dataset.format,
      file.querySelector('small').textContent].join(' · ') : t('processor');
    $('[data-download-label]').textContent = os ? t(file ? 'getOS' : 'pickOS').replace('{os}', system) : t('choose');
    $('[data-other-label]').textContent = t(os ? 'other' : 'all');
    if (os) $('#package-info').textContent = details;
    note.textContent = !chosen ? t('device') : chosen !== os || !file ? t('processor') :
      file.dataset.cpu === 'universal' ? t('universal') :
      t('recommended')+' · '+system+' '+file.querySelector('span').textContent+' · '+file.dataset.format;
  }
  function display(platform) {
    chosen = platform;
    select(buttons,buttons.find(el => el.dataset.os === platform));
    for (const panel of panels) {
      panel.hidden = !!platform && panel.dataset.platform !== platform;
      panel.querySelector('h3').hidden = !!platform;
    }
    for (const el of all('[data-for]')) el.hidden = !!platform && el.dataset.for !== platform;
    render();
  }
  for (const button of buttons) button.onclick = () => display(button.dataset.os);
  $('#platforms').hidden = false;
  display(os);
  observeDownloads(value=>{
    const first = !stats;
    stats=value;
    render();
    if (first && location.hash==='#download-stats') $('#download-stats').scrollIntoView({behavior:'instant'});
  });
  document.addEventListener('mahilocale',render);
  if (os) desktopCPU(navigator,os).then(cpu => {
    // A delayed browser response must not reset manual OS or language selections.
    if (!cpu) return;
    file = $('#packages-'+os+' a[data-cpu="'+cpu+'"]');
    if (!file) return;
    file.classList.add('recommended');
    main.href = file.getAttribute('href');
    main.download = '';
    render();
  });
}
function refreshLanguage() {
  document.title = 'MahiStudio — '+t('title');
  $('meta[name="description"]').content = t('intro');
  pause(root.classList.contains('paused'));
  step(current);
  $('[data-play]').textContent = t(timer ? 'stop' : current === 2 ? 'replay' : 'play');
  show(active);
  filterPresets(more.getAttribute('aria-expanded') === 'true');
  for (const button of all('[data-copy]')) {
    button.textContent = t('Salin');
    const provider = button.closest('li')?.querySelector('strong').textContent;
    button.setAttribute('aria-label', t('Salin')+' · '+(provider || (button.dataset.copy === 'feed' ? t('Pembaruan') : 'uname -m')));
  }
}
document.addEventListener('mahilocale',refreshLanguage);
refreshLanguage();
setupDownloads();
