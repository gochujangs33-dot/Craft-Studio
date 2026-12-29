function fileName() {
  return P.name.trim().replace(/[\\/?*:|"<>\x00-\x1f]/g, '-') || 'CardCraft';
}
function download(blob, name) {
  if (!blob?.size) throw Error('파일을 만들지 못했습니다.');
  const a = document.createElement('a'),
    url = URL.createObjectURL(blob);
  a.href = url;
  a.download = name;
  document.body.append(a);
  a.click();
  a.remove();
  setTimeout(() => URL.revokeObjectURL(url), 60000);
}
function projectSave() {
  download(
    new Blob([JSON.stringify({ format: 'CardCraft', version: 1, project: P, index: idx })], {
      type: 'application/json',
    }),
    fileName() + '.cardcraft',
  );
  closeDialog();
  toast('편집 가능한 프로젝트를 저장했습니다.');
}
async function readProject(file) {
  if (!file) return;
  if (file.size > 120e6) throw Error('120MB 이하의 프로젝트를 선택하세요.');
  let data;
  try {
    data = JSON.parse(await file.text());
  } catch {
    throw Error('프로젝트 파일을 읽을 수 없습니다.');
  }
  if (data.format !== 'CardCraft' || data.version !== 1)
    throw Error('CardCraft 프로젝트 파일을 선택하세요.');
  const next = checked(data.project);
  await Promise.all([loadFace(next.font),loadFace(next.bodyFont)]);
  await Promise.all([...new Set(next.cards.map((c) => c.photo).filter(Boolean))].map(decodePhoto));
  ask(
    '프로젝트 열기',
    next.name + ' · ' + next.cards.length + '장을 엽니다. 지금 작업은 실행 취소로 되돌릴 수 있어요.',
    '열기',
    () => {
      remember();
      P = next;
      idx = clamp(Number.isInteger(data.index) ? data.index : 0, 0, P.cards.length - 1);
      zoom = 1;
      refresh();
    },
  );
}
$('#projectFile').onchange = (e) => {
  readProject(e.target.files[0]).catch(report);
  e.target.value = '';
};
function menuRow(a, ic, label, sub = '') {
  return (
    '<button class="item" data-a="' +
    a +
    '" data-i="' +
    ic +
    '">' +
    label +
    '<small>' +
    sub +
    '</small></button>'
  );
}
function previewMove(by) {
  previewIndex = (previewIndex + by + P.cards.length) % P.cards.length;
  draw($('#big'), P, previewIndex);
  $('#bigNum').textContent = pad(previewIndex + 1) + ' / ' + pad(P.cards.length);
}
$('#modal').addEventListener('close', () => {
  if (!$('#modal').open) {
    clearInterval(auto);
    auto = 0;
  }
});
$('#modal').addEventListener('click', (e) => {
  if (e.target === $('#modal') && !busy) {
    const r = e.target.getBoundingClientRect();
    if (e.clientX < r.left || e.clientY < r.top || e.clientX > r.right || e.clientY > r.bottom)
      closeDialog();
  }
});
function pasteDialog() {
  dialog(
    '원고로 카드 만들기',
    '<p>빈 줄로 카드를 구분하세요. 각 묶음의 첫 줄은 제목, 나머지는 본문이 됩니다. 빈 줄이 없으면 한 줄에 한 장씩 만들어요.</p><textarea rows="9" id="raw" maxlength="13000" placeholder="우리 가게 소식&#10;이번 주의 새 메뉴를 소개합니다.&#10;&#10;첫 번째 메뉴&#10;고소한 아몬드 라떼"></textarea><p class="hint" id="rawCount">최대 30장 · 적용 후 실행 취소 가능</p><div class="dialogFoot"><button class="outlined" data-a="close">취소</button><button class="primary" data-a="applyText" disabled>카드로 변환</button></div>',
  );
  $('#raw').oninput = () => {
    try {
      let n = splitScript($('#raw').value).length;
      $('#rawCount').textContent = '현재 카드를 새 원고 ' + n + '장으로 교체합니다.';
      actionButton('applyText').disabled = false;
    } catch (e) {
      $('#rawCount').textContent = e.message;
      actionButton('applyText').disabled = true;
    }
  };
  $('#raw').focus();
}
const sleep = (n) => new Promise((ok) => setTimeout(ok, n));
let busy = false,
  cancelled = false;
$('#modal').oncancel = (e) => {
  if (busy) e.preventDefault();
};
const supportedVideos = () =>
  typeof MediaRecorder === 'undefined' || !HTMLCanvasElement.prototype.captureStream
    ? []
    : ['video/mp4;codecs=avc1.420028', 'video/mp4', 'video/webm;codecs=vp9', 'video/webm'].filter((t) =>
        MediaRecorder.isTypeSupported(t),
      );
async function picture(i, fmt) {
  const canvas = document.createElement('canvas');
  draw(canvas, P, i);
  return new Promise((ok, no) =>
    canvas.toBlob(
      (b) => (b ? ok(b) : no(Error('이미지 생성 오류'))),
      fmt === 'jpg' ? 'image/jpeg' : 'image/png',
      0.96,
    ),
  );
}
function progress(msg, n) {
  $('#working').textContent = msg;
  $('#prog').value = n;
}
async function recordSlides(seconds) {
  const mime = supportedVideos()[0];
  if (!mime) throw Error('이 브라우저에서는 동영상 내보내기를 지원하지 않습니다.');
  const canvas = document.createElement('canvas');
  draw(canvas, P, 0);
  const g = canvas.getContext('2d'),
    stream = canvas.captureStream(24),
    chunks = [];
  let recorder;
  try {
    recorder = new MediaRecorder(stream, { mimeType: mime, videoBitsPerSecond: 6500000 });
    const done = new Promise((ok, no) => {
      recorder.ondataavailable = (e) => {
        if (e.data.size) chunks.push(e.data);
      };
      recorder.onstop = ok;
      recorder.onerror = () => no(Error('동영상 인코딩에 실패했습니다.'));
    });
    recorder.start();
    const frame = document.createElement('canvas');
    for (let i = 0; i < P.cards.length && !cancelled; i++) {
      draw(frame, P, i);
      const now = performance.now();
      do {
        const f = (performance.now() - now) / (1000 * seconds);
        g.save();
        g.resetTransform();
        g.globalAlpha = i && f < 0.11 ? 0.32 + f * 5 : 1;
        g.drawImage(frame, 0, 0);
        g.restore();
        progress(
          i + 1 + ' / ' + P.cards.length + '장 · 이 창을 유지해 주세요.',
          (i + f) / P.cards.length,
        );
        await sleep(40);
      } while (!cancelled && performance.now() - now < 1000 * seconds);
    }
    if (recorder.state !== 'inactive') recorder.stop();
    await done;
    if (!cancelled)
      download(
        new Blob(chunks, { type: mime.split(';')[0] }),
        fileName() + (mime.includes('mp4') ? '.mp4' : '.webm'),
      );
  } finally {
    stream.getTracks().forEach((t) => t.stop());
  }
}
async function output(kind) {
  if (busy) return;
  const fmt = $('#zipFormat')?.value || 'png',
    seconds = Number($('#seconds')?.value || 3);
  cancelled = false;
  busy = true;
  dialog(
    '파일 만들기',
    '<p id="working">준비 중입니다…</p><br><progress id="prog" max="1" value="0"></progress><div class="dialogFoot"><button data-a="stop" class="outlined">취소</button></div>',
  );
  actionButton('close').hidden = true;
  try {
    await document.fonts.ready;
    if (kind === 'video') await recordSlides(seconds);
    else if (kind === 'zip') {
      const files = {};
      for (let i = 0; i < P.cards.length && !cancelled; i++) {
        progress(i + 1 + ' / ' + P.cards.length + '장 변환 중', i / P.cards.length);
        files['card-' + pad(i + 1) + '.' + fmt] = new Uint8Array(
          await (await picture(i, fmt)).arrayBuffer(),
        );
        await sleep(10);
      }
      if (!cancelled) {
        progress('파일을 묶고 있어요', 1);
        download(
          new Blob([fflate.zipSync(files, { level: 0 })], { type: 'application/zip' }),
          fileName() + '.zip',
        );
      }
    } else {
      const image = await picture(idx, kind);
      if (!cancelled) download(image, fileName() + '-' + pad(idx + 1) + '.' + kind);
    }
    toast(cancelled ? '내보내기를 취소했습니다.' : '파일을 만들었습니다. 다운로드 폴더를 확인하세요.');
  } finally {
    busy = false;
    closeDialog();
  }
}
Object.assign(act, {
  file: () =>
    dialog(
      '프로젝트',
      menuRow('rename', 'pencil', '이름 변경', safe(P.name.slice(0, 16))) +
        menuRow('projectSave', 'save', '프로젝트 저장', 'Ctrl + S') +
        menuRow('open', 'folder-open', '프로젝트 열기', '.cardcraft') +
        menuRow('new', 'file-plus-2', '새로 만들기') +
        '<hr>' +
        menuRow('tour', 'circle-play', '제작 과정 시연') +
        menuRow('help', 'circle-help', '사용 가이드') +
        menuRow('licenses', 'info', '라이선스 및 출처'),
    ),
  rename: () =>
    dialog(
      '이름 변경',
      '<input id="rename" maxlength="64" value="' +
        safe(P.name) +
        '"><div class="dialogFoot"><button data-a="applyName" class="primary">적용</button></div>',
    ),
  applyName: () => {
    remember();
    P.name = $('#rename').value.trim() || '제목 없는 카드뉴스';
    sync();
    closeDialog();
  },
  projectSave,
  open: () => $('#projectFile').click(),
  new: () =>
    ask(
      '새 프로젝트',
      '현재 카드가 초기화됩니다. 계속 보관할 작업은 파일로 먼저 저장하세요.',
      '새로 만들기',
      () => {
        remember();
        P = sample();
        P.example = -1;
        P.name = '제목 없는 카드뉴스';
        P.cards = [makeCard(['새 이야기', '제목을 입력하세요'])];
        P.brand = '';
        idx = 0;
        zoom = 1;
        refresh();
      },
    ),
  paste: pasteDialog,
  applyText: () => {
    const cards = splitScript($('#raw').value);
    remember();
    P.cards = cards;
    P.name = cards[0].title.slice(0, 38);
    P.example = -1;
    idx = 0;
    refresh();
    closeDialog();
    drawerClose();
  },
  preview: () => {
    dialog(
      '미리보기',
      '<canvas id="big"></canvas><div class="bar"><button data-a="bigPrev" title="이전" data-i="chevron-left"></button><span id="bigNum"></span><button data-a="bigNext" title="다음" data-i="chevron-right"></button><button data-a="play" title="자동 재생" data-i="play"></button><button class="primary" data-a="exportFromPreview" data-i="download">내보내기</button></div>',
      'preview',
    );
    previewIndex = idx;
    previewMove(0);
    let start;
    $('#big').ontouchstart = (e) => (start = e.touches[0].clientX);
    $('#big').ontouchend = (e) => {
      const delta = e.changedTouches[0].clientX - start;
      if (Math.abs(delta) > 40) previewMove(delta > 0 ? -1 : 1);
    };
  },
  bigPrev: () => previewMove(-1),
  bigNext: () => previewMove(1),
  play: () => {
    if (auto) {
      clearInterval(auto);
      auto = 0;
    } else auto = setInterval(() => previewMove(1), 2600);
    actionButton('play').innerHTML = icon(auto ? 'pause' : 'play');
    actionButton('play').title = auto ? '일시 정지' : '자동 재생';
  },
  exportFromPreview: () => {
    go(previewIndex);
    act.export();
  },
  export: () => {
    const type = supportedVideos()[0],
      n = P.cards.length;
    dialog(
      '내보내기',
      '<p>' +
        safe(P.name) +
        ' · 1080 × ' +
        ratios[P.ratio] +
        ' px</p><h3>현재 카드 · ' +
        (idx + 1) +
        '장</h3><div class="pair"><button class="outlined" data-a="png">PNG 저장</button><button class="outlined" data-a="jpg">JPG 저장</button></div><hr><h3>전체 ' +
        n +
        '장 · 이미지 묶음</h3><div class="pair"><select id="zipFormat" aria-label="저장 형식"><option value="png">PNG</option><option value="jpg">JPG</option></select><button class="primary" data-i="download" data-a="zip">' +
        n +
        '장 ZIP 저장</button></div><hr><h3>슬라이드 영상 · 무음</h3>' +
        (type
          ? '<div class="pair"><select id="seconds" aria-label="카드당 재생 시간">' +
            [1, 2, 3, 4, 5]
              .map(
                (t) =>
                  '<option value="' +
                  t +
                  '" ' +
                  (t === 3 ? 'selected' : '') +
                  '>한 장당 ' +
                  t +
                  '초</option>',
              )
              .join('') +
            '</select><button class="outlined" data-a="video" data-i="video">' +
            (type.includes('mp4') ? 'MP4' : 'WebM') +
            ' 저장</button></div><p class="hint">영상 길이만큼 시간이 필요합니다. 완료될 때까지 창을 유지하세요.</p>'
          : '<p>현재 브라우저에서 영상 저장을 지원하지 않습니다.</p>') +
        '<hr>' +
        menuRow('projectSave', 'save', '편집용 프로젝트 저장', '.cardcraft'),
    );
  },
  zip: () => output('zip'),
  png: () => output('png'),
  jpg: () => output('jpg'),
  video: () => output('video'),
  stop: () => {
    cancelled = true;
  },
  help: () =>
    dialog(
      'CardCraft 사용 가이드',
      '<h3>01　카드 만들기</h3><p>예시 주제를 선택하거나 원고를 붙여 넣어 1~30장을 만드세요. 카드에서 글자나 사진을 누르면 해당 항목을 편집할 수 있어요.</p><h3>02　디자인과 사진</h3><p>템플릿, 색상, 비율은 전체에 적용됩니다. 사진은 카드마다 다르게 넣을 수 있습니다. 사진 탭에서 확대와 위치를 조정하세요.</p><h3>03　순서와 저장</h3><p>아래 카드를 끌거나 화살표로 이동하세요. Ctrl+Z는 실행 취소, Ctrl+S는 프로젝트 저장입니다. Mac은 ⌘를 사용하세요.</p><h3>04　안전한 보관</h3><p>마지막 작업 하나를 이 브라우저에 저장합니다. 다른 기기에서 작업하거나 브라우저 데이터를 지우기 전에 파일로 저장하세요. 사진과 원고는 서버로 전송되지 않습니다.</p><div class="dialogFoot"><button class="primary" data-a="close">확인</button></div>',
    ),
  licenses: () => dialog('CardCraft · Apache-2.0 및 외부 구성요소', '<pre>' + safe(NOTICES) + '</pre>', 'browse'),
});
async function start() {
  config();
  tint('불러오는 중', 'hard-drive');
  try {
    const last = await connect();
    if (last) {
      P = checked(last.project);
      idx = clamp(last.index || 0, 0, P.cards.length - 1);
    }
    tint(last ? '자동 저장됨' : '자동 저장 켜짐');
  } catch {
    tint('파일 저장 권장', 'info');
  }
  await decodePhoto('coffee');
  await loadAssets();
  refresh();
  ready = true;
}
start().catch(report);
