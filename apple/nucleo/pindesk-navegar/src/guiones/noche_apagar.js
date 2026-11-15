(function(){
  var N = window.__pindeskNoche;
  if (!N || !N.on) return 'no';
  N.on = false;
  if (N.obs) N.obs.disconnect();
  if (N.est && N.est.parentNode) N.est.parentNode.removeChild(N.est);
  var ts = document.querySelectorAll('[data-pindesk-noche]');
  for (var i = 0; i < ts.length; i++) {
    var e = ts[i], l = [];
    try { l = JSON.parse(e.getAttribute('data-pindesk-noche') || '[]'); } catch (x) {}
    for (var k = 0; k < l.length; k++) {
      var p = l[k].split('|');
      if (p[1]) e.style.setProperty(p[0], p[1], p[2] || ''); else e.style.removeProperty(p[0]);
    }
    e.removeAttribute('data-pindesk-noche');
  }
  return 'ok';
})()