// The front page. Its code is the code of README.md, which the doc tests compile.

import { rust, output, shell } from './highlight.mjs';
import { escape } from './html.mjs';
import { spans } from './markdown.mjs';
import { DOCS_RS, TAGLINE } from '../site.mjs';

/** The part of the README under one heading. */
function section(readme, title) {
  const start = readme.indexOf(`\n## ${title}\n`);
  if (start < 0) throw new Error(`README.md has no section "${title}", which the front page shows`);
  const end = readme.indexOf('\n## ', start + 4);
  return readme.slice(start, end < 0 ? undefined : end);
}
const fences = (markdown, lang) =>
  [...markdown.matchAll(new RegExp(`^\`\`\`${lang}[^\\n]*\\n([\\s\\S]*?)^\`\`\``, 'gm'))].map((match) => match[1].trimEnd());

const must = (value, what) => {
  if (!value) throw new Error(`README.md no longer has ${what}, which the front page shows`);
  return value;
};

/** Names the node of the tree that each line of a description belongs to. */
export function levels(lines) {
  const open = [];
  return lines.map((line) => {
    const node = /^\s*(?:pub )?(client|scope|GET|POST|PUT|PATCH|DELETE)\b/.exec(line);
    const kind = node && (/client|scope/.test(node[1]) ? node[1] : 'endpoint');
    const change = (line.match(/\{/g) ?? []).length - (line.match(/\}/g) ?? []).length;
    const level = kind ?? open.at(-1) ?? '';
    if (change > 0) open.push(kind ?? open.at(-1) ?? '');
    if (change < 0) open.pop();
    return level;
  });
}

const block = (lang, lines, className = '') =>
  `<div class="code ${className}" data-lang="${lang}" data-copy><pre tabindex="0"><code>${lines.join('')}</code></pre></div>`;
const wrap = (html) => html.map((line) => `<span class="l">${line}\n</span>`);

