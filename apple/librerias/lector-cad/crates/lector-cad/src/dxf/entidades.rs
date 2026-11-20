//! De los pares de una entidad (o registro de tabla) al modelo, segun los
//! codigos de grupo de la DXF Reference. Los angulos del DXF van en grados
//! (salvo los parametros de ELLIPSE y el giro de MTEXT) y aqui se pasan a
//! radianes.

use super::pares::Par;
use super::{rad, Pendientes};
use crate::armar::Armador;
use crate::color::Color;
use crate::modelo::*;

/// Ayudas para buscar en los pares de una entidad.
pub(crate) struct G<'b, 'a>(pub &'b [Par<'a>]);

impl<'a> G<'_, 'a> {
    fn par(&self, c: i32) -> Option<&Par<'a>> {
        self.0.iter().find(|p| p.codigo == c)
    }
    fn f(&self, c: i32, def: f64) -> f64 {
        self.par(c).map_or(def, Par::f)
    }
    fn i(&self, c: i32, def: i64) -> i64 {
        self.par(c).map_or(def, Par::i)
    }
    fn s(&self, c: i32) -> String {
        self.par(c).map(Par::s).unwrap_or_default()
    }
    fn hay(&self, c: i32) -> bool {
        self.par(c).is_some()
    }
    /// El punto de los codigos `c`, `c+10`, `c+20`.
    fn p3(&self, c: i32) -> P3 {
        [self.f(c, 0.0), self.f(c + 10, 0.0), self.f(c + 20, 0.0)]
    }
    fn normal(&self) -> P3 {
        if self.hay(210) || self.hay(220) || self.hay(230) {
            [self.f(210, 0.0), self.f(220, 0.0), self.f(230, 1.0)]
        } else {
            Z
        }
    }
}

/// El primer handle de un codigo.
pub(crate) fn buscar_handle(buf: &[Par], codigo: i32) -> Option<u64> {
    buf.iter()
        .find(|p| p.codigo == codigo)
        .map(Par::handle)
        .filter(|&h| h != 0)
}

/// Los pares de lo comun (hasta la segunda subclase `100`).
fn prefijo<'b, 'a>(buf: &'b [Par<'a>]) -> &'b [Par<'a>] {
    let corte = buf
        .iter()
        .position(|p| p.codigo == 100 && !p.es("AcDbEntity"))
        .unwrap_or(buf.len());
    buf.get(..corte).unwrap_or(buf)
}

fn color_de(g: &G) -> Color {
    if let Some(p) = g.par(420) {
        return Color::Rgb((p.i() as u32) & 0x00ff_ffff);
    }
    match g.par(62) {
        Some(p) => Color::de_aci(p.i() as i32),
        None => Color::PorCapa,
    }
}

/// Lo comun de una entidad (capa, color...).
fn comun(buf: &[Par], a: &mut Armador, forma: Forma) -> Entidad {
    let g = G(prefijo(buf));
    let mut e = Entidad::nueva(forma);
    e.handle = buscar_handle(buf, 5).unwrap_or(0);
    e.capa = a.capa_cruda(g.par(8).map_or(&[][..], Par::bytes));
    e.color = color_de(&g);
    if g.hay(6) {
        let n = g.s(6);
        e.tipo_linea = if n.eq_ignore_ascii_case("BYLAYER") {
            RefTipoLinea::PorCapa
        } else if n.eq_ignore_ascii_case("BYBLOCK") {
            RefTipoLinea::PorBloque
        } else {
            a.ref_tipo_linea(&n)
        };
    }
    e.escala_tipo_linea = g.f(48, 1.0);
    // Espesor (39) con su extrusion (210).
    let esp = G(buf).f(39, 0.0);
    if esp != 0.0 && esp.is_finite() {
        e.tres_d = Some(Box::new(Geom3d::Espesor {
            espesor: esp,
            extrusion: G(buf).normal(),
        }));
    }
    e.grosor = g.i(370, GROSOR_POR_CAPA as i64) as Grosor;
    e.invisible = g.i(60, 0) & 1 != 0;
    if let Some(p) = g.par(440) {
        let v = p.i() as u32;
        if v >> 24 == 2 {
            e.transparencia = Some(255 - (v & 0xff) as u8);
        }
    }
    e
}

// ------------------------------------------------------------------- tablas

