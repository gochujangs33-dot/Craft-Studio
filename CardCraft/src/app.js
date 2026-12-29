let undo = [],
  redo = [],
  zoom = 1,
  activeTab = 'text',
  lastAction = '',
  lastAt = 0,
  toastTimer,
  dirty = false,
  saveTimer,
  db,
  saving = 0,
  dragFrom = -1,
  confirmAction,
  previewIndex = 0,
  auto,
  ready = false;
const fields = Object.keys(sizes);
const mobile = () => matchMedia('(max-width:1010px)').matches;
const actionButton = (a) => document.querySelector('button[data-a="' + a + '"]');
function toast(message) {
  const el = $('#toast');
  clearTimeout(toastTimer);
  el.textContent = message;
  el.hidden = false;
  toastTimer = setTimeout(() => (el.hidden = true), 3100);
}
function dialog(title, body, kind = '') {
  const d = $('#modal');
  clearInterval(auto);
  d.className = kind;
  d.innerHTML =
    '<div class="bar"><h2>' +
    safe(title) +
    '</h2><button title="닫기" data-i="x" data-a="close"></button></div>' +
    body;
  mark(d);
  if (!d.open) d.showModal();
  d.scrollTop = 0;
}
function closeDialog() {
  clearInterval(auto);
  $('#modal').close();
}
function ask(title, text, ok, fn) {
  confirmAction = fn;
  dialog(
    title,
    '<p>' +
      safe(text) +
      '</p><div class="dialogFoot"><button class="outlined" data-a="close">취소</button><button class="primary" data-a="confirm">' +
      safe(ok) +
      '</button></div>',
  );
}
function tint(msg, ico = 'cloud-check') {
  $('#saved').innerHTML = icon(ico) + safe(msg);
  $('#saved').title = '현재 브라우저의 이 기기에 저장됩니다.';
}
function connect() {
  return new Promise((ok, fail) => {
    const r = indexedDB.open('CardCraftLocal1', 1);
    r.onupgradeneeded = () => r.result.createObjectStore('drafts');
    r.onerror = () => fail(r.error);
    r.onsuccess = () => {
      db = r.result;
      const q = db.transaction('drafts').objectStore('drafts').get('last');
      q.onerror = () => fail(q.error);
      q.onsuccess = () => ok(q.result);
    };
  });
}
function persist() {
  clearTimeout(saveTimer);
  const n = ++saving;
  function fail() {
    if (n === saving) {
      tint('파일 저장 필요', 'info');
      toast('저장 공간을 확인하거나 프로젝트를 파일로 저장하세요.');
    }
  }
  if (!db) {
    tint('파일 저장 필요', 'info');
    return;
  }
  try {
    let tx = db.transaction('drafts', 'readwrite');
    tx.objectStore('drafts').put({ project: P, index: idx }, 'last');
    tx.oncomplete = () => {
      if (n === saving) {
        tint('자동 저장됨');
        dirty = false;
      }
    };
    tx.onabort = fail;
  } catch {
    fail();
  }
}
function schedule() {
  dirty = true;
  saving++;
  clearTimeout(saveTimer);
  tint('저장 중', 'hard-drive');
  saveTimer = setTimeout(persist, 400);
}
document.addEventListener('visibilitychange', () => {
  if (document.hidden && dirty) persist();
});
window.addEventListener('beforeunload', (e) => {
  if (dirty) {
    if (db) persist();
    else {
      e.preventDefault();
      e.returnValue = '';
    }
  }
});
function remember(key = '') {
  const now = Date.now();
  if (!key || key !== lastAction || now - lastAt > 900) {
    undo.push([clone(P), idx]);
    if (undo.length > 46) undo.shift();
  }
  lastAction = key;
  lastAt = now;
  redo = [];
  schedule();
}
function historyUI() {
  for (let [a, off] of [
    ['undo', !undo.length],
    ['redo', !redo.length],
    ['moveLeft', idx === 0],
    ['moveRight', idx === P.cards.length - 1],
    ['prev', idx === 0],
    ['next', idx === P.cards.length - 1],
    ['delete', P.cards.length === 1],
    ['add', P.cards.length >= 30],
    ['copy', P.cards.length >= 30],
  ])
    actionButton(a).disabled = off;
}
async function rewind(a, b) {
  if (!a.length) return;
  b.push([clone(P), idx]);
  [P, idx] = a.pop();
  lastAction = '';
  schedule();
  await loadAssets();
  refresh();
}
const ranges = (keys, src = 'setting') =>
  keys
    .split(' ')
    .map((k) => {
      const [label, min, max, step, unit] = rangeSpecs[k];
      return (
        '<div class="range"><div class="line"><label for="r_' +
        k +
        '">' +
        label +
        '</label><output></output></div><input type="range" id="r_' +
        k +
        '" min="' +
        min +
        '" max="' +
        max +
        '" step="' +
        step +
        '" data-' +
        src +
        '="' +
        k +
        '"></div>'
      );
    })
    .join('');
