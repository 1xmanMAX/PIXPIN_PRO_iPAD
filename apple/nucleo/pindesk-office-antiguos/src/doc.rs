//! **Word 97-2003 (`.doc`, `.dot`) leido por dentro** (Android
//! `LectorDoc.kt`). Lector propio y acotado, escrito a partir de la
//! especificacion publica [MS-DOC] (sin codigo de terceros): saca el
//! documento principal —ni encabezados, ni notas, ni cuadros de texto— con lo
//! que se ve al leerlo:
//!
//! - el texto, por la tabla de piezas (`Clx`), en 8 o 16 bits;
//! - el formato de cada tramo (CHPX): negrita, cursiva, subrayado, tachado,
//!   tamano, color, letra, super/subindice;
//! - el de cada parrafo (PAPX): estilo (los encabezados por su `sti` o su
//!   nivel de esquema), alineacion, listas (vineta o numero, por
//!   `PlfLst`/`PlfLfo`) y tablas (marcas de celda y fila, anchos y celdas
//!   unidas);
//! - los campos se quedan con su resultado (lo que se ve), no con su codigo;
//! - las imagenes en linea (del flujo `Data`) y las flotantes (por
//!   `PlcSpaMom` y el almacen de Office Art).
//!
//! Un `.doc` cifrado (RC4 u ofuscado) se reconoce y se dice. Un Word 6/95 se
//! lee como texto llano, por su tabla de piezas si es «complejo».

use std::collections::{BTreeSet, HashMap};

use pindesk_hojas::cfb::Cfb;

use crate::Motivo;
use crate::bytes::{cp1252, i16a, i32a, trozo, u8a, u16a};
use crate::imagenes;
use crate::modelo::*;

pub(crate) fn leer(cfb: &Cfb) -> Result<Documento, Motivo> {
    let wd = flujo(cfb, "WordDocument")?.ok_or(Motivo::Danado)?;
    LectorDoc::nuevo(wd).leer(cfb)
}

pub(crate) fn flujo(cfb: &Cfb, nombre: &str) -> Result<Option<Vec<u8>>, Motivo> {
    cfb.flujo(nombre).map_err(|_| Motivo::Danado)
}

struct Pieza {
    cp0: i64,
    cp1: i64,
    fc: i64,
    comprimida: bool,
}

struct Tramo8 {
    fc0: i64,
    fc1: i64,
    grpprl: Vec<u8>,
}

struct Papx {
    fc0: i64,
    fc1: i64,
    istd: i32,
    grpprl: Vec<u8>,
}

#[derive(Clone)]
struct Chp {
    negrita: bool,
    cursiva: bool,
    tachado: bool,
    subrayado: bool,
    medios_puntos: i32,
    color: Option<u32>,
    vertical: i8,
    fuente: i32,
    oculto: bool,
    especial: bool,
    foto: i32,
}

impl Default for Chp {
    fn default() -> Self {
        Chp {
            negrita: false,
            cursiva: false,
            tachado: false,
            subrayado: false,
            medios_puntos: 20,
            color: None,
            vertical: 0,
            fuente: -1,
            oculto: false,
            especial: false,
            foto: -1,
        }
    }
}

#[derive(Clone)]
struct Pap {
    istd: i32,
    jc: i32,
    en_tabla: bool,
    fin_de_fila: bool,
    itap: i32,
    fin_de_fila_interior: bool,
    ilvl: i32,
    ilfo: i32,
    esquema: i32,
    definicion: Option<Vec<u8>>,
    union_vertical: HashMap<i32, i32>,
}

impl Default for Pap {
    fn default() -> Self {
        Pap {
            istd: 0,
            jc: 0,
            en_tabla: false,
            fin_de_fila: false,
            itap: 0,
            fin_de_fila_interior: false,
            ilvl: 0,
            ilfo: 0,
            esquema: 9,
            definicion: None,
            union_vertical: HashMap::new(),
        }
    }
}

struct EstiloDoc {
    sti: i32,
    base: i32,
    papx: Vec<u8>,
    chpx: Vec<u8>,
}

/// De donde se saca la imagen de un BSE: dentro de la tabla o del flujo
/// principal (diferida).
enum Bse {
    EnTabla(i64),
    EnDocumento(i64),
    Nada,
}

const ICO: [Option<u32>; 17] = [
    None,
    Some(0x000000),
    Some(0x0000FF),
    Some(0x00FFFF),
    Some(0x00FF00),
    Some(0xFF00FF),
    Some(0xFF0000),
    Some(0xFFFF00),
    Some(0xFFFFFF),
    Some(0x000080),
    Some(0x008080),
    Some(0x008000),
    Some(0x800080),
    Some(0x800000),
    Some(0x808000),
    Some(0x808080),
    Some(0xC0C0C0),
];

struct LectorDoc {
    wd: Vec<u8>,
    tbl: Vec<u8>,
    datos: Vec<u8>,
    piezas: Vec<Pieza>,
    chpx: Vec<Tramo8>,
    papx: Vec<Papx>,
    estilos: HashMap<i32, EstiloDoc>,
    fuentes: Vec<String>,
    /// lsid → formato del numero (`nfc`) de cada nivel.
    listas: HashMap<i32, [i32; 9]>,
    lfos: Vec<i32>,
    /// cp → (spid, ancho, alto en twips) de las formas flotantes.
    spa_por_cp: HashMap<i64, [i32; 3]>,
    bse_por_spid: HashMap<i32, i32>,
    bses: Vec<Bse>,
    chp_de_estilo: HashMap<i32, Chp>,
    ccp_texto: i64,
    base: i64,
    cuantos_fc_lcb: i32,
}