pub(crate) fn capa(buf: &[Par]) -> Capa {
    let g = G(buf);
    let flags = g.i(70, 0);
    let aci = g.i(62, 7);
    let color = match g.par(420) {
        Some(p) => Color::Rgb((p.i() as u32) & 0x00ff_ffff),
        None => match Color::de_aci(aci as i32) {
            Color::Indice(i) => Color::Indice(i),
            _ => Color::Indice(7),
        },
    };
    Capa {
        nombre: g.s(2),
        color,
        tipo_linea: g.s(6),
        encendida: aci >= 0,
        congelada: flags & 1 != 0,
        bloqueada: flags & 4 != 0,
        imprimible: g.i(290, 1) != 0,
        grosor: g.i(370, GROSOR_NORMAL as i64) as Grosor,
        handle: buscar_handle(buf, 5).unwrap_or(0),
    }
}

pub(crate) fn tipo_linea(buf: &[Par]) -> TipoLinea {
    let g = G(buf);
    TipoLinea {
        nombre: g.s(2),
        descripcion: g.s(3),
        largo: g.f(40, 0.0),
        trazos: buf.iter().filter(|p| p.codigo == 49).map(Par::f).collect(),
        handle: buscar_handle(buf, 5).unwrap_or(0),
    }
}

pub(crate) fn estilo(buf: &[Par]) -> EstiloTexto {
    let g = G(buf);
    let fuente = g.s(3);
    // La familia TrueType va en los datos extendidos de «ACAD» (1000).
    let mut familia = None;
    let mut en_acad = false;
    for p in buf {
        match p.codigo {
            1001 => en_acad = p.es("ACAD"),
            1000 if en_acad && familia.is_none() => {
                let s = p.s();
                if !s.trim().is_empty() {
                    familia = Some(s);
                }
            }
            _ => {}
        }
    }
    let f = fuente.to_lowercase();
    let es_ttf = familia.is_some()
        || f.ends_with(".ttf")
        || f.ends_with(".otf")
        || f.ends_with(".ttc")
        || (!f.is_empty() && !f.contains('.') && !f.ends_with("shx"));
    EstiloTexto {
        nombre: g.s(2),
        fuente,
        fuente_grande: g.s(4),
        familia_ttf: familia,
        es_ttf,
        alto: g.f(40, 0.0),
        factor_ancho: g.f(41, 1.0),
        oblicuo: rad(g.f(50, 0.0)),
        es_forma: g.i(70, 0) & 1 != 0,
        handle: buscar_handle(buf, 5).unwrap_or(0),
    }
}

/// Una presentacion (LAYOUT) y el handle de su BLOCK_RECORD.
pub(crate) fn presentacion(buf: &[Par]) -> (Presentacion, Option<u64>) {
    // Lo de AcDbLayout va tras su `100`; antes estan los de AcDbPlotSettings.
    let corte = buf
        .iter()
        .position(|p| p.codigo == 100 && p.es("AcDbLayout"))
        .unwrap_or(0);
    let resto = buf.get(corte..).unwrap_or(buf);
    let g = G(resto);
    let h = resto
        .iter()
        .find(|p| p.codigo == 330)
        .map(Par::handle)
        .filter(|&h| h != 0);
    // El papel, de lo de AcDbPlotSettings (antes de AcDbLayout).
    let ps = G(buf.get(..corte).unwrap_or(&[]));
    let papel = (ps.f(44, 0.0) > 0.0 && ps.f(45, 0.0) > 0.0).then(|| Papel {
        ancho: ps.f(44, 0.0),
        alto: ps.f(45, 0.0),
        margenes: [ps.f(40, 0.0), ps.f(41, 0.0), ps.f(42, 0.0), ps.f(43, 0.0)],
        origen: [ps.f(46, 0.0), ps.f(47, 0.0)],
        unidades: ps.i(72, 1) as i16,
        giro: ps.i(73, 0) as i16,
    });
    (
        Presentacion {
            nombre: g.s(1),
            orden: g.i(71, 0) as i32,
            bloque: String::new(),
            lim_min: [g.f(10, 0.0), g.f(20, 0.0)],
            lim_max: [g.f(11, 0.0), g.f(21, 0.0)],
            ext_min: g.p3(14),
            ext_max: g.p3(15),
            papel,
        },
        h,
    )
}

// --------------------------------------------------------------- entidades

