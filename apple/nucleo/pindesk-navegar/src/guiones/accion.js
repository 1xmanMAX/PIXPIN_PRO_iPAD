(function(id, op, arg){
  function r(o) { return JSON.stringify(o); }
  if (op === 'desplazar') { window.scrollBy(0, (arg === 'arriba' ? -1 : 1) * (window.innerHeight || 600) * 0.8); return r({ ok: true }); }
  var P = window.__pindesk;
  var e = (P && P.els) ? P.els[id] : null;
  if (!e || !e.isConnected) return r({ ok: false, err: 'sin-elemento' });
  var tg = e.tagName.toLowerCase(), ty = (e.getAttribute('type') || '').toLowerCase();
  try { e.scrollIntoView({ block: 'center' }); } catch (x) {}
  if (op === 'pulsar') { try { e.focus(); } catch (x) {} e.click(); return r({ ok: true }); }
  if (op === 'escribir') {
    if (ty === 'password' || /cc-|password|one-time-code/.test((e.getAttribute('autocomplete') || '').toLowerCase())) return r({ ok: false, err: 'sensible' });
    if (e.isContentEditable && tg !== 'input' && tg !== 'textarea') { e.focus(); e.textContent = arg; e.dispatchEvent(new Event('input', { bubbles: true })); return r({ ok: true }); }
    if (tg !== 'input' && tg !== 'textarea') return r({ ok: false, err: 'no-es-campo' });
    try { e.focus(); } catch (x) {}
    var proto = tg === 'textarea' ? HTMLTextAreaElement.prototype : HTMLInputElement.prototype;
    var d = Object.getOwnPropertyDescriptor(proto, 'value');
    if (d && d.set) d.set.call(e, arg); else e.value = arg;
    e.dispatchEvent(new Event('input', { bubbles: true }));
    e.dispatchEvent(new Event('change', { bubbles: true }));
    return r({ ok: true });
  }
  if (op === 'elegir') {
    if (tg === 'select') {
      var b = (arg || '').toLowerCase().trim(), hit = -1, i;
      for (i = 0; i < e.options.length; i++) { var t = (e.options[i].text || '').toLowerCase().trim(), v = (e.options[i].value || '').toLowerCase(); if (t === b || v === b) { hit = i; break; } }
      if (hit < 0) for (i = 0; i < e.options.length; i++) { if ((e.options[i].text || '').toLowerCase().indexOf(b) >= 0) { hit = i; break; } }
      if (hit < 0) return r({ ok: false, err: 'sin-opcion' });
      e.selectedIndex = hit;
      e.dispatchEvent(new Event('input', { bubbles: true }));
      e.dispatchEvent(new Event('change', { bubbles: true }));
      return r({ ok: true, v: e.options[hit].text });
    }
    e.click();
    return r({ ok: true });
  }
  if (op === 'enviar') {
    var f = e.form || (e.closest && e.closest('form'));
    if (f) { if (f.requestSubmit) { try { f.requestSubmit(); } catch (x) { f.submit(); } } else f.submit(); return r({ ok: true }); }
    ['keydown', 'keypress', 'keyup'].forEach(function(n) { e.dispatchEvent(new KeyboardEvent(n, { key: 'Enter', code: 'Enter', keyCode: 13, which: 13, bubbles: true })); });
    return r({ ok: true, sinFormulario: true });
  }
  if (op === 'marcar') {
    e.style.setProperty('outline', '3px solid #ffb300', 'important');
    e.style.setProperty('outline-offset', '2px', 'important');
    if (arg) {
      var n = document.createElement('span');
      n.textContent = arg;
      n.setAttribute('data-pindesk-nota', '1');
      n.style.cssText = 'background:#ffb300;color:#222;font:600 12px sans-serif;padding:2px 6px;border-radius:8px;margin-left:6px;position:relative;z-index:2147483647';
      if (e.parentNode) e.parentNode.insertBefore(n, e.nextSibling);
    }
    return r({ ok: true });
  }
  return r({ ok: false, err: 'op' });
})(%ID%, %OP%, %ARG%)