export function home({ readme, started, resolve }) {
  const program = must(fences(section(readme, 'A complete program'), 'rust')[0], 'a complete program');
  const description = must(/^concord_api::api! \{\n[\s\S]*?^\}$/m.exec(program)?.[0], 'a description');
  const body = must(/async fn main\(\)[^\n]*\n([\s\S]*?)\n {4}Ok\(\(\)\)/.exec(program)?.[1], 'a `main`');
  const usage = body.replace(/^ {4}/gm, '');

  const kinds = levels(description.split('\n'));
  const tree = rust(description).map(
    (line, i) => `<span class="l"${kinds[i] ? ` data-level="${kinds[i]}"` : ''}>${line}\n</span>`,
  );

  // The guide asserts this request in a doc test, so the picture is what is sent.
  const url = [
    ['client', 'https://api.github.com'],
    ['scope', '/repos/tokio-rs/tokio'],
    ['endpoint', '/issues?state=open&per_page=10'],
  ];
  const whole = url.map(([, part]) => part).join('');
  if (!started.includes(`"${whole}"`)) throw new Error(`guide/getting_started.md no longer asserts the request ${whole}`);
  const sent = (level, text) => `<span data-level="${level}">${escape(text)}</span>`;

  const errors = fences(section(readme, 'Mistakes are compile errors'), 'text');
  const secret = must(errors.find((text) => text.includes('change of base')), 'the error about a secret');
  const unused = must(errors.find((text) => text.includes('never used')), 'the error about an unused input');

  const facts = [...section(readme, 'What a call does, and does not do').matchAll(/^- ([\s\S]*?)(?=\n- |\n*$(?![\s\S]))/gm)].map(
    (match) => spans(match[1].replace(/\n\s+/g, ' '), { link: resolve }),
  );
  if (facts.length < 4) throw new Error('README.md no longer lists what a call does');

  const line = (code, holds) => `<pre class="one" tabindex="0"><code>${rust(code, holds)[0]}</code></pre>`;

  const [first, second] = TAGLINE.split(/(?<=tree,) /);

  return `<main id="main" class="home">
<section class="hero">
<h1><span>${escape(first)}</span> <span>${escape(second)}</span></h1>
<p class="lead">Write the address, the credentials and the shape of an API where they apply. Every endpoint below inherits them, and <code>api!</code> turns the whole into a typed async client.</p>
<div class="start">
<div class="code install" data-lang="sh" data-copy><pre><code><span class="l">${shell('cargo add concord-api')[0]}\n</span></code></pre></div>
<p class="buttons"><a class="button first" href="guide/getting-started.html">Get started</a>
<a class="button" href="guide/index.html">User guide</a>
<a class="button" href="reference.html">Language reference</a>
<a class="button" href="${DOCS_RS}">docs.rs</a></p>
</div>
</section>

<section class="show" aria-labelledby="show">
<div class="intro">
<h2 id="show">One request, written on three levels</h2>
<p>Each line belongs to a node of the tree. Follow the colours from the description to the request that it sends.</p>
</div>
<div class="panels">
<div class="panel tree"><h3>You describe</h3>
${block('rust', tree)}
</div>
<div class="panel"><h3>You call</h3>
${block('rust', wrap(rust(usage)))}
<h3>It sends</h3>
<div class="request"><p class="line"><b>GET</b> ${url.map(([level, part]) => sent(level, part)).join('<wbr>')}</p>
<p class="line">${sent('client', 'user-agent: my-app')}</p>
<dl>
<div data-level="client"><dt>client</dt><dd>the address, the headers, the format</dd></div>
<div data-level="scope"><dt>scope</dt><dd>the repository, for all that is below it</dd></div>
<div data-level="endpoint"><dt>endpoint</dt><dd>only what is its own</dd></div>
</dl></div>
</div>
</div>
</section>

<section class="mistakes" aria-labelledby="mistakes">
<div class="intro">
<h2 id="mistakes">A mistake is a compile error</h2>
<p>The description is checked as a whole, before anything is sent. The message points at your own tokens and says what to write instead. The output below is abridged.</p>
</div>
<div class="mistake"><div><h3>A token does not follow a change of host</h3>
<p>A scope that moves to another <code>base</code> must declare again any entry that holds a <code>Secret</code>, or remove it.</p></div>
${block('text', wrap(output(secret)))}</div>
<div class="mistake"><div><h3>Nothing is forgotten</h3>
<p>An input that no part of the request uses is an error, not a filter that silently does nothing.</p></div>
${block('text', wrap(output(unused)))}</div>
</section>

<section class="pillars" aria-labelledby="pillars">
<h2 id="pillars">What you get</h2>
<div class="grid">
<div><h3><a href="guide/describing.html">A declarative tree</a></h3>
<p>Scopes, shared parts and inherited headers. Adding an endpoint is usually a line or two, and a large API can be split over several files.</p>
${line('GET list(..page) -> Vec<Issue>;', 'node')}</div>
<div><h3><a href="reference.html#when-a-description-does-not-compile">Compile-time checks</a></h3>
<p>Placeholders without an input, duplicate methods, headers replaced by accident and types that a reader cannot produce do not compile.</p>
${line('status { 404 => None }', 'node')}</div>
<div><h3><a href="guide/resilience.html">Production resilience</a></h3>
<p>Retries that know which requests are safe to repeat, <code>Retry-After</code>, backoff, timeouts, shared rate limits and tokens that renew themselves.</p>
${line('github.with_retry(Retry::standard())')}</div>
<div><h3><a href="guide/testing.html">Testing with <code>concord-testkit</code></a></h3>
<p>Scripted responses on a virtual clock, and a local server for exact bytes. A test fails when a request was not expected or an answer was not used.</p>
${line('script.answer(503).header("retry-after", "30");')}</div>
</div>
</section>

<section class="defaults" aria-labelledby="defaults">
<h2 id="defaults">What a call does, and does not do</h2>
<ul>${facts.map((fact) => `<li>${fact}</li>`).join('\n')}</ul>
<p class="buttons"><a class="button first" href="guide/getting-started.html">Get started</a> <a class="button" href="examples.html">See the examples</a></p>
</section>
</main>`;
}