function selector(k, label, options) {
  return (
    '<label class="caption" for="s_' +
    k +
    '">' +
    label +
    '</label><select id="s_' +
    k +
    '" data-setting="' +
    k +
    '">' +
    options.map((v, i) => '<option value="' + i + '">' + v + '</option>').join('') +
    '</select>'
  );
}
function config() {
  mark(document);
  $('#examples').innerHTML = examples
    .map((e, i) => '<button data-example="' + i + '">' + e[0] + '</button>')
    .join('');
  $('#ratio').innerHTML = Object.entries(ratios)
    .map(([r, h]) => '<option value="' + r + '">' + r + '　1080 × ' + h + '</option>')
    .join('');
  $('#fontCount').textContent = '무료 한글 글꼴 '+fonts.length+'종';
  $('#photoControls').innerHTML = ranges('zoom x y shade', 'photo');
  $('#coffee').style.backgroundImage = 'url("' + PHOTO + '")';
  $('#options').innerHTML =
    '<h2>세부 설정</h2><br><h3>색상</h3>' +
    ['바탕', '제목', '포인트', '보조색', '본문']
      .map(
        (s, i) =>
          '<label class="colorrow"><input type="color" data-color="' +
          i +
          '">' +
          s +
          '<code></code></label>',
      )
      .join('') +
    '<hr><h3>글자</h3>' +
    selector('align', '정렬', ['왼쪽', '가운데', '오른쪽']) +
    ranges('heading bodySize weight bodyWeight tracking leading') +
    '<hr><h3>모양과 여백</h3>' +
    selector('pattern', '배경 패턴', ['단색', '점', '모눈', '빗금']) +
    ranges('margin radius offset') +
    '<hr><h3>계정과 장식</h3>' +
    selector('brandPos', '계정 위치', ['왼쪽', '가운데', '오른쪽']) +
    '<label class="toggle">쪽 번호<input data-setting="numbers" type="checkbox"></label><label class="toggle">장식 요소<input data-setting="decorate" type="checkbox"></label>';
}
function styleList(box, all = false) {
  const ids = all ? layouts.map((_, i) => i) : [0, 1, 2, 3, 4, ...(P.layout > 5 ? [P.layout] : [5])];
  box.innerHTML = ids
    .map(
      (i) =>
        '<button data-look="' +
        i +
        '" class="' +
        (i === P.layout ? 'on' : '') +
        '"><canvas></canvas>' +
        layouts[i] +
        '</button>',
    )
    .join('');
  box.querySelectorAll('button').forEach((b) => {
    let l = +b.dataset.look,
      ex = sample();
    ex.layout = l;
    ex.colors = palettes[themes[l]].slice(1);
    ex.cards[0] = makeCard(
      ['GUIDE', '일상의', '작은 변화', '오늘부터 시작하는 습관'],
      [0, 2, 4, 9, 11].includes(l) ? 'coffee' : '',
    );
    ex.heading = 128;
    draw(b.querySelector('canvas'), ex, 0, 280);
  });
}
function paletteList(box, all = false) {
  const ids = all ? palettes.map((_, i) => i) : [0, 1, 2, ...(P.palette > 3 ? [P.palette] : [3])];
  box.innerHTML = ids
    .map(
      (i) =>
        '<button data-palette="' +
        i +
        '" class="pal ' +
        (P.palette === i ? 'on' : '') +
        '"><b>' +
        palettes[i][0] +
        '</b><span class="colors">' +
        palettes[i]
          .slice(1)
          .map((c) => '<i style="background:' + c + '"></i>')
          .join('') +
        '</span>' +
        (P.palette === i ? icon('check') : '<span style="width:14px"></span>') +
        '</button>',
    )
    .join('');
}
function sync() {
  syncFonts();
  $$('#examples button').forEach((b) => b.classList.toggle('on', +b.dataset.example === P.example));
  for (let k of fields) {
    let el = $('#' + k);
    if (el.value !== here()[k]) el.value = here()[k];
    $('#' + k + 'Len').textContent = el.value.length + ' / ' + sizes[k];
  }
  if ($('#name').value !== P.name) $('#name').value = P.name;
  $('#name').style.width =
    clamp(
      [...P.name].reduce((w, c) => w + (c.charCodeAt(0) > 255 ? 14 : 8), 17),
      62,
      330,
    ) + 'px';
  $$('[data-setting],[data-photo]').forEach((el) => {
    let key = el.dataset.setting || el.dataset.photo,
      val = el.hasAttribute('data-photo') ? here()[key] : P[key];
    if (el.type === 'checkbox') el.checked = val;
    else if (el.value !== String(val)) el.value = val;
    if (el.type === 'range') el.parentNode.querySelector('output').textContent = val + rangeSpecs[key][4];
  });
  $$('[data-color]').forEach((el) => {
    const col = P.colors[el.dataset.color];
    el.value = col;
    el.parentNode.querySelector('code').textContent = col.toUpperCase();
  });
  $('#pageCount').textContent = (idx ? '카드 ' + (idx + 1) : '표지') + ' / ' + P.cards.length;
  $('#position').textContent = pad(idx + 1) + ' / ' + pad(P.cards.length);
  historyUI();
}
function photoPane() {
  const image = here().photo;
  $('#drop').replaceChildren();
  if (image) {
    let im = document.createElement('img');
    im.src = image === 'coffee' ? PHOTO : image;
    im.alt = '선택한 카드의 사진';
    $('#drop').append(im);
  }
  $('#drop').insertAdjacentHTML(
    'beforeend',
    icon('image-plus') + '<span>' + (image ? '사진 교체' : '클릭하거나 사진을 끌어 놓으세요') + '</span>',
  );
  actionButton('removePhoto').disabled = !image;
  $('#photoControls').hidden = !image;
}
function fit() {
  const v = $('#viewport'),
    m = matchMedia('(max-width:620px)').matches ? 38 : Math.min(138, Math.max(92, v.clientWidth * 0.19));
  let k =
    Math.max(
      0.08,
      Math.min((v.clientWidth - m) / 1080, (v.clientHeight - (mobile() ? 22 : 36)) / ratios[P.ratio]),
    ) * zoom;
  $('#sheet').style.width = Math.floor(1080 * k) + 'px';
  $('#sheet').style.height = Math.floor(ratios[P.ratio] * k) + 'px';
  $('#scale').textContent = Math.round(zoom * 100) + '%';
}
function repaint(whole = false) {
  const scale = draw($('#canvas'), P, idx);
  $('#fitHint').textContent =
    scale < 0.99
      ? '카드에 맞게 글자를 ' + Math.round(scale * 100) + '%로 조절했어요.'
      : '글자 수에 맞춰 크기가 자동 조절됩니다.';
  $$('#film canvas').forEach((el, i) => {
    if (whole || i === idx) draw(el, P, i, 180);
  });
}
function film() {
  $('#film').innerHTML = P.cards
    .map(
      (c, i) =>
        '<button draggable="true" data-page="' +
        i +
        '" title="' +
        safe(i + 1 + '장 ' + c.title.replaceAll('\n', ' ') + ' · 드래그로 순서 변경') +
        '" class="' +
        (i === idx ? 'active' : '') +
        '"><canvas></canvas><em>' +
        (i + 1) +
        '</em></button>',
    )
    .join('');
  focusThumb();
}
function focusThumb() {
  const cur = $('#film .active'),
    bar = $('#film');
  if (!cur) return;
  const l = cur.getBoundingClientRect(),
    r = bar.getBoundingClientRect();
  if (l.right > r.right - 4) bar.scrollLeft += l.right - r.right + 10;
  else if (l.left < r.left + 4) bar.scrollLeft += l.left - r.left - 10;
}
function refresh() {
  sync();
  photoPane();
  styleList($('#styles'));
  paletteList($('#palettes'));
  film();
  fit();
  repaint(true);
  focusThumb();
}
function go(i) {
  idx = clamp(i, 0, P.cards.length - 1);
  lastAction = '';
  $$('#film button').forEach((b, n) => b.classList.toggle('active', n === idx));
  sync();
  photoPane();
  repaint();
  focusThumb();
  if (zoom === 1 && !matchMedia('(prefers-reduced-motion:reduce)').matches)
    $('#sheet').animate(
      [
        { opacity: 0.65, transform: 'translateY(4px)' },
        { opacity: 1, transform: 'none' },
      ],
      { duration: 170 },
    );
}
function move(a, b) {
  if (b < 0 || b >= P.cards.length || a === b) return;
  remember();
  P.cards.splice(b, 0, ...P.cards.splice(a, 1));
  idx = b;
  refresh();
}
function add(duplicate = false) {
  if (P.cards.length === 30) return toast('최대 30장까지 만들 수 있습니다.');
  remember();
  const n = duplicate
    ? clone(here())
    : makeCard(['POINT ' + pad(idx + 1), '새 카드 제목', '', '내용을 적어 주세요.']);
  P.cards.splice(++idx, 0, n);
  refresh();
  if (!duplicate) {
    if (!mobile() || !$('#content').classList.contains('show') || activeTab !== 'text') panel('text');
    $('#title').focus();
    $('#title').select();
  }
}
function drawerClose() {
  $$('aside,#mobile button').forEach((el) => el.classList.remove('show', 'on'));
  $('#scrim').hidden = true;
}
function panel(key) {
  const left = ['text', 'photo'].includes(key),
    container = left ? $('#content') : $('#design');
  if (mobile()) {
    const off = container.classList.contains('show') && activeTab === key;
    drawerClose();
    if (off) return;
    container.classList.add('show');
    $('#scrim').hidden = false;
    $('#mobile [data-a="' + key + '"]').classList.add('on');
  }
  activeTab = key;
  container
    .querySelectorAll('.tabs button')
    .forEach((b) => b.classList.toggle('on', b.dataset.a === key));
  container.querySelector('.scroll').scrollTop = 0;
  if (left) {
    $('#textFields').hidden = key !== 'text';
    $('#photos').hidden = key !== 'photo';
    photoPane();
  } else {
    $('#looks').hidden = key !== 'design';
    $('#details').hidden = key !== 'detail';
  }
}
function applyPhoto(key) {
  remember();
  Object.assign(here(), photoSettings, { photo: key });
  if (key && ![0, 2, 4, 5, 7, 9, 11].includes(P.layout)) toast('사진을 적용했습니다.');
  refresh();
}
async function upload(file) {
  if (!file) return;
  if (!/^image\/(png|jpeg|webp)$/.test(file.type) || file.size > 20000000)
    throw Error('20MB 이하의 PNG, JPG, WebP 사진을 선택하세요.');
  const before = here(),
    src = await createImageBitmap(file),
    a = Math.min(1, 2200 / Math.max(src.width, src.height));
  const cvs = document.createElement('canvas');
  cvs.width = Math.max(1, Math.round(src.width * a));
  cvs.height = Math.max(1, Math.round(src.height * a));
  cvs.getContext('2d').drawImage(src, 0, 0, cvs.width, cvs.height);
  src.close();
  const key = cvs.toDataURL('image/webp', 0.91);
  await decodePhoto(key);
  if (here() === before) applyPhoto(key);
}
function theme(i) {
  P.palette = i;
  P.colors = palettes[i].slice(1);
}
const act = {
  text: () => panel('text'),
  photo: () => panel('photo'),
  design: () => panel('design'),
  detail: () => panel('detail'),
  upload: () => $('#photoFile').click(),
  removePhoto: () => applyPhoto(''),
  coffee: () => applyPhoto('coffee'),
  moveLeft: () => move(idx, idx - 1),
  moveRight: () => move(idx, idx + 1),
  add: () => add(),
  copy: () => add(true),
  delete: () =>
    ask(
      '카드를 삭제할까요?',
      idx + 1 + '번째 카드를 삭제합니다. 실행 취소로 되돌릴 수 있어요.',
      '삭제',
      () => {
        remember();
        P.cards.splice(idx, 1);
        idx = Math.min(idx, P.cards.length - 1);
        refresh();
      },
    ),
  undo: () => rewind(undo, redo),
  redo: () => rewind(redo, undo),
  prev: () => go(idx - 1),
  next: () => go(idx + 1),
  minus: () => {
    zoom = clamp(zoom - 0.1, 0.5, 2);
    fit();
  },
  plus: () => {
    zoom = clamp(zoom + 0.1, 0.5, 2);
    fit();
  },
  fit: () => {
    zoom = 1;
    fit();
  },
  allStyles: () => {
    dialog('템플릿 12종', '<div class="samples"></div>', 'browse');
    styleList($('#modal .samples'), true);
  },
  allPalettes: () => {
    dialog('컬러 팔레트 12종', '<div class="paletteList"></div>', 'browse');
    paletteList($('#modal .paletteList'), true);
  },
  reset: () => {
    remember();
    Object.assign(P, clone(defaultStyle));
    refresh();
  },
  confirm: () => {
    closeDialog();
    return confirmAction();
  },
  close: closeDialog,
};
function report(e) {
  console.error(e);
  if ($('#modal').open) closeDialog();
  toast(e.message || '처리하지 못했습니다. 다시 시도해 주세요.');
}
document.addEventListener('click', async (e) => {
  if (!ready) return;
  if (e.target.id === 'scrim') {
    drawerClose();
    return;
  }
  const b = e.target.closest('button');
  if (!b || b.disabled) return;
  let d = b.dataset;
  try {
    if (d.a) {
      await act[d.a]?.();
      return;
    }
    if (d.page != null) {
      go(+d.page);
      return;
    }
    if (d.look != null || d.palette != null) {
      remember();
      if (d.look != null) {
        P.layout = +d.look;
        theme(themes[P.layout]);
      } else theme(+d.palette);
      if ($('#modal').open) closeDialog();
      refresh();
      return;
    }
    if (d.example != null) {
      const i = +d.example;
      ask(
        '예시를 불러올까요?',
        examples[i][0] + ' 7장으로 교체합니다. 실행 취소로 기존 작업을 되돌릴 수 있어요.',
        '불러오기',
        () => {
          remember();
          P = sample(i);
          idx = 0;
          refresh();
        },
      );
    }
  } catch (err) {
    report(err);
  }
});
document.addEventListener('input', (e) => {
  const el = e.target,
    d = el.dataset;
  if (!ready || el.closest('dialog')) return;
  if (el.id === 'name') {
    remember('name');
    P.name = el.value;
    sync();
    return;
  }
  if ('field' in d) {
    remember(idx + el.id);
    here()[el.id] = el.value;
    sync();
    repaint();
    if (el.id === 'title')
      $('#film .active').title =
        idx + 1 + '장 ' + el.value.replaceAll('\n', ' ') + ' · 드래그로 순서 변경';
    return;
  }
  if (d.setting || d.photo || d.color != null) {
    const key = d.setting || d.photo;
    remember(key || 'color' + d.color);
    if (d.color != null) {
      P.palette = -1;
      P.colors[d.color] = el.value;
      paletteList($('#palettes'));
    } else
      (d.photo ? here() : P)[key] =
        el.type === 'checkbox'
          ? el.checked
          : ['brand', 'ratio'].includes(key)
            ? el.value
            : Number(el.value);
    if (key === 'ratio') {
      zoom = 1;
      fit();
    }
    sync();
    repaint(!d.photo);
  }
});
$('#name').onblur = () => {
  if (!P.name.trim()) {
    P.name = '제목 없는 카드뉴스';
    sync();
    schedule();
  }
};
$('#photoFile').onchange = (e) => {
  upload(e.target.files[0]).catch(report);
  e.target.value = '';
};
const isFile = (e) => [...e.dataTransfer.types].includes('Files');
document.addEventListener('dragover', (e) => {
  if (isFile(e)) {
    e.preventDefault();
    document.body.classList.add('drag');
  }
});
document.addEventListener('dragleave', (e) => {
  if (!e.relatedTarget) document.body.classList.remove('drag');
});
document.addEventListener('drop', (e) => {
  document.body.classList.remove('drag');
  if (!isFile(e)) return;
  e.preventDefault();
  if (!$('#modal').open) upload(e.dataTransfer.files[0]).catch(report);
});
const strip = $('#film');
strip.ondragstart = (e) => {
  dragFrom = +e.target.closest('button').dataset.page;
  e.dataTransfer.setData('text/plain', dragFrom);
};
strip.ondragover = (e) => {
  if (dragFrom >= 0) {
    e.preventDefault();
    strip.querySelector('.over')?.classList.remove('over');
    e.target.closest('button')?.classList.add('over');
  }
};
strip.ondrop = (e) => {
  if (dragFrom < 0) return;
  const b = e.target.closest('button');
  if (b) {
    e.preventDefault();
    move(dragFrom, +b.dataset.page);
  }
  dragFrom = -1;
};
document.addEventListener('dragend', () => {
  dragFrom = -1;
  strip.querySelector('.over')?.classList.remove('over');
});
function hit(e) {
  const r = $('#canvas').getBoundingClientRect(),
    x = ((e.clientX - r.left) * 1080) / r.width,
    y = ((e.clientY - r.top) * ratios[P.ratio]) / r.height;
  return [...hits].reverse().find((b) => x >= b.x && x <= b.x + b.w && y >= b.y && y <= b.y + b.h)?.key;
}
$('#canvas').onclick = (e) => {
  const k = hit(e);
  if (!k) return;
  panel(k === 'photo' ? 'photo' : 'text');
  if (k !== 'photo') {
    $('#' + k).focus();
    $('#' + k).select();
  }
};
let down = 0;
$('#canvas').ontouchstart = (e) => (down = e.touches[0].clientX);
$('#canvas').ontouchend = (e) => {
  let x = e.changedTouches[0].clientX - down;
  if (Math.abs(x) > 55) go(idx + (x > 0 ? -1 : 1));
};
document.addEventListener('keydown', (e) => {
  if ($('#modal').open) {
    if ($('#modal').classList.contains('preview') && ['ArrowLeft', 'ArrowRight'].includes(e.key)) {
      e.preventDefault();
      previewMove(e.key === 'ArrowLeft' ? -1 : 1);
    }
    return;
  }
  if (e.key === 'Escape') {
    drawerClose();
    return;
  }
  if ((e.ctrlKey || e.metaKey) && e.key.toLowerCase() === 's') {
    e.preventDefault();
    projectSave();
    return;
  }
  if (e.target.matches('input,textarea,select')) return;
  if (e.ctrlKey || e.metaKey) {
    const k = e.key.toLowerCase();
    if (['z', 'y', 'd'].includes(k)) {
      e.preventDefault();
      (k === 'd' ? act.copy : k === 'y' || e.shiftKey ? act.redo : act.undo)();
    }
  } else if (['ArrowLeft', 'ArrowRight'].includes(e.key)) {
    e.preventDefault();
    go(idx + (e.key === 'ArrowRight' ? 1 : -1));
  }
});
new ResizeObserver(fit).observe($('#viewport'));
window.addEventListener('resize', () => {
  if (!mobile()) drawerClose();
});
