#!/usr/bin/env node
// Builds the site into `website/dist`. It needs Node and nothing else: `node website/build.mjs`.
//
// The guide, the reference, the examples and the changelog are the files of the repository. Whatever
// they say that the site cannot render or link stops the build.

import { createHash } from 'node:crypto';
import { cpSync, mkdirSync, readFileSync, readdirSync, rmSync, writeFileSync } from 'node:fs';
import { basename, dirname, join } from 'node:path';
import { fileURLToPath } from 'node:url';

import { block } from './lib/code.mjs';
import { home } from './lib/home.mjs';
import { escape, slug } from './lib/html.mjs';
import { layout } from './lib/layout.mjs';
import { resolve } from './lib/links.mjs';
import { render } from './lib/markdown.mjs';
import { BASE, ORIGIN, REPOSITORY, TAGLINE, companions, groups, pages } from './site.mjs';

const here = dirname(fileURLToPath(import.meta.url));
const repository = dirname(here);
const dist = join(here, 'dist');
const read = (path) => readFileSync(join(repository, path), 'utf8');
const files = (path, extension) => readdirSync(join(repository, path)).filter((name) => name.endsWith(extension)).sort();
const fail = (message) => {
  throw new Error(message);
};

// ---- What the pages are made from

const manifest = read('Cargo.toml');
const version = /^\[workspace\.package\][\s\S]*?^version = "([^"]+)"/m.exec(manifest)?.[1] ?? fail('Cargo.toml has no version');

const listed = new Set(pages.map((page) => page.source));
for (const name of files('concord-api/src/guide', '.md')) {
  if (!listed.has(`concord-api/src/guide/${name}`)) fail(`website/site.mjs does not list the chapter ${name}`);
}

