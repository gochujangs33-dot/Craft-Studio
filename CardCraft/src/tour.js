// The tour uses an independent deck and never changes the user's project.
const steps = [
  ['예시 주제 고르기', '홈카페·숏폼 편집·집 정리 중에서 시작하거나 원고를 붙여 넣으세요.'],
  [
    '일곱 장 펼치기',
    '표지부터 마지막 장까지 아래 카드 목록에서 선택할 수 있어요. 드래그로 순서를 바꿔 보세요.',
  ],
  [
    '제목과 강조 문구 바꾸기',
    '글자를 클릭한 뒤 왼쪽 입력칸에 작성하세요. 줄 수에 맞춰 크기가 자동 조절됩니다.',
  ],
  ['사진 넣기', '카드에 사진을 끌어 놓으세요. 사진 탭에서 크기와 위치를 조절할 수 있어요.'],
  ['템플릿 고르기', '12개 레이아웃 중 한 가지를 고르면 모든 장에 같은 디자인 규칙이 적용됩니다.'],
  ['색과 글자 맞추기', '팔레트와 글꼴을 선택하세요. 세부 설정에서는 여백과 자간까지 조절할 수 있어요.'],
  ['전체 미리보기', '미리보기에서 화살표나 자동 재생 버튼으로 카드 흐름을 확인하세요.'],
  [
    '이미지와 영상 저장하기',
    '내보내기에서 한 장씩 저장하거나 ZIP, 무음 슬라이드 영상으로 받아 보세요. 편집용 프로젝트도 저장할 수 있습니다.',
  ],
];
let tourStep = 0,
  tourTime;
function tourFrame(n) {
  tourStep = n;
  let p = sample(),
    i = n === 1 ? 1 : 0;
  if (n === 2) p.cards[0].photo = '';
  if (n >= 2) {
    p.cards[0].title = '내일 아침은';
    p.cards[0].accent = '핸드드립 한 잔';
    p.cards[0].body = '집에서 즐기는 나만의 커피 클래스';
  }
  if (n === 4) p.layout = 4;
  if (n === 5) {
    p.colors = palettes[3].slice(1);
    p.font = 1;
  }
  if (n === 6) i = 3;
  draw($('#tourCanvas'), p, i, 540);
  $('#tourTitle').textContent = steps[n][0];
  $('#tourDesc').textContent = steps[n][1];
  $('#tourNum').textContent = pad(n + 1) + ' / 08';
  $('#tourNext').textContent = n === 7 ? '편집하기' : '다음 단계';
  actionButton('tourPrev').disabled = n === 0;
  $$('#tourDots button').forEach((el, j) => el.classList.toggle('filled', j <= n));
  if (n === 7) tourStop();
  if (!matchMedia('(prefers-reduced-motion:reduce)').matches)
    $('#tourCanvas').animate(
      [
        { opacity: 0.45, transform: 'translateX(15px)' },
        { opacity: 1, transform: 'none' },
      ],
      { duration: 340 },
    );
}
function tourStop() {
  clearInterval(tourTime);
  tourTime = 0;
  const b = actionButton('tourPlay');
  if (b) {
    b.innerHTML = icon('play') + '자동 재생';
  }
}
Object.assign(act, {
  tour: () => {
    dialog(
      '카드뉴스 만들기',
      '<div id="tourDots">' +
        steps
          .map((_, i) => '<button data-a="step' + i + '" title="' + (i + 1) + '단계"></button>')
          .join('') +
        '</div><div class="tourContent"><canvas id="tourCanvas"></canvas><div><b id="tourNum"></b><h2 id="tourTitle"></h2><p id="tourDesc"></p></div></div><div class="dialogFoot"><button data-a="tourPlay" data-i="play">자동 재생</button><div class="spacer"></div><button data-a="tourPrev" data-i="chevron-left" title="이전 단계"></button><button id="tourNext" data-a="tourNext" class="primary">다음 단계</button></div>',
      'tour',
    );
    tourFrame(0);
  },
  tourPlay: () => {
    if (tourTime) return tourStop();
    if (tourStep === 7) tourFrame(0);
    actionButton('tourPlay').innerHTML = icon('pause') + '일시 정지';
    tourTime = setInterval(() => tourFrame(tourStep + 1), 3700);
  },
  tourPrev: () => {
    tourStop();
    tourFrame(Math.max(0, tourStep - 1));
  },
  tourNext: () => {
    tourStop();
    if (tourStep === 7) {
      closeDialog();
      drawerClose();
    } else tourFrame(tourStep + 1);
  },
});
steps.forEach(
  (_, i) =>
    (act['step' + i] = () => {
      tourStop();
      tourFrame(i);
    }),
);
$('#modal').addEventListener('close', tourStop);
