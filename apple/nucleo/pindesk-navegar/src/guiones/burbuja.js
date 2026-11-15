(function(texto, oscuro){
  var H = document.getElementById('pindesk-burbuja');
  if (!texto) { if (H && H.parentNode) H.parentNode.removeChild(H); return 'fuera'; }
  if (!H) {
    H = document.createElement('div');
    H.id = 'pindesk-burbuja';
    H.setAttribute('aria-hidden', 'true');
    H.setAttribute('data-pindesk-sin-noche', '1');
    H.style.cssText = 'position:fixed;left:16px;bottom:16px;z-index:2147483647;pointer-events:none;margin:0;padding:0;border:0';
    var R = H.attachShadow({ mode: 'closed' });
    var c = document.createElement('div');
    c.style.cssText = 'font:600 13px Segoe UI,system-ui,sans-serif;padding:8px 14px;border-radius:18px;max-width:420px;box-shadow:0 4px 16px rgba(0,0,0,.25);display:flex;gap:8px;align-items:center;transition:opacity .2s';
    var p = document.createElement('span');
    p.textContent = 'WEB';
    p.style.cssText = 'font:700 10px Segoe UI,system-ui,sans-serif;letter-spacing:.06em;padding:2px 6px;border-radius:8px;background:#1C7ED6;color:#fff';
    var t = document.createElement('span');
    c.appendChild(p); c.appendChild(t); R.appendChild(c);
    H.__c = c; H.__t = t;
    (document.body || document.documentElement).appendChild(H);
  }
  H.__t.textContent = texto;
  H.__c.style.background = oscuro ? '#25262b' : '#ffffff';
  H.__c.style.color = oscuro ? '#e9ecef' : '#212529';
  return 'ok';
})(%TEXTO%, %OSCURO%)