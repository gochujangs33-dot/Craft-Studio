// Each font is embedded. The browser only needs to decode a face for preview or use.
const loadFace = async (i) => {
  const matches = await document.fonts.load(FONT_CATALOG[i][3] + ' 32px "' + fonts[i] + '"', '가나다 한글 A123');
  if (!matches.length) throw Error(FONT_CATALOG[i][1] + ' 글꼴을 불러오지 못했습니다.');
};
function styleFace(el, i) {
  el.style.fontFamily = '"' + fonts[i] + '", Pretendard, sans-serif';
  el.style.fontWeight = i === 0 ? 650 : FONT_CATALOG[i][3];
}
function syncFonts() {
  for (const [node, index, control] of [
    ['#titleFontName', P.font, 'weight'], ['#bodyFontName', P.bodyFont, 'bodyWeight']
  ]) {
    const el = $(node);
    el.textContent = FONT_CATALOG[index][1];
    styleFace(el,index);
    const slider = $('#r_' + control);
    slider.disabled = index !== 0;
    slider.closest('.range').hidden = slider.disabled;
  }
}
function browseFonts(key) {
  const heading=key==='font';
  const sampleText=(heading ? here().title || here().accent : here().body).trim().replace(/\s+/g,' ').slice(0,30) || '우리의 일상을 기록하는 시간';
  const groups = ['전체', ...new Set(FONT_CATALOG.map(f=>f[2]))];
  dialog((heading?'제목':'본문')+' 글꼴 선택',
    '<input type="search" id="typeQuery" placeholder="글꼴 이름 검색" aria-label="글꼴 검색" autocomplete="off">'+
    '<div class="seg" id="typeTabs">'+groups.map(g=>'<button type="button">'+g+'</button>').join('')+'</div>'+
    '<div id="typeList"></div><div class="hint">현재 카드의 문구로 미리 봅니다. 선택하면 전체 카드에 적용됩니다.</div>', 'font-browser');
  let group=0;
  const list=$('#typeList'), search=$('#typeQuery');
  function updateList(){
    $$('#typeTabs button').forEach((b,i)=>b.classList.toggle('on',i===group));
    const q=search.value.toLowerCase().replace(/[-\s]/g,'');
    list.replaceChildren();
    FONT_CATALOG.forEach(([id,name,category],i)=>{
      if(group && category!==groups[group])return;
      if(!(name+id).toLowerCase().replace(/[-\s]/g,'').includes(q))return;
      const row=document.createElement('button');
      row.className='typeRow'+(i===P[key]?' chosen':'');
      row.setAttribute('aria-pressed',String(i===P[key]));
      row.setAttribute('aria-label',name);
      const title=document.createElement('span'), sample=document.createElement('span');
      title.textContent=name+'  ·  '+category; sample.textContent=sampleText;
      styleFace(sample,i);
      row.append(title,sample);
      if(i===P[key])row.insertAdjacentHTML('beforeend',icon('check'));
      row.onclick=async()=>{
        try{
          await loadFace(i);
          if(!row.isConnected || !$('#modal').open)return;
          if(P[key]!==i){remember();P[key]=i;sync();repaint(true)}
          closeDialog();
        }catch(err){report(err)}
      };
      list.append(row);
    });
    if(!list.children.length)list.textContent='검색 결과가 없습니다.';
    list.scrollTop=0;
  }
  $$('#typeTabs button').forEach((b,i)=>b.onclick=()=>{group=i;updateList()});
  search.oninput=updateList;
  updateList();
}
act.chooseTitle=()=>browseFonts('font');
act.chooseBody=()=>browseFonts('bodyFont');