impl LectorDoc {
    fn nuevo(wd: Vec<u8>) -> LectorDoc {
        LectorDoc {
            wd,
            tbl: Vec::new(),
            datos: Vec::new(),
            piezas: Vec::new(),
            chpx: Vec::new(),
            papx: Vec::new(),
            estilos: HashMap::new(),
            fuentes: Vec::new(),
            listas: HashMap::new(),
            lfos: Vec::new(),
            spa_por_cp: HashMap::new(),
            bse_por_spid: HashMap::new(),
            bses: Vec::new(),
            chp_de_estilo: HashMap::new(),
            ccp_texto: 0,
            base: 0,
            cuantos_fc_lcb: 0,
        }
    }

    fn leer(mut self, cfb: &Cfb) -> Result<Documento, Motivo> {
        let wd = &self.wd;
        if wd.len() < 0x40 {
            return Err(Motivo::Danado);
        }
        let ident = u16a(wd, 0);
        let n_fib = u16a(wd, 2);
        let banderas = u16a(wd, 0x0A);
        // Word 2 (0xA59B, 0xA5DB): demasiado antiguo.
        if ident == 0xA59B || ident == 0xA5DB {
            return Err(Motivo::Version);
        }
        if ident != 0xA5EC && ident != 0xA5DC {
            return Err(Motivo::Danado);
        }
        // fEncrypted (bit 8) u fObfuscated (bit 15): con contrasena.
        if banderas & 0x0100 != 0 || banderas & 0x8000 != 0 {
            return Err(Motivo::Cifrado);
        }
        if n_fib < 0xC1 {
            return self.word95(banderas);
        }
        let tabla = if banderas & 0x0200 != 0 {
            "1Table"
        } else {
            "0Table"
        };
        self.tbl = flujo(cfb, tabla)?.ok_or(Motivo::Danado)?;
        self.datos = flujo(cfb, "Data").ok().flatten().unwrap_or_default();
        // FibBase (32), csw + fibRgW, cslw + fibRgLw, cbRgFcLcb + fibRgFcLcbBlob.
        let mut o: i64 = 0x20;
        let csw = i64::from(u16a(&self.wd, o));
        o += 2 + csw * 2;
        let cslw = i64::from(u16a(&self.wd, o));
        let rg_lw = o + 2;
        self.ccp_texto = i64::from(i32a(&self.wd, rg_lw + 12).max(0));
        o = rg_lw + cslw * 4;
        self.cuantos_fc_lcb = u16a(&self.wd, o);
        self.base = o + 2;
        self.leer_piezas()?;
        self.leer_fkps();
        self.leer_fuentes();
        self.leer_estilos();
        self.leer_listas();
        self.leer_dibujos();
        Ok(Constructor::default().recorrer(&mut self))
    }

    fn fc(&self, i: i32) -> i64 {
        if i < self.cuantos_fc_lcb {
            i64::from(i32a(&self.wd, self.base + i64::from(i) * 8))
        } else {
            0
        }
    }

    fn lcb(&self, i: i32) -> i64 {
        if i < self.cuantos_fc_lcb {
            i64::from(i32a(&self.wd, self.base + i64::from(i) * 8 + 4))
        } else {
            0
        }
    }

    // ---------------------------------------------------------- estructuras

    fn leer_piezas(&mut self) -> Result<(), Motivo> {
        let tbl = &self.tbl;
        let mut o = self.fc(33);
        let fin = (o + self.lcb(33)).min(tbl.len() as i64);
        if self.lcb(33) <= 0 || o < 0 || o >= tbl.len() as i64 {
            return Err(Motivo::Danado);
        }
        while o < fin {
            match u8a(tbl, o) {
                1 => o += 3 + i64::from(i16a(tbl, o + 1).max(0)),
                2 => {
                    let largo = i64::from(i32a(tbl, o + 1));
                    let plc = o + 5;
                    let n = (largo - 4) / 12;
                    if n <= 0 || plc + largo > tbl.len() as i64 {
                        return Err(Motivo::Danado);
                    }
                    for k in 0..n {
                        let cp0 = i64::from(i32a(tbl, plc + k * 4));
                        let cp1 = i64::from(i32a(tbl, plc + (k + 1) * 4));
                        let pcd = plc + (n + 1) * 4 + k * 8;
                        let bruto = i32a(tbl, pcd + 2);
                        let comprimida = bruto & 0x4000_0000 != 0;
                        let f = i64::from(bruto & 0x3FFF_FFFF);
                        self.piezas.push(Pieza {
                            cp0,
                            cp1,
                            fc: if comprimida { f / 2 } else { f },
                            comprimida,
                        });
                    }
                    break;
                }
                _ => return Err(Motivo::Danado),
            }
        }
        if self.piezas.is_empty() {
            return Err(Motivo::Danado);
        }
        self.piezas.sort_by_key(|p| p.cp0);
        Ok(())
    }

    fn paginas(&self, i: i32) -> Vec<i64> {
        let (f, l) = (self.fc(i), self.lcb(i));
        if l < 12 || f < 0 || f + l > self.tbl.len() as i64 {
            return Vec::new();
        }
        let n = (l - 4) / 8;
        (0..n)
            .map(|k| i64::from(i32a(&self.tbl, f + (n + 1) * 4 + k * 4) & 0x3F_FFFF) * 512)
            .collect()
    }

