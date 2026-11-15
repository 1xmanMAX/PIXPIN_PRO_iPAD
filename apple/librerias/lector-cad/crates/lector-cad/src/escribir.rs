//! **El plano como DXF R12** (AC1009), el DXF que abre cualquier programa de
//! CAD, para exportar un DWG. Segun los codigos de grupo de la DXF Reference.
//!
//! Lo que R12 no tiene se baja a lo que si tiene: LWPOLYLINE pasa a POLYLINE
//! con VERTEX; ELLIPSE, SPLINE y los contornos de HATCH a polilineas
//! troceadas (los HATCH solidos, ademas, rellenos con SOLID); MTEXT a un TEXT
//! por linea; las cotas a un INSERT de su bloque; LEADER y MULTILEADER a
//! polilineas (y su texto); las mallas a 3DFACE. El color verdadero pasa al
//! indice ACI mas cercano y lo que no es ASCII a `\U+XXXX`.

use std::fmt::Write as _;

use crate::geom::ocs;
use crate::modelo::*;
use crate::teselar;

struct Dxf {
    s: String,
}

impl Dxf {
    fn par(&mut self, c: i32, v: impl std::fmt::Display) {
        let _ = write!(self.s, "{c}\n{v}\n");
    }
    fn texto(&mut self, c: i32, v: &str) {
        let mut t = String::with_capacity(v.len());
        for ch in v.chars() {
            match ch {
                '\n' | '\r' => t.push(' '),
                c if (c as u32) < 128 => t.push(c),
                c if (c as u32) <= 0xffff => {
                    let _ = write!(t, "\\U+{:04X}", c as u32);
                }
                _ => t.push('?'),
            }
        }
        self.par(c, t);
    }
    fn p3(&mut self, c: i32, p: P3) {
        self.par(c, num(p[0]));
        self.par(c + 10, num(p[1]));
        self.par(c + 20, num(p[2]));
    }
}

/// Un numero sin NaN ni infinitos.
fn num(v: f64) -> f64 {
    if v.is_finite() {
        v
    } else {
        0.0
    }
}

fn grados(r: f64) -> f64 {
    num(r.to_degrees())
}

