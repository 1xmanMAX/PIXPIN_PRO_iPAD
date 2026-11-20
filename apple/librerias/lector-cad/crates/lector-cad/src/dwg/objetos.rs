//! **Los objetos** de la seccion AcDb:AcDbObjects (capitulo 20 de la Open
//! Design Specification): la parte comun de objetos y entidades y la de
//! cada tipo que interesa. Cada objeto se lee aparte: si uno esta roto se
//! salta y se avisa, sin tumbar el resto.
//!
//! De muchas entidades solo se lee el principio (lo que hace falta para
//! verla): el resto de sus datos se salta, porque los handles van en su
//! propio flujo y no dependen de haberlos leido.

use super::bits::{flujo_de_cadenas, Bits};
use super::flujos::Flujos;
use crate::color::Color;
use crate::error::{Error, Resultado};
use crate::modelo::*;

/// Una clase del AcDb:Classes.
#[derive(Debug, Clone)]
pub struct Clase {
    pub numero: u16,
    pub nombre_dxf: String,
    pub es_entidad: bool,
}

/// Lo comun a todas las entidades.
#[derive(Debug, Clone, Default)]
pub struct Comun {
    pub modo: u8,
    pub reactores: u32,
    pub con_xdic: bool,
    pub sin_enlaces: bool,
    pub color: Color,
    pub transparencia: Option<u8>,
    pub libro: bool,
    pub ltscale: f64,
    pub lt_flags: u8,
    pub ps_flags: u8,
    pub mat_flags: u8,
    pub estilos_visuales: [bool; 3],
    pub invisible: bool,
    pub grosor: u8,
    pub por_capa_lt: bool,
    pub grafico: Option<Vec<u8>>,
}

/// Un vertice de POLYLINE (todavia sin juntar a su polilinea).
#[derive(Debug, Clone, Default)]
pub struct VerticeDwg {
    pub flags: u8,
    pub v: Vertice,
    /// Cara de una malla (VERTEX PFACE FACE).
    pub cara: Option<[i32; 4]>,
}

/// Una entidad leida, con sus referencias por handle sin resolver.
#[derive(Debug, Clone)]
pub struct EntDwg {
    pub handle: u64,
    pub tipo: u16,
    pub comun: Comun,
    pub dueno: Option<u64>,
    pub capa: u64,
    pub tipo_linea: Option<u64>,
    /// Estilo de texto, bloque, definicion de imagen... segun la forma.
    pub referencia: u64,
    /// Lo que posee (ATTRIB de un INSERT, VERTEX de una POLYLINE), 2004+.
    pub hijos: Vec<u64>,
    pub forma: Forma,
    /// Si es un VERTEX.
    pub vertice: Option<VerticeDwg>,
    /// Flags de POLYLINE (70 del DXF) para juntar sus vertices.
    pub flags_polilinea: i32,
    /// M x N de una malla de poligonos.
    pub malla_mn: (i32, i32),
    /// Espesor, ACIS o malla de subdivision (ver [`Entidad::tres_d`]).
    pub tres_d: Option<Box<Geom3d>>,
}

/// **Lo que queda por resolver de una entidad leida** (los handles de su
/// capa, tipo de linea, estilo o bloque, sus hijos...): la entidad ya va
/// hecha en [`EntLeida::e`] y esto, pequeno, aparte, hasta colocarla. Asi
/// no estan vivas a la vez la lectura (EntDwg) y la entidad de cada objeto.
#[derive(Debug, Clone, Default)]
pub struct Pendiente {
    pub handle: u64,
    pub tipo: u16,
    /// El modo (0 en un bloque, 1 papel, 2 modelo) de lo comun.
    pub modo: u8,
    pub lt_flags: u8,
    pub dueno: Option<u64>,
    pub capa: u64,
    pub tipo_linea: Option<u64>,
    pub referencia: u64,
    pub hijos: Vec<u64>,
    pub vertice: Option<Box<VerticeDwg>>,
    pub flags_polilinea: i32,
    pub malla_mn: (i32, i32),
}

/// Una entidad leida: la entidad (sin la de VERTEX, SEQEND, BLOCK y
/// ENDBLK, que no se dibujan) y lo que falta resolver.
#[derive(Debug, Clone)]
pub struct EntLeida {
    pub e: Option<Entidad>,
    pub p: Pendiente,
}

impl EntDwg {
    /// La entidad hecha (con lo que no depende de otros objetos) y lo que
    /// queda por resolver.
    fn partir(self) -> EntLeida {
        let EntDwg {
            handle,
            tipo,
            comun,
            dueno,
            capa,
            tipo_linea,
            referencia,
            hijos,
            forma,
            vertice,
            flags_polilinea,
            malla_mn,
            tres_d,
        } = self;
        let e = (vertice.is_none() && !matches!(tipo, 4..=6)).then(|| {
            let mut x = Entidad::nueva(forma);
            x.handle = handle;
            x.color = comun.color;
            x.escala_tipo_linea = comun.ltscale;
            x.invisible = comun.invisible;
            x.transparencia = comun.transparencia;
            x.grosor = grosor_de(comun.grosor);
            x.tres_d = tres_d;
            x
        });
        EntLeida {
            e,
            p: Pendiente {
                handle,
                tipo,
                modo: comun.modo,
                lt_flags: comun.lt_flags,
                dueno,
                capa,
                tipo_linea,
                referencia,
                hijos,
                vertice: vertice.map(Box::new),
                flags_polilinea,
                malla_mn,
            },
        }
    }
}

/// El espesor de una entidad plana, si tiene.
fn espesor(e: &mut EntDwg, espesor: f64, extrusion: P3) {
    if espesor != 0.0 && espesor.is_finite() {
        e.tres_d = Some(Box::new(Geom3d::Espesor { espesor, extrusion }));
    }
}

/// Un registro de BLOCK_HEADER.
#[derive(Debug, Clone, Default)]
pub struct BloqueDwg {
    pub handle: u64,
    pub nombre: String,
    pub base: P3,
    pub anonimo: bool,
    pub xref: bool,
    pub ruta: String,
    /// Sus entidades en orden (2004+).
    pub entidades: Vec<u64>,
}

/// Lo que puede salir de un objeto.
#[derive(Debug, Clone)]
pub enum Leido {
    Entidad(Box<EntLeida>),
    /// La capa y el handle de su tipo de linea.
    Capa(Capa, u64),
    Estilo(EstiloTexto),
    TipoLinea(TipoLinea),
    Bloque(BloqueDwg),
    /// La presentacion y el handle de su BLOCK_RECORD.
    Presentacion(Presentacion, u64),
    DefImagen(u64, String),
    /// El sistema de coordenadas (GEODATA).
    Geo(GeoDatos),
    /// Los puntos de un `AECC_POINT_NODE` de Civil 3D.
    PuntosCogo(Vec<PuntoCogo>),
    Nada,
}

/// Los puntos COGO que se leen de un plano, como mucho.
const MAX_PUNTOS_COGO: usize = 2_000_000;

/// Indice de grosor del DWG (0-23) a centesimas de milimetro.
const GROSORES: [i16; 24] = [
    0, 5, 9, 13, 15, 18, 20, 25, 30, 35, 40, 50, 53, 60, 70, 80, 90, 100, 106, 120, 140, 158, 200,
    211,
];

pub fn grosor_de(i: u8) -> Grosor {
    match i {
        29 => GROSOR_POR_CAPA,
        30 => GROSOR_POR_BLOQUE,
        31 => GROSOR_NORMAL,
        n => GROSORES.get(n as usize).copied().unwrap_or(GROSOR_NORMAL),
    }
}

/// Un objeto abierto: su tipo, su handle y los flujos.
pub struct Obj<'a> {
    pub tipo: u16,
    pub handle: u64,
    pub f: Flujos<'a>,
    pub eed: Vec<(u64, Vec<u8>)>,
    ini: usize,
    fin: usize,
    fin_datos: usize,
}

const FUERA: Error = Error::Truncado("objeto");

