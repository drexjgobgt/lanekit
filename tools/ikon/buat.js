// Draws LaneKit's own icon family: one 256 grid, one light from above, one weight.
// node buat.js -> svg/ (sources), ../../app/assets/ikon/*.png, lembar.png (contact sheet)
import { Resvg } from '@resvg/resvg-js';
import fs from 'node:fs';
const N = 256, C = 128;
// superellipse: the corner flows into the side instead of starting abruptly
const squircle = (r, n = 5) => { let d = ''; for (let i = 0; i <= 720; i++) { const q = i / 180, f = q % 1, a = (Math.floor(q) + (f * f * (3 - 2 * f))) * Math.PI / 2, c = Math.cos(a), s = Math.sin(a); d += `${i ? 'L' : 'M'}${(C + Math.sign(c) * r * Math.abs(c) ** (2 / n)).toFixed(2)} ${(C + Math.sign(s) * r * Math.abs(s) ** (2 / n)).toFixed(2)}`; } return d + 'Z'; };
const BODY = squircle(124), RIM = squircle(122.6);
const lerp = (a, b, t) => '#' + [0, 2, 4].map(i => Math.round(parseInt(a.slice(1 + i, 3 + i), 16) * (1 - t) + parseInt(b.slice(1 + i, 3 + i), 16) * t).toString(16).padStart(2, '0')).join('');
const grad = (id, a, b) => `<linearGradient id="${id}" x1="0" y1="0" x2="0" y2="1"><stop offset="0" stop-color="${a}"/><stop offset="1" stop-color="${b}"/></linearGradient>`;

// one light for the whole symbol, however many parts it has
const ink = (id, a, b) => grad(id, a, b).replace('x1="0" y1="0" x2="0" y2="1"', 'gradientUnits="userSpaceOnUse" x1="0" y1="52" x2="0" y2="204"');
const gear = () => { const t = 8, R = 71, r = 54; let d = ''; for (let i = 0; i < t; i++) { const a = i / t * Math.PI * 2 - Math.PI / 2, w = Math.PI / t; for (const [k, q] of [[-0.60, r], [-0.36, R], [0.36, R], [0.60, r]]) { const x = a + k * w; d += `${d ? 'L' : 'M'}${(C + Math.cos(x) * q).toFixed(1)} ${(C + Math.sin(x) * q).toFixed(1)}`; } } return d + 'Z'; };
// Each symbol gets ink (main), soft (second plane), cut (shows the body through)
const S = {
  aplikasi: { c: ['#2C4270', '#0D1530'], draw: () => { const col = [['#7CEBFF', '#2BB8F5'], ['#8FB4FF', '#4C7DF7'], ['#C9B0FF', '#8B63F6']]; let g = '', d = ''; col.forEach((k, x) => { d += grad('l' + x, ...k); for (let y = 0; y < 3; y++) g += `<rect x="${59 + x * 52}" y="${59 + y * 52}" width="34" height="34" rx="12" fill="url(#l${x})"/>`; }); return [d, g]; }, flat: g => g },
  berkas: { c: ['#45E0A2', '#0A9567'], draw: (i, s) => ['', `<path d="M54 86c0-9 7-16 16-16h32c5 0 9 2 12 5l10 11h62c9 0 16 7 16 16v20H54z" fill="${s}"/><rect x="70" y="86" width="116" height="60" rx="9" fill="#fff" opacity=".96"/><rect x="86" y="99" width="62" height="7" rx="3.5" fill="#0A9567" opacity=".38"/><path d="M46 124c-1-9 6-16 15-16h134c9 0 16 7 15 16l-6 52c-1 8-8 14-16 14H68c-8 0-15-6-16-14z" fill="${i}"/>`] },
  peramban: { c: ['#5CBcFF'.toLowerCase(), '#1557DF'], draw: (i, s, k) => ['<clipPath id="g"><circle cx="128" cy="128" r="74"/></clipPath>', `<circle cx="128" cy="128" r="74" fill="${i}"/><g clip-path="url(#g)" fill="none" stroke="${k}" stroke-width="9"><path d="M128 50v156M50 128h156"/><ellipse cx="128" cy="128" rx="36" ry="76"/><path d="M58 88c42 17 98 17 140 0M58 168c42-17 98-17 140 0"/></g>`] },
  terminal: { c: ['#A98BFF', '#5B2BD1'], draw: () => [grad('scr', '#2B2350', '#120C2C'), `<rect x="48" y="62" width="160" height="132" rx="24" fill="url(#scr)"/><rect x="48.8" y="62.8" width="158.4" height="130.4" rx="23.2" fill="none" stroke="#fff" stroke-opacity=".20" stroke-width="1.6"/><path d="M80 102l28 26-28 26" fill="none" stroke="#fff" stroke-width="15" stroke-linecap="round" stroke-linejoin="round"/><rect x="124" y="147" width="50" height="14" rx="7" fill="#6EF0C0"/>`] },
  setelan: { c: ['#A9B4C8', '#4E5970'], draw: (i, s, k) => ['', `<path d="${gear()}" fill="${i}" stroke="${i}" stroke-width="13" stroke-linejoin="round"/><circle cx="128" cy="128" r="27" fill="${k}"/><circle cx="128" cy="128" r="11" fill="${i}"/>`] },
  sampah: { c: ['#8795B2', '#3D4860'], draw: (i, s, k) => ['', bin(i, s, k)] },
  sampah_isi: { c: ['#8795B2', '#3D4860'], draw: (i, s, k) => ['', `<path d="M83 96l8-30 22-9 14 15 17-20 25 9 5 35z" fill="#fff" stroke="#fff" stroke-width="7" stroke-linejoin="round"/><path d="M91 66l12 22M127 72l-4 20M144 52l4 26 21-17M148 78l14 14" fill="none" stroke="#8795B2" stroke-width="5" stroke-linecap="round" stroke-linejoin="round"/>${pail(i, k)}`] },
  musik: { c: ['#FF7DB4', '#CF1F68'], draw: i => ['', `<path d="M98 82c0-7 5-12 11-14l64-15c8-2 15 4 15 12v24l-90 21z" fill="${i}"/><path d="M106 84v88M180 70v86" stroke="${i}" stroke-width="16" fill="none"/><ellipse cx="89" cy="175" rx="26" ry="20" transform="rotate(-16 89 175)" fill="${i}"/><ellipse cx="163" cy="159" rx="26" ry="20" transform="rotate(-16 163 159)" fill="${i}"/>`] },
  // an L of one lane and the Dock, holding a window
  lanekit: { c: ['#3FC6FF', '#2340F0'], draw: (i, s) => ['', `<path d="M72 54h12a18 18 0 0 1 18 18V142a14 14 0 0 0 14 14H184a18 18 0 0 1 18 18v10a18 18 0 0 1 -18 18H80a26 26 0 0 1 -26 -26V72a18 18 0 0 1 18 -18z" fill="${i}"/><rect x="114" y="54" width="88" height="90" rx="22" fill="${s}"/>`] },
};
function pail(i, k) { return `<path d="M76 104h104l-8 84c-1 9-8 15-17 15h-54c-9 0-16-6-17-15z" fill="${i}" stroke="${i}" stroke-width="6" stroke-linejoin="round"/><path d="M106 126l3 54M128 126v54M150 126l-3 54" stroke="${k}" stroke-width="9" stroke-linecap="round"/>`; }
function bin(i, s, k) { return `<path d="M107 66c0-10 6-15 14-15h14c8 0 14 5 14 15" fill="none" stroke="${s}" stroke-width="10"/><rect x="64" y="66" width="128" height="22" rx="11" fill="${i}"/>${pail(i, k)}`; }