    fn leer_fkps(&mut self) {
        let wd = &self.wd;
        let n = wd.len() as i64;
        for p in self.paginas(12) {
            if p + 512 > n {
                continue;
            }
            let crun = i64::from(u8a(wd, p + 511));
            for j in 0..crun {
                let f0 = i64::from(i32a(wd, p + j * 4));
                let f1 = i64::from(i32a(wd, p + (j + 1) * 4));
                let b = i64::from(u8a(wd, p + (crun + 1) * 4 + j));
                let g = if b == 0 {
                    Vec::new()
                } else {
                    let at = p + b * 2;
                    let cb = i64::from(u8a(wd, at));
                    trozo(wd, at + 1, at + 1 + cb).to_vec()
                };
                self.chpx.push(Tramo8 {
                    fc0: f0,
                    fc1: f1,
                    grpprl: g,
                });
            }
        }
        for p in self.paginas(13) {
            if p + 512 > n {
                continue;
            }
            let cpara = i64::from(u8a(wd, p + 511));
            for j in 0..cpara {
                let f0 = i64::from(i32a(wd, p + j * 4));
                let f1 = i64::from(i32a(wd, p + (j + 1) * 4));
                let b = i64::from(u8a(wd, p + (cpara + 1) * 4 + j * 13));
                let vacio = Papx {
                    fc0: f0,
                    fc1: f1,
                    istd: 0,
                    grpprl: Vec::new(),
                };
                if b == 0 {
                    self.papx.push(vacio);
                    continue;
                }
                let at = p + b * 2;
                let cb = i64::from(u8a(wd, at));
                let (ini, largo) = if cb != 0 {
                    (at + 1, 2 * cb - 1)
                } else {
                    (at + 2, 2 * i64::from(u8a(wd, at + 1)))
                };
                if largo < 2 || ini + largo > n {
                    self.papx.push(vacio);
                    continue;
                }
                self.papx.push(Papx {
                    fc0: f0,
                    fc1: f1,
                    istd: u16a(wd, ini),
                    grpprl: trozo(wd, ini + 2, ini + largo).to_vec(),
                });
            }
        }
        self.chpx.sort_by_key(|t| t.fc0);
        self.papx.sort_by_key(|t| t.fc0);
    }

    fn leer_fuentes(&mut self) {
        let tbl = &self.tbl;
        let (f, l) = (self.fc(15), self.lcb(15));
        if l <= 4 || f < 0 || f + l > tbl.len() as i64 {
            return;
        }
        let mut n = u16a(tbl, f);
        let mut o = f + 4;
        if n == 0xFFFF {
            n = u16a(tbl, f + 2);
            o = f + 6;
        }
        for _ in 0..n {
            if o >= tbl.len() as i64 {
                break;
            }
            let cch = i64::from(u8a(tbl, o));
            let ffn = o + 1;
            let mut u = Vec::new();
            let mut k = ffn + 39;
            while k + 1 < ffn + cch && k + 1 < tbl.len() as i64 {
                let c = u16a(tbl, k);
                if c == 0 {
                    break;
                }
                u.push(c as u16);
                k += 2;
            }
            self.fuentes.push(String::from_utf16_lossy(&u));
            o += 1 + cch;
        }
    }

    fn leer_estilos(&mut self) {
        let tbl = &self.tbl;
        let (f, l) = (self.fc(1), self.lcb(1));
        if l <= 4 || f < 0 || f + l > tbl.len() as i64 {
            return;
        }
        let cb_stshi = i64::from(u16a(tbl, f));
        let stshi = f + 2;
        let cstd = u16a(tbl, stshi);
        let cb_base = i64::from(u16a(tbl, stshi + 2));
        let mut o = stshi + cb_stshi;
        for istd in 0..cstd {
            if o + 2 > f + l {
                break;
            }
            let cb = i64::from(u16a(tbl, o));
            let std = o + 2;
            o = std + cb;
            if cb == 0 {
                continue;
            }
            let sti = u16a(tbl, std) & 0x0FFF;
            let stk = u16a(tbl, std + 2) & 0x000F;
            let istd_base = u16a(tbl, std + 2) >> 4;
            let cupx = u16a(tbl, std + 4) & 0x000F;
            let mut p = std + cb_base;
            let cch = i64::from(u16a(tbl, p));
            p += 2 + cch * 2 + 2;
            let mut upx: Vec<Vec<u8>> = Vec::new();
            for _ in 0..cupx {
                if p + 2 > std + cb {
                    break;
                }
                let cb_upx = i64::from(u16a(tbl, p));
                upx.push(trozo(tbl, p + 2, (p + 2 + cb_upx).min(std + cb)).to_vec());
                p += 2 + cb_upx + (cb_upx & 1);
            }
            let (pp, cp) = match stk {
                1 => (
                    upx.first().cloned().unwrap_or_default(),
                    upx.get(1).cloned().unwrap_or_default(),
                ),
                2 => (Vec::new(), upx.first().cloned().unwrap_or_default()),
                _ => (Vec::new(), Vec::new()),
            };
            // El papx de un estilo de parrafo empieza por su istd (2 bytes).
            self.estilos.insert(
                istd,
                EstiloDoc {
                    sti,
                    base: istd_base,
                    papx: if pp.len() >= 2 {
                        pp[2..].to_vec()
                    } else {
                        Vec::new()
                    },
                    chpx: cp,
                },
            );
        }
    }

    fn leer_listas(&mut self) {
        let tbl = &self.tbl;
        let mut o = self.fc(73);
        if self.lcb(73) > 2 && o >= 0 && o + self.lcb(73) <= tbl.len() as i64 {
            let n = i64::from(i16a(tbl, o).max(0));
            o += 2;
            let cab: Vec<(i32, bool)> = (0..n)
                .map(|k| {
                    let p = o + k * 28;
                    (i32a(tbl, p), u8a(tbl, p + 26) & 1 == 1)
                })
                .collect();
            o += n * 28;
            for (lsid, simple) in cab {
                let mut nfcs = [0i32; 9];
                for nfc in nfcs.iter_mut().take(if simple { 1 } else { 9 }) {
                    if o >= tbl.len() as i64 {
                        break;
                    }
                    *nfc = u8a(tbl, o + 4);
                    let cb_chpx = i64::from(u8a(tbl, o + 24));
                    let cb_papx = i64::from(u8a(tbl, o + 25));
                    o += 28 + cb_papx + cb_chpx;
                    let cch = i64::from(u16a(tbl, o));
                    o += 2 + cch * 2;
                }
                self.listas.insert(lsid, nfcs);
            }
        }
        o = self.fc(74);
        if self.lcb(74) > 4 && o >= 0 && o + self.lcb(74) <= tbl.len() as i64 {
            let n = i32a(tbl, o);
            o += 4;
            for _ in 0..n.max(0) {
                if o + 16 > tbl.len() as i64 {
                    break;
                }
                self.lfos.push(i32a(tbl, o));
                o += 16;
            }
        }
    }