impl<'a> Obj<'a> {
    /// Lee hasta los datos extendidos (incluidos) del objeto en el byte `pos`.
    pub fn abrir(datos: &'a [u8], pos: usize, v: Version) -> Resultado<Obj<'a>> {
        let mut b = Bits::nuevo(datos, v);
        b.pos = pos.checked_mul(8).ok_or(FUERA)?;
        let tam = b.ms()? as usize;
        let bits_handles = if v >= Version::R2010 {
            b.umc()? as usize
        } else {
            0
        };
        let ini = b.pos;
        let fin = ini
            .checked_add(tam.checked_mul(8).ok_or(FUERA)?)
            .ok_or(FUERA)?;
        if fin > datos.len().saturating_mul(8) || tam == 0 {
            return Err(FUERA);
        }
        let mut d = b.trozo(ini, fin);
        let tipo = d.ot()?;
        let fin_datos = if v >= Version::R2010 {
            fin.checked_sub(bits_handles).ok_or(FUERA)?
        } else if v >= Version::R2000 {
            ini.checked_add(d.rl()? as usize).ok_or(FUERA)?
        } else {
            0
        };
        let (_, handle) = d.h()?;
        Ok(Obj {
            tipo,
            handle,
            f: Flujos {
                d,
                s: None,
                h: None,
                v,
            },
            eed: Vec::new(),
            ini,
            fin,
            fin_datos,
        })
    }

    /// Los datos extendidos (se guardan solo si `guardar`).
    fn eed(&mut self, guardar: bool) -> Resultado<()> {
        loop {
            let n = self.f.d.bs()? as u16 as usize;
            if n == 0 {
                return Ok(());
            }
            let (_, app) = self.f.d.h()?;
            if guardar {
                let mut x = Vec::with_capacity(n);
                for _ in 0..n {
                    x.push(self.f.d.rc()?);
                }
                self.eed.push((app, x));
            } else {
                self.f.d.saltar(n * 8)?;
            }
        }
    }

    /// Coloca los flujos de cadenas y handles una vez sabido donde acaban
    /// los datos.
    fn cerrar(&mut self) -> Resultado<()> {
        let v = self.f.v;
        if self.fin_datos <= self.ini || self.fin_datos > self.fin {
            return Err(Error::Corrupto("fin de datos de objeto imposible".into()));
        }
        if v >= Version::R2007 {
            self.f.s = flujo_de_cadenas(&self.f.d, self.ini, self.fin_datos)?;
        }
        self.f.h = Some(self.f.d.trozo(self.fin_datos, self.fin));
        self.f.d.fin = self.fin_datos;
        Ok(())
    }

    /// Lo comun de un objeto que no es entidad; deja leidos el dueno,
    /// reactores y diccionario (devuelve el dueno).
    fn comun_objeto(&mut self) -> Resultado<u64> {
        let v = self.f.v;
        self.eed(self.tipo == 0x35)?;
        if v <= Version::R14 {
            self.fin_datos = self.ini.checked_add(self.f.d.rl()? as usize).ok_or(FUERA)?;
        }
        let reactores = self.f.bl()?.max(0) as u32;
        let mut con_xdic = true;
        if v >= Version::R2004 {
            con_xdic = !self.f.b()?;
        }
        if v >= Version::R2013 {
            self.f.b()?;
        }
        self.cerrar()?;
        let dueno = self.f.ha(self.handle)?;
        for _ in 0..reactores.min(10_000) {
            self.f.h()?;
        }
        if con_xdic {
            self.f.h()?;
        }
        Ok(dueno)
    }

    /// Lo comun de una entidad (20.4.1) y sus handles comunes (20.4.2).
    fn comun_entidad(&mut self) -> Resultado<(Comun, Option<u64>, u64, Option<u64>)> {
        let v = self.f.v;
        self.eed(false)?;
        let mut c = Comun::default();
        if self.f.b()? {
            let n = if v >= Version::R2010 {
                self.f.d.bll()? as usize
            } else {
                self.f.rl()? as usize
            };
            if n.saturating_mul(8) > self.f.d.quedan() {
                return Err(FUERA);
            }
            let mut g = Vec::with_capacity(n);
            for _ in 0..n {
                g.push(self.f.rc()?);
            }
            c.grafico = Some(g);
        }
        if v <= Version::R14 {
            self.fin_datos = self.ini.checked_add(self.f.d.rl()? as usize).ok_or(FUERA)?;
        }
        c.modo = self.f.bb()?;
        c.reactores = self.f.bl()?.max(0) as u32;
        c.con_xdic = true;
        if v >= Version::R2004 {
            c.con_xdic = !self.f.b()?;
        }
        if v >= Version::R2013 {
            self.f.b()?;
        }
        if v <= Version::R14 {
            c.por_capa_lt = self.f.b()?;
        }
        // Los enlaces anterior/siguiente solo existen hasta 2000.
        c.sin_enlaces = if v <= Version::R2000 {
            self.f.b()?
        } else {
            true
        };
        let (color, t, libro) = self.f.d.enc()?;
        c.color = color;
        c.transparencia = t;
        c.libro = libro;
        c.ltscale = self.f.bd()?;
        if v >= Version::R2000 {
            c.lt_flags = self.f.bb()?;
            c.ps_flags = self.f.bb()?;
        }
        if v >= Version::R2007 {
            c.mat_flags = self.f.bb()?;
            self.f.rc()?;
        }
        if v >= Version::R2010 {
            c.estilos_visuales = [self.f.b()?, self.f.b()?, self.f.b()?];
        }
        c.invisible = self.f.bs()? & 1 != 0;
        if v >= Version::R2000 {
            c.grosor = self.f.rc()?;
        } else {
            c.grosor = 29;
        }
        self.cerrar()?;
        // Handles comunes.
        let dueno = if c.modo == 0 {
            Some(self.f.ha(self.handle)?)
        } else {
            None
        };
        for _ in 0..c.reactores.min(10_000) {
            self.f.h()?;
        }
        if c.con_xdic {
            self.f.h()?;
        }
        let mut capa = 0;
        let mut lt = None;
        if v <= Version::R14 {
            capa = self.f.h()?.1;
            if !c.por_capa_lt {
                lt = Some(self.f.h()?.1);
            }
        }
        if v <= Version::R2000 && !c.sin_enlaces {
            self.f.h()?;
            self.f.h()?;
        }
        if v >= Version::R2004 && c.libro {
            self.f.h()?;
        }
        if v >= Version::R2000 {
            capa = self.f.h()?.1;
            if c.lt_flags == 3 {
                lt = Some(self.f.h()?.1);
            }
        }
        if v >= Version::R2007 && c.mat_flags == 3 {
            self.f.h()?;
        }
        if v >= Version::R2000 && c.ps_flags == 3 {
            self.f.h()?;
        }
        if v >= Version::R2010 {
            for e in c.estilos_visuales {
                if e {
                    self.f.h()?;
                }
            }
        }
        Ok((c, dueno, capa, lt))
    }

    /// Los datos extendidos de «ACAD» de un estilo: la familia TrueType.
    fn familia_ttf(&self) -> Option<String> {
        for (_, d) in &self.eed {
            // El primer elemento de cadena (codigo 0).
            if d.first() != Some(&0) {
                continue;
            }
            let resto = d.get(1..)?;
            if self.f.v >= Version::R2007 {
                let n = u16::from_le_bytes([*resto.first()?, *resto.get(1)?]) as usize;
                let s = crate::texto::de_utf16(resto.get(2..2 + n * 2)?);
                return Some(s).filter(|s| !s.is_empty());
            }
            let n = *resto.first()? as usize;
            let s = crate::texto::de_pagina(resto.get(3..3 + n)?);
            return Some(s).filter(|s| !s.is_empty());
        }
        None
    }
}

/// Lee un objeto. `clases` para los tipos variables (500+).
pub fn leer(
    datos: &[u8],
    pos: usize,
    v: Version,
    clases: &[Clase],
    max_vertices: usize,
) -> Resultado<Leido> {
    let mut o = Obj::abrir(datos, pos, v)?;
    let nombre_clase = if o.tipo >= 500 {
        clases
            .iter()
            .find(|c| c.numero == o.tipo)
            .map(|c| (c.nombre_dxf.as_str(), c.es_entidad))
    } else {
        None
    };
    let tipo = o.tipo;
    let es_entidad = match nombre_clase {
        Some((_, e)) => e,
        None => matches!(tipo, 1..=0x29 | 0x2B..=0x2F | 0x4A | 0x4D | 0x4E | 0x1F2),
    };
    if !es_entidad {
        return leer_objeto(&mut o, nombre_clase.map(|c| c.0));
    }
    let (comun, dueno, capa, tipo_linea) = o.comun_entidad()?;
    let mut e = EntDwg {
        handle: o.handle,
        tipo,
        comun,
        dueno,
        capa,
        tipo_linea,
        referencia: 0,
        hijos: Vec::new(),
        forma: Forma::Desconocida {
            tipo: String::new(),
            grafico: None,
        },
        vertice: None,
        flags_polilinea: 0,
        malla_mn: (0, 0),
        tres_d: None,
    };
    let nombre = nombre_clase.map(|c| c.0).unwrap_or("");
    entidad(&mut o, &mut e, nombre, max_vertices)?;
    Ok(Leido::Entidad(Box::new(e.partir())))
}

fn nombre_tabla(f: &mut Flujos) -> Resultado<String> {
    let n = f.tv()?;
    if f.v >= Version::R2007 {
        // 2007+: las tres marcas van juntas en un BS (como el 70 del DXF).
        f.bs()?;
    } else {
        f.b()?; // 64-flag
        f.bs()?; // xrefindex+1
        f.b()?; // xdep
    }
    Ok(n)
}

fn leer_objeto(o: &mut Obj, clase: Option<&str>) -> Resultado<Leido> {
    let v = o.f.v;
    match (o.tipo, clase) {
        (0x33, _) => {
            o.comun_objeto()?;
            let f = &mut o.f;
            let nombre = nombre_tabla(f)?;
            let (congelada, mut encendida, bloqueada, imprimible, grosor);
            if v <= Version::R14 {
                congelada = f.b()?;
                // El bit dice «apagada» (como el 2 de los flags de 2000+).
                encendida = !f.b()?;
                f.b()?;
                bloqueada = f.b()?;
                imprimible = true;
                // R13 y R14 no tienen grosores de linea.
                grosor = GROSOR_NORMAL;
            } else {
                let x = f.bs()? as u16;
                congelada = x & 1 != 0;
                encendida = x & 2 == 0;
                bloqueada = x & 8 != 0;
                imprimible = x & 16 != 0;
                grosor = grosor_de(((x & 0x3e0) >> 5) as u8);
            }
            // El indice negativo tambien es «apagada».
            let ind = f.d.clone().bs().unwrap_or(0);
            let color = f.cmc()?;
            if ind < 0 {
                encendida = false;
            }
            let color = match color {
                Color::PorCapa | Color::PorBloque => Color::Indice(7),
                c => c,
            };
            // Handles: referencia externa, estilo de impresion, material, tipo de linea.
            f.h()?;
            if v >= Version::R2000 {
                f.h()?;
            }
            if v >= Version::R2007 {
                f.h()?;
            }
            let lt = f.h()?.1;
            Ok(Leido::Capa(
                Capa {
                    nombre,
                    color,
                    tipo_linea: String::new(),
                    encendida,
                    congelada,
                    bloqueada,
                    imprimible,
                    grosor,
                    handle: o.handle,
                },
                lt,
            ))
        }
        (0x35, _) => {
            o.comun_objeto()?;
            let familia = o.familia_ttf();
            let f = &mut o.f;
            let nombre = nombre_tabla(f)?;
            f.b()?; // vertical
            let es_forma = f.b()?;
            let alto = f.bd()?;
            let ancho = f.bd()?;
            let oblicuo = f.bd()?;
            f.rc()?;
            f.bd()?;
            let fuente = f.tv()?;
            let grande = f.tv()?;
            let fl = fuente.to_lowercase();
            let es_ttf = familia.is_some()
                || fl.ends_with(".ttf")
                || fl.ends_with(".otf")
                || fl.ends_with(".ttc")
                || (!fl.is_empty() && !fl.contains('.'));
            Ok(Leido::Estilo(EstiloTexto {
                nombre,
                fuente,
                fuente_grande: grande,
                familia_ttf: familia,
                es_ttf,
                alto,
                factor_ancho: ancho,
                oblicuo,
                es_forma,
                handle: o.handle,
            }))
        }
        (0x39, _) => {
            o.comun_objeto()?;
            let f = &mut o.f;
            let nombre = nombre_tabla(f)?;
            let descripcion = f.tv()?;
            let largo = f.bd()?;
            f.rc()?;
            let n = f.rc()?;
            let mut trazos = Vec::with_capacity(n as usize);
            for _ in 0..n {
                trazos.push(f.bd()?);
                f.bs()?;
                f.rd()?;
                f.rd()?;
                f.bd()?;
                f.bd()?;
                f.bs()?;
            }
            Ok(Leido::TipoLinea(TipoLinea {
                nombre,
                descripcion,
                largo,
                trazos,
                handle: o.handle,
            }))
        }
        (0x31, _) => {
            o.comun_objeto()?;
            let f = &mut o.f;
            let nombre = nombre_tabla(f)?;
            let anonimo = f.b()?;
            f.b()?; // con atributos
            let xref = f.b()?;
            let superpuesta = f.b()?;
            if v >= Version::R2000 {
                f.b()?;
            }
            let n_poseidos = if v >= Version::R2004 {
                f.cuenta_h(50_000_000)?
            } else {
                0
            };
            let base = f.bd3()?;
            let ruta = f.tv()?;
            let mut inserciones = 0usize;
            if v >= Version::R2000 {
                while f.rc()? != 0 {
                    inserciones += 1;
                }
                f.tv()?; // descripcion
                let n = f.bl()?.max(0) as usize;
                f.d.saltar(n.saturating_mul(8))?;
            }
            let _ = inserciones;
            // Handles: NULL, BLOCK y sus entidades.
            f.h()?;
            f.h()?;
            let mut entidades = Vec::new();
            if v >= Version::R2004 {
                entidades.reserve(n_poseidos.min(1_000_000));
                for _ in 0..n_poseidos {
                    entidades.push(f.h()?.1);
                }
            } else if !xref && !superpuesta {
                f.h()?;
                f.h()?;
            }
            Ok(Leido::Bloque(BloqueDwg {
                handle: o.handle,
                nombre,
                base,
                anonimo: anonimo || false,
                xref,
                ruta,
                entidades,
            }))
        }
        (0x52, _) | (_, Some("LAYOUT")) => {
            o.comun_objeto()?;
            let f = &mut o.f;
            f.tv()?;
            f.tv()?;
            f.bs()?;
            let mut medidas = [0.0; 6];
            for m in &mut medidas {
                *m = f.bd()?;
            }
            f.tv()?;
            let origen = f.bd2()?;
            let unidades = f.bs()?;
            let giro = f.bs()?;
            f.bs()?;
            let papel = (medidas[4] > 0.0 && medidas[5] > 0.0).then_some(Papel {
                ancho: medidas[4],
                alto: medidas[5],
                margenes: [medidas[0], medidas[1], medidas[2], medidas[3]],
                origen,
                unidades,
                giro,
            });
            f.bd2()?;
            f.bd2()?;
            if v <= Version::R2000 {
                f.d.t8()?;
            }
            f.bd()?;
            f.bd()?;
            f.tv()?;
            f.bs()?;
            f.bd()?;
            f.bd2()?;
            if v >= Version::R2004 {
                f.bs()?;
                f.bs()?;
                f.bs()?;
            }
            let nombre = f.tv()?;
            let orden = f.bl()?;
            f.bs()?;
            f.bd3()?;
            let lim_min = f.rd2()?;
            let lim_max = f.rd2()?;
            f.bd3()?;
            f.bd3()?;
            f.bd3()?;
            f.bd()?;
            f.bs()?;
            let ext_min = f.bd3()?;
            let ext_max = f.bd3()?;
            if v >= Version::R2004 {
                f.h()?; // vista de impresion
            }
            if v >= Version::R2007 {
                f.h()?; // estilo visual
            }
            let bloque = f.h()?.1;
            Ok(Leido::Presentacion(
                Presentacion {
                    nombre,
                    orden,
                    bloque: String::new(),
                    lim_min,
                    lim_max,
                    ext_min,
                    ext_max,
                    papel,
                },
                bloque,
            ))
        }
        (_, Some("IMAGEDEF")) => {
            o.comun_objeto()?;
            let f = &mut o.f;
            f.bl()?;
            f.rd2()?;
            let ruta = f.tv()?;
            Ok(Leido::DefImagen(o.handle, ruta))
        }
        // La definicion del sistema es el primer TV (va en el flujo de cadenas).
        (_, Some("GEODATA")) if v >= Version::R2007 => {
            o.comun_objeto()?;
            let xml = o.f.tv()?;
            Ok(super::civil::geodatos_de_xml(&xml).map_or(Leido::Nada, Leido::Geo))
        }
        (_, Some("AECC_POINT_NODE")) => {
            o.comun_objeto()?;
            Ok(Leido::PuntosCogo(super::civil::puntos_del_nodo(
                &o.f.d,
                MAX_PUNTOS_COGO,
            )))
        }
        _ => Ok(Leido::Nada),
    }
}

/// TEXT (y la parte de texto de ATTRIB/ATTDEF), 20.4.3.
fn texto(f: &mut Flujos) -> Resultado<Texto> {
    let mut t = Texto {
        factor_ancho: 1.0,
        normal: Z,
        ..Default::default()
    };
    if f.v <= Version::R14 {
        let elev = f.bd()?;
        let p = f.rd2()?;
        let a = f.rd2()?;
        t.normal = f.bd3()?;
        f.bd()?;
        t.oblicuo = f.bd()?;
        t.giro = f.bd()?;
        t.alto = f.bd()?;
        t.factor_ancho = f.bd()?;
        t.texto = f.tv()?;
        t.volteo = f.bs()? as u8;
        t.alin_h = f.bs()? as u8;
        t.alin_v = f.bs()? as u8;
        t.pos = [p[0], p[1], elev];
        t.alineado = Some([a[0], a[1], elev]);
    } else {
        let fl = f.rc()?;
        let elev = if fl & 1 == 0 { f.rd()? } else { 0.0 };
        let p = f.rd2()?;
        t.pos = [p[0], p[1], elev];
        if fl & 2 == 0 {
            let x = f.dd(p[0])?;
            let y = f.dd(p[1])?;
            t.alineado = Some([x, y, elev]);
        }
        t.normal = f.be()?;
        f.bt()?;
        if fl & 4 == 0 {
            t.oblicuo = f.rd()?;
        }
        if fl & 8 == 0 {
            t.giro = f.rd()?;
        }
        t.alto = f.rd()?;
        if fl & 0x10 == 0 {
            t.factor_ancho = f.rd()?;
        }
        t.texto = f.tv()?;
        if fl & 0x20 == 0 {
            t.volteo = f.bs()? as u8;
        }
        if fl & 0x40 == 0 {
            t.alin_h = f.bs()? as u8;
        }
        if fl & 0x80 == 0 {
            t.alin_v = f.bs()? as u8;
        }
    }
    Ok(t)
}

/// Los datos de una entidad segun su tipo.
fn entidad(o: &mut Obj, e: &mut EntDwg, clase: &str, max_v: usize) -> Resultado<()> {
    let v = o.f.v;
    let f = &mut o.f;
    let r2004 = v >= Version::R2004;
    e.forma = match (o.tipo, clase) {
        (1, _) => {
            let t = texto(f)?;
            e.referencia = f.h()?.1;
            Forma::Texto(Box::new(t))
        }
        (2 | 3, _) => {
            let t = texto(f)?;
            if v >= Version::R2010 {
                f.rc()?;
            }
            let mut tipo_at = 1;
            if v >= Version::R2018 {
                tipo_at = f.rc()?;
            }
            if tipo_at > 1 {
                // Atributo de varias lineas (2018+): su MTEXT incrustado
                // [ODA 20.4.4] y despues la etiqueta y las banderas. Si el
                // MTEXT no cuadra, queda solo el texto de una linea.
                let mtext = mtext_incrustado(f).ok().filter(|m| {
                    m.alto.is_finite()
                        && m.alto > 0.0
                        && m.pos.iter().all(|x| x.is_finite())
                        && !m.texto.is_empty()
                });
                let mut a = Atributo {
                    texto: t,
                    ..Default::default()
                };
                if mtext.is_some() {
                    if let Ok((etiqueta, flags)) = (|| -> Resultado<(String, u8)> {
                        let n = f.bs()?.max(0) as usize;
                        if n > 0 {
                            f.d.saltar(n.saturating_mul(8))?;
                            f.h()?;
                            f.bs()?;
                        }
                        let etiqueta = f.tv()?;
                        f.bs()?;
                        Ok((etiqueta, f.rc()?))
                    })() {
                        a.etiqueta = etiqueta;
                        a.invisible = flags & 1 != 0;
                        a.constante = flags & 2 != 0;
                    }
                }
                a.mtext = mtext;
                e.referencia = f.h()?.1;
                if o.tipo == 3 {
                    Forma::DefAtributo(Box::new(a))
                } else {
                    Forma::Atributo(Box::new(a))
                }
            } else {
                let etiqueta = f.tv()?;
                f.bs()?;
                let flags = f.rc()?;
                if v >= Version::R2007 {
                    f.b()?;
                }
                let mut pregunta = String::new();
                if o.tipo == 3 {
                    if v >= Version::R2010 {
                        f.rc()?;
                    }
                    pregunta = f.tv()?;
                }
                e.referencia = f.h()?.1;
                let a = Atributo {
                    etiqueta,
                    pregunta,
                    texto: t,
                    invisible: flags & 1 != 0,
                    constante: flags & 2 != 0,
                    mtext: None,
                };
                if o.tipo == 2 {
                    Forma::Atributo(Box::new(a))
                } else {
                    Forma::DefAtributo(Box::new(a))
                }
            }
        }
        (7 | 8, _) => {
            let pos = f.bd3()?;
            let escala = if v <= Version::R14 {
                [f.bd()?, f.bd()?, f.bd()?]
            } else {
                match f.bb()? {
                    3 => [1.0, 1.0, 1.0],
                    1 => [1.0, f.dd(1.0)?, f.dd(1.0)?],
                    2 => {
                        let x = f.rd()?;
                        [x, x, x]
                    }
                    _ => {
                        let x = f.rd()?;
                        [x, f.dd(x)?, f.dd(x)?]
                    }
                }
            };
            let giro = f.bd()?;
            let normal = f.bd3()?;
            let con_atributos = f.b()?;
            // La cuenta de lo poseido solo va si hay atributos.
            let poseidos = if r2004 && con_atributos {
                f.cuenta_h(max_v)?
            } else {
                0
            };
            let (mut columnas, mut filas, mut ec, mut ef) = (1u16, 1u16, 0.0, 0.0);
            if o.tipo == 8 {
                columnas = f.bs()?.max(1) as u16;
                filas = f.bs()?.max(1) as u16;
                ec = f.bd()?;
                ef = f.bd()?;
            }
            e.referencia = f.h()?.1;
            if con_atributos && r2004 {
                for _ in 0..poseidos {
                    e.hijos.push(f.h()?.1);
                }
                // (antes de 2004, primero y ultimo: se juntan por dueno)
            }
            Forma::Insercion(Box::new(Insercion {
                bloque: String::new(),
                pos,
                escala,
                giro,
                normal,
                columnas,
                filas,
                esp_columnas: ec,
                esp_filas: ef,
                atributos: Vec::new(),
            }))
        }
        (0x0A, _) => {
            let flags = f.rc()?;
            let p = f.bd3()?;
            let a = f.bd()?;
            let (ai, af) = if a < 0.0 {
                (a.abs(), a.abs())
            } else {
                (a, f.bd()?)
            };
            let bulto = f.bd()?;
            e.vertice = Some(VerticeDwg {
                flags,
                v: Vertice {
                    p,
                    bulto,
                    ancho_ini: ai,
                    ancho_fin: af,
                },
                cara: None,
            });
            Forma::Desconocida {
                tipo: "VERTEX".into(),
                grafico: None,
            }
        }
        (0x0B..=0x0D, _) => {
            let flags = f.rc()?;
            let p = f.bd3()?;
            e.vertice = Some(VerticeDwg {
                flags,
                v: Vertice {
                    p,
                    ..Default::default()
                },
                cara: None,
            });
            Forma::Desconocida {
                tipo: "VERTEX".into(),
                grafico: None,
            }
        }
        (0x0E, _) => {
            let c = [
                f.bs()? as i32,
                f.bs()? as i32,
                f.bs()? as i32,
                f.bs()? as i32,
            ];
            e.vertice = Some(VerticeDwg {
                flags: 128,
                v: Vertice::default(),
                cara: Some(c),
            });
            Forma::Desconocida {
                tipo: "VERTEX".into(),
                grafico: None,
            }
        }
        (0x0F, _) => {
            let flags = f.bs()?;
            f.bs()?;
            let ai = f.bd()?;
            let af = f.bd()?;
            let esp = f.bt()?;
            let elev = f.bd()?;
            let normal = f.be()?;
            espesor(e, esp, normal);
            hijos(f, e, r2004, max_v)?;
            e.flags_polilinea = flags as i32;
            Forma::Polilinea {
                tipo: TipoPolilinea::D2,
                vertices: Vertices::new(),
                cerrada: flags & 1 != 0,
                elevacion: elev,
                ancho_constante: if ai == af && ai > 0.0 { ai } else { 0.0 },
                normal,
            }
        }
        (0x10, _) => {
            f.rc()?;
            let flags = f.rc()?;
            hijos(f, e, r2004, max_v)?;
            e.flags_polilinea = 8 | (flags & 1) as i32;
            Forma::Polilinea {
                tipo: TipoPolilinea::D3,
                vertices: Vertices::new(),
                cerrada: flags & 1 != 0,
                elevacion: 0.0,
                ancho_constante: 0.0,
                normal: Z,
            }
        }
        (0x1D, _) => {
            f.bs()?;
            f.bs()?;
            hijos(f, e, r2004, max_v)?;
            e.flags_polilinea = 64;
            Forma::Malla {
                vertices: Vec::new(),
                caras: Vec::new(),
            }
        }
        (0x1E, _) => {
            let flags = f.bs()?;
            f.bs()?;
            let m = f.bs()?;
            let n = f.bs()?;
            f.bs()?;
            f.bs()?;
            hijos(f, e, r2004, max_v)?;
            e.flags_polilinea = 16 | (flags as i32 & 0x21);
            e.malla_mn = (m as i32, n as i32);
            Forma::Malla {
                vertices: Vec::new(),
                caras: Vec::new(),
            }
        }
        (0x11, _) => {
            let centro = f.bd3()?;
            let radio = f.bd()?;
            let esp = f.bt()?;
            let normal = f.be()?;
            espesor(e, esp, normal);
            let inicio = f.bd()?;
            let fin = f.bd()?;
            Forma::Arco {
                centro,
                radio,
                inicio,
                fin,
                normal,
            }
        }
        (0x12, _) => {
            let centro = f.bd3()?;
            let radio = f.bd()?;
            let esp = f.bt()?;
            let normal = f.be()?;
            espesor(e, esp, normal);
            Forma::Circulo {
                centro,
                radio,
                normal,
            }
        }
        (0x13, _) => {
            let (a, b) = if v <= Version::R14 {
                (f.bd3()?, f.bd3()?)
            } else {
                let z0 = f.b()?;
                let x1 = f.rd()?;
                let x2 = f.dd(x1)?;
                let y1 = f.rd()?;
                let y2 = f.dd(y1)?;
                let (z1, z2) = if z0 {
                    (0.0, 0.0)
                } else {
                    let z1 = f.rd()?;
                    (z1, f.dd(z1)?)
                };
                ([x1, y1, z1], [x2, y2, z2])
            };
            let esp = f.bt()?;
            let normal = f.be()?;
            espesor(e, esp, normal);
            Forma::Linea { a, b }
        }
        (0x14..=0x1A, _) | (_, "ARC_DIMENSION") | (_, "LARGE_RADIAL_DIMENSION") => {
            let c = cota(f, o.tipo, clase)?;
            f.h()?; // estilo de cota
            e.referencia = f.h()?.1;
            Forma::Cota(Box::new(c))
        }
        (0x1B, _) => {
            let p = f.bd3()?;
            let esp = f.bt()?;
            let normal = f.be()?;
            espesor(e, esp, normal);
            let angulo = f.bd()?;
            Forma::Punto { p, angulo }
        }
        (0x1C, _) => {
            let (esquinas, invisibles) = if v <= Version::R14 {
                let e = [f.bd3()?, f.bd3()?, f.bd3()?, f.bd3()?];
                (e, f.bs()? as u8)
            } else {
                let sin_flags = f.b()?;
                let z0 = f.b()?;
                let x = f.rd()?;
                let y = f.rd()?;
                let z = if z0 { 0.0 } else { f.rd()? };
                let p1 = [x, y, z];
                let mut sig =
                    |a: P3| -> Resultado<P3> { Ok([f.dd(a[0])?, f.dd(a[1])?, f.dd(a[2])?]) };
                let p2 = sig(p1)?;
                let p3 = sig(p2)?;
                let p4 = sig(p3)?;
                let inv = if sin_flags { 0 } else { f.bs()? as u8 };
                ([p1, p2, p3, p4], inv)
            };
            Forma::Cara3d(Box::new(Cara3d {
                esquinas,
                invisibles,
            }))
        }
        (0x1F | 0x20, _) => {
            let esp = f.bt()?;
            let z = f.bd()?;
            let mut esq = [[0.0; 3]; 4];
            for x in &mut esq {
                let p = f.rd2()?;
                *x = [p[0], p[1], z];
            }
            let normal = f.be()?;
            espesor(e, esp, normal);
            Forma::Solido(Box::new(Solido {
                esquinas: esq,
                normal,
            }))
        }
        (0x22, _) => {
            let centro = f.bd3()?;
            let ancho = f.bd()?;
            let alto = f.bd()?;
            let mut vt = Ventana {
                centro,
                ancho,
                alto,
                alto_vista: alto,
                direccion: Z,
                ..Default::default()
            };
            if v >= Version::R2000 {
                vt.objetivo = f.bd3()?;
                vt.direccion = f.bd3()?;
                vt.giro = f.bd()?;
                vt.alto_vista = f.bd()?;
                f.bd()?;
                f.bd()?;
                f.bd()?;
                f.bd()?;
                vt.centro_vista = f.rd2()?;
                f.rd2()?;
                f.rd2()?;
                f.rd2()?;
                f.bs()?;
                if v >= Version::R2007 {
                    f.bs()?;
                }
                let congeladas = f.bl()?;
                vt.estado = f.bl()? as u32;
                // Lo de los handles (ODA 20.4.33): las capas inutilizadas en la
                // ventana y la entidad que la recorta. Si no cuadra, sin ellos.
                let base = e.handle;
                let mut capas = Vec::new();
                let mut bien = (0..=10_000).contains(&congeladas);
                for _ in 0..congeladas.clamp(0, 10_000) {
                    match f.ha(base) {
                        Ok(h) => capas.push(h),
                        Err(_) => {
                            bien = false;
                            break;
                        }
                    }
                }
                if bien {
                    if let Ok(h) = f.ha(base) {
                        vt.recorte = h;
                        vt.capas_congeladas = capas;
                    }
                }
            }
            Forma::Ventana(Box::new(vt))
        }
        (0x23, _) => {
            let centro = f.bd3()?;
            let eje = f.bd3()?;
            let normal = f.bd3()?;
            let razon = f.bd()?;
            let inicio = f.bd()?;
            let fin = f.bd()?;
            Forma::Elipse(Box::new(Elipse {
                centro,
                eje,
                razon,
                inicio,
                fin,
                normal,
            }))
        }
        (0x24, _) => spline(f, max_v)?,
        (0x28 | 0x29, _) => {
            let origen = f.bd3()?;
            let dir = f.bd3()?;
            if o.tipo == 0x28 {
                Forma::Rayo { origen, dir }
            } else {
                Forma::LineaX { origen, dir }
            }
        }
        (0x2C, _) => {
            let mut t = TextoM {
                adjunto: 1,
                interlineado: 1.0,
                ..Default::default()
            };
            t.pos = f.bd3()?;
            t.normal = f.bd3()?;
            t.direccion = Some(f.bd3()?);
            t.ancho = f.bd()?;
            if v >= Version::R2007 {
                f.bd()?;
            }
            t.alto = f.bd()?;
            t.adjunto = f.bs()?.clamp(0, 9) as u8;
            f.bs()?;
            f.bd()?;
            f.bd()?;
            t.texto = f.tv()?;
            if v >= Version::R2000 {
                f.bs()?;
                t.interlineado = f.bd()?;
            }
            e.referencia = f.h()?.1;
            Forma::TextoM(Box::new(t))
        }
        (0x2D, _) => {
            f.b()?;
            f.bs()?;
            f.bs()?;
            let n = f.cuenta(max_v)?;
            let mut vertices = Vec::with_capacity(n.min(100_000));
            for _ in 0..n {
                vertices.push(f.bd3()?);
            }
            let mut flecha = true;
            // El resto: origen, extrusion, ejes... y los indicadores.
            let resto = (|| -> Resultado<bool> {
                f.bd3()?;
                f.bd3()?;
                f.bd3()?;
                f.bd3()?;
                if v >= Version::R14 {
                    f.bd3()?;
                }
                if v <= Version::R14 {
                    f.bd()?;
                }
                f.bd()?;
                f.bd()?;
                f.b()?;
                f.b()
            })();
            if let Ok(a) = resto {
                flecha = a;
            }
            Forma::Lider {
                vertices,
                flecha,
                estilo: String::new(),
            }
        }
        (0x4D, _) | (_, "LWPOLYLINE") => {
            let (forma, esp) = lwpolilinea(f, max_v)?;
            if let Forma::Polilinea { normal, .. } = &forma {
                let n = *normal;
                espesor(e, esp, n);
            }
            forma
        }
        (0x25..=0x27, _) => {
            e.tres_d = acis(f)?.map(|d| Box::new(Geom3d::Acis(d)));
            Forma::Desconocida {
                tipo: nombre_fijo(o.tipo).to_string(),
                grafico: e.comun.grafico.take(),
            }
        }
        (_, c) if es_superficie(c) => {
            e.tres_d = acis(f)?.map(|d| Box::new(Geom3d::Acis(d)));
            Forma::Desconocida {
                tipo: c.to_string(),
                grafico: e.comun.grafico.take(),
            }
        }
        (0x4E, _) | (_, "HATCH") => Forma::Sombreado(Box::new(sombreado(f, max_v, false)?)),
        // MPOLYGON: no esta en la especificacion de la ODA. Lo que dicen
        // los ficheros (AC1027): un BL de version (1) y despues como un
        // HATCH sin el bit de asociativo, con cada contorno como polilinea
        // (cerrada B, con bultos B, cuenta BL, vertices 2RD y su bulto BD) y
        // sin el BS de tipo de patron.
        (_, "MPOLYGON") => {
            f.bl()?;
            Forma::Sombreado(Box::new(sombreado(f, max_v, true)?))
        }
        (_, "IMAGE") => {
            f.bl()?;
            let pos = f.bd3()?;
            let u = f.bd3()?;
            let vv = f.bd3()?;
            let tamano = f.rd2()?;
            e.referencia = f.h()?.1;
            Forma::Imagen(Box::new(Imagen {
                ruta: String::new(),
                pos,
                u,
                v: vv,
                tamano,
            }))
        }
        (_, "MULTILEADER") => Forma::LiderM(Box::new(lider_m(f, e)?)),
        (_, "MESH") => {
            // Si no se entiende, se queda sin 3D (y con su dibujo de reserva).
            if let Ok(m) = malla_subd(f, max_v) {
                e.tres_d = Some(Box::new(Geom3d::Subd(m)));
            }
            Forma::Desconocida {
                tipo: "MESH".into(),
                grafico: e.comun.grafico.take(),
            }
        }
        _ => {
            let nombre = if !clase.is_empty() {
                clase.to_string()
            } else {
                nombre_fijo(o.tipo).to_string()
            };
            Forma::Desconocida {
                tipo: nombre,
                grafico: e.comun.grafico.take(),
            }
        }
    };
    Ok(())
}

/// El nombre DXF de los tipos fijos que no se interpretan.
fn nombre_fijo(t: u16) -> &'static str {
    match t {
        4 => "BLOCK",
        5 => "ENDBLK",
        6 => "SEQEND",
        0x21 => "SHAPE",
        0x25 => "REGION",
        0x26 => "3DSOLID",
        0x27 => "BODY",
        0x2B => "OLEFRAME",
        0x2E => "TOLERANCE",
        0x2F => "MLINE",
        0x4A => "OLE2FRAME",
        0x1F2 => "ACAD_PROXY_ENTITY",
        _ => "DESCONOCIDA",
    }
}

