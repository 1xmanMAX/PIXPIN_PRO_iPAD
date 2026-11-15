//! **Lo que un grafico dibuja en 2D**: las rectas, los arcos, las curvas y
//! los textos que cuelgan de un `GElement`, ademas de sus solidos.
//!
//! Medido el 12-nov-2026 en las muestras de Autodesk de Revit 2024 (ver
//! `docs/formato-rvt.md`, «Dibujos 2D»):
//!
//! - El simbolo de una etiqueta, de un cajetin, de un componente de detalle
//!   o de una anotacion generica es un `FamilySymbol` cuyo `GElement` trae
//!   `GLine`, `GArc`, `GEllipse`, `GHermiteSpline`, `GPolyLine` y `GRichText`
//!   en **pies de papel** (un cajetin A1 mide 2,76 × 1,95).
//! - Una linea de detalle o de modelo (`CurveElem`) trae su curva en el
//!   `GElement`, en pies del modelo.
//! - Lo que una familia dibuja solo mirando por un eje (el abatimiento de
//!   una puerta en planta) cuelga de un `GFilter` con un `GConditionDir`:
//!   aqui se guarda con esa direccion, y quien dibuja una vista decide.
//! - `GRichText`: el texto en RTF (`m_arrRtfRawData`), su esquina
//!   (`m_modelOrigin`), sus ejes, el alto de letra (`m_defaultFontSize`, en
//!   pies de papel) y el ancho de su caja en centesimas de milimetro
//!   (`m_layoutWidthHimetric`).

use crate::geometria::Malla;
use crate::geometria::superficie::V3;
use crate::grafo::Acceso;
use crate::grafo::objeto::Valor;

/// Una curva.
#[derive(Debug, Clone, PartialEq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize))]
pub enum Forma {
    Linea([V3; 2]),
    /// `c + r·(cos t·x + sin t·y)` de `t0` a `t1`; entero si `t1 - t0` es
    /// una vuelta (o cero).
    Arco {
        c: V3,
        x: V3,
        y: V3,
        r: f64,
        t0: f64,
        t1: f64,
    },
    /// `c + rx·cos t·x + ry·sin t·y`.
    Elipse {
        c: V3,
        x: V3,
        y: V3,
        rx: f64,
        ry: f64,
        t0: f64,
        t1: f64,
    },
    /// Una quebrada (una spline ya partida, una polilinea).
    Poli(Vec<V3>),
}

/// Una curva con su estilo.
#[derive(Debug, Clone, PartialEq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize))]
pub struct Curva {
    pub forma: Forma,
    /// `GInfo.m_categoryId`: el estilo grafico (`GStyleElem`) o 0.
    pub estilo: u32,
    /// Solo se ve mirando por este eje (el de un `GConditionDir`); `None`,
    /// siempre.
    pub solo_por: Option<[f32; 3]>,
}

/// Un texto (`GRichText`).
#[derive(Debug, Clone, PartialEq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize))]
pub struct Texto {
    pub texto: String,
    /// La esquina de arriba a la izquierda de su caja.
    pub origen: V3,
    pub x: V3,
    pub y: V3,
    /// El alto de letra, en pies de papel.
    pub alto: f64,
    /// El ancho de su caja, en pies de papel (0 si no lo dice).
    pub ancho: f64,
    /// 0 izquierda, 1 derecha, 2 centro (`m_defaultHorizontalTextAlignment`).
    pub alineacion: u8,
    /// `m_modelToSheetScale`: cuanto mide en el modelo un pie de papel.
    pub escala: f64,
    pub negrita: bool,
    pub estilo: u32,
    pub solo_por: Option<[f32; 3]>,
}

/// Un ejemplar de otro simbolo dentro de un dibujo (una familia de detalle
/// anidada).
#[derive(Debug, Clone, PartialEq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize))]
pub struct Anidado {
    pub simbolo: u32,
    pub transformacion: [f64; 12],
    pub solo_por: Option<[f32; 3]>,
}

/// Lo 2D de un `GElement`.
#[derive(Debug, Clone, Default, PartialEq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize))]
pub struct Dibujo {
    pub curvas: Vec<Curva>,
    pub textos: Vec<Texto>,
    /// Las caras que solo se ven mirando por un eje (una region rellena
    /// dentro de un simbolo): su malla, en el plano del dibujo.
    pub relleno: Malla,
    /// Las regiones con relleno solido de un simbolo que se ven siempre (los
    /// puntos de las barras de un componente de detalle): su malla, en el
    /// plano del dibujo. Tambien van en la malla del simbolo, como antes.
    pub macizo: Malla,
    pub anidados: Vec<Anidado>,
}

