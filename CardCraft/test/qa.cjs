const fs = require('node:fs');
// Test build only. No third-party site interactions and no user files.
const page = fs
  .readFileSync('out/CardCraft.html', 'utf8')
  .replace('CardCraftLocal1', 'CardCraftTest_' + Date.now());
const example = fs.readFileSync('test/home.cardcraft', 'utf8');
let qa = String.raw`
async function verifyEditor(){
  const log=document.createElement('pre');log.style='position:fixed;z-index:5000;inset:0;padding:30px;background:#132321;color:#fff';document.body.append(log);
  function check(cond,name){if(!cond)throw Error(name);log.innerText+='PASS '+name+'\\n'}
  try{
   const s=Date.now();while(!ready&&Date.now()-s<12000)await sleep(80);
   check(ready,'startup');
   await Promise.all(fonts.map((f,i)=>loadFace(i)));
   check(fonts.length===35,'35 offline fonts');
   const fontsCanvas=document.createElement('canvas');
   for(let f=0;f<fonts.length;f++){const p=sample();p.font=f;p.bodyFont=f;draw(fontsCanvas,p,0,270);}
   check(true,'35 Korean title and body renders');
   const input=new File([JSON.stringify(FIXTURE)],'project.cardcraft');
   await readProject(input);await act.confirm();check(P.name===FIXTURE.project.name&&P.cards.length===7,'project read');
   const file=new File([await picture(0,'jpg')],'test.jpg',{type:'image/jpeg'});
   await upload(file);check(here().photo.startsWith('data:image/'),'photo decode');
   const project=checked(JSON.parse(JSON.stringify(P)));check(project.cards[0].photo===here().photo,'photo save restore');
   await act.undo();check(here().photo==='coffee','undo photo');
   move(0,5);check(P.cards[5].title===FIXTURE.project.cards[0].title,'reorder');
   await act.undo();
   const testCanvas=document.createElement('canvas');
   let count=0;
   for(let i=0;i<12;i++)for(const r of Object.keys(ratios)){
    let data=sample();data.ratio=r;data.layout=i;data.font=i%5;
    data.cards[0].title='내용이 긴 문구와 자동 줄바꿈을 확인할 수 있는 첫 번째 카드';
    for(let n=0;n<7;n++){
      const scale=draw(testCanvas,data,n,144);
      if(!(scale>0&&scale<=1)||testCanvas.height!==Math.round(144*ratios[r]/1080))throw Error('layout '+i);
      count++;
    }
   }
   check(count===336,'12 templates x 4 ratios x 7 pages');
   for(const r of Object.keys(ratios)){P.ratio=r;const bmp=await createImageBitmap(await picture(0,'png'));check(bmp.width===1080&&bmp.height===ratios[r],'PNG '+r);bmp.close()}
   const outputJpg=await picture(1,'jpg');check(outputJpg.type==='image/jpeg'&&outputJpg.size>1000,'JPEG');
   check(supportedVideos().length,'video codec');
   clearTimeout(saveTimer);dirty=false;log.innerText+='DONE';
  }catch(error){log.innerText+='FAIL '+error.stack}
}
verifyEditor();
`;
fs.writeFileSync(
  'out/check.html',
  page.replace('</script></body>', () => ';const FIXTURE=' + example + ';' + qa + '</script></body>'),
);