/** Renders Markdown for a page, whose links are relative to its own place. */
function markdown(source, path, options = {}) {
  const root = '../'.repeat(path.split('/').length - 1) || './';
  const link = (href) => {
    const target = resolve(href);
    return /^(https?:|#)/.test(target) ? target : root + target;
  };
  return render(source, { link, code: block, ...options });
}

const views = {
  /** The examples, in the order of their own README, which has to name each of them. */
  examples(path) {
    const readme = read('examples/README.md');
    const rows = [...readme.matchAll(/^\| \[`(\w+)`\]\((\w+\.rs)\) \| (.+) \|$/gm)];
    const sources = files('examples', '.rs');
    if (rows.map((row) => row[2]).sort().join() !== sources.join()) {
      fail(`the table of examples/README.md does not list exactly ${sources.join(', ')}`);
    }
    const parts = [
      'Complete programs, each short enough to read in one sitting.',
      '',
      `All but the first answer from a script or a function in place of the network, which is also how you would test a client of your own. Run them from a clone of [the repository](${REPOSITORY}).`,
      '',
    ];
    const programs = rows.map(([, name, file, shows]) => {
      const chapter = pages.find((page) => page.module === companions[name]) ?? fail(`no chapter goes with the example ${name}`);
      parts.push(
        `# ${name}`,
        '',
        shows,
        '',
        '```sh',
        `cargo run -p examples --example ${name}`,
        '```',
        '',
        `[Source on GitHub](${REPOSITORY}/blob/main/examples/${file}) · Read with [${chapter.title}](crate::guide::${chapter.module})`,
        '',
      );
      return [name, file];
    });
    const apis = files('tests/apis/src', '.rs').flatMap((file) => {
      const about = /^\/\/! ([\s\S]*?)(?=\n\/\/!\n|\n(?!\/\/!))/.exec(read(`tests/apis/src/${file}`))?.[1];
      return about && file !== 'lib.rs' ? [[file, about.replace(/\n\/\/! ?/g, ' ')]] : [];
    });
    parts.push(
      '# Larger descriptions',
      '',
      'The tests of Concord compile parts of real APIs. They show how a description holds up when the API is large or unusual.',
      '',
      ...apis.map(([file, about]) => `- [\`${basename(file, '.rs')}\`](${REPOSITORY}/blob/main/tests/apis/src/${file}): ${about}`),
    );
    const page = markdown(parts.join('\n'), path);
    for (const [name, file] of programs) {
      const source = block(read(`examples/${file}`).trimEnd(), 'rust');
      const details = `<details class="source"><summary>Read <code>${file}</code> here</summary>${source}</details>`;
      const marker = `${REPOSITORY}/blob/main/examples/${file}`;
      const end = page.html.indexOf('</p>', page.html.indexOf(marker)) + 4;
      page.html = `${page.html.slice(0, end)}\n${details}${page.html.slice(end)}`;
      if (!page.sections.some((section) => section.id === slug(name))) fail(`the example ${name} has no section`);
    }
    return page;
  },

  /** The table of the crate's front page, checked against its manifest. */
  features(path) {
    const docs = read('concord-api/src/lib.rs')
      .split('\n')
      .filter((line) => line.startsWith('//!'))
      .map((line) => line.replace(/^\/\/! ?/, ''))
      .join('\n');
    const text = /^# Feature flags\n([\s\S]*)$/m.exec(docs)?.[1] ?? fail('concord-api/src/lib.rs has no "Feature flags"');

    const table = [...text.matchAll(/^\| (`[^|]+`) \| (yes)?/gm)].flatMap(([, names, on]) =>
      [...names.matchAll(/`([\w-]+)`/g)].map((match) => `${match[1]}${on ? ' (default)' : ''}`),
    );
    const section = /^\[features\]\n([\s\S]*?)(?=^\[)/m.exec(read('concord-api/Cargo.toml'))[1];
    const defaults = /^default = \[(.*)\]$/m.exec(section)[1].match(/[\w-]+/g);
    const declared = [...section.matchAll(/^([\w-]+) = /gm)]
      .map((match) => match[1])
      .filter((name) => name !== 'default')
      .map((name) => `${name}${defaults.includes(name) ? ' (default)' : ''}`);
    if (table.sort().join() !== declared.sort().join()) {
      fail(`the feature table of concord-api/src/lib.rs lists ${table.join(', ')}, and its manifest ${declared.join(', ')}`);
    }

    // rustdoc resolves these from the root of the crate.
    const linked = text
      .replace(/\]\((?!https?:|crate|#)([\w:]+)\)/g, '](crate::$1)')
      .replace(/\[(`(\w+)`)\](?!\()/g, '[$1](crate::$2)');
    return markdown(`What each Cargo feature of \`concord-api\` adds.\n\n${linked}`, path);
  },
};

// ---- Pages

const built = pages.map((page) => {
  try {
    const parts = page.view
      ? views[page.view](page.path)
      : markdown(read(page.source).replace(/^# Changelog\n/, ''), page.path, { shift: page.source === 'CHANGELOG.md' ? 0 : 1, terms: page.terms });
    return { edit: page.source, ...page, ...parts, description: parts.lede };
  } catch (error) {
    throw new Error(`${page.source ?? page.path}: ${error.message}`, { cause: error });
  }
});
built.forEach((page, i) => {
  page.previous = built[i - 1];
  page.next = built[i + 1];
});

const chapters = groups
  .flatMap((group) => group.pages)
  .filter((page) => page.path.startsWith('guide/'))
  .map((page) => built.find((other) => other.path === page.path));
const index = {
  path: 'guide/index.html',
  title: 'User guide',
  group: 'Guide',
  description: 'From a first client to retries, tests and your own middleware, in reading order.',
  edit: 'concord-api/src/guide.rs',
  html: `<p>From a first client to retries, tests and your own middleware. Read the chapters in order, or start with <a href="calling.html">Calling a client</a> if somebody else described the API. Every example compiles, and those that send a request run against a function in place of the network.</p>
<ol class="chapters">
${chapters
  .map((page) => `<li><a href="${page.path.slice('guide/'.length)}"><strong>${escape(page.title)}</strong><span>${escape(page.description)}</span></a></li>`)
  .join('\n')}
</ol>
<p>The <a href="../glossary.html">glossary</a> defines the words that these chapters use, and the <a href="../reference.html">reference</a> has the exact rules of the language.</p>`,
  next: chapters[0],
};
const front = {
  path: 'index.html',
  title: 'Concord',
  kind: 'home',
  description: `${TAGLINE} Typed async clients, checked at compile time, with retries, pagination, renewed credentials and a test kit.`,
  html: home({ readme: read('README.md'), started: read('concord-api/src/guide/getting_started.md'), resolve }),
};
const missing = {
  path: '404.html',
  title: 'This page does not exist',
  description: 'The page was not found.',
  html: `<p>The address may be from another version of the documentation. Search for what you need with <kbd>/</kbd>, or start from one of these:</p>
<ul><li><a href="${BASE}guide/index.html">The user guide</a></li><li><a href="${BASE}reference.html">The <code>api!</code> language</a></li><li><a href="${BASE}examples.html">Examples</a></li></ul>`,
};

// ---- Output

rmSync(dist, { recursive: true, force: true });
mkdirSync(join(dist, 'guide'), { recursive: true });
cpSync(join(here, 'assets'), join(dist, 'assets'), { recursive: true });

const assets = Object.fromEntries(
  ['style.css', 'theme.js', 'site.js'].map((name) => {
    const hash = createHash('sha256').update(readFileSync(join(here, 'assets', name))).digest('hex').slice(0, 10);
    return [name, `${name}?v=${hash}`];
  }),
);
for (const page of [front, index, ...built, missing]) {
  writeFileSync(join(dist, page.path), layout(page, { assets, version }));
}

const entries = [index, ...built].flatMap((page) =>
  (page.sections ?? [{ id: '', title: '', text: page.description }]).map(({ id, title, text }) => ({
    u: id ? `${page.path}#${id}` : page.path,
    g: page.group,
    p: page.title,
    h: title,
    x: text,
  })),
);
writeFileSync(join(dist, 'search.json'), JSON.stringify(entries));

const addresses = [front, index, ...built].map((page) => `${ORIGIN}${BASE}${page.path === 'index.html' ? '' : page.path}`);
writeFileSync(
  join(dist, 'sitemap.xml'),
  `<?xml version="1.0" encoding="UTF-8"?>\n<urlset xmlns="http://www.sitemaps.org/schemas/sitemap/0.9">\n${addresses
    .map((address) => `  <url><loc>${address}</loc></url>`)
    .join('\n')}\n</urlset>\n`,
);
writeFileSync(join(dist, 'robots.txt'), `User-agent: *\nAllow: /\n\nSitemap: ${ORIGIN}${BASE}sitemap.xml\n`);
// GitHub Pages then serves the files as they are.
writeFileSync(join(dist, '.nojekyll'), '');

console.log(`website/dist: ${addresses.length + 1} pages, ${entries.length} search entries, Concord ${version}`);
