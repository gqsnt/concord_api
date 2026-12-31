// Syntax colours, computed when the site is built.
//
// Each highlighter returns the HTML of a block, one string per line. The one for Rust also knows the
// language inside `api! { … }` and `extend! { … }`, where `scope`, `GET` or `path` are keywords only
// at the start of a statement.

import { escape } from './html.mjs';

const KEYWORDS = new Set(
  `as async await break const continue crate dyn else enum extern false fn for if impl in let loop match
   mod move mut pub ref return self Self static struct super trait true type union unsafe use where while`
    .split(/\s+/),
);

const NODES = new Set(['client', 'scope', 'part', 'GET', 'HEAD', 'POST', 'PUT', 'PATCH', 'DELETE', 'OPTIONS', 'METHOD']);
const STATEMENTS = new Set(
  ['base', 'path', 'query', 'headers', 'body', 'read', 'status', 'problem', 'paginate', 'idempotent', 'middleware', 'idle_timeout', 'crate', 'in'],
);
const EDITS = new Set(['override', 'remove']);

const TOKEN = new RegExp(
  [
    '(?<comment>//[^\\n]*)',
    '(?<attribute>#!?\\[[^\\]\\n]*\\])',
    '(?<string>b?r#"[\\s\\S]*?"#|b?"(?:\\\\[\\s\\S]|[^"\\\\])*")',
    "(?<char>b?'(?:\\\\.[^']*|[^'\\\\])')",
    "(?<lifetime>'[a-z_]\\w*)",
    '(?<number>\\b\\d[\\d_]*(?:\\.\\d+)?(?:[ui](?:8|16|32|64|size))?\\b|\\b[1-5]xx\\b)',
    '(?<word>r#\\w+|[A-Za-z_]\\w*)',
    '(?<space>\\s+)',
    '(?<other>=>|->|::|!=|==|&&|\\.\\.=?|[\\s\\S])',
  ].join('|'),
  'g',
);

/** Splits marked-up text into lines, closing and reopening the span at each break. */
class Lines {
  lines = [''];

  push(text, kind) {
    text.split('\n').forEach((part, index) => {
      if (index > 0) this.lines.push('');
      if (part) this.lines[this.lines.length - 1] += kind ? `<i class="${kind}">${escape(part)}</i>` : escape(part);
    });
  }
}

/** `holds` is what surrounds the code: `node` for lines that belong inside a description. */
export function rust(code, holds = 'rust') {
  const out = new Lines();
  const tokens = [...code.matchAll(TOKEN)].map((match) => {
    const [kind, text] = Object.entries(match.groups).find(([, value]) => value !== undefined);
    return { kind, text };
  });
  const solid = (from, step) => {
    for (let i = from + step; tokens[i]; i += step) {
      if (tokens[i].kind !== 'space' && tokens[i].kind !== 'comment') return tokens[i];
    }
    return { kind: 'none', text: '' };
  };

  // What each open brace holds: `node` (statements of the language), `entries`, or plain `rust`.
  // Parentheses are counted for each brace, because a closure in an argument may open one.
  const braces = [];
  let next = 'rust';
  let parens = 0;

  tokens.forEach(({ kind, text }, i) => {
    const within = braces.at(-1)?.holds ?? holds;
    const before = solid(i, -1);
    const after = solid(i, 1);

    if (kind === 'space') return out.push(text);
    if (kind === 'comment') return out.push(text, 'c');
    if (kind === 'attribute') return out.push(text, 'a');
    if (kind === 'char' || kind === 'number') return out.push(text, 'n');
    if (kind === 'lifetime') return out.push(text, 'k');
    if (kind === 'string') {
      const parts = text.split(/(\{\*?[a-z_][\w.#]*\})/);
      return parts.forEach((part, index) => part && out.push(part, index % 2 ? 'h' : 's'));
    }
    if (kind === 'word') {
      const starts = parens === 0 && (['', '{', '}', ';'].includes(before.text) || before.kind === 'attribute');
      const visible = parens === 0 && (before.text === 'pub' || before.text === ')');
      if (within === 'node') {
        if (NODES.has(text) && (starts || visible)) {
          next = 'node';
          return out.push(text, 'd');
        }
        if (STATEMENTS.has(text) && starts) {
          next = 'entries';
          return out.push(text, 'd');
        }
        if (text === 'exhaustive' && before.text === 'status') return out.push(text, 'd');
      }
      if (within === 'entries') {
        if (EDITS.has(text) && starts) return out.push(text, 'd');
        if (text === 'read' && before.kind === 'number') return out.push(text, 'd');
      }
      if (after.text === '!') {
        if (text === 'api' || text === 'extend') next = 'node';
        return out.push(text, 'm');
      }
      if (KEYWORDS.has(text)) return out.push(text, 'k');
      if (/^[A-Z]/.test(text) || /^([ui](8|16|32|64|size)|f64|f32|bool|str|char)$/.test(text)) return out.push(text, 't');
      if (after.text === '(') return out.push(text, 'f');
      return out.push(text);
    }

    if (text === '(') parens += 1;
    if (text === ')') parens -= 1;
    if (text === '{') {
      braces.push({ holds: next, parens });
      next = 'rust';
      parens = 0;
    }
    if (text === '}') {
      parens = braces.pop()?.parens ?? 0;
      next = 'rust';
    }
    if (text === ';' && parens === 0) next = 'rust';
    out.push(text, /^[{}()[\];,]$/.test(text) ? 'o' : undefined);
  });
  return out.lines;
}

const pieces = (line, pattern) => {
  const out = new Lines();
  let last = 0;
  for (const match of line.matchAll(pattern)) {
    const [kind, text] = Object.entries(match.groups).find(([, value]) => value !== undefined);
    out.push(line.slice(last, match.index));
    out.push(text, kind);
    last = match.index + text.length;
  }
  out.push(line.slice(last));
  return out.lines[0];
};

export const toml = (code) =>
  code.split('\n').map((line) =>
    /^\s*\[/.test(line)
      ? `<i class="d">${escape(line)}</i>`
      : pieces(line, /(?<c>#.*$)|(?<s>"[^"]*")|(?<k>\btrue\b|\bfalse\b)|(?<f>^[\w-]+(?= ?=)|(?<=[{,] )[\w-]+(?= =))/g),
  );

export const shell = (code) =>
  code.split('\n').map((line) => pieces(line, /(?<c>(?:^|\s)#.*$)|(?<f>^\S+)|(?<a>(?<=\s)--?[\w-]+)/g));

/** What `rustc` or a log prints. */
export const output = (code) =>
  code.split('\n').map((line) => {
    if (/^error/.test(line)) return pieces(line, /(?<e>^error(?:\[E\d+\])?)|(?<b>(?<=^error(?:\[E\d+\])?).+$)/g);
    return pieces(line, /(?<e>\^{2,}.*$)|(?<o>^\s*\d*\s*\|)|(?<d>\b(?:help|note)(?=:))|(?<o2>^DEBUG)|(?<s>"[^"]*")/g).replace(
      'class="o2"',
      'class="o"',
    );
  });

export const text = (code) => code.split('\n').map(escape);
