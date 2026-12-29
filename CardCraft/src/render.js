const photos = new Map(),
  hits = [];
function decodePhoto(key) {
  if (!key) return Promise.resolve();
  if (photos.has(key)) return photos.get(key).decode();
  const im = new Image();
  photos.set(key, im);
  im.src = key === 'coffee' ? PHOTO : key;
  return im.decode().catch(() => {
    photos.delete(key);
    throw Error('사진을 읽을 수 없습니다.');
  });
}
async function loadAssets() {
  await Promise.all([...new Set(P.cards.map((c) => c.photo).filter(Boolean))].map(decodePhoto));
  await Promise.all([...new Set([0, 1, P.font, P.bodyFont])].map(loadFace));
  await document.fonts.ready;
}
function inkFor(hex) {
  const rgb = hex
    .match(/[a-f\d]{2}/gi)
    .map((q) => parseInt(q, 16) / 255)
    .map((c) => (c <= 0.04045 ? c / 12.92 : ((c + 0.055) / 1.055) ** 2.4));
  return 0.2126 * rgb[0] + 0.7152 * rgb[1] + 0.0722 * rgb[2] > 0.35 ? '#111A16' : '#FFFFFF';
}
function draw(canvas, p, i, width = 1080) {
  const c = p.cards[i],
    H = ratios[p.ratio],
    W = 1080,
    L = p.layout,
    C = p.colors;
  let [bg, ink, accent, light, copy] = C;
  const cover = i === 0,
    last = i === p.cards.length - 1 && !cover;
  const hasPhoto = c.photo && photos.get(c.photo)?.naturalWidth;
  const main = canvas.id === 'canvas',
    m = 10.8 * p.margin,
    w = W - 2 * m;
  if (main) hits.length = 0;
  canvas.width = width;
  canvas.height = Math.round((H * width) / W);
  const g = canvas.getContext('2d');
  g.scale(width / W, width / W);
  g.textBaseline = 'top';
  g.imageSmoothingQuality = 'high';
  let fit = 1,
    variant = L;
  if (L === 0 && !cover && !last && !hasPhoto) {
    variant = [0, 8, 5, 4, 6, 1][i % 6] || 10;
    if (i % 3 === 1) {
      bg = C[1];
      ink = C[0];
      copy = C[0];
    } else if (i % 3 === 2) {
      bg = C[3];
      copy = C[1];
    }
  }
  if (L === 0 && last && !hasPhoto) {
    bg = C[1];
    ink = C[0];
    copy = ink;
  }
  const V = variant;
  function rect(x, y, a, b, r, color) {
    g.beginPath();
    g.roundRect(x, y, a, b, Math.max(0, Math.min(r, a / 2, b / 2)));
    g.fillStyle = color;
    g.fill();
  }
  function circle(x, y, r, color) {
    g.beginPath();
    g.arc(x, y, r, 0, 2 * Math.PI);
    g.fillStyle = color;
    g.fill();
  }
  function line(x, y, x1, y1, color, weight = 2) {
    g.beginPath();
    g.strokeStyle = color;
    g.lineWidth = weight;
    g.moveTo(x, y);
    g.lineTo(x1, y1);
    g.stroke();
  }
  function setFont(size, weight, display) {
    const f = display === undefined ? 0 : display ? p.font : p.bodyFont;
    g.font =
      (f > 0 ? FONT_CATALOG[f][3] : weight) +
      ' ' +
      size +
      'px "' +
      fonts[f] +
      '",Pretendard,sans-serif';
    g.letterSpacing = size * (display ? p.tracking / 100 : -0.015) + 'px';
  }
  function small(text, x, y, max, size, color, align = 'left', weight = 650) {
    g.save();
    setFont(size, weight);
    g.fillStyle = color;
    g.textAlign = align;
    g.textBaseline = 'middle';
    g.fillText(text, x, y, max);
    g.restore();
  }
  function badge(x, y, s, col, fg) {
    g.save();
    g.translate(x, y);
    g.rotate(0.18);
    g.scale(s, s);
    g.beginPath();
    for (let a = 0; a < 36; a++) {
      const angle = (a * Math.PI) / 18,
        r = a % 2 ? 88 : 102;
      g.lineTo(Math.cos(angle) * r, Math.sin(angle) * r);
    }
    g.closePath();
    g.fillStyle = col;
    g.fill();
    g.lineWidth = 6;
    g.strokeStyle = fg;
    g.lineCap = 'round';
    g.lineJoin = 'round';
    if (p.example === 0 || c.photo === 'coffee') {
      g.beginPath();
      g.moveTo(-41, -12);
      g.lineTo(28, -12);
      g.quadraticCurveTo(28, 37, -6, 37);
      g.quadraticCurveTo(-41, 37, -41, -12);
      g.moveTo(29, -7);
      g.bezierCurveTo(62, -14, 53, 22, 24, 21);
      g.stroke();
      line(-43, 44, 41, 44, fg, 5);
      for (let j = -21; j < 22; j += 19) {
        g.beginPath();
        g.moveTo(j, -27);
        g.bezierCurveTo(j + 11, -39, j - 10, -40, j, -51);
        g.stroke();
      }
    } else {
      for (let j = 0; j < 6; j++) {
        g.rotate(Math.PI / 6);
        line(-41, 0, 41, 0, fg, 8);
      }
    }
    g.restore();
  }
  function pic(x, y, a, b, r, shadow = 0) {
    g.save();
    g.beginPath();
    g.roundRect(x, y, a, b, Math.min(r, a / 2, b / 2));
    g.clip();
    if (hasPhoto) {
      const im = photos.get(c.photo),
        zoom = (Math.max(a / im.naturalWidth, b / im.naturalHeight) * c.zoom) / 100;
      const iw = im.naturalWidth * zoom,
        ih = im.naturalHeight * zoom;
      g.drawImage(im, x + ((a - iw) * c.x) / 100, y + ((b - ih) * c.y) / 100, iw, ih);
    } else {
      rect(x, y, a, b, 0, accent);
      circle(x + a * 0.25, y + b * 0.6, Math.min(a, b) * 0.4, light);
      g.fillStyle = ink;
      g.beginPath();
      g.moveTo(x, y + b);
      g.lineTo(x + a * 0.65, y + b * 0.18);
      g.lineTo(x + a, y + b * 0.9);
      g.lineTo(x + a, y + b);
      g.fill();
      for (let j = 0; j < 5; j++) line(x + a * 0.79 + j * 30, y, x + a * 0.48 + j * 30, y + b, bg, 5);
    }
    if (c.shade || shadow)
      rect(x, y, a, b, 0, 'rgba(0,0,0,' + Math.min(0.91, shadow + c.shade / 100) + ')');
    g.restore();
    if (main) {
      const matrix = g.getTransform();
      const pts = [
        [x, y],
        [x + a, y],
        [x, y + b],
        [x + a, y + b],
      ].map(([px, py]) => matrix.transformPoint({ x: px, y: py }));
      const xs = pts.map((v) => v.x),
        ys = pts.map((v) => v.y);
      const lx = Math.min(...xs),
        ly = Math.min(...ys);
      hits.push({ key: 'photo', x: lx, y: ly, w: Math.max(...xs) - lx, h: Math.max(...ys) - ly });
    }
  }
  function pattern() {
    if (!p.pattern) return;
    g.save();
    g.globalAlpha = 0.13;
    if (p.pattern === 1) {
      for (let a = 14; a < 1080; a += 34) for (let b = 14; b < H; b += 34) circle(a, b, 2.7, ink);
    }
    if (p.pattern === 2) {
      for (let x = 0; x < 1080; x += 64) line(x, 0, x, H, ink);
      for (let y = 0; y < H; y += 64) line(0, y, 1080, y, ink);
    }
    if (p.pattern === 3) for (let x = -H; x < W; x += 40) line(x, 0, x + H, H, ink, 3);
    g.restore();
  }
  function wrap(text, max) {
    let lines = [];
    for (let para of text.split('\n')) {
      let row = '';
      for (const token of para.match(/\s+|[^\s]+/gu) || []) {
        if (g.measureText(row + token).width > max && row.trim()) {
          lines.push(row.trimEnd());
          row = '';
        }
        if (!row && /^\s+$/.test(token)) continue;
        if (g.measureText(token).width > max) {
          for (const ch of token) {
            if (g.measureText(row + ch).width > max && row) {
              lines.push(row);
              row = '';
            }
            row += ch;
          }
        } else row += token;
      }
      lines.push(row.trimEnd());
    }
    return lines;
  }
  function block(x, y, a, b, ts, align = 0, vert = 0.5, ac = accent, mark = 0) {
    const factor = p.leading / 100,
      shift = Math.max((H * p.offset) / 100, slot + 42 - y);
    y += shift;
    b -= Math.max(0, shift);
    const list = [
      ['title', (ts * p.heading) / 100, p.weight, ink],
      ['accent', (ts * (cover ? 0.98 : 0.71) * p.heading) / 100, p.weight, ac],
      [
        'body',
        (Math.round(Math.min(57, Math.max(42, ts * 0.415))) * p.bodySize) / 100,
        p.bodyWeight,
        copy,
      ],
    ].filter((o) => c[o[0]].trim());
    let sections = [],
      total = 0,
      q = 1;
    for (let t = 0; t < 120; t++) {
      total = 0;
      sections = [];
      for (let [key, base, wt, color] of list) {
        const size = base * q,
          display = key !== 'body',
          dy = size * (display ? factor : factor + 0.26);
        const gap = total ? (display ? size * 0.08 : size * 0.69) : 0;
        setFont(size, wt, display);
        const lines = wrap(c[key].trim(), a - (mark === 2 && key === 'accent' ? 32 : 0));
        sections.push({ lines, key, size, wt, color, dy, gap, display });
        total += dy * lines.length + gap;
      }
      if (total <= b) break;
      q *= Math.min(0.953, Math.max(0.65, Math.sqrt(b / total)));
    }
    fit = q;
    let top = y + (b - total) * vert;
    for (let { lines, key, size, wt, color, dy, gap, display } of sections) {
      top += gap;
      setFont(size, wt, display);
      g.textAlign = 'left';
      g.textBaseline = 'middle';
      if (main) hits.push({ key, x, y: top, w: a, h: dy * lines.length });
      for (const row of lines) {
        const len = g.measureText(row).width,
          tx = x + (a - len) * align,
          ty = top + dy * 0.5;
        if (key === 'accent' && p.decorate && mark === 1) {
          g.save();
          g.translate(tx + len * 0.68, ty + size * 0.48);
          g.strokeStyle = accent;
          g.lineWidth = size * 0.075;
          g.lineCap = 'round';
          g.beginPath();
          g.moveTo(-len * 0.035, 6);
          g.quadraticCurveTo(len * 0.15, -10, len * 0.33, -2);
          g.stroke();
          g.restore();
        }
        if (key === 'accent' && mark === 2 && len) {
          rect(tx - 13, top + 3, len + 26, dy - 6, p.radius, accent);
          color = inkFor(accent);
        }
        g.fillStyle = color;
        g.fillText(row, tx, ty, a);
        top += dy;
      }
    }
  }
  const align = [0, 0.5, 1][p.align],
    slot = Math.min(H * 0.065, 89);
  let foot = ink,
    topCol = ink,
    tagCol = ink,
    tagText = bg;
  rect(0, 0, W, H, 0, bg);
  pattern();
  const upper = slot + 64,
    low = H - slot - 68;
  if (V === 0 || V === 11) {
    const cut = Math.round(H * (V === 0 ? 0.535 : 0.565)),
      inset = V === 11 ? m : 0;
    const bottom = V === 11 ? slot + 52 : 0;
    pic(inset, cut, W - 2 * inset, H - cut - bottom, V === 11 ? p.radius : 0);
    block(
      m,
      upper,
      w,
      cut - upper - 28,
      V === 0 ? 131 : 111,
      align,
      0.41,
      V === 0 ? ink : accent,
      V === 0 ? 1 : 0,
    );
    if (V === 0) {
      let fade = g.createLinearGradient(0, H - 195, 0, H);
      fade.addColorStop(0, '#0000');
      fade.addColorStop(1, '#000a');
      rect(0, H - 195, W, 195, 0, fade);
      foot = '#fff';
      if (p.decorate) badge(W - m - 72, cut + 7, 0.94, accent, inkFor(accent));
    }
  } else if (V === 2) {
    pic(0, 0, W, H, 0, 0.22);
    const shade = g.createLinearGradient(0, 0, 0, H);
    shade.addColorStop(0, '#05070866');
    shade.addColorStop(0.27, '#05070900');
    shade.addColorStop(1, '#060707e0');
    rect(0, 0, W, H, 0, shade);
    foot = ink = copy = topCol = '#ffffff';
    tagCol = '#fff';
    tagText = '#151816';
    block(m, H * 0.28, w, low - H * 0.28 - 30, 126, align, 1, light);
  } else if (V === 4) {
    const b = H * 0.48;
    g.save();
    g.translate(W * 0.5, b * 0.61);
    g.rotate(-0.042);
    g.shadowBlur = 25;
    g.shadowOffsetY = 15;
    g.shadowColor = '#0003';
    rect(-w * 0.43, 0, w * 0.86, b * 0.78, p.radius * 0.4, '#fff');
    g.shadowColor = 'transparent';
    pic(-w * 0.43 + 20, 17, w * 0.86 - 40, b * 0.78 - 65, 4);
    g.restore();
    if (p.decorate) rect(436, b * 0.61 - 22, 208, 55, 2, accent + 'e5');
    block(m, H * 0.705, w, low - H * 0.705, 103, align, 0.5, ink, 1);
  } else if (V === 9) {
    const cy = H * 0.17,
      ch = H * 0.41;
    pic(W * 0.21, cy, W * 0.58, ch, 260);
    block(m, H * 0.615, w, low - H * 0.615, 98, p.align === 0 ? 0.5 : align, 0.5, ink, 1);
  } else if (V === 5) {
    const cut = H * 0.54;
    block(m, upper, w, cut - upper - 10, 114, align, 0.5, ink, 2);
    if (hasPhoto) pic(m, cut, w, low - cut, p.radius);
    else {
      for (let j = 0; j < 4; j++) {
        let a = (w - 16) / 2,
          b = (low - cut - 16) / 2,
          xx = m + (j % 2) * (a + 16),
          yy = cut + Math.floor(j / 2) * (b + 16);
        const col = [ink, accent, light, C[0] === bg ? C[3] : C[0]][j];
        rect(xx, yy, a, b, p.radius, col);
        if (p.decorate) {
          g.save();
          g.translate(xx + a / 2, yy + b / 2);
          g.rotate(j * 0.55);
          for (let k = 0; k < j + 2; k++) {
            g.rotate(Math.PI / (j + 2));
            line(-b * 0.28, 0, b * 0.28, 0, inkFor(col), b * 0.095);
          }
          g.restore();
        }
      }
    }
  } else if (V === 7) {
    rect(m * 0.58, upper, w + m * 0.84, low - upper, p.radius + 18, ink);
    for (let x = m; x < W - m; x += 25) line(x, H * 0.68, x + 12, H * 0.68, bg, 3);
    for (let x of [m * 0.58, W - m * 0.58]) circle(x, H * 0.68, 30, bg);
    if (hasPhoto) pic(m + 12, H * 0.7, w - 24, low - H * 0.7 - 26, p.radius);
    else
      for (let j = 0; j < 84; j++) {
        let x = m + 24 + ((w - 48) * j) / 84;
        line(x, H * 0.72, x, low - 45, bg, [3, 8, 4, 4, 2, 6, 6][j % 7]);
      }
    let tmp = ink;
    ink = copy = bg;
    block(m + 31, upper + 30, w - 62, H * 0.68 - upper - 69, 123, align, 0.5, accent);
    ink = tmp;
  } else {
    const box = (V === 3 || V === 8) && inkFor(bg) !== '#FFFFFF';
    if (box && !(L === 0 && V === 8)) {
      [bg, ink] = [ink, bg];
      topCol = foot = tagCol = ink;
      tagText = bg;
      copy = ink;
      rect(0, 0, W, H, 0, bg);
      pattern();
    }
    if (V === 6) for (let y = upper; y < low; y += 58) line(m, y, W - m, y, ink + '24');
    if (V === 10 || V === 1) {
      line(m, upper, W - m, upper, ink, 3);
      line(m, low, W - m, low, ink, 3);
    }
    const hasArt = hasPhoto || (p.decorate && V !== 10),
      cut = hasArt ? H * 0.57 : low;
    if (hasPhoto) pic(m, cut, w, low - cut, p.radius);
    else if (hasArt) {
      let major = cover ? pad(Math.max(1, p.cards.length - 2)) : pad(i);
      if (V === 8 || V === 1) {
        small(major, W - m, cut + (low - cut) * 0.49, w, (low - cut) * 1.05, accent, 'right', 920);
        if (p.decorate) badge(m + 118, low - 122, 1, light, inkFor(light));
      } else if (V === 3) {
        for (let j = 0; j < 6; j++) {
          g.strokeStyle = j % 2 ? accent : light;
          g.lineWidth = 9;
          g.beginPath();
          g.ellipse(
            W * 0.5,
            cut + (low - cut) * 0.5,
            w * 0.43,
            (low - cut) * 0.26,
            -0.38 + j * 0.13,
            0,
            Math.PI * 2,
          );
          g.stroke();
        }
      } else {
        for (let j = 0; j < 3; j++) {
          const x = m + w * 0.13 + j * w * 0.32,
            y = cut + (low - cut) * 0.44;
          rect(x - 95, y - 65, 190, 143, p.radius, [accent, light, ink][j]);
          small(['01', '02', '03'][j], x, y, 140, 70, inkFor([accent, light, ink][j]), 'center', 800);
        }
      }
    }
    block(
      m,
      upper + 21,
      w,
      cut - upper - 47,
      V === 1 ? 152 : V === 10 ? 123 : 120,
      align,
      V === 10 ? 0.45 : 0.37,
      V === 3 ? light : ink,
      V === 6 ? 1 : V === 8 ? 0 : V === 3 ? 0 : 2,
    );
  }
  if (c.tag) {
    setFont(31, 720);
    let tw = Math.min(w - 180, g.measureText(c.tag).width + 58);
    rect(m, slot - 30, tw, 60, 30, tagCol);
    small(c.tag, m + tw * 0.5, slot, tw - 35, 31, tagText, 'center', 710);
    if (main) hits.push({ key: 'tag', x: m, y: slot - 32, w: tw, h: 64 });
  }
  if (p.numbers)
    small(pad(i + 1) + ' / ' + pad(p.cards.length), W - m, slot, 173, 32, topCol, 'right', 690);
  const fy = H - slot * 0.79;
  if (p.brand)
    small(
      p.brand,
      [m, W / 2, W - m - 88][p.brandPos],
      fy,
      w - 115,
      32,
      foot,
      ['left', 'center', 'right'][p.brandPos],
      640,
    );
  if (p.decorate) {
    let end = W - m;
    line(end - 63, fy, end, fy, foot, 4);
    line(end - 19, fy - 18, end, fy, foot, 4);
    line(end - 19, fy + 18, end, fy, foot, 4);
  }
  return fit;
}
