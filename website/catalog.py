"""Generate the static directory at build time, without browser API calls."""
from html import escape
from pathlib import Path
import re
import sys
from urllib.parse import urlparse

root = Path(__file__).resolve().parent.parent
art = root / 'assets/icons/providers'
catalog = (root / 'docs/providers.md').read_text()
presets = re.findall(r'^\| ([^|]+) \| `([^ ]+)` \| (\d+) \|$', catalog, re.M)
logos = {file.stem.removesuffix('-color'): file for file in art.glob('*.svg')}
logos.update(openai=art/'codex.svg', anthropic=art/'claude.svg',
             mahirouter=art/'mahirouter.jpg', siliconflow=logos['siliconcloud'],
             tencent=logos['tencentcloud'])
aliases = {'anthropic': 'claude', 'openai': 'gpt chatgpt', 'gemini': 'google',
           'qwen': 'alibaba dashscope', 'xai': 'grok', 'zai': 'glm', 'kimi': 'moonshot',
           'inception': 'mercury', 'zhipu': 'glm', 'tencent': 'hunyuan', 'xiaomi': 'mimo'}
rust = (root / 'crates/mahistudio-desktop/src/settings/catalog.rs').read_text()
rust += (root / 'crates/mahistudio-adapters/src/conversation.rs').read_text()
if len(presets) != 60 or len(set(url for _, url, _ in presets)) != len(presets):
    raise ValueError('Check API preset list before publishing')
rows = []
for i, (name, url, count) in enumerate(presets):
    if f'"{url}"' not in rust or not url.startswith('https://') or not urlparse(url).hostname:
        raise ValueError(f'Unknown preset for {name}')
    slug = re.sub('[^a-z0-9]', '', name.lower().replace('&', 'and'))
    candidates = [key for key in logos if slug.startswith(key)]
    key = max(candidates, key=len)
    logo = logos[key]
    mono = ' class="mono-logo"' if logo.suffix == '.svg' and 'currentColor' in logo.read_text() and '-color' not in logo.stem else ''
    rows.append(f'<li data-tags="{aliases.get(key, "")}"><img{mono} loading="lazy" src="art/icons/providers/{logo.name}" width="25" height="25" alt="">'
                f'<div><strong>{escape(name)}</strong><code id="url-{i}">{escape(url)}</code></div>'
                f'<button data-copy="url-{i}" aria-label="Salin Base URL {escape(name)}">{{{{Salin}}}}</button></li>')
out = Path(sys.argv[1])
html = out.read_text()
if '<!-- preset-rows -->' not in html:
    raise ValueError('Missing preset list in page')
out.write_text(html.replace('<!-- preset-rows -->', '\n'.join(rows)))
