// The frame of every page.

import { escape } from './html.mjs';
import { BASE, DOCS_RS, ORIGIN, REPOSITORY, TAGLINE, TITLE, groups } from '../site.mjs';

const ICONS = {
  menu: '<path d="M3 6h18M3 12h18M3 18h18"/>',
  search: '<circle cx="11" cy="11" r="7"/><path d="m20 20-4-4"/>',
  close: '<path d="m6 6 12 12M18 6 6 18"/>',
  sun: '<circle cx="12" cy="12" r="4"/><path d="M12 2v2M12 20v2M4.9 4.9l1.4 1.4M17.7 17.7l1.4 1.4M2 12h2M20 12h2M4.9 19.1l1.4-1.4M17.7 6.3l1.4-1.4"/>',
  moon: '<path d="M20 14.5A8.5 8.5 0 0 1 9.5 4a8.5 8.5 0 1 0 10.5 10.5Z"/>',
};
const icon = (name) =>
  `<svg class="icon icon-${name}" viewBox="0 0 24 24" width="20" height="20" fill="none" stroke="currentColor" stroke-width="1.75" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true">${ICONS[name]}</svg>`;

/** The mark: a root and two branches. */
export const MARK =
  '<svg class="mark" viewBox="0 0 24 24" width="24" height="24" fill="none" stroke="currentColor" stroke-width="2.25" aria-hidden="true"><path d="M6 7v8a4 4 0 0 0 4 4h5M6 9a3 3 0 0 0 3 3h6"/><g fill="currentColor" stroke="none"><circle cx="6" cy="5" r="3"/><circle cx="18" cy="12" r="3"/><circle cx="18" cy="19" r="3"/></g></svg>';

function menu(root, current) {
  const link = (path, label) =>
    `<li><a href="${root}${path}"${path === current ? ' aria-current="page"' : ''}>${escape(label)}</a></li>`;
  return groups
    .map(({ title, pages }) => `<h2>${title}</h2>\n<ul>\n${pages.map((page) => link(page.path, page.menu)).join('\n')}\n</ul>`)
    .join('\n');
}

/** The headings of the page, and one level below them. */
export function contents(sections) {
  const shown = sections.filter((section) => section.id && section.level <= 4 && section.kind !== 'term');
  if (shown.length < 2) return '';
  return `<ul>${shown
    .map(({ id, title, level, kind }) => {
      const label = kind === 'statement' ? `<code>${escape(title)}</code>` : escape(title);
      return `<li${level > 2 ? ' class="sub"' : ''}><a href="#${id}">${label}</a></li>`;
    })
    .join('')}</ul>`;
}