fn texto_de(g: &G, valign: i32) -> Texto {
    Texto {
        texto: g.s(1),
        pos: g.p3(10),
        alineado: if g.hay(11) { Some(g.p3(11)) } else { None },
        alto: g.f(40, 0.0),
        giro: rad(g.f(50, 0.0)),
        factor_ancho: g.f(41, 1.0),
        oblicuo: rad(g.f(51, 0.0)),
        estilo: {
            let s = g.s(7);
            if s.is_empty() {
                "Standard".into()
            } else {
                s
            }
        },
        alin_h: g.i(72, 0).clamp(0, 255) as u8,
        alin_v: g.i(valign, 0).clamp(0, 255) as u8,
        volteo: g.i(71, 0).clamp(0, 255) as u8,
        normal: g.normal(),
    }
}

fn mtexto_de(buf: &[Par]) -> TextoM {
    let g = G(buf);
    // El texto: los 3 (trozos de 250) y al final el 1.
    let mut t = String::new();
    for p in buf.iter().filter(|p| p.codigo == 3) {
        t.push_str(&p.s());
    }
    t.push_str(&g.s(1));
    TextoM {
        texto: t,
        pos: g.p3(10),
        alto: g.f(40, 0.0),
        ancho: g.f(41, 0.0),
        adjunto: g.i(71, 1).clamp(0, 9) as u8,
        direccion: if g.hay(11) { Some(g.p3(11)) } else { None },
        giro: g.f(50, 0.0),
        interlineado: g.f(44, 1.0),
        estilo: g.s(7),
        normal: g.normal(),
    }
}

