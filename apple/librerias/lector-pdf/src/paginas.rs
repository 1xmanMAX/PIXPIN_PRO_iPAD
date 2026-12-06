//! **El árbol de páginas** (ISO 32000-1, 7.7.3): las páginas en su orden, con lo que heredan de sus padres
//! (`/MediaBox`, `/CropBox`, `/Rotate`, `/Resources`), sin leer ningún contenido. Y las **etiquetas de página**
//! (12.4.2: «i, ii, iii, 1, 2...»).
//!
//! Contra archivos malos: cada nodo se visita una vez (un `/Kids` que apunta a un antepasado no hace bucle), la
//! profundidad está acotada y el número de páginas también.

use crate::documento::Documento;
use crate::objeto::{rectangulo, Dicc, Obj, Ref};
use std::collections::HashSet;
use std::sync::Arc;

const PROFUNDIDAD: usize = 256;

#[derive(Clone, Debug)]
pub struct Pagina {
    pub refe: Option<Ref>,
    pub media: [f64; 4],
    /// La `/CropBox` recortada a la `/MediaBox`: lo que se ve (lo que pinta `PdfRenderer`).
    pub crop: [f64; 4],
    /// 0, 90, 180 o 270, en el sentido de las agujas del reloj.
    pub rotacion: i32,
    pub recursos: Option<Arc<Obj>>,
    pub dicc: Arc<Obj>,
    pub unidad: f64,
}

impl Pagina {
    /// Ancho y alto de lo que se ve, en puntos, ya girado.
    pub fn tamano(&self) -> (f64, f64) {
        let w = self.crop[2] - self.crop[0];
        let h = self.crop[3] - self.crop[1];
        if self.rotacion % 180 == 0 {
            (w, h)
        } else {
            (h, w)
        }
    }

    /// Un punto del espacio de la página (puntos PDF, y hacia arriba) en el de la vista: puntos desde arriba a la
    /// izquierda de lo que se ve, ya girado.
    pub fn a_vista(&self, x: f64, y: f64) -> (f64, f64) {
        let [x0, y0, x1, y1] = self.crop;
        match self.rotacion {
            90 => (y - y0, x - x0),
            180 => (x1 - x, y - y0),
            270 => (y1 - y, x1 - x),
            _ => (x - x0, y1 - y),
        }
    }

    pub fn diccionario(&self) -> &Dicc {
        static VACIO: std::sync::OnceLock<Dicc> = std::sync::OnceLock::new();
        self.dicc.como_dicc().unwrap_or_else(|| VACIO.get_or_init(Dicc::default))
    }
}

#[derive(Clone)]
struct Heredado {
    media: Option<[f64; 4]>,
    crop: Option<[f64; 4]>,
    rotacion: Option<i64>,
    recursos: Option<Arc<Obj>>,
}

impl Documento {
    /// Las páginas, recorriendo el árbol la primera vez (luego, de memoria).
    pub fn paginas(&self) -> &[Pagina] {
        self.paginas.get_or_init(|| {
            let v = self.recorrer_paginas();
            if v.is_empty() && !self.reconstruido() {
                // Sin páginas: quizá el índice está mal. Con el reconstruido, otra vez.
                if self.reparar_ahora() {
                    return self.recorrer_paginas();
                }
            }
            v
        })
    }

    pub fn num_paginas(&self) -> usize {
        self.paginas().len()
    }

    pub fn pagina(&self, i: usize) -> Option<&Pagina> {
        self.paginas().get(i)
    }

    /// El índice de la página cuyo diccionario es `r`.
    pub fn indice_de_pagina(&self, r: Ref) -> Option<usize> {
        self.mapa_paginas().get(&r.num).copied()
    }

    fn mapa_paginas(&self) -> &std::collections::HashMap<u32, usize> {
        static_mapa(self)
    }

    fn recorrer_paginas(&self) -> Vec<Pagina> {
        let mut out = Vec::new();
        let Some(cat) = self.catalogo() else { return out };
        let Some(raiz) = cat.como_dicc().and_then(|c| c.get(b"Pages")).cloned() else { return out };
        let mut vistos: HashSet<u32> = HashSet::new();
        let inicial = Heredado { media: None, crop: None, rotacion: None, recursos: None };
        // Pila explícita: (nodo, lo heredado, profundidad). Los hijos se meten al revés para salir en orden.
        let mut pila: Vec<(Obj, Heredado, usize)> = vec![(raiz, inicial, 0)];
        while let Some((nodo, her, prof)) = pila.pop() {
            if out.len() >= self.opciones.tope_paginas || prof > PROFUNDIDAD {
                break;
            }
            let refe = nodo.como_ref();
            if let Some(r) = refe {
                if !vistos.insert(r.num) {
                    continue;
                }
            }
            let obj: Arc<Obj> = match refe {
                Some(r) => match self.objeto(r.num) {
                    Some(o) => o,
                    None => continue,
                },
                None => Arc::new(nodo.clone()),
            };
            let Some(d) = obj.como_dicc() else { continue };
            let mut h = her.clone();
            if let Some(m) = self.get(d, b"MediaBox").and_then(|o| rectangulo(&o)) {
                h.media = Some(m);
            }
            if let Some(c) = self.get(d, b"CropBox").and_then(|o| rectangulo(&o)) {
                h.crop = Some(c);
            }
            if let Some(r) = self.get(d, b"Rotate").and_then(|o| o.como_entero()) {
                h.rotacion = Some(r);
            }
            if let Some(r) = d.get(b"Resources") {
                h.recursos = Some(match r {
                    Obj::Ref(rr) => self.objeto(rr.num).unwrap_or_else(|| Arc::new(Obj::Nulo)),
                    o => Arc::new(o.clone()),
                });
            }
            let tipo = d.nombre(b"Type");
            let hijos = self.get(d, b"Kids");
            let es_nodo = tipo == Some(b"Pages") || (tipo != Some(b"Page") && hijos.as_ref().is_some_and(|k| k.como_lista().is_some()));
            if es_nodo {
                if let Some(k) = hijos.as_ref().and_then(|k| k.como_lista()) {
                    for hijo in k.iter().rev() {
                        pila.push((hijo.clone(), h.clone(), prof + 1));
                    }
                }
                continue;
            }
            // Una hoja.
            let media = h.media.unwrap_or([0.0, 0.0, 612.0, 792.0]);
            let media = if media[2] - media[0] < 1e-3 || media[3] - media[1] < 1e-3 { [0.0, 0.0, 612.0, 792.0] } else { media };
            let crop = match h.crop {
                Some(c) => {
                    let i = [c[0].max(media[0]), c[1].max(media[1]), c[2].min(media[2]), c[3].min(media[3])];
                    if i[2] - i[0] > 1e-3 && i[3] - i[1] > 1e-3 {
                        i
                    } else {
                        media
                    }
                }
                None => media,
            };
            let rotacion = (h.rotacion.unwrap_or(0).rem_euclid(360) / 90 * 90) as i32;
            let unidad = self.get(d, b"UserUnit").and_then(|o| o.como_num()).filter(|u| *u > 0.0).unwrap_or(1.0);
            out.push(Pagina { refe, media, crop, rotacion, recursos: h.recursos.clone(), dicc: obj.clone(), unidad });
        }
        out
    }