/// Los hijos de una POLYLINE (2004+: la lista; antes, primero y ultimo).
fn hijos(f: &mut Flujos, e: &mut EntDwg, r2004: bool, max_v: usize) -> Resultado<()> {
    if r2004 {
        let n = f.cuenta_h(max_v)?;
        for _ in 0..n {
            e.hijos.push(f.h()?.1);
        }
    }
    Ok(())
}

fn cota(f: &mut Flujos, tipo: u16, clase: &str) -> Resultado<Cota> {
    let v = f.v;
    let mut c = Cota::default();
    if v >= Version::R2010 {
        f.rc()?;
    }
    c.normal = f.bd3()?;
    let m = f.rd2()?;
    let elev = f.bd()?;
    c.medio_texto = [m[0], m[1], elev];
    f.rc()?;
    c.texto = f.tv()?;
    f.bd()?;
    f.bd()?;
    f.bd()?;
    f.bd()?;
    f.bd()?;
    f.bd()?;
    if v >= Version::R2000 {
        f.bs()?;
        f.bs()?;
        f.bd()?;
        c.medida = Some(f.bd()?);
    }
    if v >= Version::R2007 {
        f.b()?;
        f.b()?;
        f.b()?;
    }
    f.rd2()?;
    match (tipo, clase) {
        (0x14, _) => {
            c.tipo = 6;
            c.def = f.bd3()?;
            c.p13 = f.bd3()?;
            c.p14 = f.bd3()?;
        }
        (0x15, _) => {
            c.tipo = 0;
            c.p13 = f.bd3()?;
            c.p14 = f.bd3()?;
            c.def = f.bd3()?;
            f.bd()?;
            c.giro = f.bd()?;
        }
        (0x16, _) => {
            c.tipo = 1;
            c.p13 = f.bd3()?;
            c.p14 = f.bd3()?;
            c.def = f.bd3()?;
        }
        (0x17, _) => {
            c.tipo = 5;
            c.def = f.bd3()?;
            c.p13 = f.bd3()?;
            c.p14 = f.bd3()?;
            c.p15 = f.bd3()?;
        }
        (0x18, _) => {
            c.tipo = 2;
            f.rd2()?;
            c.p13 = f.bd3()?;
            c.p14 = f.bd3()?;
            c.p15 = f.bd3()?;
            c.def = f.bd3()?;
        }
        (0x19, _) => {
            c.tipo = 4;
            c.def = f.bd3()?;
            c.p15 = f.bd3()?;
        }
        (0x1A, _) => {
            c.tipo = 3;
            c.p15 = f.bd3()?;
            c.def = f.bd3()?;
        }
        (_, "ARC_DIMENSION") => {
            c.tipo = 7;
            c.def = f.bd3()?;
            c.p13 = f.bd3()?;
            c.p14 = f.bd3()?;
            c.p15 = f.bd3()?;
            f.b()?;
            f.bd()?;
            f.bd()?;
            f.b()?;
            f.bd3()?;
            f.bd3()?;
        }
        _ => {
            c.tipo = 8;
            c.def = f.bd3()?;
            c.p13 = f.bd3()?;
            f.bd()?;
            c.p14 = f.bd3()?;
            c.p15 = f.bd3()?;
        }
    }
    Ok(c)
}

