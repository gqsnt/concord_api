// Fenced code blocks, as HTML.

import { output, rust, shell, text, toml } from './highlight.mjs';

const HIGHLIGHTERS = { rust, toml, sh: shell, text: (code) => (/^(error|DEBUG)/.test(code) ? output(code) : text(code)) };

/** A block of code, with the info string of its fence, such as `rust,no_run`. */
export function block(code, info) {
  const lang = info.split(',')[0];
  const highlight = HIGHLIGHTERS[lang];
  if (!highlight) throw new Error(`no highlighter for a code block of kind \`${info}\``);

  // rustdoc compiles the lines that start with `# ` and does not show them. Neither does the site,
  // until the reader asks for the whole program.
  let hidden = [];
  if (lang === 'rust') {
    const lines = code.split('\n');
    hidden = lines.map((line) => /^\s*#( |$)/.test(line));
    code = lines.map((line, i) => (hidden[i] ? line.replace(/^(\s*)# ?/, '$1') : line.replace(/^(\s*)##/, '$1#'))).join('\n');
  }
  // The blank lines around what is hidden go with it.
  const lines = highlight(code);
  const blank = (i) => code.split('\n')[i]?.trim() === '';
  const shown = hidden.map((is) => !is);
  if (shown.includes(true)) {
    for (let i = shown.indexOf(true); blank(i); i += 1) hidden[i] = true;
    for (let i = shown.lastIndexOf(true); blank(i); i -= 1) hidden[i] = true;
  }
  const html = lines.map((line, i) => `<span class="l${hidden[i] ? ' x' : ''}">${line}\n</span>`).join('');
  return `<div class="code" data-lang="${lang}" data-copy><pre tabindex="0"><code>${html}</code></pre></div>`;
}