/// Una entidad de un tipo dado (salvo POLYLINE, que es [`polilinea`]).
pub(crate) fn entidad(tipo: &str, buf: &[Par], a: &mut Armador, _pend: &mut Pendientes) -> Entidad {
    let g = G(buf);
    let forma = match tipo {
        "LINE" => Forma::Linea {
            a: g.p3(10),
            b: g.p3(11),
        },
        "POINT" => Forma::Punto {
            p: g.p3(10),
            angulo: rad(g.f(50, 0.0)),
        },
        "CIRCLE" => Forma::Circulo {
            centro: g.p3(10),
            radio: g.f(40, 0.0),
            normal: g.normal(),
        },
        "ARC" => Forma::Arco {
            centro: g.p3(10),
            radio: g.f(40, 0.0),
            inicio: rad(g.f(50, 0.0)),
            fin: rad(g.f(51, 360.0)),
            normal: g.normal(),
        },
        "ELLIPSE" => Forma::Elipse(Box::new(Elipse {
            centro: g.p3(10),
            eje: g.p3(11),
            razon: g.f(40, 1.0),
            inicio: g.f(41, 0.0),
            fin: g.f(42, std::f64::consts::TAU),
            normal: g.normal(),
        })),
        "LWPOLYLINE" => lwpolilinea(buf),
        "SPLINE" => spline(buf),
        "TEXT" => Forma::Texto(Box::new(texto_de(&g, 73))),
        "MTEXT" => Forma::TextoM(Box::new(mtexto_de(buf))),
        "ATTRIB" | "ATTDEF" => {
            let flags = g.i(70, 0);
            let at = Atributo {
                etiqueta: g.s(2),
                pregunta: if tipo == "ATTDEF" {
                    g.s(3)
                } else {
                    String::new()
                },
                texto: texto_de(&g, 74),
                invisible: flags & 1 != 0,
                constante: flags & 2 != 0,
                mtext: None,
            };
            if tipo == "ATTRIB" {
                Forma::Atributo(Box::new(at))
            } else {
                Forma::DefAtributo(Box::new(at))
            }
        }
        "INSERT" => Forma::Insercion(Box::new(Insercion {
            bloque: g.s(2),
            pos: g.p3(10),
            escala: [g.f(41, 1.0), g.f(42, 1.0), g.f(43, 1.0)],
            giro: rad(g.f(50, 0.0)),
            normal: g.normal(),
            columnas: g.i(70, 1).clamp(1, u16::MAX as i64) as u16,
            filas: g.i(71, 1).clamp(1, u16::MAX as i64) as u16,
            esp_columnas: g.f(44, 0.0),
            esp_filas: g.f(45, 0.0),
            atributos: Vec::new(),
        })),
        "DIMENSION" | "ARC_DIMENSION" | "LARGE_RADIAL_DIMENSION" => {
            let tipo_cota = match tipo {
                "ARC_DIMENSION" => 7,
                "LARGE_RADIAL_DIMENSION" => 8,
                _ => (g.i(70, 0) & 7) as u8,
            };
            Forma::Cota(Box::new(Cota {
                bloque: g.s(2),
                tipo: tipo_cota,
                estilo: g.s(3),
                texto: g.s(1),
                medida: g.par(42).map(Par::f),
                def: g.p3(10),
                medio_texto: g.p3(11),
                p13: g.p3(13),
                p14: g.p3(14),
                p15: g.p3(15),
                giro: rad(g.f(50, 0.0)),
                normal: g.normal(),
            }))
        }
        "HATCH" | "MPOLYGON" => Forma::Sombreado(Box::new(sombreado(buf))),
        "SOLID" | "TRACE" => {
            let c = g.p3(12);
            Forma::Solido(Box::new(Solido {
                esquinas: [g.p3(10), g.p3(11), c, if g.hay(13) { g.p3(13) } else { c }],
                normal: g.normal(),
            }))
        }
        "3DFACE" => {
            let c = g.p3(12);
            Forma::Cara3d(Box::new(Cara3d {
                esquinas: [g.p3(10), g.p3(11), c, if g.hay(13) { g.p3(13) } else { c }],
                invisibles: g.i(70, 0).clamp(0, 15) as u8,
            }))
        }
        "LEADER" => {
            let mut v = Vec::new();
            let mut p = [0.0; 3];
            let mut abierto = false;
            for x in buf {
                match x.codigo {
                    10 => {
                        if abierto {
                            v.push(p);
                        }
                        p = [x.f(), 0.0, 0.0];
                        abierto = true;
                    }
                    20 => p[1] = x.f(),
                    30 => p[2] = x.f(),
                    _ => {}
                }
            }
            if abierto {
                v.push(p);
            }
            Forma::Lider {
                vertices: v,
                flecha: g.i(71, 1) != 0,
                estilo: g.s(3),
            }
        }
        "MULTILEADER" | "MLEADER" => Forma::LiderM(Box::new(lider_m(buf))),
        "VIEWPORT" => Forma::Ventana(Box::new(Ventana {
            centro: g.p3(10),
            ancho: g.f(40, 0.0),
            alto: g.f(41, 0.0),
            centro_vista: [g.f(12, 0.0), g.f(22, 0.0)],
            objetivo: g.p3(17),
            direccion: if g.hay(16) { g.p3(16) } else { Z },
            alto_vista: g.f(45, 0.0),
            giro: rad(g.f(51, 0.0)),
            id: g.i(69, 0) as i32,
            estado: g.i(90, 0) as u32,
            recorte: buscar_handle(buf, 340).unwrap_or(0),
            capas_congeladas: buf
                .iter()
                .filter(|p| p.codigo == 341)
                .map(Par::handle)
                .filter(|&h| h != 0)
                .take(10_000)
                .collect(),
        })),
        "IMAGE" => Forma::Imagen(Box::new(Imagen {
            ruta: String::new(),
            pos: g.p3(10),
            u: g.p3(11),
            v: g.p3(12),
            tamano: [g.f(13, 0.0), g.f(23, 0.0)],
        })),
        "RAY" => Forma::Rayo {
            origen: g.p3(10),
            dir: g.p3(11),
        },
        "XLINE" => Forma::LineaX {
            origen: g.p3(10),
            dir: g.p3(11),
        },
        otro => Forma::Desconocida {
            tipo: otro.to_string(),
            grafico: None,
        },
    };
    let mut e = comun(buf, a, forma);
    if es_acis(tipo) {
        e.tres_d = acis(buf).map(|d| Box::new(Geom3d::Acis(d)));
    } else if tipo == "MESH" {
        e.tres_d = malla_subd(buf).map(|m| Box::new(Geom3d::Subd(m)));
    }
    e
}

/// Las entidades que guardan un modelo ACIS.
pub(crate) fn es_acis(tipo: &str) -> bool {
    matches!(tipo, "3DSOLID" | "REGION" | "BODY") || crate::dwg::es_superficie(tipo)
}

/// El SAT de un 3DSOLID/REGION/BODY/superficie de un DXF hasta 2010: una
/// linea por par 1 (y el 3 la continua), cifrada como en el DWG. En 2013+
/// va en ACDSDATA (o, si algun programa lo pone aqui, en pares 310).
fn acis(buf: &[Par]) -> Option<DatosAcis> {
    let mut t: Vec<u8> = Vec::new();
    let mut b: Vec<u8> = Vec::new();
    let mut en_modelo = false;
    for p in buf {
        match p.codigo {
            100 => en_modelo = p.es("AcDbModelerGeometry"),
            1 if en_modelo => {
                if !t.is_empty() {
                    t.push(b'\n');
                }
                t.extend_from_slice(p.bytes());
            }
            3 if en_modelo => t.extend_from_slice(p.bytes()),
            310 if en_modelo => b.extend_from_slice(&p.binario()),
            _ => {}
        }
    }
    if crate::acis::es_sab(&b) {
        return Some(DatosAcis {
            binario: true,
            bytes: b,
        });
    }
    if t.is_empty() {
        return None;
    }
    // Sin cifrar empieza por la version («400 ...»); cifrada no.
    let claro = t.first().is_some_and(u8::is_ascii_digit);
    Some(DatosAcis {
        binario: false,
        bytes: if claro {
            t
        } else {
            crate::acis::descifrar_sat(&t)
        },
    })
}

