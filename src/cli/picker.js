// Allp's inline prompt. Rust owns the choices and the native execution plans.
// The control pipe carries JSON only. The TTY keeps its normal scrollback.
'use strict';
if (Number(process.versions.node.split('.')[0]) < 18) process.exit(78);
const fs = require('node:fs');
const tty = require('node:tty');
const readline = require('node:readline');
const view = JSON.parse(fs.readFileSync(0, 'utf8'));
const out = process.stderr;
let input;
try {
  input = new tty.ReadStream(fs.openSync(process.platform === 'win32' ? 'CONIN$' : '/dev/tty', 'r'));
  input.setRawMode(true);
} catch {
  process.exit(78);
}

const palette = {
  brand: '1;38;2;25;22;18;48;2;246;177;75',
  mint: '38;2;93;218;175', muted: '38;2;142;162;184', text: '1;38;2;222;232;243',
  blue: '38;2;113;190;245', warn: '38;2;255;140;127', focus: '1;38;2;255;192;98;48;2;32;48;64',
};
const tint = (style, s) => view.color ? '\x1b[' + palette[style] + 'm' + s + '\x1b[0m' : s;
const safe = s => String(s ?? '').replace(/[\x00-\x1f\x7f-\x9f\u202a-\u202e\u2066-\u2069]/gu, ' ');
function fit(value, size, pad = false) {
  let text = '', n = 0;
  for (const c of safe(value)) {
    const width = /\p{Mark}/u.test(c) ? 0 :
      /[\u1100-\u115f\u2e80-\ua4cf\uac00-\ud7a3\uf900-\ufaff\uff01-\uff60\p{Extended_Pictographic}]/u.test(c) ? 2 : 1;
    if (n + width > size) break;
    n += width;
    text += c;
  }
  return text + (pad ? ' '.repeat(Math.max(0, size - n)) : '');
}

const sources = view.kind === 'sources';
const plans = view.kind === 'plans';
const browse = view.kind === 'browse';
const packages = view.kind === 'packages';
const rows = view.items;
function sourceCount(n) {
  return n + (n === 1 ? ' source' : ' sources');
}
const scopes = (view.scopes || []).map((name, i) => ({
  name, tag: sourceCount(rows.filter(row => row.scopes.includes(i)).length),
  detail: ['System packages, universal apps and Homebrew', 'Python, Node.js, Rust, Go and PHP / Composer', 'All available package managers'][i],
}));
let scope = null, cursor = 0, offset = 0, page = 1, previous = 0;
let filter = '', editing = false, message = '', number = '', closed = false;
let checked = new Set(plans || packages ? rows.flatMap((row, i) => row.checked === false ? [] : [i]) : []);
const pickingScope = () => sources && scope === null;
const multiple = () => plans || packages || (sources && scope !== null);
const choices = () => pickingScope() ? scopes : rows;
function visible() {
  return choices().map((_, i) => i).filter(i => {
    if (pickingScope()) return true;
    if (sources && !rows[i].scopes.includes(scope)) return false;
    return !filter || [rows[i].name, rows[i].tag, rows[i].meta, rows[i].detail].join(' ').toLowerCase().includes(filter.toLowerCase());
  });
}

// Enabling an upgrade also enables its refresh. Removing a required step
// deselects everything that depends on it. Rust checks this again on return.
function setChecked(index, on) {
  if (checked.has(index) === on) return;
  if (on) {
    checked.add(index);
    for (const dep of rows[index].requires || []) setChecked(dep, true);
  } else {
    checked.delete(index);
    if (plans) rows.forEach((row, i) => { if (row.requires.includes(index)) setChecked(i, false); });
  }
}

