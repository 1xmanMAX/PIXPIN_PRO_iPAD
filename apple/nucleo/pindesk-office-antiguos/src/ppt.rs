//! **PowerPoint 97-2003 (`.ppt`, `.pps`, `.pot`) leido por dentro** (Android
//! `LectorPpt.kt`). Lector propio y acotado a partir de la especificacion
//! publica [MS-PPT] y [MS-ODRAW] (sin codigo de terceros), para que se pueda
//! **leer**:
//!
//! - el orden de las diapositivas (`Current User` → `UserEditAtom` →
//!   directorio de persistencia → `SlideListWithText`);
//! - en cada una, sus formas (Office Art) con su sitio (`ClientAnchor`, y
//!   `ChildAnchor` dentro de grupos), su texto (en la forma o en la lista de
//!   textos de la diapositiva, por `OutlineTextRefAtom`) con negrita,
//!   cursiva, subrayado, tamano, color, vinetas y alineacion
//!   (`StyleTextPropAtom`), su relleno y sus fotos (flujo `Pictures`);
//! - el fondo y las notas del orador.
//!
//! Lo que no: animaciones, transiciones, graficos incrustados (se ve su foto
//! si la trae), WordArt, degradados y lo que viene de la maestra salvo los
//! colores. Un `.ppt` cifrado se reconoce y se dice.

use std::collections::HashMap;

use pindesk_hojas::cfb::Cfb;

use crate::Motivo;
use crate::bytes::{de_cp1252, i16a, i32a, trozo, u8a, u16a};
use crate::imagenes;
use crate::modelo::*;

pub(crate) fn leer(cfb: &Cfb) -> Result<Presentacion, Motivo> {
    let doc = crate::doc::flujo(cfb, "PowerPoint Document")?.ok_or(Motivo::Danado)?;
    let fotos = crate::doc::flujo(cfb, "Pictures")?.unwrap_or_default();
    let cu = crate::doc::flujo(cfb, "Current User")?.ok_or(Motivo::Danado)?;
    LectorPpt {
        doc,
        fotos,
        persistencia: HashMap::new(),
        bses: Vec::new(),
        fuentes: HashMap::new(),
        ancho: 5760,
        alto: 4320,
        esquema: [
            0xFFFFFF, 0x000000, 0x808080, 0x000000, 0xBBE0E3, 0x333399, 0x009999, 0x99CC00,
        ],
    }
    .leer(&cu)
}

#[derive(Clone, Copy)]
struct Registro {
    ver: i32,
    instancia: i32,
    tipo: i32,
    ini: i64,
    largo: i64,
}

impl Registro {
    fn datos(&self) -> i64 {
        self.ini + 8
    }
    fn fin(&self) -> i64 {
        self.ini + 8 + self.largo
    }
}

fn registro(b: &[u8], o: i64) -> Option<Registro> {
    if o < 0 || o + 8 > b.len() as i64 {
        return None;
    }
    let vi = u16a(b, o);
    let largo = i64::from(i32a(b, o + 4));
    if largo < 0 || o + 8 + largo > b.len() as i64 {
        return None;
    }
    Some(Registro {
        ver: vi & 0xF,
        instancia: vi >> 4,
        tipo: u16a(b, o + 2),
        ini: o,
        largo,
    })
}

fn hijos(b: &[u8], r: &Registro) -> Vec<Registro> {
    let mut l = Vec::new();
    let mut o = r.datos();
    while o + 8 <= r.fin() {
        let Some(h) = registro(b, o) else { break };
        if h.fin() > r.fin() {
            break;
        }
        l.push(h);
        o = h.fin();
    }
    l
}

struct TextoDeLista {
    tipo: i32,
    texto: String,
    estilo: Option<Registro>,
    usado: bool,
}

/// Un rectangulo en las unidades de la diapositiva (maestras: 576 por pulgada).
#[derive(Clone, Copy)]
struct Ancla {
    izq: i64,
    arr: i64,
    der: i64,
    aba: i64,
}

/// La traslacion de las coordenadas de hijo de un grupo al espacio de la
/// diapositiva.
#[derive(Clone, Copy)]
struct Marco {
    propia: Ancla,
    gi: i64,
    ga: i64,
    sx: f64,
    sy: f64,
}

