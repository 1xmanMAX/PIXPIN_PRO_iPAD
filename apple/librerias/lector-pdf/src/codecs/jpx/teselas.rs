//! **Una tesela de JPEG 2000** (ISO 15444-1 anexo B y E): geometría de componentes, resoluciones, sub-bandas,
//! recintos y bloques; árboles de etiquetas; cabeceras de paquetes con relleno de bits (B.10); las cinco
//! progresiones y los cambios de progresión (B.12, POC); cabeceras empaquetadas (PPM/PPT), SOP/EPH; y después la
//! decodificación de cada bloque (anexo D), la cuantización inversa (E.1) y la síntesis de ondículas (F).

use super::flujo::{Estilo, Flujo, Global, Poc, Siz};
use super::{ondas, t1, Fallo};

fn techo_div(a: u64, b: u64) -> u64 {
    a.div_ceil(b)
}

/// Lector de bits de las cabeceras de paquetes (B.10.1): tras un 0xFF, el siguiente byte trae 7 bits.
struct BitsCab<'a> {
    d: &'a [u8],
    i: usize,
    byte: u32,
    quedan: u32,
    ff: bool,
}

impl<'a> BitsCab<'a> {
    fn nuevo(d: &'a [u8], i: usize) -> BitsCab<'a> {
        BitsCab { d, i, byte: 0, quedan: 0, ff: false }
    }
    fn bit(&mut self) -> Result<u32, Fallo> {
        if self.quedan == 0 {
            let b = *self.d.get(self.i).ok_or(Fallo::Corto)? as u32;
            self.i += 1;
            self.quedan = if self.ff { 7 } else { 8 };
            self.byte = b;
            self.ff = b == 0xFF;
        }
        self.quedan -= 1;
        Ok((self.byte >> self.quedan) & 1)
    }
    fn bits(&mut self, n: u32) -> Result<u32, Fallo> {
        let mut v = 0u32;
        for _ in 0..n {
            v = (v << 1) | self.bit()?;
        }
        Ok(v)
    }
    /// Al final de la cabecera: al byte siguiente (y si el último era 0xFF, se salta el de relleno).
    fn alinear(&mut self) {
        self.quedan = 0;
        if self.ff {
            self.i += 1;
            self.ff = false;
        }
    }
}

/// Árbol de etiquetas (B.10.2).
struct Arbol {
    /// Por nivel (de la raíz a las hojas): ancho, alto, (valor, conocido).
    niveles: Vec<(usize, usize, Vec<(u32, bool)>)>,
}

impl Arbol {
    fn nuevo(w: usize, h: usize) -> Arbol {
        let mut dims = vec![(w.max(1), h.max(1))];
        while dims.last().map(|d| d.0 > 1 || d.1 > 1).unwrap_or(false) {
            let (a, b) = *dims.last().unwrap();
            dims.push((a.div_ceil(2), b.div_ceil(2)));
        }
        dims.reverse();
        Arbol { niveles: dims.into_iter().map(|(a, b)| (a, b, vec![(0, false); a * b])).collect() }
    }