    fn leer_dibujos(&mut self) {
        // Las formas ancladas al texto principal: cp → (spid, ancho, alto en twips).
        let (f, l) = (self.fc(40), self.lcb(40));
        if l > 4 && f >= 0 && f + l <= self.tbl.len() as i64 {
            let tbl = &self.tbl;
            let n = (l - 4) / 30;
            for k in 0..n {
                let cp = i64::from(i32a(tbl, f + k * 4));
                let spa = f + (n + 1) * 4 + k * 26;
                self.spa_por_cp.insert(
                    cp,
                    [
                        i32a(tbl, spa),
                        i32a(tbl, spa + 12).wrapping_sub(i32a(tbl, spa + 4)),
                        i32a(tbl, spa + 16).wrapping_sub(i32a(tbl, spa + 8)),
                    ],
                );
            }
        }
        let (d, ld) = (self.fc(50), self.lcb(50));
        if ld <= 8 || d < 0 || d + ld > self.tbl.len() as i64 {
            return;
        }
        let fin = d + ld;
        let mut o = d;
        let mut bses = Vec::new();
        let mut por_spid = HashMap::new();
        {
            let tbl = &self.tbl;
            let wd_len = self.wd.len() as i64;
            while o + 8 <= fin {
                let tipo = u16a(tbl, o + 2);
                let largo = i64::from(i32a(tbl, o + 4));
                if largo < 0 || o + 8 + largo > fin {
                    break;
                }
                match tipo {
                    0xF000 => recorrer(tbl, o + 8, o + 8 + largo, 0, &mut |t, p, lg| {
                        if t == 0xF007 {
                            let cuerpo = p + 8;
                            let tam = i32a(tbl, cuerpo + 20);
                            let fo_delay = i64::from(i32a(tbl, cuerpo + 28));
                            let cb_nombre = i64::from(u8a(tbl, cuerpo + 33));
                            let dentro = cuerpo + 36 + cb_nombre;
                            bses.push(if lg > 36 + cb_nombre + 8 {
                                Bse::EnTabla(dentro)
                            } else if tam > 0 && (0..wd_len).contains(&fo_delay) {
                                Bse::EnDocumento(fo_delay)
                            } else {
                                Bse::Nada
                            });
                        }
                    }),
                    0xF002 => recorrer(tbl, o + 8, o + 8 + largo, 0, &mut |t, p, lg| {
                        if t == 0xF004 {
                            let mut spid = -1;
                            let mut pib = -1;
                            recorrer(tbl, p + 8, p + 8 + lg, 0, &mut |t2, p2, lg2| {
                                if t2 == 0xF00A {
                                    spid = i32a(tbl, p2 + 8);
                                }
                                if t2 == 0xF00B {
                                    let cuantas = i64::from(u16a(tbl, p2) >> 4);
                                    for k in 0..cuantas {
                                        let q = p2 + 8 + k * 6;
                                        if q + 6 > p2 + 8 + lg2 {
                                            break;
                                        }
                                        if u16a(tbl, q) & 0x3FFF == 0x0104 {
                                            pib = i32a(tbl, q + 2);
                                        }
                                    }
                                }
                            });
                            if spid >= 0 && pib > 0 {
                                por_spid.insert(spid, pib);
                            }
                        }
                    }),
                    _ => {}
                }
                o += 8 + largo;
                // Tras el contenedor de grupo, cada dibujo va precedido de un byte (dgglbl).
                if o < fin
                    && (0..=1).contains(&u8a(tbl, o))
                    && o + 9 <= fin
                    && u16a(tbl, o + 3) == 0xF002
                {
                    o += 1;
                }
            }
        }
        self.bses = bses;
        self.bse_por_spid = por_spid;
    }

    // ---------------------------------------------------------- propiedades

    fn chp_del_estilo(&mut self, istd: i32, profundidad: u32) -> Chp {
        if let Some(c) = self.chp_de_estilo.get(&istd) {
            return c.clone();
        }
        let (base_istd, chpx) = match self.estilos.get(&istd) {
            Some(e) => (Some(e.base), e.chpx.clone()),
            None => (None, Vec::new()),
        };
        let base = match base_istd {
            Some(b) if b != 0xFFF && b != istd && profundidad <= 12 => {
                self.chp_del_estilo(b, profundidad + 1)
            }
            _ => Chp::default(),
        };
        let mut c = base.clone();
        aplicar_chp(&chpx, &mut c, &base);
        // Lo de un estilo no es una foto ni algo especial.
        c.foto = -1;
        c.especial = false;
        self.chp_de_estilo.insert(istd, c.clone());
        c
    }

    fn pap_del_estilo(&self, istd: i32, p: &mut Pap, profundidad: u32) {
        let Some(e) = self.estilos.get(&istd) else {
            return;
        };
        if e.base != 0xFFF && e.base != istd && profundidad < 12 {
            self.pap_del_estilo(e.base, p, profundidad + 1);
        }
        aplicar_pap(&e.papx, p);
    }

    /// Las propiedades del parrafo cuya marca esta en `fc_marca`.
    fn pap_de(&self, fc_marca: i64) -> Pap {
        let x = buscar(&self.papx, fc_marca, |x| (x.fc0, x.fc1));
        let mut p = Pap::default();
        let istd = x.map_or(0, |x| x.istd);
        self.pap_del_estilo(istd, &mut p, 0);
        p.definicion = None;
        p.union_vertical = HashMap::new();
        p.istd = istd;
        if let Some(x) = x {
            aplicar_pap(&x.grpprl, &mut p);
        }
        p
    }

    fn nivel_de_titulo(&self, p: &Pap) -> u8 {
        if let Some(e) = self.estilos.get(&p.istd) {
            if (1..=9).contains(&e.sti) {
                return e.sti.min(6) as u8;
            }
            if e.sti == 62 {
                return 1;
            }
            if e.sti == 74 {
                return 2;
            }
        }
        if (0..=5).contains(&p.esquema) {
            (p.esquema + 1) as u8
        } else {
            0
        }
    }