/// El plano como DXF R12 (ASCII).
pub fn a_dxf_r12(d: &Dibujo) -> String {
    let mut x = Dxf {
        s: String::with_capacity(1 << 16),
    };
    let c = &d.cabecera;
    x.par(0, "SECTION");
    x.par(2, "HEADER");
    x.par(9, "$ACADVER");
    x.par(1, "AC1009");
    if let (Some(a), Some(b)) = (c.ext_min, c.ext_max) {
        x.par(9, "$EXTMIN");
        x.p3(10, a);
        x.par(9, "$EXTMAX");
        x.p3(10, b);
    }
    x.par(9, "$LIMMIN");
    x.par(10, num(c.lim_min[0]));
    x.par(20, num(c.lim_min[1]));
    x.par(9, "$LIMMAX");
    x.par(10, num(c.lim_max[0]));
    x.par(20, num(c.lim_max[1]));
    x.par(9, "$INSBASE");
    x.p3(10, c.base);
    x.par(9, "$LTSCALE");
    x.par(40, num(c.ltscale));
    x.par(9, "$TEXTSIZE");
    x.par(40, num(c.textsize));
    x.par(9, "$PDMODE");
    x.par(70, c.pdmode);
    x.par(9, "$PDSIZE");
    x.par(40, num(c.pdsize));
    x.par(0, "ENDSEC");
    // Tablas.
    x.par(0, "SECTION");
    x.par(2, "TABLES");
    x.par(0, "TABLE");
    x.par(2, "LTYPE");
    x.par(70, d.tipos_linea.len().max(1));
    if !d
        .tipos_linea
        .iter()
        .any(|t| t.nombre.eq_ignore_ascii_case("CONTINUOUS"))
    {
        x.par(0, "LTYPE");
        x.par(2, "CONTINUOUS");
        x.par(70, 0);
        x.par(3, "Solid line");
        x.par(72, 65);
        x.par(73, 0);
        x.par(40, 0.0);
    }
    for t in &d.tipos_linea {
        if t.nombre.eq_ignore_ascii_case("BYLAYER") || t.nombre.eq_ignore_ascii_case("BYBLOCK") {
            continue;
        }
        x.par(0, "LTYPE");
        x.texto(2, &t.nombre);
        x.par(70, 0);
        x.texto(3, &t.descripcion);
        x.par(72, 65);
        x.par(73, t.trazos.len());
        x.par(40, num(t.largo));
        for v in &t.trazos {
            x.par(49, num(*v));
        }
    }
    x.par(0, "ENDTAB");
    x.par(0, "TABLE");
    x.par(2, "LAYER");
    x.par(70, d.capas.len());
    for k in &d.capas {
        x.par(0, "LAYER");
        x.texto(2, &k.nombre);
        x.par(70, (k.congelada as i32) | (k.bloqueada as i32) << 2);
        let aci = match k.color.aci() {
            a @ 1..=255 => a,
            _ => 7,
        };
        x.par(62, if k.encendida { aci } else { -aci });
        x.texto(
            6,
            if k.tipo_linea.is_empty() {
                "CONTINUOUS"
            } else {
                &k.tipo_linea
            },
        );
    }
    x.par(0, "ENDTAB");
    x.par(0, "TABLE");
    x.par(2, "STYLE");
    x.par(70, d.estilos_texto.len());
    for e in &d.estilos_texto {
        x.par(0, "STYLE");
        x.texto(2, &e.nombre);
        x.par(70, if e.es_forma { 1 } else { 0 });
        x.par(40, num(e.alto));
        x.par(41, num(e.factor_ancho));
        x.par(50, grados(e.oblicuo));
        x.par(71, 0);
        x.par(42, 2.5);
        x.texto(3, &e.fuente);
        x.texto(4, &e.fuente_grande);
    }
    x.par(0, "ENDTAB");
    x.par(0, "ENDSEC");
    // Bloques (salvo los espacios).
    x.par(0, "SECTION");
    x.par(2, "BLOCKS");
    for b in &d.bloques {
        if b.es_modelo() || b.es_papel() {
            continue;
        }
        x.par(0, "BLOCK");
        x.par(8, "0");
        x.texto(2, &b.nombre);
        x.par(
            70,
            if b.anonimo { 1 } else { 0 } | if b.es_xref { 4 } else { 0 },
        );
        x.p3(10, b.base);
        x.texto(3, &b.nombre);
        if b.es_xref {
            x.texto(1, &b.ruta_xref);
        }
        for e in &b.entidades {
            entidad(&mut x, d, e, false);
        }
        x.par(0, "ENDBLK");
        x.par(8, "0");
    }
    x.par(0, "ENDSEC");
    // Entidades: el modelo y (con 67 = 1) el papel activo.
    x.par(0, "SECTION");
    x.par(2, "ENTITIES");
    for e in d.modelo() {
        entidad(&mut x, d, e, false);
    }
    if let Some(p) = d.bloque("*Paper_Space") {
        for e in &p.entidades {
            entidad(&mut x, d, e, true);
        }
    }
    x.par(0, "ENDSEC");
    x.par(0, "EOF");
    x.s
}

fn comun(x: &mut Dxf, d: &Dibujo, e: &Entidad, tipo: &str, papel: bool) {
    x.par(0, tipo);
    x.texto(8, &d.capa_de(e).nombre);
    match &e.tipo_linea {
        RefTipoLinea::PorCapa => {}
        RefTipoLinea::PorBloque => x.par(6, "BYBLOCK"),
        RefTipoLinea::Nombre(_) => x.texto(6, d.nombre_tipo_linea(e.tipo_linea).unwrap_or("")),
    }
    match e.color {
        crate::Color::PorCapa => {}
        c => x.par(62, c.aci()),
    }
    if papel {
        x.par(67, 1);
    }
}

fn polilinea(
    x: &mut Dxf,
    d: &Dibujo,
    e: &Entidad,
    papel: bool,
    pts: &[P3],
    cerrada: bool,
    d3: bool,
) {
    if pts.len() < 2 {
        return;
    }
    comun(x, d, e, "POLYLINE", papel);
    x.par(66, 1);
    x.p3(10, [0.0, 0.0, 0.0]);
    x.par(70, (cerrada as i32) | if d3 { 8 } else { 0 });
    for p in pts {
        comun(x, d, e, "VERTEX", papel);
        x.p3(10, *p);
        if d3 {
            x.par(70, 32);
        }
    }
    comun(x, d, e, "SEQEND", papel);
}

