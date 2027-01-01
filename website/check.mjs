#!/usr/bin/env node
// Checks `website/dist` after a build: every link and anchor, the files that a page needs, the
// identifiers, the metadata and the search index. Nothing is requested from the network.
//
//   node website/check.mjs
//   node website/check.mjs --rustdoc target/doc   # the links to docs.rs too, against a local build

import { existsSync, readFileSync, readdirSync, statSync } from 'node:fs';
import { dirname, join, posix, relative, sep } from 'node:path';
import { fileURLToPath } from 'node:url';

import { plain } from './lib/html.mjs';
import { BASE, DOCS_RS, ORIGIN, REPOSITORY } from './site.mjs';

const here = dirname(fileURLToPath(import.meta.url));
const dist = join(here, 'dist');
const repository = dirname(here);
const flag = process.argv.indexOf('--rustdoc');
const rustdoc = flag > 0 ? process.argv[flag + 1] : undefined;

if (!existsSync(dist)) {
  console.error('website/dist does not exist. Run `node website/build.mjs` first.');
  process.exit(1);
}

const problems = [];
const files = readdirSync(dist, { recursive: true })
  .filter((name) => statSync(join(dist, name)).isFile())
  .map((name) => name.split(sep).join('/'));
const all = new Set(files);
const decode = (text) => text.replace(/&quot;/g, '"').replace(/&lt;/g, '<').replace(/&gt;/g, '>').replace(/&amp;/g, '&');

const pages = new Map(
  files.filter((name) => name.endsWith('.html')).map((name) => {
    const html = readFileSync(join(dist, name), 'utf8');
    return [name, { html, ids: [...html.matchAll(/\sid="([^"]*)"/g)].map((match) => decode(match[1])) }];
  }),
);
const idsOf = (html) => new Set([...html.matchAll(/\sid=(?:"([^"]*)"|'([^']*)'|([^\s>]+))/g)].map((m) => decode(m[1] ?? m[2] ?? m[3])));
const generated = new Map();
let count = 0;

function checkLocal(from, href) {
  const [path, fragment] = href.split('#');
  const absolute = path.startsWith(BASE) ? path.slice(BASE.length) : posix.normalize(posix.join(posix.dirname(from), path));
  let target = path === '' ? from : absolute.split('?')[0];
  if (target === '.' || target === '' || target.endsWith('/')) target = posix.join(target, 'index.html');
  if (path.startsWith('/') && !path.startsWith(BASE)) return `${href} leaves the site`;
  if (!all.has(target)) return `${href} has no file ${target}`;
  if (fragment && !pages.get(target)?.ids.includes(decodeURIComponent(fragment))) return `${href} has no anchor in ${target}`;
  return undefined;
}

function checkRustdoc(href) {
  if (!rustdoc) return undefined;
  const [path, fragment] = href.slice(DOCS_RS.length).split('#');
  const file = join(rustdoc, 'concord_api', path === '' || path.endsWith('/') ? `${path}index.html` : path);
  if (!existsSync(file)) return `${href} has no page in ${relative('.', rustdoc)}`;
  if (!generated.has(file)) generated.set(file, idsOf(readFileSync(file, 'utf8')));
  return fragment && !generated.get(file).has(fragment) ? `${href} has no such item in rustdoc` : undefined;
}

function checkLink(from, href) {
  count += 1;
  if (href.startsWith(ORIGIN + BASE)) return checkLocal(from, href.slice(ORIGIN.length));
  if (href.startsWith(DOCS_RS)) return checkRustdoc(href);
  const file = new RegExp(`^${REPOSITORY}/(?:blob|tree)/main/([^#]*)`).exec(href)?.[1];
  if (file) return existsSync(join(repository, file)) ? undefined : `${href} is not in the repository`;
  if (href.startsWith('https://')) return undefined;
  if (/^[a-z]+:/.test(href)) return `${href} is not https`;
  return checkLocal(from, href);
}

for (const [name, { html, ids }] of pages) {
  const report = (problem) => problem && problems.push(`${name}: ${problem}`);

  for (const match of html.matchAll(/\s(?:href|src)="([^"]*)"/g)) report(checkLink(name, decode(match[1])));
  for (const match of html.matchAll(/<meta property="og:(?:url|image)" content="([^"]*)"/g)) report(checkLink(name, match[1]));

  const seen = new Set();
  for (const id of ids) {
    if (seen.has(id)) report(`the id ${id} is used twice`);
    seen.add(id);
  }
  if ((html.match(/<h1[\s>]/g) ?? []).length !== 1) report('it has not exactly one h1');
  let level = 1;
  const main = html.slice(html.indexOf('<main'), html.indexOf('</main>'));
  for (const match of main.matchAll(/<h([1-6])/g)) {
    if (Number(match[1]) > level + 1) report(`an h${match[1]} follows an h${level}`);
    level = Number(match[1]);
  }
  const title = /<title>([^<]*)<\/title>/.exec(html)?.[1];
  const description = /<meta name="description" content="([^"]*)"/.exec(html)?.[1];
  if (!title) report('it has no title');
  if (!description || description.length < 15) report('it has no description');
  if (name !== '404.html' && !html.includes('<link rel="canonical"')) report('it has no canonical address');

  // What a renderer leaves behind when it did not understand its input.
  const prose = plain(html.slice(html.indexOf('<main'), html.indexOf('</main>')).replace(/<(pre|code)[\s\S]*?<\/\1>/g, ' '));
  const leftover = /\*\*|\]\(|crate::|undefined|\[object/.exec(prose);
  if (leftover) report(`its text contains "${prose.slice(Math.max(0, leftover.index - 30), leftover.index + 30)}"`);
}

for (const entry of JSON.parse(readFileSync(join(dist, 'search.json'), 'utf8'))) {
  const problem = checkLink('index.html', entry.u);
  if (problem) problems.push(`search.json: ${problem}`);
}
const listed = [...readFileSync(join(dist, 'sitemap.xml'), 'utf8').matchAll(/<loc>([^<]*)<\/loc>/g)].map((match) => match[1]);
for (const address of listed) {
  const problem = checkLink('index.html', address);
  if (problem) problems.push(`sitemap.xml: ${problem}`);
}
if (listed.length !== pages.size - 1) problems.push(`sitemap.xml lists ${listed.length} of ${pages.size - 1} pages`);
const styles = files.filter((name) => name.endsWith('.css'));
for (const name of styles) {
  for (const match of readFileSync(join(dist, name), 'utf8').matchAll(/url\("?([^")]+)"?\)/g)) {
    const problem = match[1].startsWith('data:') ? undefined : checkLocal(name, match[1]);
    if (problem) problems.push(`${name}: ${problem}`);
  }
}

for (const problem of problems) console.error(problem);
console.log(`${pages.size} pages, ${count} links${rustdoc ? ', docs.rs links compared with rustdoc' : ''}: ${problems.length} problems`);
process.exit(problems.length > 0 ? 1 : 0);
