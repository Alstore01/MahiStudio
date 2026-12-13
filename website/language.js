// LANGUAGES and TEXT are generated from the local catalogs at build time.
const locale = (() => {
  'use strict';
  const codes = LANGUAGES.map(([code]) => code);
  const storageKey = 'mahi.language';
  const picker = document.querySelector('.language');
  const button = picker.querySelector('#language');
  const list = picker.querySelector('#language-list');
  const options = [...list.querySelectorAll('button')];
  let preference = '';
  let current;
  let browser;
  let column;
  function detect() {
    for (const tag of [...(navigator.languages || []), navigator.language]) {
      const base = String(tag).toLowerCase().split(/[-_]/)[0];
      const code = codes.find(code => code.split('-')[0] === (base === 'in' ? 'id' : base));
      if (code) return code;
    }
    return 'en';
  }
  function stored() {
    try {
      const value = localStorage.getItem(storageKey);
      return codes.includes(value) ? value : '';
    } catch { return ''; }
  }
  const t = key => TEXT[key][column];
  const name = code => LANGUAGES[codes.indexOf(code)][1];
  function apply(value) {
    preference = value;
    browser = detect();
    current = preference || browser;
    column = codes.indexOf(current);
    document.documentElement.lang = current;
    document.querySelectorAll('[data-t]').forEach(el => { el.textContent = t(el.dataset.t); });
    for (const attr of ['aria-label','alt','placeholder','title']) {
      document.querySelectorAll('[data-t-'+attr+']').forEach(el => {
        el.setAttribute(attr,t(el.getAttribute('data-t-'+attr)));
      });
    }
    button.querySelector('span').textContent = current.slice(0,2).toUpperCase();
    button.title = t('Bahasa')+' · '+name(current);
    button.setAttribute('aria-label',button.title);
    list.setAttribute('aria-label',t('Bahasa'));
    options[0].textContent = t('auto')+' · '+name(browser);
    for (const option of options) option.setAttribute('aria-pressed',String(option.dataset.lang === preference));
    document.dispatchEvent(new Event('mahilocale'));
  }
  function toggle(open,focus=false) {
    list.hidden = !open;
    button.setAttribute('aria-expanded', String(open));
    if (open) {
      const selected = list.querySelector('[aria-pressed=true]');
      selected.focus({preventScroll:true});
      list.scrollTop = selected.offsetTop - (list.clientHeight - selected.offsetHeight)/2;
    } else if (focus) button.focus({preventScroll:true});
  }
  button.onclick = () => toggle(list.hidden);
  for (const option of options) {
    option.onclick = () => {
      const code = option.dataset.lang;
      if (code && !codes.includes(code)) return;
      try {
        if (code) localStorage.setItem(storageKey,code);
        else localStorage.removeItem(storageKey);
      } catch { /* Keep the manual selection for this page. */ }
      toggle(false,true);
      apply(code);
    };
  }
  picker.addEventListener('keydown', e => {
    if (e.key === 'Escape' && !list.hidden) {
      e.preventDefault();
      toggle(false,true);
    } else if (['ArrowDown','ArrowUp','Home','End'].includes(e.key)) {
      e.preventDefault();
      if (list.hidden) return toggle(true);
      const next = options.indexOf(document.activeElement) + (e.key === 'ArrowUp' ? -1 : 1);
      options[e.key === 'Home' ? 0 : e.key === 'End' ? options.length-1 : (next+options.length)%options.length].focus();
    }
  });
  for (const event of ['pointerdown','focusin']) {
    document.addEventListener(event,e=>{if (!picker.contains(e.target) && !list.hidden) toggle(false);});
  }
  window.addEventListener('languagechange',()=>apply(preference));
  window.addEventListener('storage',e=>{ if (!e.key || e.key === storageKey) apply(stored()); });
  apply(stored());
  picker.hidden = false;
  return { t };
})();
