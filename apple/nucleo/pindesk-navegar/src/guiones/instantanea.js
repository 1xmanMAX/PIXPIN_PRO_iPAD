(function(){
  var MAX = %MAX%, TXT = %TXT%, ART = %ART%;
  var P = window.__pindesk;
  if (!P || P.u !== location.href) { P = window.__pindesk = { els: [], m: new WeakMap(), u: location.href }; }
  var vh = window.innerHeight || 800;
  function corta(s, n) { s = (s || '').replace(/\s+/g, ' ').trim(); return s.length > n ? s.slice(0, n - 1) + '…' : s; }
  function visible(e) {
    var r = e.getBoundingClientRect();
    if (r.width < 2 || r.height < 2) return false;
    if (r.bottom < -vh * 0.25 || r.top > vh * 1.6) return false;
    var st = window.getComputedStyle(e);
    return st.visibility !== 'hidden' && st.display !== 'none' && parseFloat(st.opacity || '1') > 0.05;
  }
  function etiqueta(e) {
    var t = e.getAttribute('aria-label') || '';
    if (!t && e.id) { try { var l = document.querySelector('label[for="' + CSS.escape(e.id) + '"]'); if (l) t = l.innerText; } catch (x) {} }
    if (!t && e.closest) { var l2 = e.closest('label'); if (l2 && l2 !== e) t = l2.innerText; }
    if (!t) { var lb = e.getAttribute('aria-labelledby'); if (lb) { var x2 = document.getElementById(lb.split(' ')[0]); if (x2) t = x2.innerText; } }
    if (!t) t = e.getAttribute('placeholder') || '';
    var tg = e.tagName.toLowerCase();
    if (!t && tg !== 'select' && tg !== 'textarea' && tg !== 'input') t = e.innerText || '';
    if (!t && tg === 'input') { var ty0 = (e.getAttribute('type') || '').toLowerCase(); if (ty0 === 'submit' || ty0 === 'button') t = e.value || ''; }
    if (!t) t = e.getAttribute('title') || e.getAttribute('alt') || '';
    if (!t && e.querySelector) { var img = e.querySelector('img[alt]'); if (img) t = img.getAttribute('alt'); }
    if (!t) t = e.getAttribute('name') || '';
    return corta(t, 80);
  }
  function rol(e) {
    var tg = e.tagName.toLowerCase(), ty = (e.getAttribute('type') || '').toLowerCase(), r = (e.getAttribute('role') || '').toLowerCase();
    if (tg === 'a') return 'enlace';
    if (tg === 'select') return 'lista';
    if (tg === 'textarea') return 'texto';
    if (tg === 'input') {
      if (ty === 'checkbox') return 'casilla';
      if (ty === 'radio') return 'opcion';
      if (ty === 'submit' || ty === 'button' || ty === 'image' || ty === 'reset') return 'boton';
      return 'campo';
    }
    if (r === 'link') return 'enlace';
    if (r === 'checkbox' || r === 'switch') return 'casilla';
    if (r === 'textbox' || r === 'searchbox' || r === 'combobox') return 'campo';
    if (e.isContentEditable) return 'texto';
    return 'boton';
  }
  function sensible(e) {
    var ty = (e.getAttribute('type') || '').toLowerCase(), ac = (e.getAttribute('autocomplete') || '').toLowerCase();
    return ty === 'password' || /cc-|password|one-time-code/.test(ac);
  }
  function zona(e) {
    var z = e.closest && e.closest('nav,header,footer,aside,[role=navigation],[role=banner],[role=contentinfo],[role=complementary]');
    if (!z) return '';
    var t = z.tagName.toLowerCase(), r = (z.getAttribute('role') || '').toLowerCase();
    if (t === 'footer' || r === 'contentinfo') return 'pie';
    if (t === 'aside' || r === 'complementary') return 'lateral';
    return 'menu';
  }
  var FICHA = 'article,li,tr,[role=listitem],[role=row],[itemtype*="Product"],[itemtype*="Offer"],[class*="result"],[class*="card"],[class*="product"],[class*="flight"],[class*="offer"],[class*="item"],[data-testid*="result"],[data-testid*="card"]';
  function ficha(e) {
    var c = e.closest ? e.closest(FICHA) : null, n = 0;
    while (c && n < 4) {
      var l = (c.innerText || '').length;
      if (l >= 15 && l <= 600) return c;
      c = c.parentElement ? c.parentElement.closest(FICHA) : null; n++;
    }
    return null;
  }
  var formas = [], fichas = [];
  function formulario(f) {
    if (!f) return -1;
    var i = formas.indexOf(f);
    if (i >= 0) return i;
    formas.push(f); i = formas.length - 1;
    var pista = (f.getAttribute('action') || '') + ' ' + (f.id || '') + ' ' + (typeof f.className === 'string' ? f.className : '');
    var bus = f.getAttribute('role') === 'search' || !!f.querySelector('input[type=search]') || /search|buscar|busca|query/i.test(pista);
    var a = ''; try { a = new URL(f.getAttribute('action') || location.href, location.href).host; } catch (x) {}
    fichas.push({ f: i, n: corta(f.getAttribute('aria-label') || f.getAttribute('name') || f.id || '', 60), a: a, m: (f.getAttribute('method') || 'get').toLowerCase(), b: bus });
    return i;
  }
  var sel = 'a[href],button,input:not([type=hidden]),select,textarea,[role=button],[role=link],[role=checkbox],[role=switch],[role=tab],[role=menuitem],[role=option],[role=textbox],[role=searchbox],[role=combobox],[contenteditable=""],[contenteditable=true]';
  var nodos = document.querySelectorAll(sel), els = [], mas = false;
  for (var k = 0; k < nodos.length; k++) {
    var e = nodos[k];
    if (!visible(e)) continue;
    if (els.length >= MAX) { mas = true; break; }
    var id = P.m.get(e);
    if (id === undefined) { id = P.els.length; P.els.push(e); P.m.set(e, id); }
    var tg = e.tagName.toLowerCase(), ty = (e.getAttribute('type') || '').toLowerCase();
    var o = { i: id, r: rol(e), n: etiqueta(e) };
    if (tg === 'input') o.t = ty || 'text';
    if (tg === 'a') {
      var h = e.getAttribute('href') || '';
      if (h && h.toLowerCase().indexOf('javascript:') !== 0) { try { o.h = new URL(h, location.href).href.slice(0, 300); } catch (x) {} }
      if (e.hasAttribute('download')) o.d = true;
    }
    if (sensible(e)) o.s = true;
    else if ((tg === 'input' && o.r === 'campo') || tg === 'textarea') { if (e.value) o.v = corta(e.value, 80); }
    if (tg === 'select') {
      var op = [];
      for (var j = 0; j < e.options.length && j < 25; j++) op.push(corta(e.options[j].text, 40));
      o.o = op;
      if (e.selectedIndex >= 0 && e.options[e.selectedIndex]) o.v = corta(e.options[e.selectedIndex].text, 40);
    }
    if (o.r === 'casilla' || o.r === 'opcion') o.c = !!(e.checked || e.getAttribute('aria-checked') === 'true');
    var ac = e.getAttribute('autocomplete'); if (ac) o.ac = corta(ac, 30);
    var nm = e.getAttribute('name') || e.id; if (nm) o.nm = corta(nm, 40);
    if (e.required) o.q = true;
    if (e.disabled) o.x = true;
    var fi = formulario(e.form || (e.closest && e.closest('form')));
    if (fi >= 0) o.f = fi;
    var z = zona(e); if (z) o.g = z;
    if (o.r === 'enlace' || o.r === 'boton') {
      var fc = ficha(e);
      if (fc) { var cx = corta(fc.innerText, 140); if (cx && cx !== o.n) o.cx = cx; }
    }
    els.push(o);
  }
  var its = [], vistos = [], cand = document.querySelectorAll(FICHA);
  for (var a = 0; a < cand.length && its.length < ART; a++) {
    var c = cand[a];
    var ya = false;
    for (var b = 0; b < vistos.length; b++) { if (vistos[b].contains(c) || c.contains(vistos[b])) { ya = true; break; } }
    if (ya || !visible(c) || zona(c)) continue;
    var tc = (c.innerText || '').replace(/\s+/g, ' ').trim();
    if (tc.length < 15 || tc.length > 600 || !/\d/.test(tc)) continue;
    var dentro = c.querySelectorAll(sel), prim = -1;
    for (var d = 0; d < dentro.length; d++) { var iv = P.m.get(dentro[d]); if (iv !== undefined) { prim = iv; break; } }
    if (prim < 0) continue;
    var tit = c.querySelector('h1,h2,h3,h4,[class*="title"],[class*="name"],a');
    vistos.push(c);
    its.push({ n: corta(tit ? tit.innerText : '', 100), tx: corta(tc, 400), i: prim });
  }
  var hs = [], hn = document.querySelectorAll('h1,h2,h3');
  for (var q = 0; q < hn.length && hs.length < 12; q++) { var ht = corta(hn[q].innerText, 100); if (ht) hs.push(ht); }
  var raiz = document.querySelector('main,[role=main],article') || document.body;
  var texto = raiz ? corta(raiz.innerText, TXT) : '';
  var cap = !!document.querySelector('iframe[src*="recaptcha"],iframe[src*="hcaptcha"],iframe[src*="challenges.cloudflare"],.g-recaptcha,.h-captcha,.cf-turnstile,#challenge-form,#cf-challenge-running');
  var alto = Math.max(1, (document.documentElement.scrollHeight || 1) - vh);
  return JSON.stringify({ u: location.href, ti: corta(document.title, 120), h: hs, tx: texto, e: els, fo: fichas, it: its, cap: cap, mas: mas, y: Math.min(1, Math.max(0, (window.scrollY || 0) / alto)) });
})()