impl Dibujo {
    pub fn vacio(&self) -> bool {
        self.curvas.is_empty()
            && self.textos.is_empty()
            && self.relleno.vacia()
            && self.macizo.vacia()
            && self.anidados.is_empty()
    }
}

/// Con que esta rellena una cara 2D de una familia (su `m_pGFilling`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Relleno {
    /// Sin relleno (una cara de un solido).
    Ninguno,
    /// Relleno solido: un patron (`m_patternId`) sin rayas (`m_data` nulo;
    /// el `FillPatternElem` «Solid fill» no trae `m_gridsArr`).
    Solido,
    /// Con un patron de rayas (`m_data` con sus `FillGrid`).
    Trama,
    /// Una region de mascara: sin patron (`m_patternId` -1), solo tapa lo de
    /// detras con el color del fondo.
    Mascara,
}

/// El relleno de la cara `cara` (medido el 13-nov-2026 en las familias de
/// detalle de las muestras: «Reinf Bar Section» solido, patron 3, flags 4;
/// «Concrete Footing» con trama, patron 748, flags 8; las lineas de rotura y
/// «Concrete Columns-Circular-Side», mascaras, patron -1, flags 34).
pub fn relleno_de(a: &Acceso<'_>, cara: u32) -> Relleno {
    let Some(f) = a.sub(cara, "m_pGFilling") else {
        return Relleno::Ninguno;
    };
    match a.id(f, "m_patternId") {
        Some(p) if p >= 0 => {
            if a.sub(f, "m_data").is_some() {
                Relleno::Trama
            } else {
                Relleno::Solido
            }
        }
        Some(_) => Relleno::Mascara,
        None => Relleno::Ninguno,
    }
}

fn tres(v: Vec<f64>) -> Option<V3> {
    (v.len() == 3 && v.iter().all(|x| x.is_finite())).then(|| [v[0], v[1], v[2]])
}

fn xyz(a: &Acceso<'_>, o: u32, campo: &str) -> Option<V3> {
    let p = a.sub(o, campo)?;
    tres(a.reales(p, "m_xyz"))
}

/// Los bytes de un arreglo de bytes, venga como lista corta o como bloque.
pub fn bytes_de(v: Option<&Valor>) -> Vec<u8> {
    match v {
        Some(Valor::Bytes(b)) => b.clone(),
        Some(Valor::Lista(l)) => l
            .iter()
            .filter_map(|x| x.como_entero())
            .map(|x| x as u8)
            .collect(),
        _ => Vec::new(),
    }
}

/// El estilo de un nodo (`GInfo.m_categoryId`), si es un elemento.
pub fn estilo_de(a: &Acceso<'_>, o: u32) -> u32 {
    a.sub(o, "m_GInfo")
        .and_then(|g| a.id(g, "m_categoryId"))
        .and_then(|x| u32::try_from(x).ok())
        .unwrap_or(0)
}