impl Marco {
    fn aplicar(&self, a: Ancla) -> Ancla {
        let p = self.propia;
        Ancla {
            izq: (p.izq as f64 + (a.izq - self.gi) as f64 * self.sx) as i64,
            arr: (p.arr as f64 + (a.arr - self.ga) as f64 * self.sy) as i64,
            der: (p.izq as f64 + (a.der - self.gi) as f64 * self.sx) as i64,
            aba: (p.arr as f64 + (a.aba - self.ga) as f64 * self.sy) as i64,
        }
    }
}

struct CarRun {
    cuantos: i64,
    negrita: Option<bool>,
    cursiva: Option<bool>,
    subrayado: Option<bool>,
    tamano: Option<i32>,
    color: Option<u32>,
    fuente: Option<i32>,
}

struct ParRun {
    cuantos: i64,
    nivel: i32,
    vineta: Option<bool>,
    alin: Option<i32>,
}

struct LectorPpt {
    doc: Vec<u8>,
    fotos: Vec<u8>,
    persistencia: HashMap<i64, i64>,
    bses: Vec<i64>,
    fuentes: HashMap<i32, String>,
    ancho: i64,
    alto: i64,
    esquema: [u32; 8],
}

fn emu(v: i64) -> i64 {
    v.saturating_mul(914_400) / 576
}

fn es_titulo(tipo: i32) -> bool {
    tipo == 0 || tipo == 6
}

impl LectorPpt {
    fn i32(&self, o: i64) -> i32 {
        i32a(&self.doc, o)
    }

    fn leer(mut self, cu: &[u8]) -> Result<Presentacion, Motivo> {
        let atomo = registro(cu, 0).ok_or(Motivo::Danado)?;
        if atomo.tipo != 0x0FF6 {
            return Err(Motivo::Danado);
        }
        let token = i32a(cu, atomo.datos() + 4) as u32;
        if token == 0xF3D1_C4DF {
            return Err(Motivo::Cifrado);
        }
        let mut edicion = i64::from(i32a(cu, atomo.datos() + 8));
        // Las ediciones, de la ultima a la primera: la mas nueva manda.
        let mut doc_ref: i64 = -1;
        let mut vueltas = 0;
        while edicion > 0 && vueltas < 1000 {
            vueltas += 1;
            let Some(ue) = registro(&self.doc, edicion) else {
                break;
            };
            if ue.tipo != 0x0FF5 {
                break;
            }
            if doc_ref < 0 {
                doc_ref = i64::from(self.i32(ue.datos() + 16));
            }
            if ue.largo >= 0x20 && self.i32(ue.datos() + 28) != 0 {
                return Err(Motivo::Cifrado);
            }
            if let Some(pd) = registro(&self.doc, i64::from(self.i32(ue.datos() + 12)))
                && pd.tipo == 0x1772
            {
                let mut o = pd.datos();
                while o + 4 <= pd.fin() {
                    let v = self.i32(o) as u32;
                    o += 4;
                    let id = i64::from(v & 0xFFFFF);
                    let n = i64::from(v >> 20);
                    for k in 0..n {
                        if o + 4 > pd.fin() {
                            break;
                        }
                        let destino = i64::from(self.i32(o));
                        self.persistencia.entry(id + k).or_insert(destino);
                        o += 4;
                    }
                }
            }
            let anterior = i64::from(self.i32(ue.datos() + 8));
            if anterior >= edicion {
                break;
            }
            edicion = anterior;
        }
        let contenedor = self
            .persistencia
            .get(&doc_ref)
            .and_then(|&o| registro(&self.doc, o))
            .filter(|r| r.tipo == 0x03E8)
            .or_else(|| self.buscar_documento())
            .ok_or(Motivo::Danado)?;
        // 0 diapositivas, 2 notas: (persistIdRef, slideId) y los textos de cada diapositiva.
        let mut lista_diapositivas: Vec<(i64, Vec<TextoDeLista>)> = Vec::new();
        let mut notas_por_id: HashMap<i32, i64> = HashMap::new();
        for h in hijos(&self.doc, &contenedor) {
            match h.tipo {
                0x03E9 => {
                    self.ancho = i64::from(self.i32(h.datos()));
                    self.alto = i64::from(self.i32(h.datos() + 4));
                }
                0x03F2 => self.leer_fuentes(&h),
                0x040B => self.leer_almacen(&h, 0),
                0x0FF0 => {
                    // Indice en `lista_diapositivas` de la diapositiva en curso.
                    let mut actual: Option<usize> = None;
                    let mut tipo_texto = 4;
                    for x in hijos(&self.doc, &h) {
                        match x.tipo {
                            0x03F3 => {
                                let r = i64::from(self.i32(x.datos()));
                                if h.instancia == 0 {
                                    lista_diapositivas.push((r, Vec::new()));
                                    actual = Some(lista_diapositivas.len() - 1);
                                } else {
                                    if h.instancia == 2 {
                                        notas_por_id.insert(self.i32(x.datos() + 12), r);
                                    }
                                    actual = None;
                                }
                            }
                            0x0F9F => tipo_texto = self.i32(x.datos()),
                            0x0FA0 | 0x0FA8 => {
                                if let Some(a) = actual {
                                    let texto = self.texto_de(&x);
                                    lista_diapositivas[a].1.push(TextoDeLista {
                                        tipo: tipo_texto,
                                        texto,
                                        estilo: None,
                                        usado: false,
                                    });
                                }
                            }
                            0x0FA1 => {
                                if let Some(a) = actual
                                    && let Some(t) = lista_diapositivas[a].1.last_mut()
                                {
                                    t.estilo = Some(x);
                                }
                            }
                            _ => {}
                        }
                    }
                }
                _ => {}
            }
        }
        if self.ancho <= 0 || self.alto <= 0 || self.ancho > 1_000_000 || self.alto > 1_000_000 {
            self.ancho = 5760;
            self.alto = 4320;
        }
        let mut diapositivas = Vec::new();
        for (r, mut textos) in lista_diapositivas {
            diapositivas.push(self.diapositiva(r, &mut textos, &notas_por_id));
        }
        Ok(Presentacion {
            ancho: emu(self.ancho),
            alto: emu(self.alto),
            diapositivas,
        })
    }