    fn lista_de(&self, p: &Pap) -> Option<EnLista> {
        if p.ilfo <= 0 || p.ilfo == 0x7FF || p.ilfo as usize > self.lfos.len() {
            return None;
        }
        let nivel = p.ilvl.clamp(0, 8);
        let Some(nfcs) = self.listas.get(&self.lfos[(p.ilfo - 1) as usize]) else {
            return Some(EnLista {
                numerada: false,
                nivel: nivel as u8,
            });
        };
        let nfc = nfcs[nivel as usize];
        Some(EnLista {
            numerada: nfc != 23 && nfc != 255,
            nivel: nivel as u8,
        })
    }

    fn foto_en_linea(&self, loc: i64) -> Option<Imagen> {
        let datos = &self.datos;
        if loc < 0 || loc + 0x44 > datos.len() as i64 {
            return None;
        }
        let lcb = i64::from(i32a(datos, loc));
        let cb_cab = i64::from(u16a(datos, loc + 4));
        if lcb <= cb_cab || loc + lcb > datos.len() as i64 {
            return None;
        }
        let mm = i16a(datos, loc + 6);
        let escala = |v: i32| if v == 0 { 1000 } else { v };
        let ancho =
            i16a(datos, loc + 0x1C) as f32 * escala(u16a(datos, loc + 0x20)) as f32 / 1000.0 / 20.0;
        let alto =
            i16a(datos, loc + 0x1E) as f32 * escala(u16a(datos, loc + 0x22)) as f32 / 1000.0 / 20.0;
        let mut ini = loc + cb_cab;
        if mm == 0x66 {
            ini += 1 + i64::from(u8a(datos, ini));
        }
        let b = imagenes::blips_en(datos, ini, loc + lcb, 0)
            .into_iter()
            .next()?;
        let ext = imagenes::extension(&b).unwrap_or("bin").to_string();
        Some(Imagen {
            bytes: b,
            extension: ext,
            ancho: ancho.max(0.0),
            alto: alto.max(0.0),
        })
    }

    fn foto_flotante(&self, cp: i64) -> Option<Imagen> {
        let spa = self.spa_por_cp.get(&cp)?;
        let pib = *self.bse_por_spid.get(&spa[0])?;
        let b = match self.bses.get(usize::try_from(pib - 1).ok()?)? {
            Bse::EnTabla(o) => imagenes::de_blip(&self.tbl, *o),
            Bse::EnDocumento(o) => imagenes::de_blip(&self.wd, *o),
            Bse::Nada => None,
        }?;
        let ext = imagenes::extension(&b).unwrap_or("bin").to_string();
        Some(Imagen {
            bytes: b,
            extension: ext,
            ancho: spa[1] as f32 / 20.0,
            alto: spa[2] as f32 / 20.0,
        })
    }

    /// **Word 6/95**: el texto del documento principal (`ccpText` letras) en
    /// 8 bits. Si es «complejo» (guardado rapido), por su tabla de piezas,
    /// que en estas versiones va en el propio flujo WordDocument (`fcClx` en
    /// 0x1A2); si no, de corrido desde `fcMin`. Los campos ensenan su
    /// resultado, no su codigo; las celdas, separadas por tabuladores. Sin
    /// formato: solo el texto, legible.
    fn word95(&self, banderas: i32) -> Result<Documento, Motivo> {
        let wd = &self.wd;
        let n = wd.len() as i64;
        let ccp = i64::from(i32a(wd, 0x34));
        if !(0..=n).contains(&ccp) {
            return Err(Motivo::Danado);
        }
        let mut crudo: Vec<u16> = Vec::new();
        if banderas & 0x0004 != 0 {
            if n < 0x1AA {
                return Err(Motivo::Version);
            }
            let fc_clx = i64::from(i32a(wd, 0x1A2));
            let lcb_clx = i64::from(i32a(wd, 0x1A6));
            if fc_clx <= 0 || lcb_clx <= 0 || fc_clx + lcb_clx > n {
                return Err(Motivo::Version);
            }
            let mut o = fc_clx;
            let fin = fc_clx + lcb_clx;
            // Primero los grpprl (Prc: 0x01, tamano, datos); luego la tabla de piezas (0x02).
            while o < fin && u8a(wd, o) == 1 {
                o += 3 + i64::from(u16a(wd, o + 1));
            }
            if o + 5 > fin || u8a(wd, o) != 2 {
                return Err(Motivo::Version);
            }
            let lcb_plc = i64::from(i32a(wd, o + 1));
            let plc = o + 5;
            if lcb_plc < 16 || plc + lcb_plc > n {
                return Err(Motivo::Version);
            }
            let piezas = (lcb_plc - 4) / 12;
            for i in 0..piezas {
                let cp0 = i64::from(i32a(wd, plc + 4 * i));
                let cp1 = i64::from(i32a(wd, plc + 4 * (i + 1))).min(ccp);
                if cp0 >= ccp {
                    break;
                }
                let bruto = i32a(wd, plc + 4 * (piezas + 1) + 8 * i + 2);
                let f = i64::from(bruto & 0x3FFF_FFFF);
                let fc = if bruto & 0x4000_0000 != 0 { f / 2 } else { f };
                for cp in cp0.max(0)..cp1 {
                    let f = fc + (cp - cp0);
                    if f < 0 || f >= n {
                        break;
                    }
                    crudo.push(cp1252(u8a(wd, f) as u8));
                }
            }
        } else {
            let a = i64::from(i32a(wd, 0x18));
            let b = i64::from(i32a(wd, 0x1C)).min(a + ccp);
            if a < 0 || b <= a || b > n {
                return Err(Motivo::Danado);
            }
            crudo.extend(trozo(wd, a, b).iter().map(|&v| cp1252(v)));
        }
        // Campos: 0x13 codigo 0x14 resultado 0x15 (anidables): se queda el resultado.
        let mut limpio: Vec<u16> = Vec::with_capacity(crudo.len());
        let mut en_codigo = 0;
        let mut pila: Vec<bool> = Vec::new();
        for ch in crudo {
            match ch {
                0x13 => {
                    pila.push(true);
                    en_codigo += 1;
                }
                0x14 => {
                    if pila.last() == Some(&true) {
                        if let Some(u) = pila.last_mut() {
                            *u = false;
                        }
                        en_codigo -= 1;
                    }
                }
                0x15 => {
                    if pila.pop() == Some(true) {
                        en_codigo -= 1;
                    }
                }
                _ if en_codigo == 0 => match ch {
                    0x07 => limpio.push(u16::from(b'\t')),
                    0x0B => limpio.push(u16::from(b'\n')),
                    0x0C => limpio.push(u16::from(b'\r')),
                    0x1E => limpio.push(u16::from(b'-')),
                    0x1F | 0x01 | 0x08 => {}
                    _ => limpio.push(ch),
                },
                _ => {}
            }
        }
        let limpio = String::from_utf16_lossy(&limpio);
        let bloques = limpio
            .split('\r')
            .map(|linea| {
                let mut tramos = Vec::new();
                for (i, t) in linea.split('\n').enumerate() {
                    if i > 0 {
                        tramos.push(Tramo::SaltoDeLinea);
                    }
                    let texto: String = t
                        .trim_end_matches('\t')
                        .chars()
                        .filter(|&c| c >= ' ' || c == '\t')
                        .collect();
                    if !texto.is_empty() {
                        tramos.push(Tramo::texto(texto, Estilo::default()));
                    }
                }
                Bloque::Parrafo(Parrafo::de(tramos))
            })
            .collect();
        Ok(Documento { bloques })
    }
}