/// La curva de un nodo `GLine`, `GArc`, `GEllipse`, `GHermiteSpline`,
/// `GNurbSpline` o `GPolyLine`; `None` si no es una curva (o es un eje sin
/// tramo).
pub fn forma_de(a: &Acceso<'_>, o: u32) -> Option<Forma> {
    let clase = a.clase(o)?;
    let tramo = || {
        let p = a.reales(o, "m_endParams");
        (p.len() == 2 && p[0].is_finite() && p[1].is_finite()).then(|| (p[0], p[1]))
    };
    match clase {
        "GLine" => {
            let (t0, t1) = tramo()?;
            // Una recta sin tramo es un eje (el de giro de un arco): no se dibuja.
            if (t1 - t0).abs() < 1e-9 || (t1 - t0).abs() > 1e7 {
                return None;
            }
            let or = tres(a.reales(o, "m_origin"))?;
            let d = tres(a.reales(o, "m_dirVec"))?;
            let en = |t: f64| [or[0] + d[0] * t, or[1] + d[1] * t, or[2] + d[2] * t];
            Some(Forma::Linea([en(t0), en(t1)]))
        }
        "GArc" => {
            let (t0, t1) = tramo().unwrap_or((0.0, 0.0));
            let r = a
                .real(o, "m_radius")
                .filter(|r| r.is_finite() && *r > 0.0)?;
            Some(Forma::Arco {
                c: tres(a.reales(o, "m_center"))?,
                x: tres(a.reales(o, "m_xVec"))?,
                y: tres(a.reales(o, "m_yVec"))?,
                r,
                t0,
                t1,
            })
        }
        "GEllipse" => {
            let (t0, t1) = tramo().unwrap_or((0.0, 0.0));
            Some(Forma::Elipse {
                c: tres(a.reales(o, "m_center"))?,
                x: tres(a.reales(o, "m_xVec"))?,
                y: tres(a.reales(o, "m_yVec"))?,
                rx: a.real(o, "m_xLen").filter(|r| r.is_finite())?,
                ry: a.real(o, "m_yLen").filter(|r| r.is_finite())?,
                t0,
                t1,
            })
        }
        "GHermiteSpline" => {
            // Cada nodo con su punto y su tangente (respecto de su
            // parametro): cada tramo es un Hermite cubico, partido en 8.
            let nodos: Vec<(f64, V3, V3)> = a
                .lista(o, "m_NodeArray")
                .iter()
                .filter_map(|v| match v {
                    Valor::Objeto(n) => Some((
                        a.real(*n, "m_iParametr")?,
                        tres(a.reales(*n, "m_iPoint"))?,
                        tres(a.reales(*n, "m_iTangent")).unwrap_or([0.0; 3]),
                    )),
                    _ => None,
                })
                .collect();
            if nodos.len() < 2 || nodos.len() > 20_000 {
                return None;
            }
            let mut p = Vec::with_capacity(nodos.len() * 8);
            p.push(nodos[0].1);
            for w in nodos.windows(2) {
                let (u0, p0, m0) = w[0];
                let (u1, p1, m1) = w[1];
                let h = u1 - u0;
                const N: usize = 8;
                for k in 1..=N {
                    let s = k as f64 / N as f64;
                    let (s2, s3) = (s * s, s * s * s);
                    let (h00, h10, h01, h11) = (
                        2.0 * s3 - 3.0 * s2 + 1.0,
                        s3 - 2.0 * s2 + s,
                        -2.0 * s3 + 3.0 * s2,
                        s3 - s2,
                    );
                    let mut q = [0.0; 3];
                    for i in 0..3 {
                        q[i] = h00 * p0[i] + h10 * h * m0[i] + h01 * p1[i] + h11 * h * m1[i];
                    }
                    if q.iter().all(|x| x.is_finite()) {
                        p.push(q);
                    }
                }
            }
            Some(Forma::Poli(p))
        }
        "GNurbSpline" => {
            // Sin evaluar: la quebrada de sus puntos de control (se le
            // parece; las de un dibujo suelen ser de grado 3 con muchos).
            let p: Vec<V3> = a
                .lista(o, "m_ctrlPoints")
                .iter()
                .filter_map(|v| match v {
                    Valor::Objeto(n) => {
                        let c = a.reales(*n, "m_xyz");
                        let c = if c.len() >= 3 {
                            c
                        } else {
                            a.reales(*n, "m_coord")
                        };
                        (c.len() >= 3 && c.iter().all(|x| x.is_finite()))
                            .then(|| [c[0], c[1], c[2]])
                    }
                    _ => None,
                })
                .collect();
            (p.len() >= 2).then_some(Forma::Poli(p))
        }
        "GPolyLine" => {
            let p: Vec<V3> = a
                .lista(o, "m_coord")
                .iter()
                .filter_map(|v| tres(v.como_lista().iter().filter_map(Valor::como_real).collect()))
                .collect();
            (p.len() >= 2).then_some(Forma::Poli(p))
        }
        _ => None,
    }
}

/// El texto de un nodo `GRichText`.
pub fn texto_de(a: &Acceso<'_>, o: u32, solo_por: Option<[f32; 3]>) -> Option<Texto> {
    let t = rtf_a_texto(&bytes_de(a.campo(o, "m_arrRtfRawData")));
    if t.trim().is_empty() {
        return None;
    }
    let alto = a
        .real(o, "m_defaultFontSize")
        .filter(|x| x.is_finite() && *x > 0.0)?;
    Some(Texto {
        texto: t,
        origen: xyz(a, o, "m_modelOrigin")?,
        x: xyz(a, o, "m_modelXUnitVec").unwrap_or([1.0, 0.0, 0.0]),
        y: xyz(a, o, "m_modelYUnitVec").unwrap_or([0.0, 1.0, 0.0]),
        alto,
        // Himetric: centesimas de milimetro.
        ancho: a.entero(o, "m_layoutWidthHimetric").unwrap_or(0) as f64 / 100.0 / 304.8,
        alineacion: a.entero(o, "m_defaultHorizontalTextAlignment").unwrap_or(0) as u8,
        escala: a
            .real(o, "m_modelToSheetScale")
            .filter(|x| x.is_finite() && *x > 0.0)
            .unwrap_or(1.0),
        negrita: a.entero(o, "m_isDefaultFontBold").unwrap_or(0) != 0,
        estilo: estilo_de(a, o),
        solo_por,
    })
}