    fn buscar_documento(&self) -> Option<Registro> {
        let mut o = 0;
        while o + 8 <= self.doc.len() as i64 {
            let r = registro(&self.doc, o)?;
            if r.tipo == 0x03E8 {
                return Some(r);
            }
            o = r.fin();
        }
        None
    }

    fn texto_de(&self, r: &Registro) -> String {
        if r.tipo == 0x0FA0 {
            let unidades: Vec<u16> = (0..r.largo / 2)
                .map(|k| u16a(&self.doc, r.datos() + 2 * k) as u16)
                .collect();
            String::from_utf16_lossy(&unidades)
        } else {
            de_cp1252(trozo(&self.doc, r.datos(), r.fin()))
        }
    }

    fn leer_fuentes(&mut self, env: &Registro) {
        for h in hijos(&self.doc, env) {
            if h.tipo != 0x07D5 {
                continue;
            }
            for f in hijos(&self.doc, &h) {
                if f.tipo != 0x0FB7 {
                    continue;
                }
                let mut u = Vec::new();
                for k in 0..32 {
                    let c = u16a(&self.doc, f.datos() + 2 * k) as u16;
                    if c == 0 {
                        break;
                    }
                    u.push(c);
                }
                self.fuentes
                    .insert(f.instancia, String::from_utf16_lossy(&u));
            }
        }
    }

    fn leer_almacen(&mut self, r: &Registro, nivel: u32) {
        if nivel > 6 {
            return;
        }
        for h in hijos(&self.doc, r) {
            if h.tipo == 0xF007 {
                let o = i64::from(self.i32(h.datos() + 28));
                self.bses.push(o);
            } else if h.ver == 0xF {
                self.leer_almacen(&h, nivel + 1);
            }
        }
    }

    fn foto(&self, pib: i32) -> Option<Vec<u8>> {
        let i = usize::try_from(pib.checked_sub(1)?).ok()?;
        let o = *self.bses.get(i)?;
        imagenes::de_blip(&self.fotos, o)
    }

    // ---------------------------------------------------------- diapositivas