/// MESH: los codigos de AcDbSubDMesh en orden (71, 72, 91 nivel, 92 y los
/// vertices, 93 y la lista de caras, 94 y las aristas, 95 y los pliegues).
fn malla_subd(buf: &[Par]) -> Option<MallaSubd> {
    let ini = buf
        .iter()
        .position(|p| p.codigo == 100 && p.es("AcDbSubDMesh"))?;
    let mut it = buf.get(ini + 1..)?.iter().peekable();
    let mut m = MallaSubd::default();
    let cuenta = |c: i32, it: &mut std::iter::Peekable<std::slice::Iter<Par>>| -> Option<usize> {
        for p in it.by_ref() {
            if p.codigo == c {
                return usize::try_from(p.i()).ok().filter(|&n| n <= 50_000_000);
            }
        }
        None
    };
    while let Some(p) = it.peek() {
        if p.codigo == 91 {
            m.nivel = p.i().clamp(0, 16) as u32;
        }
        if p.codigo == 92 {
            break;
        }
        it.next();
    }
    let nv = cuenta(92, &mut it)?;
    for _ in 0..nv {
        let x = it.next()?.f();
        let y = it.next()?.f();
        let z = it.next()?.f();
        m.vertices.push([x, y, z]);
    }
    let nl = cuenta(93, &mut it)?;
    let mut lista = Vec::with_capacity(nl.min(1_000_000));
    for _ in 0..nl {
        lista.push(it.next()?.i());
    }
    let mut i = 0usize;
    while i < lista.len() {
        let n = usize::try_from(*lista.get(i)?).ok()?;
        let c: Vec<u32> = lista
            .get(i + 1..i + 1 + n)?
            .iter()
            .map(|&x| x.max(0) as u32)
            .collect();
        if n < 3 || c.iter().any(|&x| x as usize >= nv) {
            return None;
        }
        m.caras.push(c);
        i += 1 + n;
    }
    if let Some(na) = cuenta(94, &mut it) {
        for _ in 0..na {
            let a = it.next()?.i().max(0) as u32;
            let b = it.next()?.i().max(0) as u32;
            m.aristas.push([a, b]);
        }
        if let Some(np) = cuenta(95, &mut it) {
            for _ in 0..np {
                m.pliegues.push(it.next()?.f());
            }
        }
    }
    Some(m)
}

fn lwpolilinea(buf: &[Par]) -> Forma {
    let g = G(buf);
    let flags = g.i(70, 0);
    let mut v: Vec<Vertice> = Vec::with_capacity(g.i(90, 0).clamp(0, 100_000) as usize);
    for p in buf {
        match p.codigo {
            10 => v.push(Vertice {
                p: [p.f(), 0.0, 0.0],
                ..Default::default()
            }),
            20 => {
                if let Some(x) = v.last_mut() {
                    x.p[1] = p.f();
                }
            }
            40 => {
                if let Some(x) = v.last_mut() {
                    x.ancho_ini = p.f();
                }
            }
            41 => {
                if let Some(x) = v.last_mut() {
                    x.ancho_fin = p.f();
                }
            }
            42 => {
                if let Some(x) = v.last_mut() {
                    x.bulto = p.f();
                }
            }
            _ => {}
        }
    }
    Forma::Polilinea {
        tipo: TipoPolilinea::Ligera,
        vertices: v.into(),
        cerrada: flags & 1 != 0,
        elevacion: g.f(38, 0.0),
        ancho_constante: g.f(43, 0.0),
        normal: g.normal(),
    }
}