export function layout(page, { assets, version }) {
  const { path, title, description, html, sections = [], previous, next, edit, kind = 'doc' } = page;
  // `404.html` is shown at any address, so it cannot use relative links.
  const root = path === '404.html' ? BASE : '../'.repeat(path.split('/').length - 1) || './';
  const url = `${ORIGIN}${BASE}${path === 'index.html' ? '' : path}`;
  const full = path === 'index.html' ? `${TITLE}: typed HTTP API clients in Rust` : `${title} · ${TITLE}`;
  const toc = kind === 'doc' ? contents(sections) : '';
  const top = (href, label, on) => `<a href="${root}${href}"${on ? ' class="on"' : ''}>${label}</a>`;

  const main =
    kind === 'doc'
      ? `<main id="main" class="doc">
<article>
<p class="group">${escape(page.group ?? TITLE)}</p>
<h1>${escape(title)}</h1>
${toc ? `<details class="toc-inline"><summary>On this page</summary>${toc}</details>` : ''}
${html}
</article>
<footer class="after">
${edit ? `<p class="edit"><a href="${REPOSITORY}/blob/main/${edit}">Source of this page</a></p>` : ''}
${
  previous || next
    ? `<nav class="steps" aria-label="Previous and next page">
${previous ? `<a rel="prev" href="${root}${previous.path}"><span>Previous</span>${escape(previous.title)}</a>` : '<span></span>'}
${next ? `<a rel="next" href="${root}${next.path}"><span>Next</span>${escape(next.title)}</a>` : ''}
</nav>`
    : ''
}
</footer>
</main>
${toc ? `<nav class="toc" aria-label="On this page"><h2>On this page</h2>${toc}</nav>` : ''}`
      : html;

  return `<!doctype html>
<html lang="en" data-root="${root}">
<head>
<meta charset="utf-8">
<meta name="viewport" content="width=device-width, initial-scale=1">
<title>${escape(full)}</title>
<meta name="description" content="${escape(description)}">
${
  path === '404.html'
    ? '<meta name="robots" content="noindex">'
    : `<link rel="canonical" href="${url}">
<meta property="og:type" content="website">
<meta property="og:site_name" content="${TITLE}">
<meta property="og:title" content="${escape(full)}">
<meta property="og:description" content="${escape(description)}">
<meta property="og:url" content="${url}">
<meta property="og:image" content="${ORIGIN}${BASE}assets/og.png">
<meta property="og:image:width" content="1200">
<meta property="og:image:height" content="630">
<meta property="og:image:alt" content="${escape(`${TITLE}. ${TAGLINE}`)}">
<meta name="twitter:card" content="summary_large_image">`
}
<meta name="color-scheme" content="light dark">
<link rel="icon" href="${root}assets/favicon.svg" type="image/svg+xml">
<link rel="preload" href="${root}assets/fonts/instrument-sans-latin-wght-normal.woff2" as="font" type="font/woff2" crossorigin>
<link rel="stylesheet" href="${root}assets/${assets['style.css']}">
<script src="${root}assets/${assets['theme.js']}"></script>
<script type="module" src="${root}assets/${assets['site.js']}"></script>
</head>
<body class="${kind}">
<a class="skip" href="#main">Skip to the content</a>
<header class="top">
<button id="menu-button" type="button" aria-label="Menu" aria-controls="menu" aria-expanded="false">${icon('menu')}</button>
<a class="brand" href="${root}index.html">${MARK}<span>${TITLE}</span></a>
<a class="version" href="${root}changelog.html" title="Changelog">v${version}</a>
<nav class="sections" aria-label="Sections">
${top('guide/index.html', 'Guide', path.startsWith('guide/') && path !== 'guide/recipes.html')}
${top('guide/recipes.html', 'Recipes', path === 'guide/recipes.html')}
${top('reference.html', 'Reference', path === 'reference.html')}
${top('examples.html', 'Examples', path === 'examples.html')}
</nav>
<button class="search-button" type="button" data-search aria-label="Search">${icon('search')}<span>Search</span><kbd class="chord">⌘K</kbd></button>
<a class="out" href="${DOCS_RS}">docs.rs</a>
<a class="out" href="${REPOSITORY}">GitHub</a>
<button id="theme" type="button" aria-label="Switch theme">${icon('sun')}${icon('moon')}</button>
</header>
<div class="frame">
<nav id="menu" class="menu" aria-label="Documentation">
${menu(root, path)}
<p class="menu-out"><a href="${DOCS_RS}">docs.rs</a> <a href="${REPOSITORY}">GitHub</a></p>
</nav>
<script>(()=>{const m=document.getElementById('menu'),a=m.querySelector('[aria-current]');try{m.scrollTop=+sessionStorage.getItem('concord-menu')||0}catch{}if(a){const t=a.offsetTop,h=m.clientHeight;if(t<m.scrollTop+8||t>m.scrollTop+h-48)m.scrollTop=t-h/2}})()</script>
<div id="shade"></div>
${main}
</div>
<footer class="bottom">
<p>MIT or Apache-2.0. The package on crates.io is <a href="https://crates.io/crates/concord-api"><code>concord-api</code></a>; the one named <code>concord</code> is an unrelated program.</p>
<p><a href="${root}changelog.html">Changelog</a> <a href="${REPOSITORY}/blob/main/CONTRIBUTING.md">Contributing</a> <a href="${REPOSITORY}/security/policy">Security</a></p>
</footer>
<dialog id="search" aria-label="Search the documentation">
<div class="field">${icon('search')}<input id="search-input" type="search" placeholder="Search the guide and the reference" aria-label="Search" role="combobox" aria-expanded="true" aria-controls="search-results" autocomplete="off" autocapitalize="off" spellcheck="false" enterkeyhint="go"><button id="search-close" type="button" aria-label="Close">${icon('close')}</button></div>
<div id="search-results" role="listbox" aria-label="Results"></div>
<p id="search-note" role="status"></p>
<p class="keys"><kbd>↑</kbd><kbd>↓</kbd> to move <kbd>↵</kbd> to open <kbd>esc</kbd> to close</p>
</dialog>
<p id="status" class="hush" role="status"></p>
</body>
</html>
`;
}