const write = s => fs.writeSync(2, s);
function erase() {
  if (!previous) return '';
  return '\r\x1b[2K' + '\x1b[1A\r\x1b[2K'.repeat(previous - 1);
}
function restore() {
  input.setRawMode(false);
  input.pause();
  write(erase() + '\x1b[?25h');
}
function finish(reply = null) {
  if (closed) return;
  closed = true;
  process.off('exit', restore);
  restore();
  fs.writeSync(1, JSON.stringify(reply));
  process.exit(0);
}
function draw() {
  const w = Math.min(100, Math.max(18, (out.columns || 80) - 2));
  const list = visible(), items = choices(), multi = multiple();
  page = Math.max(1, Math.min(9, (out.rows || 24) - 6));
  cursor = Math.max(0, Math.min(cursor, list.length - 1));
  offset = Math.max(0, Math.min(Math.max(offset, cursor - page + 1), cursor, list.length - page));
  const row = items[list[cursor]];
  const title = pickingScope() ? 'Where should Allp search?' : sources ? scopes[scope].name : view.title;
  const count = multi ? checked.size + ' selected' : (list.length ? cursor + 1 : 0) + ' / ' + list.length;
  const suffix = w >= 34 && (multi || browse || list.length > page) ? count : '';
  const head = fit(title, Math.max(1, w - 9 - suffix.length), true);
  const lines = [tint('brand', ' ALLP ') + tint('text', ' ' + head) + tint('mint', suffix)];
  if (editing || filter) lines.push(tint('blue', fit('  / ' + filter + (editing ? '▏' : ''), w)));
  else if (sources) lines.push(tint('muted', fit('  ' + view.command + ' ' + view.query, w)));
  if (!list.length) lines.push(tint('muted', '  No matches'));
  for (let i = offset; i < Math.min(list.length, offset + page); i++) {
    const id = list[i], item = items[id], active = i === cursor;
    const marker = multi ? checked.has(id) ? '[✓] ' : '[ ] ' : '[' + (id + 1) + '] ';
    const tag = w >= 41 ? fit(item.tag, Math.min(22, Math.floor(w / 3))) : '';
    const label = fit(item.name, w - marker.length - tag.length - 5, true);
    const prefix = (active ? ' › ' : '   ') + marker;
    lines.push(active ? tint('focus', prefix + label + ' ' + tag + ' ') :
      tint(checked.has(id) ? 'mint' : 'muted', prefix) + label + ' ' + tint('muted', tag));
  }
  if (row?.meta) lines.push(tint('mint', fit('  ' + row.meta, w)));
  const detail = message || row?.warning || row?.detail || '';
  if (detail) lines.push(tint(message || row?.warning ? 'warn' : 'blue', fit('  ' + detail, w)));
  const escape = filter || editing ? 'Esc clear' : sources && multi ? 'Esc back' : browse ? 'Esc close' : 'Esc cancel';
  const help = editing ? 'Enter apply   ' + escape : w < 68 ?
    (multi ? 'Space tick  ' : '↑↓ move  ') + 'Enter OK  ' + escape : multi ?
      'Space toggle   a all/none   Enter continue   / filter   ' + escape :
      '↑↓ move   Enter ' + (browse ? 'details' : 'select') + '   ' + (pickingScope() ? '1–3 scope' : '/ filter') + '   ' + escape;
  lines.push(tint('muted', fit('  ' + help, w)));
  write(erase() + lines.join('\r\n'));
  previous = lines.length;
}

function accept() {
  const id = visible()[cursor];
  if (pickingScope()) {
    scope = id;
    checked = new Set(visible());
    if (!checked.size) { scope = null; message = 'No sources here. Choose another scope.'; return; }
    cursor = offset = 0;
  } else if (multiple()) {
    if (!visible().length) { message = 'No matches. Press Esc to clear the filter.'; return; }
    if (!checked.size) { message = 'Select at least one ' + (plans ? 'action' : packages ? 'package' : 'source') + ' with Space'; return; }
    finish({ scope: scope ?? 0, indices: [...checked] });
  } else if (id !== undefined) finish(id);
}

function keypress(str, key) {
  if (key.ctrl && ['c', 'd'].includes(key.name)) return finish();
  message = '';
  const enter = key.name === 'return' || key.name === 'enter';
  const list = visible(), id = list[cursor];
  if (key.name === 'escape') {
    if (editing || filter) { editing = false; filter = ''; cursor = 0; }
    else if (sources && scope !== null) { cursor = scope; scope = null; checked.clear(); }
    else return finish();
  } else if (editing) {
    if (enter) editing = false;
    else if (key.name === 'backspace') filter = Array.from(filter).slice(0, -1).join('');
    else if (!key.ctrl && !key.meta && str && filter.length < 100) filter += safe(str);
    cursor = 0;
  } else if (key.name === 'q' || (str === '0' && !number)) return finish();
  else if (enter) {
    if (number && !list.includes(Number(number) - 1)) message = 'No such result';
    else accept();
  }
  else if (key.name === 'up' || key.name === 'k') cursor--;
  else if (key.name === 'down' || key.name === 'j') cursor++;
  else if (key.name === 'pageup') cursor -= page;
  else if (key.name === 'pagedown') cursor += page;
  else if (key.name === 'home') cursor = 0;
  else if (key.name === 'end') cursor = list.length - 1;
  else if (str === '/' && !pickingScope()) editing = true;
  else if (multiple() && key.name === 'space' && id !== undefined) setChecked(id, !checked.has(id));
  else if (multiple() && key.name === 'a') {
    const on = !list.every(i => checked.has(i));
    list.forEach(i => setChecked(i, on));
  } else if (!multiple() && /^\d$/.test(str)) {
    number += str;
    const next = list.indexOf(Number(number) - 1);
    if (next >= 0) cursor = next;
    else message = 'No such result';
  }
  if (editing || !/^\d$/.test(str)) number = '';
  draw();
}

process.once('exit', restore);
for (const event of ['SIGHUP', 'SIGINT', 'SIGTERM']) process.once(event, () => finish());
input.on('end', () => finish());
input.on('error', () => finish());
readline.emitKeypressEvents(input, { escapeCodeTimeout: 65 });
input.on('keypress', keypress);
out.on('resize', draw);
write('\x1b[?25l');
draw();
