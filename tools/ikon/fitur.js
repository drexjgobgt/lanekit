// Draws the feature icons of the README in the same family as the app's own icons.
// node fitur.js -> ../../docs/icons/*.svg
import fs from 'node:fs';
const C = 128;
const squircle = (r, n = 5) => { let d = ''; for (let i = 0; i < 180; i++) { const a = i / 90 * Math.PI, c = Math.cos(a), s = Math.sin(a); d += `${i ? 'L' : 'M'}${(C + Math.sign(c) * r * Math.abs(c) ** (2 / n)).toFixed(1)} ${(C + Math.sign(s) * r * Math.abs(s) ** (2 / n)).toFixed(1)}`; } return d + 'Z'; };
const box = (x, y, w, h, r, o = 1) => `<rect x="${x}" y="${y}" width="${w}" height="${h}" rx="${r}" fill="#fff" fill-opacity="${o}"/>`;
const line = (d, w = 14, o = 1) => `<path d="${d}" fill="none" stroke="#fff" stroke-opacity="${o}" stroke-width="${w}" stroke-linecap="round" stroke-linejoin="round"/>`;
const dot = (x, y, r, o = 1, f = '#fff') => `<circle cx="${x}" cy="${y}" r="${r}" fill="${f}" fill-opacity="${o}"/>`;
const F = {
  dock: ['#3FC6FF', '#2340F0', box(48, 60, 160, 84, 20, .42) + box(48, 158, 160, 40, 20) + [80, 112, 144, 176].map(x => dot(x, 178, 9, 1, '#2B6BF3')).join('')],
  notch: ['#5A6785', '#1D2438', box(40, 70, 176, 116, 22, .36) + '<path d="M78 70h100v20a20 20 0 0 1-20 20H98a20 20 0 0 1-20-20z" fill="#fff"/>' + box(100, 200, 56, 10, 5, .6)],
  control: ['#A98BFF', '#5B2BD1', box(50, 54, 72, 60, 20) + box(134, 54, 72, 60, 20, .5) + box(50, 128, 156, 30, 15, .38) + box(50, 128, 104, 30, 15) + box(50, 172, 156, 30, 15, .38) + box(50, 172, 66, 30, 15)],
  switcher: ['#FFB65C', '#EF6A1F', box(46, 74, 76, 108, 18, .46) + box(98, 58, 112, 140, 22) + box(114, 76, 80, 12, 6).replace('#fff', '#F28A3A')],
  mission: ['#45E0A2', '#0A9567', [48, 102, 156].map((x, i) => box(x, 50, 46, 32, 10, i ? .5 : 1)).join('') + box(48, 98, 94, 62, 14) + box(152, 98, 56, 62, 14, .7) + box(48, 170, 60, 38, 12, .7) + box(118, 170, 90, 38, 12)],
  snap: ['#7CD8E8', '#167C9B', box(48, 58, 74, 140, 18) + box(134, 58, 74, 64, 18, .55) + box(134, 134, 74, 64, 18, .55)],
  apps: ['#5C7BFF', '#2A2FB8', [0, 1, 2].flatMap(y => [0, 1, 2].map(x => box(58 + x * 52, 58 + y * 52, 36, 36, 12, (x + y) % 2 ? .6 : 1))).join('')],
  running: ['#FF9C8A', '#D8394C', line('M88 116l40-40 40 40', 20) + box(56, 142, 144, 22, 11, .55) + box(56, 176, 96, 22, 11, .55) + dot(188, 187, 11)],
  search: ['#8EA0C0', '#3E4B6B', '<circle cx="116" cy="116" r="48" fill="none" stroke="#fff" stroke-width="20"/>' + line('M154 154l42 42', 24)],
  tools: ['#FF7DB4', '#CF1F68', line('M56 94V74a18 18 0 0 1 18-18h20M162 56h20a18 18 0 0 1 18 18v20M200 162v20a18 18 0 0 1-18 18h-20M94 200H74a18 18 0 0 1-18-18v-20', 17) + box(90, 100, 76, 56, 16) + dot(128, 128, 15, 1, '#E5488A')],
  wallpaper: ['#6FD3FF', '#1C78D8', box(46, 60, 164, 136, 26, .4) + dot(94, 100, 16) + '<path d="M46 172l44-42c6-6 14-6 20 0l22 22 16-16c6-6 14-6 20 0l42 40v-2c0 14-10 22-24 22H72c-14 0-26-10-26-24z" fill="#fff"/>'],
  shelf: ['#FFC46B', '#E8861A', '<path d="M44 52h168v18a26 26 0 0 1-26 26H70a26 26 0 0 1-26-26z" fill="#fff" fill-opacity=".42"/>' + box(62, 78, 58, 66, 14) + box(136, 78, 58, 66, 14, .75) + line('M128 166v38M108 188l20 20 20-20', 16)],
  pin: ['#B9A5FF', '#6A45DE', box(46, 94, 164, 110, 22, .42) + '<path d="M104 94V78a18 18 0 0 1 18-18h66a18 18 0 0 1 18 18v16z" fill="#fff"/>' + dot(128, 78, 8, 1, '#7A55E6') + box(144, 74, 46, 8, 4).replace('#fff', '#7A55E6') + box(66, 120, 96, 14, 7, .8) + box(66, 150, 64, 14, 7, .8)],
  live: ['#FF9CC2', '#C2467F', box(46, 60, 164, 136, 26, .32) + [[92, 98, 24, -30], [158, 88, 18, 35], [178, 142, 24, 15], [118, 158, 20, -65]].map(([x, y, r, a]) => `<path transform="translate(${x} ${y}) rotate(${a}) scale(${r / 20})" d="M0-22C16-6 18 8 12 16 8 21 3 20 0 15-3 20-8 21-12 16-18 8-16-6 0-22z" fill="#fff"/>`).join('')],
  motion: ['#C9A2FF', '#7A35D6', line('M50 178C84 178 88 84 126 84s34 62 80 62', 18) + dot(206, 146, 17) + dot(50, 178, 12, .6)],
};
fs.mkdirSync('../../docs/icons', { recursive: true });
for (const [n, [a, b, g]] of Object.entries(F)) fs.writeFileSync(`../../docs/icons/${n}.svg`, `<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 256 256"><defs><linearGradient id="b" x1="0" y1="0" x2="0" y2="1"><stop offset="0" stop-color="${a}"/><stop offset="1" stop-color="${b}"/></linearGradient><linearGradient id="r" x1="0" y1="0" x2="0" y2="1"><stop offset="0" stop-color="#fff" stop-opacity=".6"/><stop offset="1" stop-color="#fff" stop-opacity=".04"/></linearGradient></defs><path d="${squircle(124)}" fill="url(#b)"/><path d="${squircle(122.6)}" fill="none" stroke="url(#r)" stroke-width="2.8"/>${g}</svg>`);