fn spline(buf: &[Par]) -> Forma {
    let g = G(buf);
    let mut control = Vec::new();
    let mut ajuste = Vec::new();
    for p in buf {
        match p.codigo {
            10 => control.push([p.f(), 0.0, 0.0]),
            20 => {
                if let Some(c) = control.last_mut() {
                    c[1] = p.f()
                }
            }
            30 => {
                if let Some(c) = control.last_mut() {
                    c[2] = p.f()
                }
            }
            11 => ajuste.push([p.f(), 0.0, 0.0]),
            21 => {
                if let Some(c) = ajuste.last_mut() {
                    c[1] = p.f()
                }
            }
            31 => {
                if let Some(c) = ajuste.last_mut() {
                    c[2] = p.f()
                }
            }
            _ => {}
        }
    }
    Forma::Spline(Box::new(Spline {
        grado: g.i(71, 3).clamp(1, 32) as u32,
        nudos: buf.iter().filter(|p| p.codigo == 40).map(Par::f).collect(),
        control,
        pesos: buf.iter().filter(|p| p.codigo == 41).map(Par::f).collect(),
        ajuste,
        cerrada: g.i(70, 0) & 1 != 0,
        normal: g.normal(),
    }))
}

/// POLYLINE con sus VERTEX.
pub(crate) fn polilinea(cab: &[Par], verts: &[&[Par]], a: &mut Armador) -> Entidad {
    let g = G(cab);
    let flags = g.i(70, 0);
    let forma = if flags & 64 != 0 {
        // Malla de caras: los vertices con 128|64 son puntos, los de solo
        // 128 caras (71-74).
        let mut vertices = Vec::new();
        let mut caras = Vec::new();
        for v in verts {
            let gv = G(v);
            let fv = gv.i(70, 0);
            if fv & 64 != 0 {
                vertices.push(gv.p3(10));
            } else if fv & 128 != 0 {
                caras.push([
                    gv.i(71, 0) as i32,
                    gv.i(72, 0) as i32,
                    gv.i(73, 0) as i32,
                    gv.i(74, 0) as i32,
                ]);
            }
        }
        Forma::Malla { vertices, caras }
    } else if flags & 16 != 0 {
        // Malla M x N: se hacen sus caras.
        let m = g.i(71, 0).max(0) as usize;
        let n = g.i(72, 0).max(0) as usize;
        let vertices: Vec<P3> = verts.iter().map(|v| G(v).p3(10)).collect();
        Forma::Malla {
            caras: caras_de_malla(m, n, flags & 1 != 0, flags & 32 != 0, vertices.len()),
            vertices,
        }
    } else {
        let d3 = flags & 8 != 0;
        let (ai, af) = (g.f(40, 0.0), g.f(41, 0.0));
        let vertices = verts
            .iter()
            .filter(|v| G(v).i(70, 0) & 16 == 0)
            .map(|v| {
                let gv = G(v);
                Vertice {
                    p: gv.p3(10),
                    bulto: gv.f(42, 0.0),
                    ancho_ini: gv.f(40, ai),
                    ancho_fin: gv.f(41, af),
                }
            })
            .collect();
        Forma::Polilinea {
            tipo: if d3 {
                TipoPolilinea::D3
            } else {
                TipoPolilinea::D2
            },
            vertices,
            cerrada: flags & 1 != 0,
            elevacion: g.f(30, 0.0),
            ancho_constante: 0.0,
            normal: g.normal(),
        }
    };
    comun(cab, a, forma)
}

/// Las caras de una malla de M x N vertices (indices desde 1).
pub(crate) fn caras_de_malla(
    m: usize,
    n: usize,
    cerrada_m: bool,
    cerrada_n: bool,
    total: usize,
) -> Vec<[i32; 4]> {
    let mut caras = Vec::new();
    if m < 2 || n < 2 || m.saturating_mul(n) > total {
        return caras;
    }
    let fm = if cerrada_m { m } else { m - 1 };
    let fn_ = if cerrada_n { n } else { n - 1 };
    for i in 0..fm {
        for j in 0..fn_ {
            let i2 = (i + 1) % m;
            let j2 = (j + 1) % n;
            let id = |a: usize, b: usize| (a * n + b + 1) as i32;
            caras.push([id(i, j), id(i, j2), id(i2, j2), id(i2, j)]);
        }
    }
    caras
}