fn spline(f: &mut Flujos, max_v: usize) -> Resultado<Forma> {
    let v = f.v;
    let mut escenario = f.bl()?;
    if v >= Version::R2013 {
        let flags1 = f.bl()?;
        let nudo = f.bl()?;
        escenario = if nudo == 15 || flags1 & 1 == 0 { 1 } else { 2 };
        let _ = flags1;
    }
    let grado = f.bl()?.clamp(1, 32) as u32;
    let (mut n_nudos, mut n_ctrl, mut n_ajuste, mut con_pesos, mut cerrada) =
        (0, 0, 0, false, false);
    if escenario == 2 {
        f.bd()?;
        f.bd3()?;
        f.bd3()?;
        n_ajuste = f.cuenta(max_v)?;
    } else {
        f.b()?; // racional
        cerrada = f.b()?;
        f.b()?; // periodica
        f.bd()?;
        f.bd()?;
        n_nudos = f.cuenta(max_v)?;
        n_ctrl = f.cuenta(max_v)?;
        con_pesos = f.b()?;
    }
    let mut nudos = Vec::with_capacity(n_nudos.min(100_000));
    for _ in 0..n_nudos {
        nudos.push(f.bd()?);
    }
    let mut control = Vec::with_capacity(n_ctrl.min(100_000));
    let mut pesos = Vec::new();
    for _ in 0..n_ctrl {
        control.push(f.bd3()?);
        if con_pesos {
            pesos.push(f.bd()?);
        }
    }
    let mut ajuste = Vec::with_capacity(n_ajuste.min(100_000));
    for _ in 0..n_ajuste {
        ajuste.push(f.bd3()?);
    }
    Ok(Forma::Spline(Box::new(Spline {
        grado,
        nudos,
        control,
        pesos,
        ajuste,
        cerrada,
        normal: Z,
    })))
}