/// Recorre registros de Office Art en `[a, b)`, entrando en los
/// contenedores; `f` recibe (tipo, inicio, largo).
fn recorrer(tbl: &[u8], a: i64, b: i64, nivel: u32, f: &mut dyn FnMut(i32, i64, i64)) {
    let mut o = a;
    while o + 8 <= b && nivel < 10 {
        let ver = u16a(tbl, o) & 0xF;
        let tipo = u16a(tbl, o + 2);
        let largo = i64::from(i32a(tbl, o + 4));
        if largo < 0 || o + 8 + largo > b {
            return;
        }
        f(tipo, o, largo);
        if ver == 0xF && tipo != 0xF004 {
            recorrer(tbl, o + 8, o + 8 + largo, nivel + 1, f);
        }
        o += 8 + largo;
    }
}

/// Recorre los sprm de un grpprl; `f` recibe (operando, donde empieza su valor).
fn sprms(g: &[u8], mut f: impl FnMut(i32, i64)) {
    let n = g.len() as i64;
    let mut o: i64 = 0;
    while o + 2 <= n {
        let op = u16a(g, o);
        o += 2;
        let largo = match op >> 13 {
            0 | 1 => 1,
            2 | 4 | 5 => 2,
            3 => 4,
            7 => 3,
            _ => {
                if op == 0xD608 || op == 0xD606 {
                    if o + 2 <= n {
                        i64::from(u16a(g, o)) + 1
                    } else {
                        2
                    }
                } else if o < n {
                    i64::from(u8a(g, o)) + 1
                } else {
                    1
                }
            }
        };
        if o + largo > n {
            return;
        }
        f(op, o);
        o += largo;
    }
}

fn conmutar(v: i32, base: bool) -> bool {
    match v {
        0 => false,
        1 => true,
        0x80 => base,
        0x81 => !base,
        _ => base,
    }
}

fn aplicar_chp(g: &[u8], c: &mut Chp, base: &Chp) {
    sprms(g, |op, at| {
        let v = u8a(g, at);
        match op {
            0x0835 => c.negrita = conmutar(v, base.negrita),
            0x0836 => c.cursiva = conmutar(v, base.cursiva),
            0x0837 => c.tachado = conmutar(v, base.tachado),
            0x2A53 => {
                if v != 0 {
                    c.tachado = true
                }
            }
            0x2A3E => c.subrayado = v != 0,
            0x4A43 => c.medios_puntos = u16a(g, at),
            0x2A42 => c.color = ICO.get(v as usize).copied().flatten(),
            0x6870 => {
                c.color = if u8a(g, at + 3) == 0xFF {
                    None
                } else {
                    Some(
                        ((u8a(g, at) as u32) << 16)
                            | ((u8a(g, at + 1) as u32) << 8)
                            | u8a(g, at + 2) as u32,
                    )
                }
            }
            0x2A48 => {
                c.vertical = match v {
                    1 => 1,
                    2 => -1,
                    _ => 0,
                }
            }
            0x4A4F => c.fuente = u16a(g, at),
            0x083C => c.oculto = conmutar(v, base.oculto),
            0x0855 => c.especial = v != 0,
            0x6A03 => c.foto = i32a(g, at),
            _ => {}
        }
    });
}

fn aplicar_pap(g: &[u8], p: &mut Pap) {
    sprms(g, |op, at| {
        let v = u8a(g, at);
        match op {
            0x2403 | 0x2461 => p.jc = v,
            0x2416 => p.en_tabla = v != 0,
            0x2417 => p.fin_de_fila = v != 0,
            0x6649 => p.itap = i32a(g, at),
            0x244C => p.fin_de_fila_interior = v != 0,
            0x260A => p.ilvl = v,
            0x460B => p.ilfo = u16a(g, at),
            0x2640 => p.esquema = v,
            0xD608 => p.definicion = Some(trozo(g, at, at + i64::from(u16a(g, at)) + 1).to_vec()),
            0xD62B if at + 2 < g.len() as i64 => {
                p.union_vertical.insert(u8a(g, at + 1), u8a(g, at + 2));
            }
            _ => {}
        }
    });
}

