// Run on a hosted CI runner. No requests to a site or to a font CDN.
const { chromium } = require('playwright-core');
const assert = require('node:assert/strict');
const fs = require('node:fs');
const {pathToFileURL} = require('node:url');
const {resolve} = require('node:path');
const crypto = require('node:crypto');
const {unzipSync}=require('fflate');

async function main(){
 const input=fs.readFileSync('out/CardCraft.html');
 const pkg=JSON.parse(fs.readFileSync('../version.json')).apps.cardcraft;
 assert.equal(crypto.createHash('sha256').update(input).digest('hex'),pkg.sha256);
 assert.equal(input.length,pkg.bytes);
 assert.equal(fs.readFileSync('out/NOTICE.txt','utf8'),fs.readFileSync('../licenses/cardcraft-NOTICE','utf8'));
 const browser=await chromium.launch({channel:process.platform==='win32'?'msedge':'chrome',headless:true});
 try{
  const context=await browser.newContext({acceptDownloads:true,offline:true,viewport:{width:1366,height:850}});
  const page=await context.newPage(),errors=[];
  page.on('pageerror', e=>errors.push(e.message));
  await page.goto(pathToFileURL(resolve('out/check.html')).href);
  const log=page.locator('body > pre');
  await log.filter({hasText:/DONE|FAIL/}).waitFor({timeout:60000});
  console.log(await log.innerText());
  assert.match(await log.innerText(), /DONE$/);
  await page.goto(pathToFileURL(resolve('out/CardCraft.html')).href);
  await page.locator('#film button').first().waitFor();
  assert.equal(await page.locator('#film button').count(),7);
  for (const [key, query, label] of [['chooseTitle','나눔명조','나눔명조'],['chooseBody','gowundodum','고운돋움']]){
    await page.locator('[data-a="'+key+'"]').click();
    await page.locator('#typeQuery').fill(query);
    await page.getByRole('button',{name:label,exact:true}).click();
    await page.locator('dialog').waitFor({state:'hidden'});
  }
  await page.locator('#saved').filter({hasText:'자동 저장됨'}).waitFor();
  await page.reload();
  await page.locator('#film button').first().waitFor();
  assert.equal(await page.locator('#titleFontName').innerText(),'나눔명조');
  assert.equal(await page.locator('#bodyFontName').innerText(),'고운돋움');
  await page.locator('header [data-a=export]').click();
  const done=page.waitForEvent('download',{timeout:45000});
  await page.locator('[data-a=zip]').click();
  const download=await done, zip=unzipSync(fs.readFileSync(await download.path()));
  assert.equal(Object.keys(zip).length,7);
  for (const im of Object.values(zip)) {
    const buf=Buffer.from(im);
    assert.equal(buf.readUInt32BE(16),1080);
    assert.equal(buf.readUInt32BE(20),1350);
  }
  await page.setViewportSize({width:390,height:844});
  await page.locator('#mobile [data-a=design]').click();
  await page.locator('[data-a=chooseTitle]').click();
  assert.equal(await page.locator('#typeList .typeRow').count(),35);
  assert.deepEqual(errors,[]);
  console.log('PASS offline file, font preview, reload, 7 PNGs, mobile font menu');
 } finally {await browser.close()}
}
main().catch(e=>{console.error(e);process.exitCode=1});