fn lwpolilinea(f: &mut Flujos, max_v: usize) -> Resultado<(Forma, f64)> {
    let v = f.v;
    let flags = f.bs()?;
    let ancho = if flags & 4 != 0 { f.bd()? } else { 0.0 };
    let elevacion = if flags & 8 != 0 { f.bd()? } else { 0.0 };
    let esp = if flags & 2 != 0 { f.bd()? } else { 0.0 };
    let normal = if flags & 1 != 0 { f.bd3()? } else { Z };
    let n = f.cuenta(max_v)?;
    let n_bultos = if flags & 16 != 0 { f.cuenta(max_v)? } else { 0 };
    let n_ids = if v >= Version::R2010 && flags & 1024 != 0 {
        f.cuenta(max_v)?
    } else {
        0
    };
    let n_anchos = if flags & 32 != 0 { f.cuenta(max_v)? } else { 0 };
    let mut vs: Vec<Vertice> = Vec::with_capacity(n.min(1_000_000));
    let mut prev = [0.0, 0.0];
    for i in 0..n {
        let p = if v <= Version::R14 || i == 0 {
            f.rd2()?
        } else {
            [f.dd(prev[0])?, f.dd(prev[1])?]
        };
        prev = p;
        vs.push(Vertice {
            p: [p[0], p[1], 0.0],
            ..Default::default()
        });
    }
    for i in 0..n_bultos {
        let b = f.bd()?;
        if let Some(x) = vs.get_mut(i) {
            x.bulto = b;
        }
    }
    for _ in 0..n_ids {
        f.bl()?;
    }
    for i in 0..n_anchos {
        let a = f.bd()?;
        let b = f.bd()?;
        if let Some(x) = vs.get_mut(i) {
            x.ancho_ini = a;
            x.ancho_fin = b;
        }
    }
    Ok((
        Forma::Polilinea {
            tipo: TipoPolilinea::Ligera,
            vertices: vs.into(),
            cerrada: flags & 512 != 0,
            elevacion,
            ancho_constante: ancho,
            normal,
        },
        esp,
    ))
}