    fn diapositiva(
        &mut self,
        r: i64,
        textos: &mut [TextoDeLista],
        notas_por_id: &HashMap<i32, i64>,
    ) -> Diapositiva {
        let Some(sl) = self
            .persistencia
            .get(&r)
            .and_then(|&o| registro(&self.doc, o))
        else {
            return Diapositiva {
                piezas: self.textos_sueltos(textos),
                ..Default::default()
            };
        };
        let mut piezas = Vec::new();
        let mut fondo = None;
        let mut notas_id = 0;
        let hijos_sl = hijos(&self.doc, &sl);
        if let Some(cs) = hijos_sl.iter().find(|h| h.tipo == 0x07F0) {
            let mut e = [0u32; 8];
            for (k, v) in e.iter_mut().enumerate() {
                *v = self.rgb(cs.datos() + 4 * k as i64);
            }
            self.esquema = e;
        }
        for h in &hijos_sl {
            match h.tipo {
                0x03EF => notas_id = self.i32(h.datos() + 16),
                0x040C => {
                    for dg in hijos(&self.doc, h) {
                        if dg.tipo != 0xF002 {
                            continue;
                        }
                        for x in hijos(&self.doc, &dg) {
                            match x.tipo {
                                0xF003 => self.grupo(&x, &mut piezas, textos, None, 0),
                                0xF004 => match self.forma(&x, textos, None) {
                                    Some((_, Some(f))) => fondo = Some(f),
                                    Some((Some(pz), None)) => piezas.push(pz),
                                    _ => {}
                                },
                                _ => {}
                            }
                        }
                    }
                }
                _ => {}
            }
        }
        piezas.extend(self.textos_sueltos(textos));
        let notas = notas_por_id
            .get(&notas_id)
            .map(|&r| self.notas_de(r))
            .unwrap_or_default();
        Diapositiva {
            piezas,
            fondo,
            notas,
        }
    }

    /// Los textos de la lista que ninguna forma uso: un titulo arriba y el
    /// cuerpo debajo.
    fn textos_sueltos(&self, textos: &mut [TextoDeLista]) -> Vec<Pieza> {
        let (a, h) = (emu(self.ancho), emu(self.alto));
        let mut r = Vec::new();
        for t in textos.iter_mut() {
            if t.usado || t.texto.trim().is_empty() {
                continue;
            }
            t.usado = true;
            let titulo = es_titulo(t.tipo);
            let caja = if titulo {
                Caja {
                    x: a / 20,
                    y: h / 25,
                    ancho: a * 9 / 10,
                    alto: h / 6,
                }
            } else {
                Caja {
                    x: a / 20,
                    y: h * 22 / 100,
                    ancho: a * 9 / 10,
                    alto: h * 7 / 10,
                }
            };
            r.push(Pieza::Texto(CajaDeTexto {
                caja,
                parrafos: self.parrafos(&t.texto, t.estilo.as_ref(), t.tipo),
                relleno: None,
                borde: None,
                es_titulo: titulo,
            }));
        }
        r
    }

    /// Un grupo: `marco` traslada sus coordenadas de hijo al espacio de la
    /// diapositiva.
    fn grupo(
        &mut self,
        g: &Registro,
        piezas: &mut Vec<Pieza>,
        textos: &mut [TextoDeLista],
        marco: Option<Marco>,
        nivel: u32,
    ) {
        if nivel > 8 {
            return;
        }
        let hs = hijos(&self.doc, g);
        let mut transformar = marco;
        if let Some(primero) = hs.first().filter(|h| h.tipo == 0xF004) {
            let dentro = hijos(&self.doc, primero);
            let fspgr = dentro.iter().find(|h| h.tipo == 0xF009);
            let propia = self.ancla_de(&dentro, marco);
            if let (Some(f), Some(p)) = (fspgr, propia) {
                let gi = i64::from(self.i32(f.datos()));
                let ga = i64::from(self.i32(f.datos() + 4));
                let gd = i64::from(self.i32(f.datos() + 8));
                let gb = i64::from(self.i32(f.datos() + 12));
                let sx = (p.der - p.izq) as f64 / (gd - gi).max(1) as f64;
                let sy = (p.aba - p.arr) as f64 / (gb - ga).max(1) as f64;
                // El marco de este grupo ya lleva hechas las cuentas de los de fuera.
                transformar = Some(Marco {
                    propia: p,
                    gi,
                    ga,
                    sx,
                    sy,
                });
            }
        }
        for (k, h) in hs.iter().enumerate() {
            match h.tipo {
                0xF003 => self.grupo(h, piezas, textos, transformar, nivel + 1),
                0xF004 if k > 0 || nivel == 0 => {
                    if let Some((Some(pz), _)) = self.forma(h, textos, transformar) {
                        piezas.push(pz);
                    }
                }
                _ => {}
            }
        }
    }