fn sombreado(buf: &[Par]) -> Sombreado {
    let g = G(buf);
    let mut s = Sombreado {
        patron: g.s(2),
        solido: g.i(70, 0) & 1 != 0,
        escala: 1.0,
        normal: g.normal(),
        ..Default::default()
    };
    // Los pares en orden: el contorno empieza en 91.
    let mut i = buf.iter().position(|p| p.codigo == 91).unwrap_or(buf.len());
    s.elevacion = buf
        .get(..i)
        .and_then(|b| b.iter().find(|p| p.codigo == 30))
        .map_or(0.0, Par::f);
    let n_caminos = buf.get(i).map_or(0, Par::i).clamp(0, 1_000_000) as usize;
    i += 1;
    let mut cur = Cursor { b: buf, i };
    for _ in 0..n_caminos {
        if !cur.ir_a(92) {
            break;
        }
        let flags = cur.tomar().map_or(0, |p| p.i()) as u32;
        let mut c = Contorno {
            flags,
            bordes: Vec::new(),
        };
        if flags & 2 != 0 {
            let con_bulto = cur.si(72).map_or(0, |p| p.i()) != 0;
            let cerrada = cur.si(73).map_or(0, |p| p.i()) != 0;
            let n = cur.si(93).map_or(0, |p| p.i()).clamp(0, 10_000_000) as usize;
            let mut v = Vec::with_capacity(n.min(100_000));
            for _ in 0..n {
                let x = cur.si(10).map_or(0.0, |p| p.f());
                let y = cur.si(20).map_or(0.0, |p| p.f());
                let b = if con_bulto {
                    cur.si(42).map_or(0.0, |p| p.f())
                } else {
                    0.0
                };
                v.push([x, y, b]);
            }
            c.bordes.push(Borde::Polilinea {
                vertices: v,
                cerrada,
            });
        } else {
            let n = cur.si(93).map_or(0, |p| p.i()).clamp(0, 10_000_000) as usize;
            for _ in 0..n {
                let Some(t) = cur.si(72).map(|p| p.i()) else {
                    break;
                };
                let p2 = |cur: &mut Cursor, c: i32| {
                    [
                        cur.si(c).map_or(0.0, |p| p.f()),
                        cur.si(c + 10).map_or(0.0, |p| p.f()),
                    ]
                };
                match t {
                    1 => {
                        let a = p2(&mut cur, 10);
                        let b = p2(&mut cur, 11);
                        c.bordes.push(Borde::Linea { a, b });
                    }
                    2 => {
                        let centro = p2(&mut cur, 10);
                        let radio = cur.si(40).map_or(0.0, |p| p.f());
                        let inicio = rad(cur.si(50).map_or(0.0, |p| p.f()));
                        let fin = rad(cur.si(51).map_or(360.0, |p| p.f()));
                        let antihorario = cur.si(73).map_or(1, |p| p.i()) != 0;
                        c.bordes.push(Borde::Arco {
                            centro,
                            radio,
                            inicio,
                            fin,
                            antihorario,
                        });
                    }
                    3 => {
                        let centro = p2(&mut cur, 10);
                        let eje = p2(&mut cur, 11);
                        let razon = cur.si(40).map_or(1.0, |p| p.f());
                        let inicio = rad(cur.si(50).map_or(0.0, |p| p.f()));
                        let fin = rad(cur.si(51).map_or(360.0, |p| p.f()));
                        let antihorario = cur.si(73).map_or(1, |p| p.i()) != 0;
                        c.bordes.push(Borde::Elipse {
                            centro,
                            eje,
                            razon,
                            inicio,
                            fin,
                            antihorario,
                        });
                    }
                    4 => {
                        let grado = cur.si(94).map_or(3, |p| p.i()).clamp(1, 32) as u32;
                        let racional = cur.si(73).map_or(0, |p| p.i()) != 0;
                        let _periodica = cur.si(74);
                        let nn = cur.si(95).map_or(0, |p| p.i()).clamp(0, 1_000_000) as usize;
                        let nc = cur.si(96).map_or(0, |p| p.i()).clamp(0, 1_000_000) as usize;
                        let mut nudos = Vec::with_capacity(nn.min(10_000));
                        for _ in 0..nn {
                            match cur.si(40) {
                                Some(p) => nudos.push(p.f()),
                                None => break,
                            }
                        }
                        let mut control = Vec::with_capacity(nc.min(10_000));
                        let mut pesos = Vec::new();
                        for _ in 0..nc {
                            control.push(p2(&mut cur, 10));
                            if racional {
                                pesos.push(cur.si(42).map_or(1.0, |p| p.f()));
                            }
                        }
                        // Puntos de ajuste y tangentes (2010+): se saltan.
                        if let Some(nf) = cur.si(97).map(|p| p.i().clamp(0, 1_000_000)) {
                            for _ in 0..nf {
                                p2(&mut cur, 11);
                            }
                            cur.si(12);
                            cur.si(22);
                            cur.si(13);
                            cur.si(23);
                        }
                        c.bordes.push(Borde::Spline {
                            grado,
                            nudos,
                            control,
                            pesos,
                        });
                    }
                    _ => break,
                }
            }
        }
        // Los objetos del contorno (97 y sus 330) se saltan.
        if let Some(n) = cur.si(97).map(|p| p.i().clamp(0, 10_000_000)) {
            for _ in 0..n {
                cur.si(330);
            }
        }
        s.contornos.push(c);
    }
    // El patron.
    let resto = G(buf.get(cur.i..).unwrap_or(&[]));
    s.angulo = rad(resto.f(52, 0.0));
    s.escala = resto.f(41, 1.0);
    if let Some(n) = buf
        .get(cur.i..)
        .and_then(|b| b.iter().position(|p| p.codigo == 78))
    {
        let mut c2 = Cursor {
            b: buf,
            i: cur.i + n + 1,
        };
        let total = buf.get(cur.i + n).map_or(0, |p| p.i()).clamp(0, 10_000) as usize;
        for _ in 0..total {
            let Some(ang) = c2.si(53) else { break };
            let mut l = LineaPatron {
                angulo: rad(ang.f()),
                ..Default::default()
            };
            l.base = [
                c2.si(43).map_or(0.0, |p| p.f()),
                c2.si(44).map_or(0.0, |p| p.f()),
            ];
            l.desplazamiento = [
                c2.si(45).map_or(0.0, |p| p.f()),
                c2.si(46).map_or(0.0, |p| p.f()),
            ];
            let nd = c2.si(79).map_or(0, |p| p.i()).clamp(0, 1000);
            for _ in 0..nd {
                if let Some(d) = c2.si(49) {
                    l.trazos.push(d.f());
                }
            }
            s.lineas.push(l);
        }
    }
    if resto.i(450, 0) != 0 {
        s.degradado = Some(resto.s(470));
    }
    s
}