fn sombreado(f: &mut Flujos, max_v: usize, mpoligono: bool) -> Resultado<Sombreado> {
    let v = f.v;
    let mut s = Sombreado {
        escala: 1.0,
        ..Default::default()
    };
    if v >= Version::R2004 {
        let degradado = f.bl()? != 0;
        f.bl()?;
        f.bd()?;
        f.bd()?;
        f.bl()?;
        f.bd()?;
        let n = f.cuenta(1000)?;
        for _ in 0..n {
            f.bd()?;
            f.bs()?;
            f.bl()?;
            f.rc()?;
        }
        let nombre = f.tv()?;
        if degradado {
            s.degradado = Some(nombre);
        }
    }
    s.elevacion = f.bd()?;
    s.normal = f.bd3()?;
    s.patron = f.tv()?;
    s.solido = f.b()?;
    if !mpoligono {
        // Asociativo (el MPOLYGON no lo trae).
        f.b()?;
    }
    let n = f.cuenta(max_v)?;
    let mut con_pixel = false;
    for _ in 0..n {
        if mpoligono {
            // MPOLYGON: cada contorno es una polilinea, sin banderas ni
            // objetos de origen: cerrada, con bultos, cuenta y vertices.
            let cerrada = f.b()?;
            let con_bulto = f.b()?;
            let m = f.cuenta(max_v)?;
            let mut vs = Vec::with_capacity(m.min(100_000));
            for _ in 0..m {
                let p = f.rd2()?;
                let b = if con_bulto { f.bd()? } else { 0.0 };
                vs.push([p[0], p[1], b]);
            }
            s.contornos.push(Contorno {
                flags: 2,
                bordes: vec![Borde::Polilinea {
                    vertices: vs,
                    cerrada,
                }],
            });
            continue;
        }
        let flags = f.bl()? as u32;
        if flags & 4 != 0 {
            con_pixel = true;
        }
        let mut c = Contorno {
            flags,
            bordes: Vec::new(),
        };
        if flags & 2 == 0 {
            let m = f.cuenta(max_v)?;
            for _ in 0..m {
                let t = f.rc()?;
                c.bordes.push(match t {
                    1 => Borde::Linea {
                        a: f.rd2()?,
                        b: f.rd2()?,
                    },
                    2 => Borde::Arco {
                        centro: f.rd2()?,
                        radio: f.bd()?,
                        inicio: f.bd()?,
                        fin: f.bd()?,
                        antihorario: f.b()?,
                    },
                    3 => Borde::Elipse {
                        centro: f.rd2()?,
                        eje: f.rd2()?,
                        razon: f.bd()?,
                        inicio: f.bd()?,
                        fin: f.bd()?,
                        antihorario: f.b()?,
                    },
                    4 => {
                        let grado = f.bl()?.clamp(1, 32) as u32;
                        let racional = f.b()?;
                        f.b()?;
                        let nn = f.cuenta(max_v)?;
                        let nc = f.cuenta(max_v)?;
                        let mut nudos = Vec::with_capacity(nn.min(10_000));
                        for _ in 0..nn {
                            nudos.push(f.bd()?);
                        }
                        let mut control = Vec::with_capacity(nc.min(10_000));
                        let mut pesos = Vec::new();
                        for _ in 0..nc {
                            control.push(f.rd2()?);
                            if racional {
                                pesos.push(f.bd()?);
                            }
                        }
                        if v >= Version::R2010 {
                            let nf = f.cuenta(max_v)?;
                            for _ in 0..nf {
                                f.rd2()?;
                            }
                            if nf > 0 {
                                f.rd2()?;
                                f.rd2()?;
                            }
                        }
                        Borde::Spline {
                            grado,
                            nudos,
                            control,
                            pesos,
                        }
                    }
                    _ => return Err(Error::Corrupto(format!("borde de sombreado {t}"))),
                });
            }
        } else {
            let con_bulto = f.b()?;
            let cerrada = f.b()?;
            let m = f.cuenta(max_v)?;
            let mut vs = Vec::with_capacity(m.min(100_000));
            for _ in 0..m {
                let p = f.rd2()?;
                let b = if con_bulto { f.bd()? } else { 0.0 };
                vs.push([p[0], p[1], b]);
            }
            c.bordes.push(Borde::Polilinea {
                vertices: vs,
                cerrada,
            });
        }
        f.cuenta_h(max_v)?;
        s.contornos.push(c);
    }
    if mpoligono {
        // Si el patron no se entiende, queda el contorno.
        if patron_de_sombreado(f, &mut s, true).is_err() {
            s.lineas.clear();
        }
        return Ok(s);
    }
    patron_de_sombreado(f, &mut s, false)?;
    let _ = con_pixel;
    Ok(s)
}