    fn ancla_de(&self, dentro: &[Registro], marco: Option<Marco>) -> Option<Ancla> {
        if let Some(c) = dentro.iter().find(|h| h.tipo == 0xF00F) {
            let a = Ancla {
                izq: i64::from(self.i32(c.datos())),
                arr: i64::from(self.i32(c.datos() + 4)),
                der: i64::from(self.i32(c.datos() + 8)),
                aba: i64::from(self.i32(c.datos() + 12)),
            };
            return Some(match marco {
                Some(m) => m.aplicar(a),
                None => a,
            });
        }
        if let Some(c) = dentro.iter().find(|h| h.tipo == 0xF010) {
            let d = c.datos();
            return Some(if c.largo >= 16 {
                Ancla {
                    izq: i64::from(self.i32(d + 4)),
                    arr: i64::from(self.i32(d)),
                    der: i64::from(self.i32(d + 8)),
                    aba: i64::from(self.i32(d + 12)),
                }
            } else {
                Ancla {
                    izq: i64::from(i16a(&self.doc, d + 2)),
                    arr: i64::from(i16a(&self.doc, d)),
                    der: i64::from(i16a(&self.doc, d + 4)),
                    aba: i64::from(i16a(&self.doc, d + 6)),
                }
            });
        }
        None
    }