    /// Decodifica lo necesario para saber si el valor de la hoja (x, y) es menor que `umbral`; devuelve el valor
    /// conocido hasta ahora (que es el de verdad si es menor).
    fn leer(&mut self, b: &mut BitsCab, x: usize, y: usize, umbral: u32) -> Result<u32, Fallo> {
        let n = self.niveles.len();
        let mut bajo = 0u32;
        for lv in 0..n {
            let sh = n - 1 - lv;
            let (w, _, ref mut nodos) = self.niveles[lv];
            let i = (y >> sh) * w + (x >> sh);
            let nodo = &mut nodos[i];
            if nodo.0 < bajo {
                nodo.0 = bajo;
            }
            while !nodo.1 && nodo.0 < umbral {
                if b.bit()? == 1 {
                    nodo.1 = true;
                } else {
                    nodo.0 += 1;
                }
            }
            bajo = nodo.0;
            if !nodo.1 {
                // Sin bajar más: ya se sabe que es ≥ umbral.
                return Ok(bajo);
            }
        }
        Ok(bajo)
    }
}

struct Bloque {
    x0: u32,
    y0: u32,
    x1: u32,
    y1: u32,
    incluido: bool,
    lblock: u32,
    ceros: u32,
    pasadas: u32,
    /// (datos, pasadas, cerrado).
    segs: Vec<(Vec<u8>, u32, bool)>,
}

struct Banda {
    orient: u8,
    x0: u32,
    y0: u32,
    x1: u32,
    y1: u32,
    /// Exponente del tamaño de bloque (ya acotado por el recinto).
    cbx: u32,
    cby: u32,
    /// Bloques en la rejilla absoluta: desde (bx0, by0), nbx × nby.
    bx0: u32,
    by0: u32,
    nbx: u32,
    bloques: Vec<Bloque>,
    mb: u32,
    paso: f32,
}

struct RecintoBanda {
    /// Rango de bloques (en la rejilla de la banda) que caen en el recinto.
    bx0: u32,
    by0: u32,
    nbx: u32,
    nby: u32,
    incl: Arbol,
    ceros: Arbol,
}

struct Resolucion {
    x0: u32,
    y0: u32,
    x1: u32,
    y1: u32,
    ppx: u32,
    ppy: u32,
    px0: u32,
    py0: u32,
    npw: u32,
    nph: u32,
    bandas: Vec<Banda>,
    /// Por recinto, por banda.
    recintos: Vec<Vec<RecintoBanda>>,
}

struct CompTesela {
    x0: u32,
    y0: u32,
    x1: u32,
    y1: u32,
    estilo: Estilo,
    res: Vec<Resolucion>,
    roi: u32,
}

/// El resultado de una tesela: por componente, sus muestras (ya con la inversa de MCT y el desplazamiento de
/// nivel), su rectángulo en la rejilla de ese componente reducida.
pub struct Salida {
    pub comps: Vec<(u32, u32, u32, u32, Vec<f32>)>,
}

/// Decodifica la tesela `t` descartando `reducir` niveles de resolución.
pub fn decodificar(f: &Flujo, t: usize, reducir: u32, tope: u64, cancelar: &dyn Fn() -> bool) -> Result<Salida, Fallo> {
    let tes = &f.teselas[t];
    let siz = &f.siz;
    let p = &tes.param;
    let pr = &f.principal;
    let global: Global = p.global.clone().or_else(|| pr.global.clone()).ok_or(Fallo::Formato("sin COD"))?;
    let ncomp = siz.comps.len();
    let ntx = techo_div((siz.x1 - siz.tx0) as u64, siz.tw as u64) as u32;
    let (tq, tv) = (tes.indice % ntx, tes.indice / ntx);
    let tx0 = (siz.tx0 + tq * siz.tw).max(siz.x0);
    let ty0 = (siz.ty0 + tv * siz.th).max(siz.y0);
    let tx1 = (siz.tx0 + (tq + 1) * siz.tw).min(siz.x1);
    let ty1 = (siz.ty0 + (tv + 1) * siz.th).min(siz.y1);
    let mut comps: Vec<CompTesela> = Vec::with_capacity(ncomp);
    for c in 0..ncomp {
        let e = p.estilo_c[c].clone().or_else(|| p.estilo.clone()).or_else(|| pr.estilo_c[c].clone()).or_else(|| pr.estilo.clone()).ok_or(Fallo::Formato("sin COD"))?;
        let q = p.cuant_c[c].clone().or_else(|| p.cuant.clone()).or_else(|| pr.cuant_c[c].clone()).or_else(|| pr.cuant.clone()).ok_or(Fallo::Formato("sin QCD"))?;
        let roi = if p.roi[c] > 0 { p.roi[c] } else { pr.roi[c] };
        let k = &siz.comps[c];
        let (cx0, cy0) = (techo_div(tx0 as u64, k.dx as u64) as u32, techo_div(ty0 as u64, k.dy as u64) as u32);
        let (cx1, cy1) = (techo_div(tx1 as u64, k.dx as u64) as u32, techo_div(ty1 as u64, k.dy as u64) as u32);
        let nl = e.niveles;
        // Lo más grande que se reserva es la tesela-componente a la resolución pedida (y su banda más grande).
        let red_c = (reducir.min(e.niveles)) as u64;
        let area = ((cx1 - cx0) as u64 >> red_c).max(1) * ((cy1 - cy0) as u64 >> red_c).max(1);
        if area > tope {
            return Err(Fallo::Limite);
        }
        let mut res = Vec::new();
        for r in 0..=nl {
            let esc = 1u64 << (nl - r);
            let (rx0, ry0) = (techo_div(cx0 as u64, esc) as u32, techo_div(cy0 as u64, esc) as u32);
            let (rx1, ry1) = (techo_div(cx1 as u64, esc) as u32, techo_div(cy1 as u64, esc) as u32);
            let (ppx, ppy) = e.recintos[r as usize];
            let px0 = rx0 >> ppx;
            let py0 = ry0 >> ppy;
            let npw = if rx1 > rx0 { (rx1 - 1) >> ppx } else { 0 } + 1 - px0;
            let nph = if ry1 > ry0 { (ry1 - 1) >> ppy } else { 0 } + 1 - py0;
            let (npw, nph) = if rx1 > rx0 && ry1 > ry0 { (npw, nph) } else { (0, 0) };
            // Bloques: acotados por el recinto (B-17, B-18).
            let (cbx, cby) = if r == 0 { (e.xcb.min(ppx), e.ycb.min(ppy)) } else { (e.xcb.min(ppx.saturating_sub(1)), e.ycb.min(ppy.saturating_sub(1))) };
            let orients: &[u8] = if r == 0 { &[0] } else { &[1, 2, 3] };
            let mut bandas = Vec::new();
            for &o in orients {
                let (xo, yo) = match o {
                    1 => (1u64, 0u64),
                    2 => (0, 1),
                    3 => (1, 1),
                    _ => (0, 0),
                };
                let nb = if r == 0 { nl } else { nl - r + 1 };
                let d = 1u64 << nb;
                let h = if nb > 0 { 1u64 << (nb - 1) } else { 0 };
                let bx0 = techo_div((cx0 as u64).saturating_sub(h * xo), d) as u32;
                let bx1 = techo_div((cx1 as u64).saturating_sub(h * xo), d) as u32;
                let by0 = techo_div((cy0 as u64).saturating_sub(h * yo), d) as u32;
                let by1 = techo_div((cy1 as u64).saturating_sub(h * yo), d) as u32;
                // Cuantización (E.1): el índice de la banda en QCD es LL, y luego HL, LH, HH de cada nivel.
                let idx = if r == 0 { 0 } else { 1 + 3 * (r as usize - 1) + (o as usize - 1) };
                let (eps, mu) = match q.estilo {
                    1 => {
                        let (e0, m0) = q.pasos[0];
                        let nbb = if r == 0 { nl } else { nl - r + 1 };
                        ((e0 as i64 - nl as i64 + nbb as i64).max(0) as u32, m0)
                    }
                    _ => *q.pasos.get(idx).or(q.pasos.last()).unwrap(),
                };
                let ganancia = match o {
                    0 => 0,
                    3 => 2,
                    _ => 1,
                };
                let rb = k.bits + ganancia;
                let mb = (q.guarda + eps).saturating_sub(1) + roi;
                let paso = if e.reversible { 1.0 } else { (2f64.powi(rb as i32 - eps as i32) * (1.0 + mu as f64 / 2048.0)) as f32 };
                let (gbx0, gby0) = (bx0 >> cbx, by0 >> cby);
                let nbx = if bx1 > bx0 { ((bx1 - 1) >> cbx) + 1 - gbx0 } else { 0 };
                let nby = if by1 > by0 { ((by1 - 1) >> cby) + 1 - gby0 } else { 0 };
                if nbx as u64 * nby as u64 > 1 << 22 {
                    return Err(Fallo::NoSoportado("demasiados bloques"));
                }
                let mut bloques = Vec::with_capacity((nbx * nby) as usize);
                for j in 0..nby {
                    for i in 0..nbx {
                        let gx = (gbx0 + i) << cbx;
                        let gy = (gby0 + j) << cby;
                        bloques.push(Bloque {
                            x0: gx.max(bx0),
                            y0: gy.max(by0),
                            x1: (gx + (1 << cbx)).min(bx1),
                            y1: (gy + (1 << cby)).min(by1),
                            incluido: false,
                            lblock: 3,
                            ceros: 0,
                            pasadas: 0,
                            segs: Vec::new(),
                        });
                    }
                }
                bandas.push(Banda { orient: o, x0: bx0, y0: by0, x1: bx1, y1: by1, cbx, cby, bx0: gbx0, by0: gby0, nbx, bloques, mb, paso });
            }
            // Recintos: en cada banda, el trozo de rejilla de bloques que cae dentro.
            let mut recintos = Vec::with_capacity((npw * nph) as usize);
            if npw as u64 * nph as u64 > 1 << 20 {
                return Err(Fallo::NoSoportado("demasiados recintos"));
            }
            for k in 0..npw * nph {
                let (pxi, pyi) = (px0 + k % npw, py0 + k / npw);
                let mut v = Vec::new();
                for b in &bandas {
                    let (sx, sy) = if r == 0 { (ppx, ppy) } else { (ppx.saturating_sub(1), ppy.saturating_sub(1)) };
                    // El recinto en coordenadas de la banda y en bloques.
                    let x0 = (pxi << sx).max(b.x0);
                    let x1 = ((pxi + 1) << sx).min(b.x1);
                    let y0 = (pyi << sy).max(b.y0);
                    let y1 = ((pyi + 1) << sy).min(b.y1);
                    let (bx0, nbx) = if x1 > x0 { (x0 >> b.cbx, ((x1 - 1) >> b.cbx) + 1 - (x0 >> b.cbx)) } else { (0, 0) };
                    let (by0, nby) = if y1 > y0 { (y0 >> b.cby, ((y1 - 1) >> b.cby) + 1 - (y0 >> b.cby)) } else { (0, 0) };
                    let (nbx, nby) = if nbx == 0 || nby == 0 { (0, 0) } else { (nbx, nby) };
                    v.push(RecintoBanda { bx0, by0, nbx, nby, incl: Arbol::nuevo(nbx as usize, nby as usize), ceros: Arbol::nuevo(nbx as usize, nby as usize) });
                }
                recintos.push(v);
            }
            res.push(Resolucion { x0: rx0, y0: ry0, x1: rx1, y1: ry1, ppx, ppy, px0, py0, npw, nph, bandas, recintos });
        }
        comps.push(CompTesela { x0: cx0, y0: cy0, x1: cx1, y1: cy1, estilo: e, res, roi });
    }

    // Orden de los paquetes.
    let orden = orden_de_paquetes(siz, &comps, &global, if p.poc.is_empty() { &pr.poc } else { &p.poc }, (tx0, ty0))?;
    // Las cabeceras: del propio flujo, de PPT o de PPM.
    let ppm_tesela: Vec<u8> = if f.ppm.is_empty() {
        Vec::new()
    } else {
        let mut v = Vec::new();
        let mut k = 0;
        for (i, &tp) in f.orden_partes.iter().enumerate() {
            if tp == tes.indice {
                if let Some(x) = f.ppm.get(i) {
                    v.extend_from_slice(x);
                }
                k += 1;
            }
        }
        let _ = k;
        v
    };
    let empaquetadas: Option<&[u8]> = if !ppm_tesela.is_empty() { Some(&ppm_tesela) } else if !tes.ppt.is_empty() { Some(&tes.ppt) } else { None };
    let datos = &tes.datos;
    let mut pos = 0usize;
    let mut pos_cab = 0usize;
    for (n, &(l, r, c, k)) in orden.iter().enumerate() {
        if n % 256 == 0 && cancelar() {
            return Err(Fallo::Cancelado);
        }
        let ct = &mut comps[c as usize];
        let estilo_cb = ct.estilo.cblk;
        let Some(res) = ct.res.get_mut(r as usize) else { continue };
        if pos >= datos.len() && empaquetadas.is_none() {
            break;
        }
        // SOP.
        if global.sop && datos.get(pos..pos + 2) == Some(&[0xFF, 0x91]) {
            pos += 6;
        }
        let (fuente, ini): (&[u8], usize) = match empaquetadas {
            Some(e) => (e, pos_cab),
            None => (datos, pos),
        };
        let mut b = BitsCab::nuevo(fuente, ini);
        // (banda, bloque, [(largo, pasadas)]).
        let mut incluidos: Vec<(usize, usize, Vec<(u32, u32)>)> = Vec::new();
        let r_ok = (|| -> Result<(), Fallo> {
            if b.bit()? == 0 {
                return Ok(());
            }
            for (bi, rb) in res.recintos[k as usize].iter_mut().enumerate() {
                let banda = &mut res.bandas[bi];
                for j in 0..rb.nby {
                    for i in 0..rb.nbx {
                        let gx = rb.bx0 + i - banda.bx0;
                        let gy = rb.by0 + j - banda.by0;
                        let idx = (gy * banda.nbx + gx) as usize;
                        let bl = &mut banda.bloques[idx];
                        let incl = if bl.incluido {
                            b.bit()? == 1
                        } else {
                            rb.incl.leer(&mut b, i as usize, j as usize, l + 1)? <= l
                        };
                        if !incl {
                            continue;
                        }
                        if !bl.incluido {
                            // Planos de bits a cero: el valor entero del árbol.
                            let mut v = 0;
                            loop {
                                let x = rb.ceros.leer(&mut b, i as usize, j as usize, v + 1)?;
                                if x <= v {
                                    bl.ceros = x;
                                    break;
                                }
                                v = x;
                                if v > 64 {
                                    return Err(Fallo::Formato("planos a cero"));
                                }
                            }
                            bl.incluido = true;
                        }
                        // Número de pasadas (tabla B.4).
                        let np = if b.bit()? == 0 {
                            1
                        } else if b.bit()? == 0 {
                            2
                        } else {
                            let v = b.bits(2)?;
                            if v < 3 {
                                3 + v
                            } else {
                                let v = b.bits(5)?;
                                if v < 31 {
                                    6 + v
                                } else {
                                    37 + b.bits(7)?
                                }
                            }
                        };
                        while b.bit()? == 1 {
                            bl.lblock += 1;
                            if bl.lblock > 32 {
                                return Err(Fallo::Formato("Lblock"));
                            }
                        }
                        // Los segmentos que terminan en este paquete (B.10.7.2).
                        let mut trozos = Vec::new();
                        let mut desde = bl.pasadas;
                        let fin = bl.pasadas + np;
                        let mut cuenta = 0;
                        for pn in bl.pasadas..fin {
                            cuenta += 1;
                            if termina(pn, estilo_cb) || pn + 1 == fin {
                                let bits = bl.lblock + (31 - (cuenta as u32).leading_zeros());
                                let largo = b.bits(bits.min(32))?;
                                trozos.push((largo, pn + 1 - desde));
                                desde = pn + 1;
                                cuenta = 0;
                            }
                        }
                        bl.pasadas = fin;
                        incluidos.push((bi, idx, trozos));
                    }
                }
            }
            Ok(())
        })();
        if r_ok.is_err() {
            // Cabecera rota: se para aquí (lo decodificado hasta ahora vale).
            break;
        }
        b.alinear();
        let mut fin_cab = b.i;
        if global.eph && fuente.get(fin_cab..fin_cab + 2) == Some(&[0xFF, 0x92]) {
            fin_cab += 2;
        }
        if empaquetadas.is_some() {
            pos_cab = fin_cab;
        } else {
            pos = fin_cab;
        }
        // El cuerpo: los bytes de cada bloque, en el mismo orden.
        for (bi, idx, trozos) in incluidos {
            let bl = &mut res.bandas[bi].bloques[idx];
            let mut pas = bl.pasadas - trozos.iter().map(|t| t.1).sum::<u32>();
            for (largo, np) in trozos {
                let fin = (pos + largo as usize).min(datos.len());
                let trozo = &datos[pos.min(fin)..fin];
                pos = fin;
                let ultimo_pase = pas + np - 1;
                let cerrar = termina(ultimo_pase, estilo_cb);
                match bl.segs.last_mut() {
                    Some(s) if !s.2 => {
                        s.0.extend_from_slice(trozo);
                        s.1 += np;
                        s.2 = cerrar;
                    }
                    _ => bl.segs.push((trozo.to_vec(), np, cerrar)),
                }
                pas += np;
            }
        }
    }

    // Bloques → coeficientes → síntesis, por componente.
    let mut salida = Salida { comps: Vec::with_capacity(ncomp) };
    let mut buf = vec![0i32; 4096];
    for ct in comps.iter() {
        let nl = ct.estilo.niveles;
        let red = reducir.min(nl);
        let rmax = nl - red;
        // La banda LL.
        let r0 = &ct.res[0];
        let mut actual = banda_a_f32(&r0.bandas[0], ct, &mut buf, cancelar)?;
        let (mut aw, mut ah) = ((r0.x1 - r0.x0) as usize, (r0.y1 - r0.y0) as usize);
        for r in 1..=rmax as usize {
            let rr = &ct.res[r];
            let (w, h) = ((rr.x1 - rr.x0) as usize, (rr.y1 - rr.y0) as usize);
            let bandas: Vec<Vec<f32>> = rr.bandas.iter().map(|b| banda_a_f32(b, ct, &mut buf, cancelar)).collect::<Result<_, _>>()?;
            let mut a = vec![0f32; w * h];
            // Entrelazado (F.3.3): las posiciones pares (absolutas) son de paso bajo.
            let lx0 = rr.x0.div_ceil(2) as usize;
            let hx0 = (rr.x0 / 2) as usize;
            let ly0 = rr.y0.div_ceil(2) as usize;
            let hy0 = (rr.y0 / 2) as usize;
            let anchos = [aw, (rr.bandas[0].x1 - rr.bandas[0].x0) as usize, (rr.bandas[1].x1 - rr.bandas[1].x0) as usize, (rr.bandas[2].x1 - rr.bandas[2].x0) as usize];
            let altos = [ah, (rr.bandas[0].y1 - rr.bandas[0].y0) as usize, (rr.bandas[1].y1 - rr.bandas[1].y0) as usize, (rr.bandas[2].y1 - rr.bandas[2].y0) as usize];
            // Columna de la primera muestra baja y alta de cada fila (por la paridad de x0).
            let (pl, ph) = if rr.x0 % 2 == 0 { (0usize, 1usize) } else { (1, 0) };
            for y in 0..h {
                let v = rr.y0 as usize + y;
                // Fila baja: LL y HL; alta: LH y HH.
                let (iz, de) = if v % 2 == 0 { (0usize, 1usize) } else { (2, 3) };
                let fy = if v % 2 == 0 { v / 2 - ly0 } else { v / 2 - hy0 };
                let fila = &mut a[y * w..(y + 1) * w];
                for (q, inicio) in [(iz, pl), (de, ph)] {
                    let (src, ww, hh): (&[f32], usize, usize) = if q == 0 { (&actual, anchos[0], altos[0]) } else { (&bandas[q - 1], anchos[q], altos[q]) };
                    if fy >= hh {
                        continue;
                    }
                    let s = &src[fy * ww..(fy + 1) * ww];
                    for (k, &val) in s.iter().enumerate() {
                        let x = inicio + 2 * k;
                        if x >= w {
                            break;
                        }
                        fila[x] = val;
                    }
                }
            }
            let _ = (lx0, hx0);
            ondas::nivel(&mut a, w, h, rr.x0, rr.y0, ct.estilo.reversible);
            actual = a;
            aw = w;
            ah = h;
        }
        let rr = &ct.res[rmax as usize];
        salida.comps.push((rr.x0, rr.y0, aw as u32, ah as u32, actual));
        let _ = (ct.x0, ct.y0, ct.x1, ct.y1, rr.ppx, rr.ppy);
    }
    // Inversa de la transformación de componentes (G.2, G.3).
    if global.mct && ncomp >= 3 {
        let rev = comps[0].estilo.reversible;
        let n = salida.comps[0].4.len();
        if salida.comps[1].4.len() == n && salida.comps[2].4.len() == n {
            let (a, resto) = salida.comps.split_at_mut(1);
            let (b, c) = resto.split_at_mut(1);
            let (y, cb, cr) = (&mut a[0].4, &mut b[0].4, &mut c[0].4);
            for i in 0..n {
                let (y0, y1, y2) = (y[i], cb[i], cr[i]);
                if rev {
                    let g = y0 - ondas::suelo((y2 + y1) * 0.25);
                    y[i] = y2 + g;
                    cb[i] = g;
                    cr[i] = y1 + g;
                } else {
                    y[i] = y0 + 1.402 * y2;
                    cb[i] = y0 - 0.344_13 * y1 - 0.714_14 * y2;
                    cr[i] = y0 + 1.772 * y1;
                }
            }
        }
    }
    // Desplazamiento de nivel (G.1.2).
    for (c, s) in salida.comps.iter_mut().enumerate() {
        let k = &siz.comps[c];
        if !k.con_signo {
            let d = (1u64 << (k.bits - 1).min(40)) as f32;
            s.4.iter_mut().for_each(|v| *v += d);
        }
    }
    Ok(salida)
}

fn termina(pasada: u32, estilo: u8) -> bool {
    if estilo & t1::TERMINAR != 0 {
        return true;
    }
    if estilo & t1::BYPASS != 0 {
        return pasada == 9 || (pasada >= 10 && (pasada - 10) % 3 != 0);
    }
    false
}

/// Los coeficientes reconstruidos de una banda (decodificando sus bloques).
fn banda_a_f32(b: &Banda, ct: &CompTesela, _buf: &mut Vec<i32>, cancelar: &dyn Fn() -> bool) -> Result<Vec<f32>, Fallo> {
    let (w, h) = ((b.x1 - b.x0) as usize, (b.y1 - b.y0) as usize);
    let mut v = vec![0f32; w * h];
    if w == 0 || h == 0 {
        return Ok(v);
    }
    if cancelar() {
        return Err(Fallo::Cancelado);
    }
    let roi = ct.roi;
    let reversible = ct.estilo.reversible;
    let cblk = ct.estilo.cblk;
    // Cada bloque, por su cuenta (en varios hilos si hay muchos): sus coeficientes ya reconstruidos.
    let uno = |bl: &Bloque| -> Option<Vec<f32>> {
        let (bw, bh) = ((bl.x1 - bl.x0) as usize, (bl.y1 - bl.y0) as usize);
        if bl.segs.is_empty() || bw == 0 || bh == 0 {
            return None;
        }
        let mut q = vec![0i32; bw * bh];
        let segs: Vec<t1::Segmento> = bl.segs.iter().map(|s| t1::Segmento { datos: &s.0, pasadas: s.1 }).collect();
        t1::bloque(bw, bh, b.orient, cblk, b.mb, bl.ceros, &segs, &mut q);
        let lim = if roi > 0 { (1u64 << roi.min(31)) as f32 } else { f32::MAX };
        Some(
            q.iter()
                .map(|&q| {
                    if q == 0 {
                        return 0.0;
                    }
                    let d = q.unsigned_abs();
                    // Doble de la magnitud: impar = exacta (reversible); si no, el centro del intervalo.
                    let mut m = if reversible && d & 1 == 1 { ((d - 1) / 2) as f32 } else { d as f32 * 0.5 };
                    if m >= lim {
                        m /= lim;
                    }
                    let val = m * b.paso;
                    if q < 0 {
                        -val
                    } else {
                        val
                    }
                })
                .collect(),
        )
    };
    #[cfg(feature = "paralelo")]
    let hechos: Vec<Option<Vec<f32>>> = if b.bloques.len() >= 8 {
        use rayon::prelude::*;
        b.bloques.par_iter().map(uno).collect()
    } else {
        b.bloques.iter().map(uno).collect()
    };
    #[cfg(not(feature = "paralelo"))]
    let hechos: Vec<Option<Vec<f32>>> = b.bloques.iter().map(uno).collect();
    for (bl, c) in b.bloques.iter().zip(hechos) {
        let Some(c) = c else { continue };
        let bw = (bl.x1 - bl.x0) as usize;
        let (ox, oy) = ((bl.x0 - b.x0) as usize, (bl.y0 - b.y0) as usize);
        for (y, fila) in c.chunks_exact(bw).enumerate() {
            v[(oy + y) * w + ox..(oy + y) * w + ox + bw].copy_from_slice(fila);
        }
    }
    Ok(v)
}

/// La lista de paquetes (capa, resolución, componente, recinto) en el orden del flujo (B.12), con POC si hay.
fn orden_de_paquetes(siz: &Siz, comps: &[CompTesela], g: &Global, poc: &[Poc], (tx0, ty0): (u32, u32)) -> Result<Vec<(u32, u32, u32, u32)>, Fallo> {
    let ncomp = comps.len() as u32;
    let rmax = comps.iter().map(|c| c.estilo.niveles).max().unwrap_or(0) + 1;
    let volumenes: Vec<Poc> = if poc.is_empty() {
        vec![Poc { rs: 0, cs: 0, lye: g.capas, re: rmax, ce: ncomp, orden: g.progresion }]
    } else {
        poc.to_vec()
    };
    let total: u64 = comps.iter().map(|c| c.res.iter().map(|r| (r.npw * r.nph) as u64).sum::<u64>()).sum::<u64>() * g.capas as u64;
    if total > 1 << 24 {
        return Err(Fallo::NoSoportado("demasiados paquetes"));
    }
    let mut sig: Vec<Vec<Vec<u32>>> = comps.iter().map(|c| c.res.iter().map(|r| vec![0u32; (r.npw * r.nph) as usize]).collect()).collect();
    let mut v = Vec::with_capacity(total as usize);
    // La posición de cada recinto en la rejilla de referencia (para las progresiones por posición).
    let posicion = |c: usize, r: usize, k: u32| -> (u64, u64) {
        let ct = &comps[c];
        let rr = &ct.res[r];
        let nl = ct.estilo.niveles as usize;
        let s = &siz.comps[c];
        let (pxi, pyi) = ((rr.px0 + k % rr.npw.max(1)) as u64, (rr.py0 + k / rr.npw.max(1)) as u64);
        let x = (pxi << (rr.ppx as usize + nl - r)) * s.dx as u64;
        let y = (pyi << (rr.ppy as usize + nl - r)) * s.dy as u64;
        (x.max(tx0 as u64), y.max(ty0 as u64))
    };
    for vol in &volumenes {
        let (re, ce) = (vol.re.min(rmax), vol.ce.min(ncomp));
        let lye = vol.lye.min(g.capas);
        let mut emitir = |v: &mut Vec<(u32, u32, u32, u32)>, l: u32, r: u32, c: u32, k: u32| {
            let s = &mut sig[c as usize][r as usize][k as usize];
            if *s == l {
                v.push((l, r, c, k));
                *s += 1;
            }
        };
        let tiene = |c: u32, r: u32| (r as usize) < comps[c as usize].res.len();
        let nprec = |c: u32, r: u32| {
            let rr = &comps[c as usize].res[r as usize];
            rr.npw * rr.nph
        };
        match vol.orden {
            0 => {
                for l in 0..lye {
                    for r in vol.rs..re {
                        for c in vol.cs..ce {
                            if tiene(c, r) {
                                for k in 0..nprec(c, r) {
                                    emitir(&mut v, l, r, c, k);
                                }
                            }
                        }
                    }
                }
            }
            1 => {
                for r in vol.rs..re {
                    for l in 0..lye {
                        for c in vol.cs..ce {
                            if tiene(c, r) {
                                for k in 0..nprec(c, r) {
                                    emitir(&mut v, l, r, c, k);
                                }
                            }
                        }
                    }
                }
            }
            o => {
                // RPCL (2), PCRL (3), CPRL (4): por la posición en la rejilla de cada recinto.
                let mut lista: Vec<((u64, u64, u64, u64, u64), u32, u32, u32)> = Vec::new();
                for c in vol.cs..ce {
                    for r in vol.rs..re {
                        if !tiene(c, r) {
                            continue;
                        }
                        for k in 0..nprec(c, r) {
                            let (x, y) = posicion(c as usize, r as usize, k);
                            let clave = match o {
                                2 => (r as u64, y, x, c as u64, 0),
                                3 => (y, x, c as u64, r as u64, 0),
                                _ => (c as u64, y, x, r as u64, 0),
                            };
                            lista.push((clave, r, c, k));
                        }
                    }
                }
                lista.sort_by_key(|x| x.0);
                for (_, r, c, k) in lista {
                    for l in 0..lye {
                        emitir(&mut v, l, r, c, k);
                    }
                }
            }
        }
    }
    Ok(v)
}