/// El final de un HATCH: estilo, tipo de patron y, si no es solido, las
/// lineas del patron. En el MPOLYGON falta el tipo de patron.
fn patron_de_sombreado(f: &mut Flujos, s: &mut Sombreado, mpoligono: bool) -> Resultado<()> {
    f.bs()?;
    if !mpoligono {
        f.bs()?;
    }
    if !s.solido {
        s.angulo = f.bd()?;
        s.escala = f.bd()?;
        f.b()?;
        let n = f.bs()?.max(0) as usize;
        for _ in 0..n.min(10_000) {
            let mut l = LineaPatron {
                angulo: f.bd()?,
                base: f.bd2()?,
                desplazamiento: f.bd2()?,
                trazos: Vec::new(),
            };
            let nd = f.bs()?.max(0) as usize;
            for _ in 0..nd.min(1000) {
                l.trazos.push(f.bd()?);
            }
            s.lineas.push(l);
        }
    }
    Ok(())
}

/// MULTILEADER basica (20.4.48 y 20.4.86): sus lineas, su texto o bloque.
fn lider_m(f: &mut Flujos, e: &mut EntDwg) -> Resultado<LiderM> {
    let v = f.v;
    let r2010 = v >= Version::R2010;
    let mut m = LiderM::default();
    if r2010 {
        f.bs()?; // version (2)
    }
    // El contexto va incrustado sin la cabecera de AcDbObjectContextData:
    // solo el handle de la escala (en su flujo).
    f.h()?;
    let raices = f.cuenta(10_000)?;
    for _ in 0..raices {
        f.b()?;
        f.b()?;
        f.bd3()?;
        f.bd3()?;
        let cortes = f.cuenta(100_000)?;
        for _ in 0..cortes {
            f.bd3()?;
            f.bd3()?;
        }
        f.bl()?;
        f.bd()?;
        let lineas = f.cuenta(10_000)?;
        for _ in 0..lineas {
            let n = f.cuenta(1_000_000)?;
            let mut l = Vec::with_capacity(n.min(10_000));
            for _ in 0..n {
                l.push(f.bd3()?);
            }
            let rupturas = f.cuenta(100_000)?;
            for _ in 0..rupturas {
                f.bl()?;
                let pares = f.cuenta(100_000)?;
                for _ in 0..pares {
                    f.bd3()?;
                    f.bd3()?;
                }
            }
            f.bl()?;
            if r2010 {
                f.bs()?;
                f.cmc()?;
                f.h()?;
                f.bl()?;
                f.bd()?;
                f.h()?;
                f.bl()?;
            }
            if !l.is_empty() {
                m.lineas.push(l);
            }
        }
        if r2010 {
            f.bs()?;
        }
    }
    f.bd()?; // escala general
    f.bd3()?; // base del contenido
    m.alto_texto = f.bd()?;
    m.flecha = f.bd()?;
    f.bd()?;
    f.bs()?;
    f.bs()?;
    f.bs()?;
    f.bs()?;
    if f.b()? {
        m.texto = Some(f.tv()?);
        f.bd3()?;
        f.h()?;
        m.pos_texto = f.bd3()?;
    } else if f.b()? {
        e.referencia = f.h()?.1;
        f.bd3()?;
        m.pos_bloque = f.bd3()?;
    }
    Ok(m)
}

