(function(){
  var W = window;
  if (W.__pindeskNoche && W.__pindeskNoche.on) return 'ya';
  var N = W.__pindeskNoche = W.__pindeskNoche || {};
  N.on = true;
  var BG = [210, 0.04, 0.10], FG = [40, 0.08, 0.90];
  function hsl(r, g, b) {
    r /= 255; g /= 255; b /= 255;
    var mx = Math.max(r, g, b), mn = Math.min(r, g, b), l = (mx + mn) / 2, h = 0, s = 0, d = mx - mn;
    if (d > 0) {
      s = l > 0.5 ? d / (2 - mx - mn) : d / (mx + mn);
      if (mx === r) h = ((g - b) / d + (g < b ? 6 : 0)); else if (mx === g) h = (b - r) / d + 2; else h = (r - g) / d + 4;
      h *= 60;
    }
    return [h, s, l];
  }
  function sc(x, a, b, c, d) { return c + (x - a) * (d - c) / (b - a); }
  function css(h, s, l, a) { return 'hsla(' + Math.round(h) + ',' + Math.round(s * 100) + '%,' + Math.round(l * 100) + '%,' + a + ')'; }
  function rgba(t) {
    var m = /rgba?\(([\d.]+),\s*([\d.]+),\s*([\d.]+)(?:,\s*([\d.]+))?\)/.exec(t || '');
    if (!m) return null;
    return [+m[1], +m[2], +m[3], m[4] === undefined ? 1 : +m[4]];
  }
  function fondo(c) {
    var x = hsl(c[0], c[1], c[2]), h = x[0], s = x[1], l = x[2];
    var gris = s < 0.12 || (l > 0.8 && h > 200 && h < 280);
    var lx = l < 0.5 ? sc(l, 0, 0.5, 0, 0.4) : sc(l, 0.5, 1, 0.4, BG[2]);
    if (gris) return css(BG[0], BG[1], lx, c[3]);
    if (h > 60 && h < 180) h = h > 120 ? sc(h, 120, 180, 135, 180) : sc(h, 60, 120, 60, 105);
    if (h > 40 && h < 80) lx *= 0.75;
    return css(h, s, lx, c[3]);
  }
  function texto(c) {
    var x = hsl(c[0], c[1], c[2]), h = x[0], s = x[1], l = x[2];
    var gris = l < 0.2 || s < 0.24, azul = !gris && h > 205 && h < 245;
    if (azul) h = sc(h, 205, 245, 205, 220);
    var lx = l > 0.5 ? sc(l, 0.5, 1, 0.55, FG[2]) : sc(l, 0, 0.5, FG[2], azul ? 0.6 : 0.55);
    if (gris) return css(FG[0], FG[1], lx, c[3]);
    return css(h, s, lx, c[3]);
  }
  function borde(c) {
    var x = hsl(c[0], c[1], c[2]), gris = x[2] < 0.2 || x[1] < 0.24;
    return css(gris ? BG[0] : x[0], gris ? BG[1] : x[1], sc(x[2], 0, 1, 0.5, 0.2), c[3]);
  }
  function luz(c) { var x = hsl(c[0], c[1], c[2]); return x[2]; }
  // Si la página ya es oscura (su fondo), no se toca.
  var raiz = rgba(getComputedStyle(document.documentElement).backgroundColor), cuerpo = document.body ? rgba(getComputedStyle(document.body).backgroundColor) : null;
  var base = (cuerpo && cuerpo[3] > 0.5) ? cuerpo : ((raiz && raiz[3] > 0.5) ? raiz : [255, 255, 255, 1]);
  if (luz(base) < 0.3) { N.on = false; return 'ya-oscura'; }
  var est = document.createElement('style');
  est.id = 'pindesk-noche';
  est.textContent = 'html,body{background-color:' + css(BG[0], BG[1], BG[2], 1) + ' !important;color:' + css(FG[0], FG[1], FG[2], 1) + ' !important;color-scheme:dark !important}' +
    'img,video,picture,canvas,svg image{filter:brightness(0.85) contrast(1.05)}' +
    '::selection{background:hsla(210,60%,35%,1)}' +
    'input,textarea,select{color-scheme:dark}';
  (document.head || document.documentElement).appendChild(est);
  N.est = est;
  var PROPS = [['background-color', fondo], ['color', texto], ['border-top-color', borde], ['border-bottom-color', borde], ['border-left-color', borde], ['border-right-color', borde], ['outline-color', borde], ['fill', texto]];
  function pintar(e) {
    if (!e || e.nodeType !== 1 || e.hasAttribute('data-pindesk-sin-noche')) return;
    var t = e.tagName;
    if (t === 'IMG' || t === 'VIDEO' || t === 'CANVAS' || t === 'IFRAME' || t === 'SCRIPT' || t === 'STYLE') return;
    var cs = getComputedStyle(e), puestos = [];
    for (var i = 0; i < PROPS.length; i++) {
      var p = PROPS[i][0], c = rgba(cs.getPropertyValue(p));
      if (!c || c[3] === 0) continue;
      if (p.indexOf('border') === 0 && parseFloat(cs.getPropertyValue(p.replace('color', 'width'))) === 0) continue;
      if (p === 'fill' && t !== 'svg' && t !== 'path' && t !== 'text') continue;
      var v = PROPS[i][1](c);
      puestos.push(p + '|' + (e.style.getPropertyValue(p) || '') + '|' + (e.style.getPropertyPriority(p) || ''));
      e.style.setProperty(p, v, 'important');
    }
    var bi = cs.backgroundImage;
    if (bi && bi.indexOf('gradient') >= 0) {
      puestos.push('background-image|' + (e.style.getPropertyValue('background-image') || '') + '|');
      e.style.setProperty('background-image', bi.replace(/rgba?\([^)]*\)/g, function(m) { var c = rgba(m); return c ? fondo(c) : m; }), 'important');
    }
    if (puestos.length) e.setAttribute('data-pindesk-noche', JSON.stringify(puestos));
    else e.setAttribute('data-pindesk-noche', '[]');
  }
  // Por tandas, para no bloquear la página.
  var cola = [];
  function poner(nodos) { for (var i = 0; i < nodos.length; i++) cola.push(nodos[i]); if (!N.tanda) N.tanda = setTimeout(vaciar, 0); }
  function vaciar() {
    N.tanda = 0;
    var hasta = Date.now() + 12, n = 0;
    while (cola.length && N.on) {
      var e = cola.shift();
      if (e && e.nodeType === 1 && !e.hasAttribute('data-pindesk-noche')) pintar(e);
      if (++n % 50 === 0 && Date.now() > hasta) { N.tanda = setTimeout(vaciar, 16); return; }
    }
  }
  poner(document.querySelectorAll('body *'));
  N.obs = new MutationObserver(function(ms) {
    if (!N.on) return;
    for (var i = 0; i < ms.length; i++) {
      var a = ms[i].addedNodes;
      for (var j = 0; j < a.length; j++) {
        if (a[j].nodeType === 1) { poner([a[j]]); if (a[j].querySelectorAll) poner(a[j].querySelectorAll('*')); }
      }
    }
  });
  N.obs.observe(document.documentElement, { childList: true, subtree: true });
  return 'ok';
})()