    /// Una forma: la pieza que sale y, si es el fondo, su color.
    fn forma(
        &self,
        sp: &Registro,
        textos: &mut [TextoDeLista],
        marco: Option<Marco>,
    ) -> Option<(Option<Pieza>, Option<u32>)> {
        let dentro = hijos(&self.doc, sp);
        let fsp = dentro.iter().find(|h| h.tipo == 0xF00A)?;
        let banderas = self.i32(fsp.datos() + 4);
        if banderas & 0x8 != 0 {
            return None;
        }
        let mut props: HashMap<i32, i32> = HashMap::new();
        if let Some(opt) = dentro.iter().find(|h| h.tipo == 0xF00B) {
            for k in 0..i64::from(opt.instancia) {
                let q = opt.datos() + k * 6;
                if q + 6 > opt.fin() {
                    break;
                }
                props.insert(u16a(&self.doc, q) & 0x3FFF, self.i32(q + 2));
            }
        }
        let relleno = props.get(&0x0181).and_then(|&c| {
            let lleno = props.get(&0x01BF).is_none_or(|&b| {
                if b & 0x0010_0000 != 0 {
                    b & 0x10 != 0
                } else {
                    true
                }
            });
            if lleno { self.color_de_arte(c) } else { None }
        });
        if banderas & 0x400 != 0 {
            return Some((None, relleno));
        }
        if banderas & 0x1 != 0 {
            return None;
        }
        let mut ancla = self.ancla_de(&dentro, marco);
        // El texto: en la propia forma o en la lista de la diapositiva.
        let mut parrafos: Option<Vec<Parrafo>> = None;
        let mut titulo = false;
        let mut colocador = -1;
        if let Some(cd) = dentro.iter().find(|h| h.tipo == 0xF011)
            && let Some(x) = hijos(&self.doc, cd).iter().find(|h| h.tipo == 0x0BC3)
        {
            colocador = u8a(&self.doc, x.datos() + 4);
        }
        if let Some(tb) = dentro.iter().find(|h| h.tipo == 0xF00D) {
            let mut tipo_texto = 4;
            let mut texto: Option<String> = None;
            let mut estilo: Option<Registro> = None;
            for x in hijos(&self.doc, tb) {
                match x.tipo {
                    0x0F9F => tipo_texto = self.i32(x.datos()),
                    0x0FA0 | 0x0FA8 => texto = Some(self.texto_de(&x)),
                    0x0FA1 => estilo = Some(x),
                    0x0F9E => {
                        if let Ok(i) = usize::try_from(self.i32(x.datos()))
                            && let Some(t) = textos.get_mut(i)
                        {
                            t.usado = true;
                            texto = Some(t.texto.clone());
                            estilo = t.estilo;
                            tipo_texto = t.tipo;
                        }
                    }
                    _ => {}
                }
            }
            if let Some(t) = texto {
                parrafos = Some(self.parrafos(&t, estilo.as_ref(), tipo_texto));
                titulo = es_titulo(tipo_texto);
            }
        }
        let (an, al) = (self.ancho, self.alto);
        let ancla = ancla.take().unwrap_or_else(|| {
            // Sin sitio propio (un marcador que se queda con el de la maestra): el de siempre.
            if titulo || matches!(colocador, 0x0D | 0x0F | 0x01 | 0x03) {
                Ancla {
                    izq: an / 20,
                    arr: al / 25,
                    der: an * 19 / 20,
                    aba: al / 5,
                }
            } else {
                Ancla {
                    izq: an / 20,
                    arr: al * 22 / 100,
                    der: an * 19 / 20,
                    aba: al * 92 / 100,
                }
            }
        });
        let caja = Caja {
            x: emu(ancla.izq),
            y: emu(ancla.arr),
            ancho: emu((ancla.der - ancla.izq).max(1)),
            alto: emu((ancla.aba - ancla.arr).max(1)),
        };
        if let Some(&pib) = props.get(&0x0104)
            && let Some(b) = self.foto(pib)
        {
            let extension = imagenes::extension(&b).unwrap_or("png").to_string();
            return Some((
                Some(Pieza::Foto {
                    caja,
                    imagen: Imagen {
                        bytes: b,
                        extension,
                        ancho: 0.0,
                        alto: 0.0,
                    },
                }),
                None,
            ));
        }
        let ps = parrafos.unwrap_or_default();
        if ps.is_empty() && relleno.is_none() {
            return None;
        }
        Some((
            Some(Pieza::Texto(CajaDeTexto {
                caja,
                parrafos: ps,
                relleno,
                borde: None,
                es_titulo: titulo,
            })),
            None,
        ))
    }

    fn notas_de(&self, r: i64) -> String {
        let Some(n) = self
            .persistencia
            .get(&r)
            .and_then(|&o| registro(&self.doc, o))
        else {
            return String::new();
        };
        let mut sb = String::new();
        self.bajar_notas(&n, 0, &mut sb);
        sb.trim().to_string()
    }

    fn bajar_notas(&self, r: &Registro, nivel: u32, sb: &mut String) {
        if nivel > 10 {
            return;
        }
        for h in hijos(&self.doc, r) {
            if h.tipo == 0xF00D {
                let mut tipo = 4;
                for x in hijos(&self.doc, &h) {
                    match x.tipo {
                        0x0F9F => tipo = self.i32(x.datos()),
                        0x0FA0 | 0x0FA8 if tipo == 2 => {
                            if !sb.is_empty() {
                                sb.push('\n');
                            }
                            sb.push_str(&self.texto_de(&x).replace(['\r', '\u{b}'], "\n"));
                        }
                        _ => {}
                    }
                }
            } else if h.ver == 0xF {
                self.bajar_notas(&h, nivel + 1, sb);
            }
        }
    }

    // ---------------------------------------------------------- texto