/// Las clases de superficie que guardan un modelo ACIS como un 3DSOLID.
pub fn es_superficie(c: &str) -> bool {
    matches!(
        c,
        "PLANESURFACE"
            | "EXTRUDEDSURFACE"
            | "LOFTEDSURFACE"
            | "REVOLVEDSURFACE"
            | "SWEPTSURFACE"
            | "NURBSURFACE"
            | "SURFACE"
    )
}

/// Tope de lo que se acepta de datos ACIS de una entidad.
const MAX_ACIS: usize = 1 << 30;

/// Los datos ACIS de REGION, 3DSOLID, BODY y las superficies [ODA 20.4.41]:
/// version 1, bloques de SAT cifrado; version 2, un SAT o SAB seguido.
/// `None` si estan vacios (2013+: van en AcDs:Data).
fn acis(f: &mut Flujos) -> Resultado<Option<DatosAcis>> {
    if f.b()? {
        return Ok(None);
    }
    f.b()?;
    let version = f.bs()?;
    let mut bytes = Vec::new();
    match version {
        1 => loop {
            let n = f.bl()?;
            if n <= 0 {
                break;
            }
            let n = n as usize;
            if n.saturating_mul(8) > f.d.quedan() || bytes.len() + n > MAX_ACIS {
                return Err(FUERA);
            }
            bytes.reserve(n);
            for _ in 0..n {
                bytes.push(f.rc()?);
            }
        },
        2 => {
            // Sin largo: hasta la marca de fin.
            while f.d.quedan() >= 8 {
                let c = f.rc()?;
                bytes.push(c);
                // Las marcas de fin acaban en «data».
                if c == b'a' && crate::acis::termina(&bytes) {
                    break;
                }
                if bytes.len() > MAX_ACIS {
                    return Err(Error::Limite("datos ACIS"));
                }
            }
            if crate::acis::es_sab(&bytes) {
                return Ok(Some(DatosAcis {
                    binario: true,
                    bytes,
                }));
            }
            return Ok(Some(DatosAcis {
                binario: false,
                bytes,
            }));
        }
        _ => return Ok(None),
    }
    if bytes.is_empty() {
        return Ok(None);
    }
    Ok(Some(DatosAcis {
        binario: false,
        bytes: crate::acis::descifrar_sat(&bytes),
    }))
}

/// Si una entidad es de las que guardan un modelo ACIS.
pub fn es_acis(tipo_dwg: u16, forma: &Forma) -> bool {
    matches!(tipo_dwg, 0x25..=0x27)
        || matches!(forma, Forma::Desconocida { tipo, .. } if es_superficie(tipo))
}

/// El MTEXT incrustado de un atributo de varias lineas (2018+): los campos
/// de MTEXT de [ODA 20.4.46] desde el punto de insercion (como dice la DXF
/// Reference para el «Embedded Object»).
fn mtext_incrustado(f: &mut Flujos) -> Resultado<TextoM> {
    let mut t = TextoM {
        adjunto: 1,
        interlineado: 1.0,
        ..Default::default()
    };
    t.pos = f.bd3()?;
    t.normal = f.bd3()?;
    t.direccion = Some(f.bd3()?);
    t.ancho = f.bd()?;
    f.bd()?; // alto del rectangulo (2007+)
    t.alto = f.bd()?;
    t.adjunto = f.bs()?.clamp(0, 9) as u8;
    f.bs()?;
    f.bd()?;
    f.bd()?;
    t.texto = f.tv()?;
    f.bs()?;
    t.interlineado = f.bd()?;
    f.b()?;
    let fondo = f.bl()?;
    if fondo & 0x11 != 0 {
        f.bl()?;
        f.cmc()?;
        f.bl()?;
    }
    if !f.b()? {
        f.bs()?;
        f.b()?;
        f.h()?;
        f.bl()?;
        f.bd3()?;
        f.bd3()?;
        for _ in 0..4 {
            f.bd()?;
        }
        if f.bs()? != 0 {
            let n = f.bl()?.max(0) as usize;
            f.bd()?;
            f.bd()?;
            f.b()?;
            f.b()?;
            for _ in 0..n.min(1000) {
                f.bd()?;
            }
        }
    }
    Ok(t)
}

/// MESH (AcDbSubDMesh): no esta en [ODA]; el orden de los datos es el de
/// sus codigos DXF (71 version, 72 pliegue de fusion, 91 nivel, 92 vertices,
/// 93 lista de caras, 94 aristas, 95 pliegues), comprobado con ficheros.
pub fn malla_subd(f: &mut Flujos, max_v: usize) -> Resultado<MallaSubd> {
    let _version = f.bs()?;
    let _fusion = f.b()?;
    let nivel = f.bl()?.clamp(0, 16) as u32;
    let nv = f.cuenta(max_v)?;
    let mut vertices = Vec::with_capacity(nv.min(1_000_000));
    for _ in 0..nv {
        vertices.push(f.bd3()?);
    }
    let nl = f.cuenta(max_v.saturating_mul(4))?;
    let mut lista = Vec::with_capacity(nl.min(4_000_000));
    for _ in 0..nl {
        lista.push(f.bl()?);
    }
    let mut caras = Vec::new();
    let mut i = 0usize;
    while i < lista.len() {
        let n = lista.get(i).copied().unwrap_or(0);
        if n < 3 || n as usize > lista.len() - i - 1 {
            return Err(Error::Corrupto("MESH: lista de caras".into()));
        }
        let c: Vec<u32> = lista
            .get(i + 1..i + 1 + n as usize)
            .unwrap_or(&[])
            .iter()
            .map(|&x| x.max(0) as u32)
            .collect();
        if c.iter().any(|&x| x as usize >= nv) {
            return Err(Error::Corrupto("MESH: indice de vertice".into()));
        }
        caras.push(c);
        i += 1 + n as usize;
    }
    let na = f.cuenta(max_v)?;
    let mut aristas = Vec::with_capacity(na.min(1_000_000));
    for _ in 0..na {
        let a = f.bl()?.max(0) as u32;
        let b = f.bl()?.max(0) as u32;
        aristas.push([a, b]);
    }
    let np = f.cuenta(max_v)?;
    let mut pliegues = Vec::with_capacity(np.min(1_000_000));
    for _ in 0..np {
        pliegues.push(f.bd()?);
    }
    Ok(MallaSubd {
        nivel,
        vertices,
        caras,
        aristas,
        pliegues,
    })
}