/// La curva de un nodo, con su estilo.
pub fn curva_de(a: &Acceso<'_>, o: u32, solo_por: Option<[f32; 3]>) -> Option<Curva> {
    Some(Curva {
        forma: forma_de(a, o)?,
        estilo: estilo_de(a, o),
        solo_por,
    })
}

/// **Un RTF a texto llano**: los renglones (`\par`, `\line`), las
/// tabulaciones, los caracteres con escape (`\'hh` en Windows-1252 y `\uN`)
/// y nada del formato. Los destinos que no son texto (la tabla de fuentes,
/// la de colores, los `{\*…}`) se saltan.
pub fn rtf_a_texto(b: &[u8]) -> String {
    let mut o = String::new();
    // Por grupo: si se salta y cuantos caracteres sustitutos siguen a `\u`.
    let mut pila: Vec<(bool, usize)> = Vec::new();
    let (mut salta, mut uc) = (false, 1usize);
    let mut pendientes = 0usize;
    let mut i = 0usize;
    let n = b.len();
    while i < n {
        let c = b[i];
        match c {
            b'{' => {
                pila.push((salta, uc));
                i += 1;
            }
            b'}' => {
                if let Some((s, u)) = pila.pop() {
                    salta = s;
                    uc = u;
                }
                i += 1;
            }
            b'\\' => {
                i += 1;
                if i >= n {
                    break;
                }
                let d = b[i];
                if d == b'\'' {
                    // \'hh
                    let h = b
                        .get(i + 1..i + 3)
                        .and_then(|x| std::str::from_utf8(x).ok())
                        .and_then(|x| u8::from_str_radix(x, 16).ok());
                    i += 3;
                    if pendientes > 0 {
                        pendientes -= 1;
                    } else if let (Some(h), false) = (h, salta) {
                        o.push(cp1252(h));
                    }
                } else if d.is_ascii_alphabetic() {
                    let ini = i;
                    while i < n && b[i].is_ascii_alphabetic() {
                        i += 1;
                    }
                    let palabra = &b[ini..i];
                    let ini_num = i;
                    if i < n && (b[i] == b'-' || b[i].is_ascii_digit()) {
                        i += 1;
                        while i < n && b[i].is_ascii_digit() {
                            i += 1;
                        }
                    }
                    let num: Option<i32> = std::str::from_utf8(&b[ini_num..i])
                        .ok()
                        .and_then(|x| x.parse().ok());
                    if i < n && b[i] == b' ' {
                        i += 1;
                    }
                    match palabra {
                        b"par" | b"line" | b"sect" | b"page" => {
                            if !salta {
                                o.push('\n');
                            }
                        }
                        b"tab" => {
                            if !salta {
                                o.push('\t');
                            }
                        }
                        b"u" => {
                            if let (Some(k), false) = (num, salta) {
                                let k = if k < 0 { k + 65536 } else { k } as u32;
                                if let Some(ch) = char::from_u32(k) {
                                    o.push(ch);
                                }
                            }
                            pendientes = uc;
                        }
                        b"uc" => uc = num.unwrap_or(1).max(0) as usize,
                        b"fonttbl" | b"colortbl" | b"stylesheet" | b"info" | b"pict"
                        | b"object" | b"header" | b"footer" | b"generator" | b"listtable"
                        | b"listoverridetable" | b"pntext" | b"pn" | b"listtext" => salta = true,
                        b"emdash" => o.push('—'),
                        b"endash" => o.push('–'),
                        b"bullet" => o.push('•'),
                        b"lquote" => o.push('‘'),
                        b"rquote" => o.push('’'),
                        b"ldblquote" => o.push('“'),
                        b"rdblquote" => o.push('”'),
                        _ => {}
                    }
                } else {
                    // Un simbolo de control: \\ \{ \} \~ \* …
                    i += 1;
                    match d {
                        b'*' => salta = true,
                        b'\\' | b'{' | b'}' => {
                            if pendientes > 0 {
                                pendientes -= 1;
                            } else if !salta {
                                o.push(d as char);
                            }
                        }
                        b'~' => {
                            if !salta {
                                o.push(' ');
                            }
                        }
                        b'\n' | b'\r' if !salta => o.push('\n'),
                        _ => {}
                    }
                }
            }
            b'\r' | b'\n' | 0 => i += 1,
            _ => {
                i += 1;
                if pendientes > 0 {
                    pendientes -= 1;
                } else if !salta {
                    o.push(cp1252(c));
                }
            }
        }
    }
    // Sin el renglon vacio del final ni espacios colgando.
    let o = o.replace('\u{a0}', " ");
    o.trim_end_matches(['\n', ' ', '\t']).to_string()
}