    /// Las etiquetas de todas las páginas («i», «ii», «1», «A-3»...), o None si el documento no las define.
    pub fn etiquetas(&self) -> Option<Vec<String>> {
        let cat = self.catalogo()?;
        let arbol = self.get(cat.como_dicc()?, b"PageLabels")?;
        let mut rangos: Vec<(i64, Dicc)> = Vec::new();
        self.arbol_numeros(&arbol, &mut rangos, 0, &mut HashSet::new());
        if rangos.is_empty() {
            return None;
        }
        rangos.sort_by_key(|r| r.0);
        let n = self.num_paginas();
        let mut out = Vec::with_capacity(n);
        for i in 0..n {
            let k = rangos.iter().rposition(|(desde, _)| *desde <= i as i64);
            let Some(k) = k else {
                out.push((i + 1).to_string());
                continue;
            };
            let (desde, d) = &rangos[k];
            let inicio = d.get(b"St").and_then(|o| o.como_entero()).unwrap_or(1).max(1);
            let num = inicio + (i as i64 - desde);
            let prefijo = d.get(b"P").map(|o| self.resolver(o).clone()).and_then(|o| o.como_cadena().map(crate::texto::codificaciones::texto_pdf)).unwrap_or_default();
            let cuerpo = match d.nombre(b"S") {
                Some(b"D") => num.to_string(),
                Some(b"R") => romano(num).to_uppercase(),
                Some(b"r") => romano(num),
                Some(b"A") => letras(num).to_uppercase(),
                Some(b"a") => letras(num),
                _ => String::new(),
            };
            out.push(prefijo + &cuerpo);
        }
        Some(out)
    }

    fn arbol_numeros(&self, nodo: &Obj, out: &mut Vec<(i64, Dicc)>, prof: usize, vistos: &mut HashSet<u32>) {
        if prof > 32 || out.len() > 100_000 {
            return;
        }
        if let Some(r) = nodo.como_ref() {
            if !vistos.insert(r.num) {
                return;
            }
        }
        let v = self.resolver(nodo);
        let Some(d) = v.como_dicc() else { return };
        if let Some(nums) = self.get(d, b"Nums") {
            if let Some(l) = nums.como_lista() {
                for par in l.chunks(2) {
                    if let [k, val] = par {
                        if let (Some(k), Some(dd)) = (k.como_entero(), self.resolver(val).como_dicc()) {
                            out.push((k, dd.clone()));
                        }
                    }
                }
            }
        }
        if let Some(kids) = self.get(d, b"Kids") {
            if let Some(l) = kids.como_lista() {
                for k in l {
                    self.arbol_numeros(k, out, prof + 1, vistos);
                }
            }
        }
    }
}

fn static_mapa(d: &Documento) -> &std::collections::HashMap<u32, usize> {
    d.mapa_paginas_celda().get_or_init(|| {
        d.paginas().iter().enumerate().filter_map(|(i, p)| p.refe.map(|r| (r.num, i))).collect()
    })
}

pub fn romano(mut n: i64) -> String {
    if n <= 0 || n > 100_000 {
        return n.to_string();
    }
    let t = [(1000, "m"), (900, "cm"), (500, "d"), (400, "cd"), (100, "c"), (90, "xc"), (50, "l"), (40, "xl"), (10, "x"), (9, "ix"), (5, "v"), (4, "iv"), (1, "i")];
    let mut s = String::new();
    for (v, l) in t {
        while n >= v {
            s.push_str(l);
            n -= v;
        }
    }
    s
}

/// a..z, luego aa..zz, aaa... (12.4.2).
pub fn letras(n: i64) -> String {
    if n <= 0 || n > 100_000 {
        return n.to_string();
    }
    let n = n - 1;
    let c = (b'a' + (n % 26) as u8) as char;
    std::iter::repeat_n(c, (n / 26 + 1) as usize).collect()
}

#[cfg(test)]
mod pruebas {
    use super::*;
    #[test]
    fn numeracion() {
        assert_eq!(romano(14), "xiv");
        assert_eq!(letras(1), "a");
        assert_eq!(letras(28), "bb");
    }
}