    /// Los parrafos de `texto` con el formato de su `StyleTextPropAtom` (si
    /// no se entiende, sin formato).
    fn parrafos(&self, texto: &str, estilo: Option<&Registro>, tipo_texto: i32) -> Vec<Parrafo> {
        let largo = texto.encode_utf16().count() as i64 + 1;
        let (pars, cars) = match estilo {
            Some(r) => self.estilos(r, largo),
            None => (Vec::new(), Vec::new()),
        };
        let cuerpo = matches!(tipo_texto, 1 | 7 | 8);
        let tamano_base: f32 = match tipo_texto {
            0 => 40.0,
            6 => 44.0,
            1 | 5 | 7 | 8 => 28.0,
            2 => 12.0,
            _ => 18.0,
        };
        let mut salida: Vec<Parrafo> = Vec::new();
        let (mut pi, mut p_usados) = (0usize, 0i64);
        let (mut ci, mut c_usados) = (0usize, 0i64);
        for linea in texto.split('\r') {
            let pr = pars.get(pi);
            let mut tramos = Vec::new();
            let mut sb = String::new();
            let mut actual: Option<Estilo> = None;
            let cerrar = |sb: &mut String, actual: &Option<Estilo>, tramos: &mut Vec<Tramo>| {
                if !sb.is_empty()
                    && let Some(e) = actual
                {
                    tramos.push(Tramo::texto(std::mem::take(sb), e.clone()));
                }
            };
            let mut unidades = 0i64;
            for ch in linea.chars() {
                let cr = cars.get(ci);
                let nivel = pr.map_or(0, |p| p.nivel);
                let tamano = cr
                    .and_then(|c| c.tamano)
                    .map(|t| t as f32)
                    .unwrap_or(tamano_base - if cuerpo { 4.0 * nivel as f32 } else { 0.0 })
                    .max(6.0);
                let e = Estilo {
                    negrita: cr.and_then(|c| c.negrita).unwrap_or(false),
                    cursiva: cr.and_then(|c| c.cursiva).unwrap_or(false),
                    subrayado: cr.and_then(|c| c.subrayado).unwrap_or(false),
                    tamano: Some(tamano),
                    color: cr.and_then(|c| c.color),
                    fuente: cr
                        .and_then(|c| c.fuente)
                        .and_then(|f| self.fuentes.get(&f).cloned()),
                    ..Default::default()
                };
                if actual.as_ref() != Some(&e) {
                    cerrar(&mut sb, &actual, &mut tramos);
                    actual = Some(e);
                }
                if ch == '\u{b}' {
                    cerrar(&mut sb, &actual, &mut tramos);
                    tramos.push(Tramo::SaltoDeLinea);
                } else if ch >= ' ' || ch == '\t' {
                    sb.push(ch);
                }
                let n = ch.len_utf16() as i64;
                unidades += n;
                c_usados += n;
                if let Some(cr) = cr
                    && c_usados >= cr.cuantos
                {
                    ci += 1;
                    c_usados = 0;
                }
            }
            cerrar(&mut sb, &actual, &mut tramos);
            // El \r tambien cuenta en los dos recorridos.
            c_usados += 1;
            if let Some(cr) = cars.get(ci)
                && c_usados >= cr.cuantos
            {
                ci += 1;
                c_usados = 0;
            }
            let vineta = pr.and_then(|p| p.vineta).unwrap_or(cuerpo);
            let alineacion = match pr.and_then(|p| p.alin) {
                Some(1) => Alineacion::Centro,
                Some(2) => Alineacion::Derecha,
                Some(3) => Alineacion::Justificada,
                _ if tipo_texto == 5 || tipo_texto == 6 => Alineacion::Centro,
                _ => Alineacion::Izquierda,
            };
            let lista = (vineta && !linea.trim().is_empty()).then(|| EnLista {
                numerada: false,
                nivel: pr.map_or(0, |p| p.nivel).clamp(0, 4) as u8,
            });
            salida.push(Parrafo {
                tramos,
                titulo: 0,
                alineacion,
                lista,
                salto_de_pagina_antes: false,
            });
            p_usados += unidades + 1;
            if let Some(pr) = pr
                && p_usados >= pr.cuantos
            {
                pi += 1;
                p_usados = 0;
            }
        }
        while salida.len() > 1 && salida.last().is_some_and(|p| p.tramos.is_empty()) {
            salida.pop();
        }
        salida
    }

