const fs = require('fs'),
  path = require('path');
process.chdir(__dirname);
const read = (p) => fs.readFileSync(p, 'utf8').replace(/\r\n/g, '\n'),
  b64 = (p) => fs.readFileSync(p).toString('base64');
const assets = 'node_modules/',
  sources = ['data', 'render', 'app', 'typography', 'output', 'tour']
    .map((n) => read('src/' + n + '.js'))
    .join('\n;\n');
let notices = ['pretendard/dist/LICENSE.txt', 'lucide-static/LICENSE', 'fflate/LICENSE'];
const catalog = require('./fonts.json');
let fonts = '';
for (const [pkg, label, group, wt] of catalog) {
  const variable = pkg === 'pretendard';
  const family = variable ? 'Pretendard' : pkg;
  const base = variable ? pkg : '@fontsource/' + pkg;
  const metadata = JSON.parse(read(assets + base + '/package.json'));
  const license = base + (variable ? '/dist/LICENSE.txt' : '/LICENSE');
  if (!/SIL OPEN FONT LICENSE[ ,]+Version 1\.1/i.test(read(assets + license)) ||
      (!variable && metadata.license !== 'OFL-1.1')) throw Error('Review license for ' + pkg);
  if (!variable) notices.push(license);
  const files = variable ? ['dist/web/variable/woff2/PretendardVariable.woff2'] :
    ['korean', 'latin'].map(sub => 'files/'+pkg+'-'+sub+'-'+wt+'-normal.woff2');
  for (const file of files) {
    const filename = assets + base + '/' + file;
    const latin = file.includes('-latin-');
    if(latin && !fs.existsSync(filename)) continue;
    const range = latin ? 'unicode-range: U+0000-00FF;' : '';
    fonts += '@font-face{font-family:"'+family+'";font-weight:'+(variable?'100 900':wt)+';src:url(data:font/woff2;base64,'+b64(filename)+') format("woff2");font-display:swap;'+range+'}\n';
  }
}
const icons = {};
for (const n of 'file-folder folder-open file-plus-2 save undo-2 redo-2 eye download chevron-down chevron-up chevron-left chevron-right chevrons-left pencil check check-check cloud-check hard-drive type image image-plus upload cloud-upload copy trash-2 plus minus maximize-2 minimize-2 settings-2 wand-sparkles layout-template palette expand shrink scan search x grip-vertical circle-help circle-play play pause move-vertical arrow-right arrow-left a-large-small file-text align-left align-center align-right layers-3 refresh-ccw rotate-ccw rotate-cw panels-top-left send menu ellipsis panel-left video files square-dashed scissors crop rectangle-vertical lock book-open info keyboard maximize file-image zip file-archive list-ordered camera square-stack mouse-pointer-2 square-pen paintbrush brush more-horizontal'.split(
  ' ',
)) {
  const p = assets + 'lucide-static/icons/' + n + '.svg';
  if (fs.existsSync(p))
    icons[n] = read(p)
      .split(/<svg[^>]*>/)[1]
      .split('</svg>')[0]
      .trim();
}
const notice = read('NOTICE') + '\n\n' + notices.map((n) => n + '\n' + read(assets + n).replace(/[ \t]+$/gm, '')).join('\n\n');
const lic = read('LICENSE') + '\n\n' + notice;
const html = read('src/index.html')
  .replace('/*FONT*/', () => fonts)
  .replace('/*STYLES*/', () => read('src/style.css'))
  .replace('/*LIB*/', () => read(assets + 'fflate/umd/index.js'))
  .replace(
    '/*CONFIG*/',
    () =>
      'const FONT_CATALOG=' + JSON.stringify(catalog) + ', ICONS=' +
      JSON.stringify(icons) +
      ',PHOTO="data:image/png;base64,' +
      b64('assets/coffee.png') +
      '", NOTICES=' +
      JSON.stringify(lic).replace(/</g, '\\u003c') +
      ';',
  )
  .replace('/*CODE*/', () => sources);
const output = process.argv[2] || 'out';
fs.mkdirSync(output, { recursive: true });
fs.writeFileSync(path.join(output, 'CardCraft.html'), html);
fs.writeFileSync(path.join(output, 'NOTICE.txt'), notice);
fs.writeFileSync(path.join(output, 'LICENSE'), read('LICENSE'));
console.log('Built', Buffer.byteLength(html), 'bytes');
