const $ = (s) => document.querySelector(s),
  $$ = (s) => [...document.querySelectorAll(s)];
const icon = (n) =>
  '<svg class="ico" aria-hidden="true" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-linecap="round" stroke-linejoin="round">' +
  (ICONS[n] || '') +
  '</svg>';
const mark = (el) =>
  el.querySelectorAll('[data-i]').forEach((e) => {
    let n = e.dataset.i;
    if (e.tagName === 'I') {
      e.outerHTML = icon(n);
      return;
    }
    if (!e.textContent.trim()) {
      e.classList.add('iconOnly');
      if (e.title) e.setAttribute('aria-label', e.title);
    }
    e.insertAdjacentHTML('afterbegin', icon(n));
    e.removeAttribute('data-i');
  });
const safe = (s) =>
  String(s).replace(
    /[&<>"']/g,
    (c) => ({ '&': '&amp;', '<': '&lt;', '>': '&gt;', '"': '&quot;', "'": '&#39;' })[c],
  );
const clamp = (x, a, b) => Math.min(b, Math.max(a, x)),
  pad = (n) => ('0' + n).slice(-2),
  clone = (x) => structuredClone(x);
const layouts = [
  '매거진',
  '타이포',
  '무드',
  '네온',
  '폴라로이드',
  '그리드',
  '노트',
  '티켓',
  '포스터',
  '아치',
  '미니멀',
  '와이드',
];
const palettes = [
  ['포레스트', '#F7F4E8', '#13392D', '#F58A49', '#BBDC9A', '#415B4F'],
  ['코발트', '#EFF2FF', '#1E39C9', '#FF6A42', '#D2EF73', '#263E74'],
  ['오렌지', '#FFF2D7', '#442119', '#F36432', '#FFC67D', '#743E32'],
  ['라벤더', '#F0E9FF', '#392266', '#AF8AF2', '#FFCE99', '#5C4878'],
  ['라임', '#DBF899', '#112E29', '#58C6A1', '#FDFCEC', '#1C4638'],
  ['로즈', '#FFE2EA', '#5D2033', '#F77692', '#FFB96D', '#613143'],
  ['샌드', '#F3E1C6', '#34241E', '#C88658', '#EAC493', '#61432D'],
  ['블루밍', '#E6F9FA', '#134059', '#66C7F1', '#F9D566', '#17485B'],
  ['다크', '#171B21', '#F6F6F3', '#B3EE64', '#818BB6', '#E2E5EC'],
  ['모노', '#F5F4F1', '#161918', '#ADB5B3', '#E4DFDC', '#484E4E'],
  ['퍼플', '#5133A7', '#FAF5FF', '#DFEE6B', '#9A91F2', '#ECE5FF'],
  ['체리', '#BF2D35', '#FFF6E4', '#FFB8B3', '#F8CD7F', '#FFF1DE'],
];
const themes = [0, 1, 6, 8, 5, 4, 9, 2, 11, 3, 7, 10];
const ratios = { '4:5': 1350, '1:1': 1080, '3:4': 1440, '9:16': 1920 };
// Indices are persisted. Append new faces without changing existing IDs.
const fonts = FONT_CATALOG.map(([slug]) => slug === 'pretendard' ? 'Pretendard' : slug);
const sizes = { tag: 38, title: 100, accent: 55, body: 320 };
const examples = [
  [
    '홈카페',
    '홈카페 가이드',
    '@slowcoffee',
    [
      ['홈카페 노트', '우리 집 커피가', '달라지는 5가지', '매일 아침, 한 잔을 더 맛있게 내리는 법'],
      [
        '첫 번째 습관',
        '원두는 조금씩,\n자주 사세요',
        '향이 살아 있는 원두',
        '개봉한 날짜를 봉투에 적어 두세요.\n마실 만큼만 덜어 쓰고 공기를 빼서\n서늘한 곳에 보관하세요.',
      ],
      [
        '두 번째 습관',
        '마시기 직전에\n갈아 보세요',
        '향을 지키는 짧은 시간',
        '원두를 가는 순간부터 향이 퍼져요.\n물을 데우는 동안 딱 한 잔 분량만\n갈아 두면 충분합니다.',
      ],
      [
        '세 번째 습관',
        '물 온도를\n기록하세요',
        '오늘의 기준은 92°C',
        '맛이 쓰다면 물을 조금 식히고,\n너무 시다면 온도를 약간 높여 보세요.',
      ],
      [
        '네 번째 습관',
        '처음엔 가볍게\n적셔 주세요',
        '30초의 기다림',
        '커피 가루를 골고루 적신 뒤\n작은 거품이 가라앉을 때까지 기다리세요.',
      ],
      [
        '다섯 번째 습관',
        '비율을 정하면\n맛이 일정해져요',
        '원두 15g  /  물 240g',
        '처음엔 1 대 16으로 시작하세요.\n한 번에 하나씩만 바꿔 보면\n좋아하는 맛을 찾기 쉬워요.',
      ],
      ['홈카페 노트', '내일 아침엔', '나만의 한 잔을', '한 가지씩 시도하고 오늘의 레시피를 저장하세요.'],
    ],
  ],
  [
    '숏폼 편집',
    '숏폼 편집 가이드',
    '@studio.cut',
    [
      ['숏폼 연구소', '첫 장면에서', '시선을 잡는 법', '끝까지 보게 만드는 다섯 가지 편집 습관'],
      [
        '기획',
        '가장 좋은 컷을\n먼저 보여 주세요',
        '결과부터 시작하기',
        '완성된 모습으로 궁금증을 만들고\n과정을 짧게 이어 붙여 보세요.',
      ],
      [
        '자막',
        '한 컷에\n메시지 하나',
        '읽기 쉬운 자막',
        '소리 없이 봐도 이해할 수 있도록\n핵심 단어를 크게 배치하세요.',
      ],
      [
        '리듬',
        '장면은 한 박자\n먼저 넘겨요',
        '자연스러운 전환',
        '말이 끝나기 직전에 다음 화면을 보여 주면\n대사의 흐름이 끊기지 않아요.',
      ],
      [
        '구도',
        '화면에 여유를\n남겨 두세요',
        '안전 여백',
        '버튼이 겹치는 오른쪽과 하단을 피하고\n중요한 장면은 중심에 두세요.',
      ],
      [
        '검토',
        '휴대폰으로\n다시 확인해요',
        '작은 화면에서 점검',
        '자막을 놓치거나 장면이 잘리는 곳이\n없는지 점검해 보세요.',
      ],
      ['마무리', '오늘 올릴 영상에', '한 가지 적용하기', '다음 편집을 위해 이 카드를 저장해 두세요.'],
    ],
  ],
  [
    '집 정리',
    '하루 10분 정리법',
    '@home.notes',
    [
      ['생활 기록', '하루 10분으로', '가벼워지는 집', '한 칸부터 시작하는 정리 습관'],
      [
        '월요일',
        '현관에 남긴\n물건 비우기',
        '신발 한 켤레부터',
        '자주 신는 것만 남기고\n나머지는 제자리에 돌려놓으세요.',
      ],
      [
        '화요일',
        '식탁을\n비워 보세요',
        '우편물 정리',
        '오늘 볼 편지와 버릴 종이를 나누고\n식탁의 원래 용도를 되찾으세요.',
      ],
      [
        '수요일',
        '책상 위에\n빈 자리 만들기',
        '물건마다 주소 정하기',
        '매일 쓰는 물건은 손 가까이에,\n가끔 쓰는 물건은 서랍에 넣어요.',
      ],
      [
        '목요일',
        '옷걸이를\n한 방향으로',
        '옷장 점검',
        '최근 꺼내 입은 옷을 한쪽에 모으면\n손이 가지 않는 옷을 찾기 쉬워요.',
      ],
      [
        '금요일',
        '욕실 선반\n한 칸 비우기',
        '한 번에 하나씩',
        '빈 용기를 정리한 뒤\n같은 종류끼리 모아 두세요.',
      ],
      ['생활 기록', '이번 주는', '여기까지!', '깨끗해진 공간에서 잠깐 쉬어 가세요.'],
    ],
  ],
];
const photoSettings = { photo: '', zoom: 100, x: 50, y: 50, shade: 0 };
const defaultStyle = {
  layout: 0,
  palette: 0,
  colors: palettes[0].slice(1),
  font: 0,
  bodyFont: 0,
  heading: 100,
  bodySize: 100,
  weight: 850,
  bodyWeight: 520,
  tracking: -4,
  leading: 112,
  margin: 7,
  radius: 18,
  offset: 0,
  pattern: 0,
  align: 0,
  brandPos: 0,
  numbers: true,
  decorate: true,
};
function makeCard([tag = '', title = '', accent = '', body = ''] = [], photo = '') {
  return { tag, title, accent, body, ...photoSettings, photo };
}
function sample(n = 0) {
  let [, name, brand, rows] = examples[n],
    layout = [0, 1, 6][n],
    palette = themes[layout];
  return {
    ...clone(defaultStyle),
    name,
    brand,
    example: n,
    ratio: '4:5',
    layout,
    palette,
    colors: palettes[palette].slice(1),
    cards: rows.map((row, i) => makeCard(row, n === 0 && [0, 3, 6].includes(i) ? 'coffee' : '')),
  };
}
function splitScript(raw) {
  const blocks = raw
    .trim()
    .replace(/\r/g, '')
    .split(/\n\s*\n+/);
  const groups = blocks.length === 1 ? blocks[0].split('\n') : blocks;
  if (!raw.trim() || groups.length > 30) throw Error('1장부터 30장까지 원고를 입력해 주세요.');
  return groups.map((s, i) => {
    const [title, ...rest] = s.trim().split('\n'),
      body = rest.join('\n');
    if (title.length > 100 || body.length > 320)
      throw Error(i + 1 + '장 분량이 길어요. 제목 100자, 본문 320자까지 입력할 수 있습니다.');
    return makeCard([i === 0 ? '표지' : 'POINT ' + pad(i), title, '', body]);
  });
}
const rangeSpecs = {
  heading: ['제목 크기', 55, 145, 1, '%'],
  bodySize: ['본문 크기', 65, 155, 1, '%'],
  weight: ['제목 굵기', 300, 900, 50, ''],
  bodyWeight: ['본문 굵기', 300, 900, 10, ''],
  tracking: ['자간', -8, 14, 1, '%'],
  leading: ['행간', 95, 170, 1, '%'],
  margin: ['좌우 여백', 4, 14, 1, '%'],
  radius: ['둥근 모서리', 0, 100, 1, 'px'],
  offset: ['글 세로 위치', -6, 8, 1, '%'],
  zoom: ['사진 확대', 100, 300, 1, '%'],
  x: ['가로 위치', 0, 100, 1, '%'],
  y: ['세로 위치', 0, 100, 1, '%'],
  shade: ['사진 어둡기', 0, 80, 1, '%'],
};
let P = sample(),
  idx = 0;
const here = () => P.cards[idx];

function checked(obj) {
  if (
    !obj ||
    typeof obj.ratio !== 'string' ||
    !Array.isArray(obj.cards) ||
    !obj.cards.length ||
    obj.cards.length > 30 ||
    !Object.hasOwn(ratios, obj.ratio)
  )
    throw Error('올바른 CardCraft 프로젝트가 아닙니다.');
  let def = sample(),
    r = {};
  const bad = () => {
    throw Error('프로젝트 안에 잘못된 항목이 있습니다.');
  };
  for (const key of Object.keys(def)) {
    if (key === 'cards') continue;
    const val = key === 'bodyFont' && !Object.hasOwn(obj,key) ? 0 : obj[key];
    if (key === 'colors') {
      if (
        !Array.isArray(val) ||
        val.length !== 5 ||
        val.some((c) => typeof c !== 'string' || !/^#[0-9a-f]{6}$/i.test(c))
      )
        bad();
    } else if (typeof val !== typeof def[key] || (typeof val === 'string' && val.length > 80)) bad();
    if (typeof val === 'number') {
      const [min, max] =
        rangeSpecs[key]?.slice(1, 3) ||
        {
          layout: [0, 11],
          palette: [-1, 11],
          font: [0, fonts.length - 1],
          bodyFont: [0, fonts.length - 1],
          example: [-1, 2],
          pattern: [0, 3],
          align: [0, 2],
          brandPos: [0, 2],
        }[key];
      if (!Number.isInteger(val) || val < min || val > max) bad();
    }
    r[key] = val;
  }
  r.cards = obj.cards.map((row) => {
    let c = makeCard();
    for (let k in c) {
      const v = row[k];
      if (typeof v !== typeof c[k]) bad();
      if (k === 'photo') {
        if (v && v !== 'coffee' && !/^data:image\/(png|jpeg|webp);base64,[a-zA-Z\d+/=]+$/.test(v)) bad();
      } else if (typeof v === 'number') {
        if (!Number.isInteger(v) || v < rangeSpecs[k][1] || v > rangeSpecs[k][2]) bad();
      } else if (v.length > sizes[k]) bad();
      c[k] = v;
    }
    return c;
  });
  return r;
}