function svg(name, style) {
  const o = S[name], [a, b] = o.c, mid = lerp(a, b, 0.5);
  const defs = [], out = [];
  if (style === 'padat') {
    defs.push(grad('b', a, b), ink('i', '#FFFFFF', lerp('#FFFFFF', a, 0.26)), ink('s', lerp('#FFFFFF', a, 0.34), lerp('#FFFFFF', a, 0.52)), grad('rim', 'rgba(255,255,255,.62)', 'rgba(255,255,255,.04)'),
      `<radialGradient id="h" cx=".5" cy="-.12" r=".85"><stop offset="0" stop-color="#fff" stop-opacity=".30"/><stop offset="1" stop-color="#fff" stop-opacity="0"/></radialGradient>`,
      `<filter id="sh" x="-20%" y="-20%" width="140%" height="150%"><feDropShadow dx="0" dy="6" stdDeviation="6" flood-color="${lerp(b, '#000000', 0.55)}" flood-opacity=".50"/></filter>`);
    const [d, g] = o.draw('url(#i)', 'url(#s)', lerp(a, b, 0.62)); defs.push(d);
    out.push(`<path d="${BODY}" fill="url(#b)"/><path d="${BODY}" fill="url(#h)"/><path d="${RIM}" fill="none" stroke="url(#rim)" stroke-width="2.8"/><g filter="url(#sh)">${g}</g>`);
  } else if (style === 'kaca') {
    defs.push(`<linearGradient id="b" x1="0" y1="0" x2="1" y2="1"><stop offset="0" stop-color="${lerp(a, '#FFFFFF', 0.12)}" stop-opacity=".80"/><stop offset="1" stop-color="${b}" stop-opacity=".62"/></linearGradient>`, ink('i', 'rgba(255,255,255,.97)', 'rgba(255,255,255,.66)'), ink('s', 'rgba(255,255,255,.60)', 'rgba(255,255,255,.34)'), grad('rim', 'rgba(255,255,255,.90)', 'rgba(255,255,255,.22)'),
      `<clipPath id="cb"><path d="${BODY}"/></clipPath><filter id="bl" x="-50%" y="-50%" width="200%" height="200%"><feGaussianBlur stdDeviation="17"/></filter>`);
    const [d, g] = o.draw('url(#i)', 'url(#s)', lerp(a, b, 0.7)); defs.push(d);
    out.push(`<path d="${BODY}" fill="#0A0C14" fill-opacity=".50"/><path d="${BODY}" fill="url(#b)"/><g clip-path="url(#cb)"><ellipse cx="86" cy="36" rx="104" ry="44" fill="#fff" fill-opacity=".40" filter="url(#bl)"/><ellipse cx="196" cy="226" rx="70" ry="36" fill="${a}" fill-opacity=".75" filter="url(#bl)"/></g><path d="${RIM}" fill="none" stroke="url(#rim)" stroke-width="3.4"/>${g}`);
  } else {
    const [d, g] = o.draw('#FFFFFF', lerp('#FFFFFF', mid, 0.42), mid); defs.push(d);
    out.push(`<path d="${BODY}" fill="${mid}"/>${g}`);
  }
  // resvg takes no rgba() in stops: split it
  const fix = t => t.replace(/stop-color="rgba\((\d+),(\d+),(\d+),([\d.]+)\)"/g, (_, r, g, b, o) => `stop-color="rgb(${r},${g},${b})" stop-opacity="${o}"`);
  return `<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 ${N} ${N}"><defs>${fix(defs.join(''))}</defs>${out.join('')}</svg>`;
}
const png = (s, w) => new Resvg(s, { fitTo: { mode: 'width', value: w }, font: { loadSystemFonts: false } }).render().asPng();
fs.mkdirSync('svg', { recursive: true });
const names = Object.keys(S), styles = ['padat', 'kaca', 'datar'];
for (const st of styles) for (const n of names) { const s = svg(n, st); fs.writeFileSync(`svg/${st}_${n}.svg`, s); fs.writeFileSync(`../../app/assets/ikon/${st}_${n}.png`, png(s, 192)); }
// contact sheet: every style at 24, 48, 72 and 128 px, on dark and light
const W = 1450; let y = 0, body = '';
for (const bg of ['#000000', '#EEF1F6']) for (const st of styles) {
  body += `<rect x="0" y="${y}" width="${W}" height="150" fill="${bg}"/>`; let x = 16;
  const list = names.filter(n => bg === '#000000' || n !== 'sampah_isi');
  for (const [sz, ns] of [[104, ['aplikasi', 'berkas', 'peramban', 'terminal']], [72, ['setelan', 'sampah', 'sampah_isi', 'musik', 'lanekit']], [48, names], [24, names]]) {
    if (sz <= 48) { ns.forEach((n, i) => { body += img(st, n, sz === 48 ? 930 + i * 56 : 930 + i * 56 + 12, sz === 48 ? y + 24 : y + 96, sz); }); continue; }
    for (const n of ns) { body += img(st, n, x, y + 75 - sz / 2, sz); x += sz + 12; }
  } y += 150;
}
function img(st, n, x, y, s) { return `<image x="${x}" y="${y}" width="${s}" height="${s}" href="data:image/png;base64,${png(svg(n, st), s * 1).toString('base64')}"/>`; }
fs.writeFileSync('lembar.png', new Resvg(`<svg xmlns="http://www.w3.org/2000/svg" width="${W}" height="${y}">${body}</svg>`).render().asPng());
// the app itself: exe icon (PNG inside ICO), window icon, README
{
  const logo = svg('lanekit', 'padat').replace('<filter id="sh"', '<filter id="none"').replace('<g filter="url(#sh)">', '<g>');
  const sizes = [16, 20, 24, 32, 40, 48, 64, 128, 256], pics = sizes.map(z => png(logo, z));
  const head = Buffer.alloc(6 + 16 * sizes.length); head.writeUInt16LE(1, 2); head.writeUInt16LE(sizes.length, 4);
  let at = head.length;
  sizes.forEach((z, i) => { const o = 6 + 16 * i; head[o] = head[o + 1] = z % 256; head.writeUInt16LE(1, o + 4); head.writeUInt16LE(32, o + 6); head.writeUInt32LE(pics[i].length, o + 8); head.writeUInt32LE(at, o + 12); at += pics[i].length; });
  fs.writeFileSync('../../app/assets/lanekit.ico', Buffer.concat([head, ...pics]));
  fs.writeFileSync('../../docs/logo.svg', logo); fs.writeFileSync('../../docs/logo.png', png(logo, 512)); fs.writeFileSync('../../app/assets/lanekit.png', png(logo, 64));
}
console.log('ok', y);