fn buscar<T>(l: &[T], fc: i64, limites: impl Fn(&T) -> (i64, i64)) -> Option<&T> {
    let (mut a, mut b) = (0i64, l.len() as i64 - 1);
    while a <= b {
        let m = ((a + b) / 2) as usize;
        let x = &l[m];
        let (ini, fin) = limites(x);
        if fc < ini {
            b = m as i64 - 1;
        } else if fc >= fin {
            a = m as i64 + 1;
        } else {
            return Some(x);
        }
    }
    None
}

// -------------------------------------------------------------- recorrido

/// Un tramo aun sin resolver: su texto y su CHPX (el formato se resuelve al
/// cerrar el parrafo, con su estilo). `grpprl`: el indice en `chpx`.
struct Crudo {
    grpprl: Option<usize>,
    texto: Vec<u16>,
    cosa: Option<Tramo>,
}

#[derive(Default)]
struct Constructor {
    bloques: Vec<Bloque>,
    tramos: Vec<Crudo>,
    salto_pendiente: bool,
    filas: Vec<(Vec<Vec<Bloque>>, Pap)>,
    celdas: Vec<Vec<Bloque>>,
    celda: Vec<Bloque>,
    campos: Vec<bool>,
}

impl Constructor {
    fn recorrer(mut self, lx: &mut LectorDoc) -> Documento {
        let mut ultimo: Option<usize> = None;
        let mut directo = Chp::default();
        let n = lx.wd.len() as i64;
        for i in 0..lx.piezas.len() {
            let (cp0, cp1, fc, comp) = {
                let p = &lx.piezas[i];
                (p.cp0, p.cp1, p.fc, p.comprimida)
            };
            let a = cp0.max(0);
            let b = cp1.min(lx.ccp_texto);
            if a >= b {
                continue;
            }
            let paso = if comp { 1 } else { 2 };
            for cp in a..b {
                let f = fc + (cp - cp0) * paso;
                if f < 0 || f + paso > n {
                    continue;
                }
                let ch = if comp {
                    cp1252(u8a(&lx.wd, f) as u8)
                } else {
                    u16a(&lx.wd, f) as u16
                };
                let fuera = match ultimo {
                    Some(k) => f < lx.chpx[k].fc0 || f >= lx.chpx[k].fc1,
                    None => true,
                };
                if fuera {
                    ultimo = buscar_indice(&lx.chpx, f);
                    directo = Chp::default();
                    if let Some(k) = ultimo {
                        aplicar_chp(&lx.chpx[k].grpprl, &mut directo, &Chp::default());
                    }
                }
                let g = ultimo;
                match ch {
                    0x13 => {
                        self.campos.push(false);
                        continue;
                    }
                    0x14 => {
                        if let Some(u) = self.campos.last_mut() {
                            *u = true;
                        }
                        continue;
                    }
                    0x15 => {
                        self.campos.pop();
                        continue;
                    }
                    _ => {}
                }
                let en_codigo = self.campos.iter().any(|c| !c);
                match ch {
                    0x0D => {
                        self.cerrar_parrafo(lx, f, false);
                        continue;
                    }
                    0x07 => {
                        self.cerrar_parrafo(lx, f, true);
                        continue;
                    }
                    0x0C => {
                        self.cerrar_parrafo(lx, f, false);
                        self.salto_pendiente = true;
                        continue;
                    }
                    _ => {}
                }
                if en_codigo || directo.oculto {
                    continue;
                }
                match ch {
                    0x0B => self.tramos.push(Crudo {
                        grpprl: g,
                        texto: Vec::new(),
                        cosa: Some(Tramo::SaltoDeLinea),
                    }),
                    0x09 => self.tramos.push(Crudo {
                        grpprl: g,
                        texto: Vec::new(),
                        cosa: Some(Tramo::Tabulador),
                    }),
                    0x01 => {
                        if (directo.especial || directo.foto >= 0)
                            && let Some(im) = lx.foto_en_linea(i64::from(directo.foto))
                        {
                            self.tramos.push(Crudo {
                                grpprl: g,
                                texto: Vec::new(),
                                cosa: Some(Tramo::Imagen(im)),
                            });
                        }
                    }
                    0x08 => {
                        if directo.especial
                            && let Some(im) = lx.foto_flotante(cp)
                        {
                            self.tramos.push(Crudo {
                                grpprl: g,
                                texto: Vec::new(),
                                cosa: Some(Tramo::Imagen(im)),
                            });
                        }
                    }
                    0x1E => self.poner(g, u16::from(b'-')),
                    0x1F => {}
                    c if c >= 0x20 => self.poner(g, c),
                    _ => {}
                }
            }
        }
        if !self.tramos.is_empty() {
            self.cerrar_parrafo(lx, -1, false);
        }
        self.cerrar_tabla();
        Documento {
            bloques: self.bloques,
        }
    }

    fn poner(&mut self, g: Option<usize>, c: u16) {
        if let Some(u) = self.tramos.last_mut()
            && u.cosa.is_none()
            && u.grpprl == g
        {
            u.texto.push(c);
            return;
        }
        self.tramos.push(Crudo {
            grpprl: g,
            texto: vec![c],
            cosa: None,
        });
    }