fn texto(
    x: &mut Dxf,
    d: &Dibujo,
    e: &Entidad,
    papel: bool,
    t: &Texto,
    tipo: &str,
    at: Option<&Atributo>,
) {
    comun(x, d, e, tipo, papel);
    x.p3(10, t.pos);
    x.par(40, num(t.alto));
    x.texto(1, &t.texto);
    if t.giro != 0.0 {
        x.par(50, grados(t.giro));
    }
    if t.factor_ancho != 1.0 {
        x.par(41, num(t.factor_ancho));
    }
    if t.oblicuo != 0.0 {
        x.par(51, grados(t.oblicuo));
    }
    x.texto(7, &t.estilo);
    if t.volteo != 0 {
        x.par(71, t.volteo);
    }
    if t.alin_h != 0 {
        x.par(72, t.alin_h);
    }
    if let Some(a) = t.alineado {
        x.p3(11, a);
    }
    if !(t.normal[0] == 0.0 && t.normal[1] == 0.0) {
        x.p3(210, t.normal);
    }
    if let Some(a) = at {
        x.texto(2, &a.etiqueta);
        if tipo == "ATTDEF" {
            x.texto(3, &a.pregunta);
        }
        x.par(70, (a.invisible as i32) | (a.constante as i32) << 1);
        if t.alin_v != 0 {
            x.par(74, t.alin_v);
        }
    } else if t.alin_v != 0 {
        x.par(73, t.alin_v);
    }
}

