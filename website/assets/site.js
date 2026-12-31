// Everything here improves a page that already works without it.

const root = document.documentElement;
const base = root.dataset.root;
const $ = (selector, within = document) => within.querySelector(selector);
const $$ = (selector, within = document) => [...within.querySelectorAll(selector)];
const make = (tag, props = {}, ...children) => {
  const node = Object.assign(document.createElement(tag), props);
  node.append(...children);
  return node;
};

// ---- Theme

const system = matchMedia('(prefers-color-scheme: dark)');
const theme = () => root.dataset.theme ?? (system.matches ? 'dark' : 'light');
const themeButton = $('#theme');
const nameTheme = () => {
  themeButton.setAttribute('aria-label', `Switch to the ${theme() === 'dark' ? 'light' : 'dark'} theme`);
};
themeButton.addEventListener('click', () => {
  const next = theme() === 'dark' ? 'light' : 'dark';
  root.dataset.theme = next;
  try {
    // The theme of the system is not stored: going back to it follows the system again.
    if (next === (system.matches ? 'dark' : 'light')) {
      delete root.dataset.theme;
      localStorage.removeItem('concord-theme');
    } else {
      localStorage.setItem('concord-theme', next);
    }
  } catch {
    // The choice then lasts for this page.
  }
  nameTheme();
});
system.addEventListener('change', nameTheme);
nameTheme();

// ---- Code blocks

const status = $('#status');
async function copy(text, button) {
  const label = button.textContent;
  try {
    await navigator.clipboard.writeText(text);
    button.textContent = 'Copied';
    status.textContent = 'Copied to the clipboard';
  } catch {
    button.textContent = 'Press Ctrl+C';
    const selection = getSelection();
    selection.selectAllChildren($('code', button.closest('[data-copy]')));
  }
  button.disabled = true;
  setTimeout(() => {
    button.textContent = label;
    button.disabled = false;
    status.textContent = '';
  }, 1400);
}

for (const block of $$('[data-copy]')) {
  const code = $('code', block);
  const tools = make('div', { className: 'tools' });
  const hidden = $$('.x', code);
  if (hidden.length > 0) {
    const toggle = make('button', { type: 'button', textContent: 'Show all lines' });
    toggle.setAttribute('aria-pressed', 'false');
    toggle.title = 'Show the imports and the setup that make this example compile';
    toggle.addEventListener('click', () => {
      const all = block.classList.toggle('all');
      toggle.setAttribute('aria-pressed', String(all));
      toggle.textContent = all ? 'Show less' : 'Show all lines';
    });
    tools.append(toggle);
  }
  const button = make('button', { type: 'button', textContent: 'Copy' });
  button.addEventListener('click', () => {
    const lines = $$('.l', code).filter((line) => block.classList.contains('all') || !line.classList.contains('x'));
    copy((lines.length > 0 ? lines.map((line) => line.textContent).join('') : code.textContent).trimEnd(), button);
  });
  tools.append(button);
  block.append(tools);
}

// ---- Menu

const menu = $('#menu');
const menuButton = $('#menu-button');
const wide = matchMedia('(min-width: 60rem)');
const setMenu = (open) => {
  root.classList.toggle('menu-open', open);
  menuButton.setAttribute('aria-expanded', String(open));
  if (open) ($('[aria-current]', menu) ?? $('a', menu))?.focus({ preventScroll: true });
};
menuButton.addEventListener('click', () => setMenu(!root.classList.contains('menu-open')));
$('#shade').addEventListener('click', () => setMenu(false));
wide.addEventListener('change', () => setMenu(false));
addEventListener('keydown', (event) => {
  if (event.key === 'Escape' && root.classList.contains('menu-open')) {
    setMenu(false);
    menuButton.focus();
  }
});
addEventListener('pagehide', () => {
  try {
    sessionStorage.setItem('concord-menu', String(menu.scrollTop));
  } catch {
    // The menu then starts at the current page.
  }
});

// ---- The section in view

const links = new Map($$('.toc a').map((link) => [decodeURIComponent(link.hash.slice(1)), link]));
const targets = [...links.keys()].map((id) => document.getElementById(id)).filter(Boolean);
if (targets.length > 0) {
  let current;
  let queued = false;
  const mark = () => {
    queued = false;
    const line = 120;
    const bottom = innerHeight + scrollY >= document.body.scrollHeight - 4;
    const seen = targets.filter((target) => target.getBoundingClientRect().top <= line);
    const target = bottom ? targets.at(-1) : seen.at(-1);
    if (target === current) return;
    links.get(current?.id)?.removeAttribute('aria-current');
    current = target;
    const link = links.get(current?.id);
    link?.setAttribute('aria-current', 'location');
    const toc = $('.toc');
    if (link && toc.scrollHeight > toc.clientHeight) {
      toc.scrollTop = link.offsetTop - toc.clientHeight / 2;
    }
  };
  addEventListener('scroll', () => {
    if (!queued) requestAnimationFrame(mark);
    queued = true;
  }, { passive: true });
  mark();
}

// ---- Search

const dialog = $('#search');
const input = $('#search-input');
const results = $('#search-results');
const note = $('#search-note');
let index;
let selected = 0;

const load = () => (index ??= fetch(`${base}search.json`)
  .then((response) => {
    if (!response.ok) throw new Error(`status ${response.status}`);
    return response.json();
  })
  .then((entries) => entries.map((entry) => ({
    ...entry,
    inTitle: (entry.h || entry.p).toLowerCase(),
    inText: entry.x.toLowerCase(),
    inPage: entry.p.toLowerCase(),
  })))
  .catch((error) => {
    index = undefined;
    throw error;
  }));