/// Recorre los pares en orden.
struct Cursor<'b, 'a> {
    b: &'b [Par<'a>],
    i: usize,
}

impl<'b, 'a> Cursor<'b, 'a> {
    fn tomar(&mut self) -> Option<&'b Par<'a>> {
        let p = self.b.get(self.i)?;
        self.i += 1;
        Some(p)
    }
    /// El siguiente par si es del codigo `c`.
    fn si(&mut self, c: i32) -> Option<&'b Par<'a>> {
        let p = self.b.get(self.i)?;
        if p.codigo == c {
            self.i += 1;
            Some(p)
        } else {
            None
        }
    }
    /// Avanza hasta el siguiente par del codigo `c` (sin tomarlo).
    fn ir_a(&mut self, c: i32) -> bool {
        while let Some(p) = self.b.get(self.i) {
            if p.codigo == c {
                return true;
            }
            self.i += 1;
        }
        false
    }
}

fn lider_m(buf: &[Par]) -> LiderM {
    let mut m = LiderM::default();
    let mut en_linea = false;
    let mut nivel = 0i32;
    let mut linea: Vec<P3> = Vec::new();
    let mut p = [0.0; 3];
    let mut abierto = false;
    for x in buf {
        match x.codigo {
            300 if x.es("CONTEXT_DATA{") => nivel = 1,
            302 if x.es("LEADER{") => nivel = 2,
            304 if x.es("LEADER_LINE{") => {
                en_linea = true;
                linea.clear();
                abierto = false;
            }
            305 if en_linea => {
                if abierto {
                    linea.push(p);
                }
                if !linea.is_empty() {
                    m.lineas.push(std::mem::take(&mut linea));
                }
                en_linea = false;
            }
            303 => nivel = 1,
            301 => nivel = 0,
            10 if en_linea => {
                if abierto {
                    linea.push(p);
                }
                p = [x.f(), 0.0, 0.0];
                abierto = true;
            }
            20 if en_linea => p[1] = x.f(),
            30 if en_linea => p[2] = x.f(),
            304 if nivel == 1 => {
                let t = x.s();
                if !t.is_empty() {
                    m.texto = Some(t);
                }
            }
            12 if nivel == 1 => m.pos_texto[0] = x.f(),
            22 if nivel == 1 => m.pos_texto[1] = x.f(),
            32 if nivel == 1 => m.pos_texto[2] = x.f(),
            15 if nivel == 1 => m.pos_bloque[0] = x.f(),
            25 if nivel == 1 => m.pos_bloque[1] = x.f(),
            35 if nivel == 1 => m.pos_bloque[2] = x.f(),
            41 if nivel == 1 => m.alto_texto = x.f(),
            140 if nivel == 1 => m.flecha = x.f(),
            _ => {}
        }
    }
    m
}
