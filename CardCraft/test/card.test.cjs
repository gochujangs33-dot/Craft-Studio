const fs = require('node:fs'),
  vm = require('node:vm'),
  test = require('node:test'),
  assert = require('node:assert/strict');
const src = fs.readFileSync('src/data.js', 'utf8');
const { checked, sample, splitScript } = vm.runInNewContext(src + ';({checked,sample,splitScript})', {
  structuredClone, FONT_CATALOG: require('../fonts.json'),
});
test('examples and all combinations of template and ratio', () => {
  for (const i of [0, 1, 2]) {
    let p = sample(i);
    for (let layout = 0; layout < 12; layout++)
      for (let ratio of ['1:1', '4:5', '3:4', '9:16']) {
        let parsed = checked({ ...p, ratio, layout });
        assert.equal(parsed.cards.length, 7);
        assert.equal(parsed.layout, layout);
        assert.equal(parsed.ratio, ratio);
      }
  }
});
test('all 35 families use bundled OFL files, and projects retain both fonts', () => {
 const catalog=require('../fonts.json');
 assert.equal(catalog.length,35);
 assert.equal(new Set(catalog.map(v=>v[0])).size,35);
 for(const [i,[id]] of catalog.entries()){
   const pkg=id==='pretendard'?'pretendard':'@fontsource/'+id;
   const license=fs.readFileSync('node_modules/'+pkg+(i?'/LICENSE':'/dist/LICENSE.txt'),'utf8');
   assert.match(license,/SIL OPEN FONT LICENSE[ ,]+Version 1\.1/i);
   const data=checked({...sample(),font:i,bodyFont:34-i});
   assert.equal(data.font,i);
   assert.equal(data.bodyFont,34-i);
 }
 assert.throws(()=>checked({...sample(),font:35}));
 assert.throws(()=>checked({...sample(),bodyFont:-1}));
});
test('import saved browser project', () => {
  const data = JSON.parse(fs.readFileSync('test/home.cardcraft', 'utf8'));
  assert.equal(data.format, 'CardCraft');
  assert.equal(checked(data.project).bodyFont, 0);
  assert.equal(checked(data.project).cards[0].title, '우리 집 커피가');
});
test('plain text and paragraph parsing', () => {
  assert.equal(splitScript('내용 1\n내용 2').length, 2);
  const rows = splitScript('첫째\r\n본문1\r\n본문2\r\n\r\n둘째');
  assert.equal(rows.length, 2);
  assert.equal(rows[0].body, '본문1\n본문2');
  assert.equal(rows[1].title, '둘째');
  assert.equal(splitScript(Array(30).fill('항목').join('\n')).length, 30);
  assert.throws(() => splitScript(Array(31).fill('항목').join('\n')));
  assert.throws(() => splitScript('가'.repeat(101)));
  assert.throws(() => splitScript(' '));
});
test('reject invalid templates and remote photo URLs', () => {
  const p = sample();
  assert.throws(() => checked({ ...p, cards: [] }));
  assert.throws(() => checked({ ...p, layout: 99 }));
  assert.throws(() => checked({ ...p, ratio: 'constructor' }));
  p.cards[0].photo = 'https://example.net/image.png';
  assert.throws(() => checked(p));
});