    fn estilos(&self, r: &Registro, largo: i64) -> (Vec<ParRun>, Vec<CarRun>) {
        let d = &self.doc;
        let mut o = r.datos();
        let fin = r.fin();
        let mut pars = Vec::new();
        let mut cubierto = 0i64;
        while cubierto < largo && o + 10 <= fin {
            let cuantos = i64::from(i32a(d, o));
            let nivel = u16a(d, o + 4);
            let m = i32a(d, o + 6);
            o += 10;
            let mut vineta = None;
            let mut alin = None;
            if m & 0xF != 0 {
                let f = u16a(d, o);
                o += 2;
                if m & 1 != 0 {
                    vineta = Some(f & 1 != 0);
                }
            }
            for (bit, n) in [(0x80, 2), (0x10, 2), (0x40, 2), (0x20, 4)] {
                if m & bit != 0 {
                    o += n;
                }
            }
            if m & 0x800 != 0 {
                alin = Some(u16a(d, o));
                o += 2;
            }
            for bit in [0x1000, 0x2000, 0x4000, 0x100, 0x400, 0x8000] {
                if m & bit != 0 {
                    o += 2;
                }
            }
            if m & 0x10_0000 != 0 {
                let n = i64::from(u16a(d, o));
                o += 2 + 4 * n;
            }
            for bit in [0x1_0000, 0xE_0000, 0x20_0000] {
                if m & bit != 0 {
                    o += 2;
                }
            }
            if cuantos <= 0 {
                break;
            }
            pars.push(ParRun {
                cuantos,
                nivel,
                vineta,
                alin,
            });
            cubierto += cuantos;
        }
        let mut cars = Vec::new();
        cubierto = 0;
        while cubierto < largo && o + 8 <= fin {
            let cuantos = i64::from(i32a(d, o));
            let m = i32a(d, o + 4);
            o += 8;
            let (mut negrita, mut cursiva, mut subrayado) = (None, None, None);
            let (mut tamano, mut color, mut fuente) = (None, None, None);
            if m & 0xFFFF != 0 {
                let f = u16a(d, o);
                o += 2;
                if m & 1 != 0 {
                    negrita = Some(f & 1 != 0);
                }
                if m & 2 != 0 {
                    cursiva = Some(f & 2 != 0);
                }
                if m & 4 != 0 {
                    subrayado = Some(f & 4 != 0);
                }
            }
            if m & 0x1_0000 != 0 {
                fuente = Some(u16a(d, o));
                o += 2;
            }
            for bit in [0x20_0000, 0x40_0000, 0x80_0000] {
                if m & bit != 0 {
                    o += 2;
                }
            }
            if m & 0x2_0000 != 0 {
                tamano = Some(u16a(d, o));
                o += 2;
            }
            if m & 0x4_0000 != 0 {
                color = self.color_de_texto(i32a(d, o));
                o += 4;
            }
            if m & 0x8_0000 != 0 {
                o += 2;
            }
            if cuantos <= 0 {
                break;
            }
            cars.push(CarRun {
                cuantos,
                negrita,
                cursiva,
                subrayado,
                tamano,
                color,
                fuente,
            });
            cubierto += cuantos;
        }
        (pars, cars)
    }

    /// El color de un texto (`ColorIndexStruct`): RGB si el indice es 0xFE;
    /// si no, el del esquema de la diapositiva.
    fn color_de_texto(&self, v: i32) -> Option<u32> {
        let v = v as u32;
        let (r, g, b, ind) = (v & 0xFF, (v >> 8) & 0xFF, (v >> 16) & 0xFF, v >> 24);
        if ind == 0xFE {
            Some((r << 16) | (g << 8) | b)
        } else {
            self.esquema.get(ind as usize).copied()
        }
    }

    /// Un color de Office Art (`OfficeArtCOLORREF`): RGB, o con la bandera
    /// de esquema (0x08) un indice del esquema.
    fn color_de_arte(&self, v: i32) -> Option<u32> {
        let v = v as u32;
        let (r, g, b, f) = (v & 0xFF, (v >> 8) & 0xFF, (v >> 16) & 0xFF, v >> 24);
        if f & 0x08 != 0 {
            self.esquema.get(r as usize).copied()
        } else if f & 0x10 != 0 {
            None
        } else {
            Some((r << 16) | (g << 8) | b)
        }
    }

    fn rgb(&self, o: i64) -> u32 {
        let d = &self.doc;
        ((u8a(d, o) as u32) << 16) | ((u8a(d, o + 1) as u32) << 8) | (u8a(d, o + 2) as u32)
    }
}