fn entidad(x: &mut Dxf, d: &Dibujo, e: &Entidad, papel: bool) {
    // La caja de su forma (la misma que la de la entidad leida con cajas
    // para lo que aqui se trocea: elipses, splines y sombreados).
    let tol =
        |f: &Forma| crate::caja::de_forma(f).map_or(0.01, |k| (k.diagonal() / 1000.0).max(1e-9));
    match &e.forma {
        Forma::Linea { a, b } => {
            comun(x, d, e, "LINE", papel);
            x.p3(10, *a);
            x.p3(11, *b);
        }
        Forma::Punto { p, angulo } => {
            comun(x, d, e, "POINT", papel);
            x.p3(10, *p);
            if *angulo != 0.0 {
                x.par(50, grados(*angulo));
            }
        }
        Forma::Circulo {
            centro,
            radio,
            normal,
        } => {
            comun(x, d, e, "CIRCLE", papel);
            x.p3(10, *centro);
            x.par(40, num(*radio));
            x.p3(210, *normal);
        }
        Forma::Arco {
            centro,
            radio,
            inicio,
            fin,
            normal,
        } => {
            comun(x, d, e, "ARC", papel);
            x.p3(10, *centro);
            x.par(40, num(*radio));
            x.par(50, grados(*inicio));
            x.par(51, grados(*fin));
            x.p3(210, *normal);
        }
        Forma::Polilinea {
            tipo,
            vertices,
            cerrada,
            elevacion,
            ancho_constante,
            normal,
        } => {
            comun(x, d, e, "POLYLINE", papel);
            x.par(66, 1);
            let d3 = *tipo == TipoPolilinea::D3;
            x.p3(10, [0.0, 0.0, if d3 { 0.0 } else { *elevacion }]);
            x.par(70, (*cerrada as i32) | if d3 { 8 } else { 0 });
            if *ancho_constante > 0.0 {
                x.par(40, num(*ancho_constante));
                x.par(41, num(*ancho_constante));
            }
            if !d3 {
                x.p3(210, *normal);
            }
            for v in vertices.iter() {
                comun(x, d, e, "VERTEX", papel);
                x.p3(10, if d3 { v.p } else { [v.p[0], v.p[1], 0.0] });
                if v.ancho_ini != 0.0 || v.ancho_fin != 0.0 {
                    x.par(40, num(v.ancho_ini));
                    x.par(41, num(v.ancho_fin));
                }
                if v.bulto != 0.0 {
                    x.par(42, num(v.bulto));
                }
                if d3 {
                    x.par(70, 32);
                }
            }
            comun(x, d, e, "SEQEND", papel);
        }
        Forma::Elipse(fv) => {
            let Elipse {
                centro,
                eje,
                razon,
                inicio,
                fin,
                normal,
            } = &**fv;
            let pts = teselar::elipse(*centro, *eje, *normal, *razon, *inicio, *fin, tol(&e.forma));
            polilinea(x, d, e, papel, &pts, false, true);
        }
        Forma::Spline(fv) => {
            let Spline {
                grado,
                nudos,
                control,
                pesos,
                ajuste,
                cerrada,
                ..
            } = &**fv;
            let pts = teselar::spline(*grado, nudos, control, pesos, ajuste, tol(&e.forma));
            polilinea(x, d, e, papel, &pts, *cerrada, true);
        }
        Forma::Malla { vertices, caras } => {
            for c in caras {
                let p = |i: i32| {
                    vertices
                        .get((i.unsigned_abs() as usize).wrapping_sub(1))
                        .copied()
                };
                let (Some(a), Some(b), Some(cc)) = (p(c[0]), p(c[1]), p(c[2])) else {
                    continue;
                };
                let dd = p(c[3]).unwrap_or(cc);
                comun(x, d, e, "3DFACE", papel);
                x.p3(10, a);
                x.p3(11, b);
                x.p3(12, cc);
                x.p3(13, dd);
            }
        }
        Forma::Texto(t) => texto(x, d, e, papel, t, "TEXT", None),
        Forma::Atributo(a) => texto(x, d, e, papel, &a.texto, "ATTRIB", Some(a)),
        Forma::DefAtributo(a) => texto(x, d, e, papel, &a.texto, "ATTDEF", Some(a)),
        Forma::TextoM(t) => {
            // Un TEXT por linea, hacia abajo, en el sistema del MTEXT.
            let giro = match t.direccion {
                Some(v) if v[0] != 0.0 || v[1] != 0.0 => v[1].atan2(v[0]),
                _ => t.giro,
            };
            let (s, c) = giro.sin_cos();
            for (i, l) in crate::mtext::lineas(&t.texto).iter().enumerate() {
                if l.trim().is_empty() {
                    continue;
                }
                let bajar = t.alto * 1.66 * t.interlineado.max(0.1) * (i as f64 + 1.0);
                let pos = [t.pos[0] + s * bajar, t.pos[1] - c * bajar, t.pos[2]];
                let tx = Texto {
                    texto: l.clone(),
                    pos,
                    alto: t.alto,
                    giro,
                    factor_ancho: 1.0,
                    estilo: t.estilo.clone(),
                    normal: Z,
                    ..Default::default()
                };
                texto(x, d, e, papel, &tx, "TEXT", None);
            }
        }
        Forma::Insercion(fv) => {
            let Insercion {
                bloque,
                pos,
                escala,
                giro,
                normal,
                columnas,
                filas,
                esp_columnas,
                esp_filas,
                atributos,
            } = &**fv;
            comun(x, d, e, "INSERT", papel);
            if !atributos.is_empty() {
                x.par(66, 1);
            }
            x.texto(2, bloque);
            x.p3(10, *pos);
            x.par(41, num(escala[0]));
            x.par(42, num(escala[1]));
            x.par(43, num(escala[2]));
            x.par(50, grados(*giro));
            if *columnas > 1 || *filas > 1 {
                x.par(70, columnas);
                x.par(71, filas);
                x.par(44, num(*esp_columnas));
                x.par(45, num(*esp_filas));
            }
            x.p3(210, *normal);
            if !atributos.is_empty() {
                for a in atributos {
                    entidad(x, d, a, papel);
                }
                comun(x, d, e, "SEQEND", papel);
            }
        }
        Forma::Cota(k) => {
            if !k.bloque.is_empty() {
                comun(x, d, e, "INSERT", papel);
                x.texto(2, &k.bloque);
                x.p3(10, [0.0; 3]);
            }
        }
        Forma::Sombreado(s) => {
            let m = ocs(s.normal);
            if s.solido {
                // Los rellenos, como en el teselado, en SOLID de tres puntos.
                for c in &s.contornos {
                    let pts = contorno(c, tol(&e.forma));
                    if let Some(&p0) = pts.first() {
                        for w in pts.windows(2).skip(1) {
                            let [a, b] = w else { continue };
                            let (a, b) = (*a, *b);
                            comun(x, d, e, "SOLID", papel);
                            for (k, q) in [p0, a, b, b].iter().enumerate() {
                                x.p3(10 + k as i32, m.punto([q[0], q[1], s.elevacion]));
                            }
                        }
                    }
                }
            }
            for c in &s.contornos {
                let pts: Vec<P3> = contorno(c, tol(&e.forma))
                    .into_iter()
                    .map(|q| m.punto([q[0], q[1], s.elevacion]))
                    .collect();
                polilinea(x, d, e, papel, &pts, true, true);
            }
        }
        Forma::Solido(fv) => {
            let Solido { esquinas, normal } = &**fv;
            comun(x, d, e, "SOLID", papel);
            for (k, q) in esquinas.iter().enumerate() {
                x.p3(10 + k as i32, *q);
            }
            x.p3(210, *normal);
        }
        Forma::Cara3d(fv) => {
            let Cara3d {
                esquinas,
                invisibles,
            } = &**fv;
            comun(x, d, e, "3DFACE", papel);
            for (k, q) in esquinas.iter().enumerate() {
                x.p3(10 + k as i32, *q);
            }
            if *invisibles != 0 {
                x.par(70, invisibles);
            }
        }
        Forma::Lider { vertices, .. } => polilinea(x, d, e, papel, vertices, false, true),
        Forma::LiderM(l) => {
            for v in &l.lineas {
                polilinea(x, d, e, papel, v, false, true);
            }
            if let Some(t) = &l.texto {
                let tm = TextoM {
                    texto: t.clone(),
                    pos: l.pos_texto,
                    alto: l.alto_texto,
                    interlineado: 1.0,
                    ..Default::default()
                };
                let e2 = Entidad {
                    forma: Forma::TextoM(Box::new(tm)),
                    ..e.clone()
                };
                entidad(x, d, &e2, papel);
            }
        }
        Forma::Desconocida { .. } => {
            // R12 no tiene solidos ni MESH: sus triangulos como 3DFACE.
            let o = crate::tres_d::Opciones3d::nivel(1);
            if let Ok(Some(me)) = crate::tres_d::malla_de_entidad(e, &o) {
                for t in me.malla.indices.chunks_exact(3) {
                    let p = |k: usize| {
                        t.get(k)
                            .and_then(|&i| me.malla.posiciones.get(i as usize))
                            .copied()
                    };
                    let (Some(a), Some(b), Some(c)) = (p(0), p(1), p(2)) else {
                        continue;
                    };
                    comun(x, d, e, "3DFACE", papel);
                    x.p3(10, a);
                    x.p3(11, b);
                    x.p3(12, c);
                    x.p3(13, c);
                }
            }
        }
        Forma::Ventana(_) | Forma::Imagen { .. } | Forma::Rayo { .. } | Forma::LineaX { .. } => {}
    }
}

