// Renders the Markdown that the guide and the reference are written in.
//
// It covers what those files use, and throws on anything else, so that a page never shows a
// construct that it did not understand.

import { escape, plain, slug } from './html.mjs';

/**
 * @param {string} source
 * @param {object} options
 * @param {(href: string) => string} options.link     resolves a link target, or throws
 * @param {(code: string, info: string) => string} options.code  renders a fenced block
 * @param {number} [options.shift]                    how far headings move down (`#` is `h2` at 1)
 * @param {boolean} [options.terms]                   gives `- **Term.**` items an anchor
 * @returns {{ html: string, sections: Section[], lede: string }}
 *
 * A section is `{ id, title, level, kind, text }`: a heading, a statement or a term, with the prose
 * below it. The table of contents and the search index are made from them.
 */
export function render(source, { link, code, shift = 1, terms = false }) {
  const definitions = new Map();
  const lines = source
    .replace(/\r\n/g, '\n')
    .split('\n')
    .filter((line, index, all) => {
      const definition = /^\[([^\]]+)\]: (\S+)$/.exec(line);
      if (!definition || insideFence(all, index)) return true;
      definitions.set(definition[1], definition[2]);
      return false;
    });

  const ids = new Set();
  const sections = [{ id: '', title: '', level: 1, kind: 'page', text: '' }];
  let lede = '';

  const say = (text) => {
    const last = sections[sections.length - 1];
    last.text += (last.text ? ' ' : '') + text;
  };
  const open = (id, title, level, kind) => {
    let unique = id;
    for (let n = 1; ids.has(unique); n += 1) unique = `${id}-${n}`;
    ids.add(unique);
    sections.push({ id: unique, title, level, kind, text: '' });
    return unique;
  };

  const inline = (text) => spans(text, { link, definitions });

  function blocks(lines, top) {
    const out = [];
    let i = 0;
    while (i < lines.length) {
      const line = lines[i];
      if (line.trim() === '') {
        i += 1;
        continue;
      }

      const fence = /^```(\S*)$/.exec(line);
      if (fence) {
        const end = lines.indexOf('```', i + 1);
        if (end < 0) throw new Error(`unclosed code block: ${line}`);
        const body = lines.slice(i + 1, end).join('\n');
        out.push(code(body, fence[1]));
        say(body.split('\n').filter((l) => !/^\s*#( |$)/.test(l)).join(' '));
        i = end + 1;
        continue;
      }

      const heading = /^(#{1,5}) (.+)$/.exec(line);
      if (heading) {
        const level = heading[1].length + shift;
        const html = inline(heading[2]);
        const title = plain(html);
        const id = open(slug(title), title, level, 'heading');
        out.push(
          `<h${level} id="${id}">${html}<a class="anchor" href="#${id}" aria-label="Link to this section: ${escape(title)}">#</a></h${level}>`,
        );
        i += 1;
        continue;
      }

      if (/^-{3,}$/.test(line)) {
        out.push('<hr>');
        i += 1;
        continue;
      }

      if (line.startsWith('|')) {
        const rows = [];
        while (i < lines.length && lines[i].startsWith('|')) rows.push(lines[i++]);
        out.push(table(rows));
        continue;
      }

      const marker = /^([-*]|\d+\.) /.exec(line);
      if (marker) {
        const [html, next] = list(lines, i, /\d/.test(marker[1]));
        out.push(html);
        i = next;
        continue;
      }

      if (/^(>|<(?!https?:)|!\[|\s{4,})/.test(line)) throw new Error(`unsupported Markdown: ${line}`);

      const paragraph = [];
      while (i < lines.length && lines[i].trim() !== '' && !/^(```|#{1,5} |\||[-*] |\d+\. )/.test(lines[i])) {
        paragraph.push(lines[i++].trim());
      }
      if (paragraph.length === 0) throw new Error(`unsupported Markdown: ${line}`);
      const text = paragraph.join('\n');
      const html = inline(text);
      if (!lede && top) lede = plain(html);

      // A paragraph that opens with `**`name`**` documents one statement of the language.
      const statement = top && /^\*\*`([^`]+)`\*\*(?: and \*\*`([^`]+)`\*\*)?/.exec(text);
      if (statement) {
        const name = statement.slice(1).filter(Boolean).map((part) => part.replace(/ \{ \}$/, '')).join(', ');
        const id = open(`statement-${slug(name)}`, name, shift + 2, 'statement');
        out.push(`<p id="${id}" class="statement">${html}</p>`);
      } else {
        out.push(`<p>${html}</p>`);
      }
      say(plain(html));
    }
    return out.join('\n');
  }

  function list(lines, start, ordered) {
    const pattern = ordered ? /^\d+\. / : /^[-*] /;
    const items = [];
    let loose = false;
    let i = start;
    while (i < lines.length && pattern.test(lines[i])) {
      const width = pattern.exec(lines[i])[0].length;
      const item = [lines[i].slice(width)];
      i += 1;
      while (i < lines.length) {
        if (lines[i].trim() === '') {
          const next = lines.slice(i).find((l) => l.trim() !== '');
          if (next === undefined || !(/^\s{2,}/.test(next) || pattern.test(next))) break;
          loose = true;
          item.push('');
        } else if (/^\s{2,}/.test(lines[i])) {
          item.push(lines[i].slice(Math.min(width, /^\s*/.exec(lines[i])[0].length)));
        } else {
          break;
        }
        i += 1;
      }
      items.push(item);
    }
    const html = items.map((item) => {
      const term = terms && /^\*\*([^*]+?)\.?\*\*/.exec(item[0]);
      let id = '';
      if (term) {
        const title = plain(inline(term[1]));
        id = ` id="${open(`term-${slug(title)}`, title, shift + 2, 'term')}"`;
      }
      let body = blocks(item, false);
      if (!loose) body = body.replace(/^<p>([\s\S]*?)<\/p>/, '$1');
      return `<li${id}>${body}</li>`;
    });
    const tag = ordered ? 'ol' : 'ul';
    return [`<${tag}>\n${html.join('\n')}\n</${tag}>`, i];
  }

  function table(rows) {
    const cells = (row) =>
      row
        .replace(/^\|/, '')
        .replace(/\|\s*$/, '')
        .split(/(?<!\\)\|/)
        .map((cell) => cell.trim().replace(/\\\|/g, '|'));
    const [head, rule, ...body] = rows;
    if (!rule || !/^\|[\s|:-]+\|$/.test(rule)) throw new Error(`a table without a rule: ${head}`);
    const width = cells(head).length;
    // On a small screen the table scrolls, and a column of prose keeps a width that can be read.
    const prose = cells(head).map((_, i) => body.some((text) => (cells(text)[i] ?? '').length > 40 && !/^`[^`]*`$/.test(cells(text)[i])));
    const row = (text, tag) => {
      const all = cells(text);
      if (all.length !== width) throw new Error(`a table row with ${all.length} cells, not ${width}: ${text}`);
      return `<tr>${all.map((cell, i) => `<${tag}${prose[i] && tag === 'td' ? ' class="prose"' : ''}>${inline(cell)}</${tag}>`).join('')}</tr>`;
    };
    for (const text of body) say(plain(inline(cells(text).join(' '))));
    const titled = cells(head).some((cell) => cell !== '');
    return [
      '<div class="table" role="region" aria-label="Table" tabindex="0"><table>',
      titled ? `<thead>${row(head, 'th')}</thead>` : '',
      `<tbody>${body.map((text) => row(text, 'td')).join('\n')}</tbody>`,
      '</table></div>',
    ].join('');
  }

  const html = blocks(lines, true);
  return { html, sections, lede };
}

function insideFence(lines, index) {
  let open = false;
  for (let i = 0; i < index; i += 1) if (lines[i].startsWith('```')) open = !open;
  return open;
}

/** Inline Markdown: code, links, emphasis and escapes. */
export function spans(text, { link, definitions = new Map() }) {
  let out = '';
  let i = 0;
  const inner = (part) => spans(part, { link, definitions });
  while (i < text.length) {
    const rest = text.slice(i);

    const ticks = /^`+/.exec(rest);
    if (ticks) {
      const fence = ticks[0];
      const close = closing(rest, fence);
      if (close < 0) throw new Error(`unclosed code span: ${rest.slice(0, 60)}`);
      const code = rest.slice(fence.length, close).replace(/\n/g, ' ');
      out += `<code>${escape(/^ .*[^ ].* $/.test(code) ? code.slice(1, -1) : code)}</code>`;
      i += close + fence.length;
      continue;
    }

    if (rest[0] === '\\' && /[!-/:-@[-`{-~]/.test(rest[1] ?? '')) {
      out += escape(rest[1]);
      i += 2;
      continue;
    }

    if (rest[0] === '[') {
      const end = bracket(rest);
      if (end > 0) {
        const label = rest.slice(1, end);
        const target = /^\(([^()\s]+)\)/.exec(rest.slice(end + 1));
        const href = target ? target[1] : definitions.get(label);
        if (href) {
          out += anchor(link(href), inner(label));
          i += end + 1 + (target ? target[0].length : 0);
          continue;
        }
      }
    }

    const auto = /^<(https?:\/\/[^>\s]+)>/.exec(rest);
    if (auto) {
      out += anchor(link(auto[1]), escape(auto[1]));
      i += auto[0].length;
      continue;
    }

    const strong = /^\*\*(?=\S)/.test(rest) ? emphasisEnd(rest, '**') : -1;
    if (strong > 0) {
      out += `<strong>${inner(rest.slice(2, strong))}</strong>`;
      i += strong + 2;
      continue;
    }
    const em = /^\*(?=[^\s*])/.test(rest) ? emphasisEnd(rest, '*') : -1;
    if (em > 0) {
      out += `<em>${inner(rest.slice(1, em))}</em>`;
      i += em + 1;
      continue;
    }

    out += escape(rest[0]);
    i += 1;
  }
  return out;
}

const anchor = (href, html) =>
  /^https?:/.test(href)
    ? `<a class="external" href="${escape(href)}">${html}</a>`
    : `<a href="${escape(href)}">${html}</a>`;

function closing(text, fence) {
  for (const match of text.slice(fence.length).matchAll(/`+/g)) {
    if (match[0].length === fence.length) return match.index + fence.length;
  }
  return -1;
}

/** The end of a `[label]`, whose code spans may hold brackets of their own. */
function bracket(text) {
  let depth = 0;
  for (let i = 0; i < text.length; i += 1) {
    if (text[i] === '`') {
      const fence = /^`+/.exec(text.slice(i))[0];
      const close = closing(text.slice(i), fence);
      if (close < 0) return -1;
      i += close + fence.length - 1;
    } else if (text[i] === '[') {
      depth += 1;
    } else if (text[i] === ']') {
      depth -= 1;
      if (depth === 0) return i;
    }
  }
  return -1;
}

function emphasisEnd(text, mark) {
  for (let i = mark.length; i < text.length; i += 1) {
    if (text[i] === '`') {
      const fence = /^`+/.exec(text.slice(i))[0];
      const close = closing(text.slice(i), fence);
      if (close < 0) return -1;
      i += close + fence.length - 1;
    } else if (text.startsWith(mark, i) && /\S/.test(text[i - 1])) {
      return i;
    }
  }
  return -1;
}
