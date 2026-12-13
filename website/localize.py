"""Expand translated HTML and create local JS dictionaries, including the icon gallery."""
import json
import re
import sys
from html import escape, unescape
from pathlib import Path

here = Path(__file__).resolve().parent
desktop = here.parent / 'crates/mahistudio-desktop'
site = Path(sys.argv[1])
languages = re.findall(r'\("([^"]+)", "([^"]+)"\)', (desktop/'src/i18n.rs').read_text().split('const DATA:')[0])
codes = [code for code, _ in languages]
if codes != (here/'locales/web.txt').read_text().splitlines()[0].split('|')[1:]:
    raise ValueError("Web and desktop language order must match")

desktop_rows = {}
for line in (desktop/'locales/ui.txt').read_text().splitlines():
    row = line.split('|')
    if len(row) == len(codes):
        desktop_rows[row[0]] = row


def catalog(filename):
    rows = {}
    for line in (here/'locales'/filename).read_text().splitlines():
        if not line or line.startswith('#'):
            continue
        key, *values = line.split('|')
        if key in rows or key in desktop_rows or not key.isascii() or not key.isalnum():
            raise ValueError(f"Invalid or duplicate translation key {key}")
        if len(values) != len(codes) or not all(v.strip() for v in values):
            raise ValueError(f"Incomplete translations for {key}")
        if any(v.count('{os}') != values[0].count('{os}') for v in values):
            raise ValueError(f"OS substitution mismatch for {key}")
        rows[key] = values
    return rows


web = catalog('web.txt')
icons = catalog('icons.txt')
if web.keys() & icons.keys():
    raise ValueError("Repeated locale key")
words = desktop_rows | web | icons
policy = ("default-src 'none'; script-src 'self'; style-src 'self'; img-src 'self'; "
          "connect-src 'self'; object-src 'none'; base-uri 'none'; form-action 'none'")
(site/'_headers').write_text(f"""/*
  Content-Security-Policy: {policy}; frame-ancestors 'none'
  X-Content-Type-Options: nosniff
  Referrer-Policy: no-referrer
  X-Frame-Options: DENY
  Permissions-Policy: camera=(), microphone=(), geolocation=()
""")

def compile_page(folder, source, gallery=False):
    prefix = '../../' if gallery else ''
    icon = '' if gallery else 'art/icons/'
    head = f'''<meta http-equiv="Content-Security-Policy" content="{policy}">
<meta name="referrer" content="no-referrer">
<link rel="stylesheet" href="{prefix}language.css">
<script src="locale.js?v=stats1" defer></script>'''
    options = ''.join(f'<button data-lang="{escape(code)}" lang="{escape(code)}">{escape(name)}</button>'
                      for code, name in languages)
    picker = f'''<div class="language" hidden>
      <button id="language" aria-controls="language-list" aria-expanded="false" aria-label="Bahasa">
        <img src="{icon}studio/language.svg" alt=""><span>ID</span>
      </button>
      <div id="language-list" role="group" hidden><button data-lang=""></button>{options}</div>
    </div>'''
    keys = {'auto', 'Bahasa', 'icons'} if gallery else set(web) | {'Bahasa', 'Salin'}
    def replace(match):
        attr, attr_key, text_key = match.groups()
        key = attr_key or text_key
        keys.add(key)
        value = escape(words[key][0])
        if attr:
            return f'data-t-{attr}="{escape(key)}" {attr}="{value}"'
        return f'<span data-t="{escape(key)}">{value}</span>'
    source = source.replace('<!-- locale-head -->', head).replace('<!-- language-picker -->',picker)
    source = re.sub(r'(aria-label|alt|title|placeholder)="\{\{([^{}]+)\}\}"|\{\{([^{}]+)\}\}',replace,source)
    if re.search(r'<[^<>]*="[^"]*<span data-t=', source):
        raise ValueError("Translation markers in attributes require a supported attribute name")
    if '{{' in source or re.search(r'@[A-Z]+@',source):
        raise ValueError("Unresolved template marker")
    (folder/'index.html').write_text(source)
    data = {key: words[key] for key in sorted(keys)}
    prelude = 'const LANGUAGES = '+json.dumps(languages,ensure_ascii=False)+';\n'
    prelude += 'const TEXT = '+json.dumps(data,ensure_ascii=False,separators=(',',':'))+';\n'
    (folder/'locale.js').write_text(prelude+(here/'language.js').read_text())


compile_page(site, (site/'index.html').read_text())
# Keep the independent desktop gallery intact. Serve external CSS and JS on the website.
folder = site/'art/icons'
source = (folder/'index.html').read_text()
style = re.search(r'<style>(.*?)</style>',source,re.S)
script = re.search(r'<script>(.*?)</script>',source,re.S)
(folder/'gallery.css').write_text(style[1]+"""
header{position:relative}
header .language{position:static}
section a{overflow-wrap:anywhere;text-align:center}
#language-list{right:0;top:100%;max-height:58dvh}
@media(max-width:800px){header input{order:3}header>div:first-child{flex:1}}
""")
(folder/'gallery.js').write_text(script[1]+"""
function updateIcons(){
    document.title = 'MahiStudio · '+locale.t('icons');
    document.querySelector('input').dispatchEvent(new Event('input'));
}
document.addEventListener('mahilocale',updateIcons);
updateIcons();
""")
source = source.replace(style[0], '<!-- locale-head -->\n<link rel="stylesheet" href="gallery.css">')
source = source.replace(script[0], '<script defer src="gallery.js"></script>')
source = source.replace('</header>','<!-- language-picker --></header>')
source = source.replace('Pilih ikon untuk menyimpan berkas vektornya.','{{galleryHelp}}')
source = source.replace('Cari ikon atau fungsi…','{{findIcon}}').replace('Cari ikon','{{findIcon}}')
source = source.replace('Tidak ada ikon yang cocok.', '{{Tidak ada hasil}}')
source = source.replace('>Cara kerja<','>{{flow}}<').replace('>Ruang kerja<','>{{space}}<').replace('>Kontrol<','>{{controls}}<')
for key in ['Skill','Model']:
    source = source.replace('>'+key+'<','>{{'+key+'}}<')
lookup = {row[0]:key for key,row in words.items()}
lookup.update({'Peninjau':'reviewers','Palet':'palette','Chat':'chat'})
def icon_label(m):
    text = unescape(m[1])
    if text.startswith('{{') or text in {'Auto','Turbo','Rust','API','MCP','Markdown','MahiRouter','War Room'}:
        return m[0]
    return 'alt="">{{'+lookup[text]+'}}</a>'
source = re.sub(r'alt="">([^<]+)</a>',icon_label,source)
compile_page(folder,source,True)