fn contorno(c: &Contorno, tol: f64) -> Vec<P2> {
    let mut v: Vec<P2> = Vec::new();
    for b in &c.bordes {
        let pts: Vec<P2> = match b {
            Borde::Linea { a, b } => vec![*a, *b],
            Borde::Polilinea { vertices, cerrada } => {
                let vs: Vec<Vertice> = vertices
                    .iter()
                    .map(|q| Vertice {
                        p: [q[0], q[1], 0.0],
                        bulto: q[2],
                        ..Default::default()
                    })
                    .collect();
                teselar::polilinea_bultos(&vs, *cerrada, tol)
            }
            Borde::Arco {
                centro,
                radio,
                inicio,
                fin,
                antihorario,
            } => {
                let p = teselar::arco(*centro, *radio, *inicio, *fin, tol);
                if *antihorario {
                    p
                } else {
                    p.into_iter()
                        .map(|q| [q[0], 2.0 * centro[1] - q[1]])
                        .collect()
                }
            }
            Borde::Elipse {
                centro,
                eje,
                razon,
                inicio,
                fin,
                ..
            } => teselar::elipse(
                [centro[0], centro[1], 0.0],
                [eje[0], eje[1], 0.0],
                Z,
                *razon,
                *inicio,
                *fin,
                tol,
            )
            .into_iter()
            .map(|q| [q[0], q[1]])
            .collect(),
            Borde::Spline {
                grado,
                nudos,
                control,
                pesos,
            } => {
                let c3: Vec<P3> = control.iter().map(|q| [q[0], q[1], 0.0]).collect();
                teselar::spline(*grado, nudos, &c3, pesos, &[], tol)
                    .into_iter()
                    .map(|q| [q[0], q[1]])
                    .collect()
            }
        };
        v.extend(pts);
    }
    v.dedup();
    v
}

#[cfg(test)]
#[allow(clippy::unwrap_used)]
mod pruebas {
    #[test]
    fn ida_y_vuelta() {
        let dxf = "0\nSECTION\n2\nENTITIES\n0\nLWPOLYLINE\n8\nMUROS\n90\n3\n70\n1\n10\n0\n20\n0\n42\n0.5\n10\n5\n20\n0\n10\n5\n20\n5\n\
0\nCIRCLE\n8\n0\n62\n3\n10\n1\n20\n1\n30\n0\n40\n2\n0\nMTEXT\n8\n0\n10\n0\n20\n9\n30\n0\n40\n1\n1\nUno\\PDos ñ\n0\nENDSEC\n0\nEOF\n";
        let d = crate::leer(dxf.as_bytes(), &crate::Opciones::default()).unwrap();
        let r12 = super::a_dxf_r12(&d);
        let d2 = crate::leer(r12.as_bytes(), &crate::Opciones::default()).unwrap();
        assert_eq!(d2.version, crate::Version::R12);
        let tipos = d2.cuenta_por_tipo();
        assert_eq!(
            tipos,
            vec![
                ("CIRCLE".into(), 1),
                ("POLYLINE".into(), 1),
                ("TEXT".into(), 2)
            ]
        );
        assert!(r12.contains("\\U+00F1"));
        assert!(d2.capa("MUROS").is_some());
    }
}