/// Un byte de Windows-1252.
fn cp1252(b: u8) -> char {
    const ALTOS: [char; 32] = [
        '€', '\u{81}', '‚', 'ƒ', '„', '…', '†', '‡', 'ˆ', '‰', 'Š', '‹', 'Œ', '\u{8d}', 'Ž',
        '\u{8f}', '\u{90}', '‘', '’', '“', '”', '•', '–', '—', '˜', '™', 'š', '›', 'œ', '\u{9d}',
        'ž', 'Ÿ',
    ];
    match b {
        0x80..=0x9f => ALTOS[(b - 0x80) as usize],
        _ => b as char,
    }
}

#[cfg(test)]
mod pruebas {
    use super::*;

    #[test]
    fn el_rtf_de_una_nota_da_su_texto() {
        let rtf = br"{\rtf1\ansi\ansicpg1252\uc1\deff0{\fonttbl{\f0\fnil Arial;}}{\colortbl ;\red0\green0\blue0;}\pard\f0\fs20 Planta \b baja\b0\par 2\'aa l\u237?nea \{ok\}\par}";
        assert_eq!(rtf_a_texto(rtf), "Planta baja\n2ª línea {ok}");
        // Caso negativo: lo que no es RTF da su texto tal cual, sin caerse.
        assert_eq!(rtf_a_texto(b"hola"), "hola");
        assert_eq!(rtf_a_texto(b"{\\rtf1 \\'"), "");
    }

    #[test]
    fn el_relleno_de_una_cara_dice_si_es_solido_trama_o_mascara() {
        use crate::esquema::{Campo, Clase, Esquema, Tipo};
        use crate::grafo::objeto::{Lectura, Objeto};
        let tipo = Tipo {
            clase: 0x0e,
            modificador: 0,
            extra: 0,
            cuenta: None,
            interior: None,
            referencia: None,
        };
        let campo = |n: &str| Campo {
            nombre: n.into(),
            tipo: tipo.clone(),
        };
        let clase = |etiqueta, nombre: &str, campos: &[&str]| Clase {
            etiqueta,
            nombre: nombre.into(),
            base: None,
            version: 1,
            campos: campos.len() as u32,
            definicion: campos.iter().map(|c| campo(c)).collect(),
        };
        let e = Esquema {
            clases: vec![
                clase(1, "Face", &["m_pGFilling"]),
                clase(2, "GFilling", &["m_data", "m_patternId"]),
                clase(3, "FillPatternData", &[]),
            ],
            leidos: 0,
            parada: None,
        };
        let o = |clase, campos: Vec<Valor>| Objeto {
            clase,
            campos: campos.into_boxed_slice(),
            inicio: 0,
        };
        let l = Lectura {
            objetos: vec![
                // 0: solida (patron 3, sin rayas); 2: con trama; 5: mascara (sin patron); 7: sin relleno.
                o(1, vec![Valor::Objeto(1)]),
                o(2, vec![Valor::Nulo, Valor::Id(3)]),
                o(1, vec![Valor::Objeto(3)]),
                o(2, vec![Valor::Objeto(4), Valor::Id(748)]),
                o(3, vec![]),
                o(1, vec![Valor::Objeto(6)]),
                o(2, vec![Valor::Nulo, Valor::Id(-1)]),
                o(1, vec![Valor::Nulo]),
            ],
            fin: 0,
        };
        let a = Acceso::nuevo(&l, &e);
        assert_eq!(relleno_de(&a, 0), Relleno::Solido);
        assert_eq!(relleno_de(&a, 2), Relleno::Trama);
        assert_eq!(relleno_de(&a, 5), Relleno::Mascara);
        // Caso negativo: la cara de un solido no tiene relleno.
        assert_eq!(relleno_de(&a, 7), Relleno::Ninguno);
    }
}