    fn cerrar_parrafo(&mut self, lx: &mut LectorDoc, fc_marca: i64, celda_fin: bool) {
        let p = if fc_marca >= 0 {
            lx.pap_de(fc_marca)
        } else {
            Pap::default()
        };
        let nivel_tabla = if p.itap > 0 {
            p.itap
        } else if p.en_tabla {
            1
        } else {
            0
        };
        let base = lx.chp_del_estilo(p.istd, 0);
        let mut resueltos: Vec<Tramo> = Vec::new();
        for t in std::mem::take(&mut self.tramos) {
            if let Some(c) = t.cosa {
                resueltos.push(c);
                continue;
            }
            let mut c = base.clone();
            if let Some(k) = t.grpprl {
                aplicar_chp(&lx.chpx[k].grpprl, &mut c, &base);
            }
            let e = Estilo {
                negrita: c.negrita,
                cursiva: c.cursiva,
                subrayado: c.subrayado,
                tachado: c.tachado,
                tamano: Some(c.medios_puntos as f32 / 2.0),
                color: c.color,
                fuente: usize::try_from(c.fuente)
                    .ok()
                    .and_then(|i| lx.fuentes.get(i).cloned()),
                vertical: c.vertical,
            };
            let texto = String::from_utf16_lossy(&t.texto);
            if let Some(Tramo::Texto(ant)) = resueltos.last_mut()
                && ant.estilo == e
            {
                ant.texto.push_str(&texto);
            } else {
                resueltos.push(Tramo::texto(texto, e));
            }
        }
        let es_fin_de_fila = nivel_tabla == 1 && p.fin_de_fila;
        if nivel_tabla == 0 {
            self.cerrar_tabla();
            let par = self.parrafo(lx, &p, resueltos);
            self.bloques.push(Bloque::Parrafo(par));
            return;
        }
        if es_fin_de_fila {
            // La marca de fin de fila: la fila se cierra (sus propiedades van en este parrafo).
            if !self.celda.is_empty() {
                let c = std::mem::take(&mut self.celda);
                self.celdas.push(c);
            }
            let cs = std::mem::take(&mut self.celdas);
            self.filas.push((cs, p));
            return;
        }
        if nivel_tabla >= 2 && p.fin_de_fila_interior {
            return;
        }
        let par = self.parrafo(lx, &p, resueltos);
        self.celda.push(Bloque::Parrafo(par));
        if celda_fin && nivel_tabla == 1 {
            let c = std::mem::take(&mut self.celda);
            self.celdas.push(c);
        }
    }

    fn parrafo(&mut self, lx: &LectorDoc, p: &Pap, tramos: Vec<Tramo>) -> Parrafo {
        let alineacion = match p.jc {
            1 => Alineacion::Centro,
            2 => Alineacion::Derecha,
            3..=5 => Alineacion::Justificada,
            _ => Alineacion::Izquierda,
        };
        let r = Parrafo {
            tramos,
            titulo: lx.nivel_de_titulo(p),
            alineacion,
            lista: lx.lista_de(p),
            salto_de_pagina_antes: self.salto_pendiente,
        };
        self.salto_pendiente = false;
        r
    }

    fn cerrar_tabla(&mut self) {
        if !self.celda.is_empty() {
            let c = std::mem::take(&mut self.celda);
            self.celdas.push(c);
        }
        if !self.celdas.is_empty() {
            let cs = std::mem::take(&mut self.celdas);
            self.filas.push((cs, Pap::default()));
        }
        if self.filas.is_empty() {
            return;
        }
        // La rejilla comun: todos los bordes de celda de todas las filas.
        let mut bordes = BTreeSet::new();
        let mut por_fila = Vec::new();
        for (cs, p) in std::mem::take(&mut self.filas) {
            let d = p.definicion.as_deref();
            let n = d.map_or(0, |d| i64::from(u8a(d, 2)));
            let centros: Option<Vec<i32>> = match d {
                Some(d) if 3 + (n + 1) * 2 <= d.len() as i64 => {
                    Some((0..=n).map(|k| i16a(d, 3 + k * 2)).collect())
                }
                _ => None,
            };
            let tcs: Vec<i32> = (0..n)
                .map(|k| {
                    let q = 3 + (n + 1) * 2 + k * 20;
                    match d {
                        Some(d) if q + 2 <= d.len() as i64 => u16a(d, q),
                        _ => 0,
                    }
                })
                .collect();
            if let Some(c) = &centros {
                bordes.extend(c.iter().copied());
            }
            por_fila.push((cs, centros, tcs, p));
        }
        let rejilla: Vec<i32> = bordes.into_iter().collect();
        let anchos: Vec<i32> = if rejilla.len() >= 2 {
            rejilla.windows(2).map(|w| (w[1] - w[0]).max(1)).collect()
        } else {
            Vec::new()
        };
        let mut salida = Vec::new();
        for (cs, centros, tcs, p) in por_fila {
            let mut celdas_fila = Vec::new();
            let mut k = 0usize;
            let tc = |i: usize| tcs.get(i).copied().unwrap_or(0);
            while k < cs.len() {
                let horz = tc(k) & 3;
                let vert = p
                    .union_vertical
                    .get(&(k as i32))
                    .copied()
                    .unwrap_or((tc(k) >> 5) & 3);
                let mut fin = k + 1;
                if horz == 1 {
                    while fin < cs.len() && (tc(fin) & 3) >= 2 {
                        fin += 1;
                    }
                }
                let columnas = match &centros {
                    Some(c) if rejilla.len() >= 2 && fin < c.len() => {
                        let a = rejilla.iter().position(|&x| x == c[k]);
                        let b = rejilla.iter().position(|&x| x == c[fin]);
                        match (a, b) {
                            (Some(a), Some(b)) if b > a => (b - a) as i32,
                            _ => (fin - k) as i32,
                        }
                    }
                    _ => (fin - k) as i32,
                };
                let union = match vert {
                    3 => Union::Empieza,
                    1 | 2 => Union::Sigue,
                    _ => Union::No,
                };
                let contenido: Vec<Bloque> = cs[k..fin].iter().flatten().cloned().collect();
                celdas_fila.push(Celda {
                    bloques: contenido,
                    columnas: columnas.max(1),
                    vertical: union,
                });
                k = fin;
            }
            salida.push(Fila {
                celdas: celdas_fila,
            });
        }
        self.bloques.push(Bloque::Tabla(Tabla {
            filas: salida,
            anchos,
        }));
    }
}

fn buscar_indice(l: &[Tramo8], fc: i64) -> Option<usize> {
    let (mut a, mut b) = (0i64, l.len() as i64 - 1);
    while a <= b {
        let m = ((a + b) / 2) as usize;
        if fc < l[m].fc0 {
            b = m as i64 - 1;
        } else if fc >= l[m].fc1 {
            a = m as i64 + 1;
        } else {
            return Some(m);
        }
    }
    None
}