function score(entry, terms, whole) {
  let total = 0;
  for (const term of terms) {
    const title = entry.inTitle.indexOf(term);
    if (title >= 0) {
      const starts = title === 0 || /[^\p{L}\p{N}]/u.test(entry.inTitle[title - 1]);
      total += starts ? 60 : 25;
    } else if (entry.inPage.includes(term)) {
      total += 12;
    } else {
      const times = entry.inText.split(term).length - 1;
      if (times === 0) return 0;
      total += 4 + 3 * Math.min(times, 5) + (entry.inText.indexOf(term) < 200 ? 3 : 0);
    }
  }
  if (entry.inTitle === whole) total += 100;
  else if (entry.inTitle.startsWith(whole)) total += 40;
  if (terms.length > 1 && entry.inText.includes(whole)) total += 20;
  if (!entry.h && terms.some((term) => entry.inTitle.includes(term))) total += 15; // a page before its sections
  if (entry.u.startsWith('changelog')) total /= 2; // how it works before when it changed
  return total - entry.inTitle.length / 50;
}

const mark = (text, terms) => {
  const pattern = new RegExp(`(${terms.map((t) => t.replace(/[.*+?^${}()|[\]\\]/g, '\\$&')).join('|')})`, 'gi');
  return text.split(pattern).map((part, i) => (i % 2 ? make('mark', { textContent: part }) : part));
};

function excerpt(entry, terms) {
  const at = Math.max(0, ...terms.map((term) => entry.inText.indexOf(term)));
  const start = at < 60 ? 0 : entry.x.indexOf(' ', at - 50) + 1;
  const end = entry.x.length - start <= 170 ? entry.x.length : entry.x.lastIndexOf(' ', start + 170);
  return `${start > 0 ? '… ' : ''}${entry.x.slice(start, end)}${end < entry.x.length ? ' …' : ''}`;
}

function select(at) {
  const all = $$('[role=option]', results);
  if (all.length === 0) return input.removeAttribute('aria-activedescendant');
  selected = (at + all.length) % all.length;
  all.forEach((option, i) => option.setAttribute('aria-selected', String(i === selected)));
  all[selected].scrollIntoView({ block: 'nearest' });
  input.setAttribute('aria-activedescendant', all[selected].id);
}

async function search() {
  const whole = input.value.trim().toLowerCase();
  const terms = whole.split(/\s+/).filter(Boolean);
  let entries;
  try {
    entries = await load();
  } catch {
    note.textContent = 'The search index did not load. Check your connection and type again.';
    return;
  }
  if (whole !== input.value.trim().toLowerCase()) return; // a later key was pressed meanwhile
  const found = terms.length === 0
    ? entries.filter((entry) => !entry.h)
    : entries
      .map((entry) => ({ entry, rank: score(entry, terms, whole) }))
      .filter(({ rank }) => rank > 0)
      .sort((a, b) => b.rank - a.rank)
      .slice(0, 24)
      .map(({ entry }) => entry);
  results.replaceChildren(...found.map((entry, i) => {
    const link = make('a', { href: base + entry.u, id: `result-${i}`, tabIndex: -1 });
    link.setAttribute('role', 'option');
    link.append(make('span', { className: 'where' }, entry.h ? entry.p : entry.g));
    link.append(make('span', { className: 'what' }, ...(terms.length ? mark(entry.h || entry.p, terms) : [entry.h || entry.p])));
    if (terms.length > 0 && entry.x) link.append(make('span', { className: 'text' }, ...mark(excerpt(entry, terms), terms)));
    link.addEventListener('pointermove', () => i !== selected && select(i));
    link.addEventListener('click', () => dialog.close());
    return link;
  }));
  note.textContent = found.length === 0
    ? `Nothing matches “${input.value.trim()}”. Try the name of a method or a statement, such as with_retry or status.`
    : '';
  results.scrollTop = 0;
  select(0);
}

const openSearch = () => {
  if (dialog.open) return;
  setMenu(false);
  dialog.showModal();
  input.select();
  search();
};
for (const button of $$('[data-search]')) {
  button.addEventListener('click', openSearch);
  button.addEventListener('pointerenter', () => load().catch(() => {}), { once: true });
}
input.addEventListener('input', search);
input.addEventListener('keydown', (event) => {
  if (event.key === 'ArrowDown') select(selected + 1);
  else if (event.key === 'ArrowUp') select(selected - 1);
  else if (event.key === 'Enter') $('[aria-selected=true]', results)?.click();
  else if (event.key === 'Escape') dialog.close(); // a search field would only empty itself
  else return;
  event.preventDefault();
});
dialog.addEventListener('click', (event) => event.target === dialog && dialog.close());
$('#search-close').addEventListener('click', () => dialog.close());
addEventListener('keydown', (event) => {
  const typing = /^(input|textarea|select)$/i.test(event.target.tagName) || event.target.isContentEditable;
  const chord = (event.metaKey || event.ctrlKey) && !event.shiftKey && !event.altKey && event.key.toLowerCase() === 'k';
  const slash = event.key === '/' && !typing && !event.metaKey && !event.ctrlKey && !event.altKey;
  if (!chord && !slash) return;
  event.preventDefault();
  openSearch();
});
if (!/mac|iphone|ipad/i.test(navigator.platform)) {
  for (const key of $$('.chord')) key.textContent = 'Ctrl K';
}
