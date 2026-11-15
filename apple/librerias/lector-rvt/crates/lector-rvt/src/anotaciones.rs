//! **Las anotaciones de cada vista**: textos, cotas, etiquetas, cotas de
//! elevacion, las tablas puestas en una hoja y los rotulos de los simbolos.
//!
//! Medido el 12-nov-2026 en las muestras de Autodesk de Revit 2024 (ver
//! `docs/formato-rvt.md`, «Anotaciones»). Todo sale del cuerpo del elemento
//! (su grafico es un `SerializedDummy`: Revit lo vuelve a dibujar):
//!
//! - `TextNote`: `m_oSavedRtfData.m_arrRtfStream` (RTF), `m_orig`,
//!   `m_baseVec`, `m_upVec`, `m_lineWidth` (el ancho de su caja, en pies de
//!   papel), `m_attrId` (su tipo, un `TextNoteAttributes`), `m_flags`
//!   (sus dos bits bajos: 0 izquierda, 1 centro, 2 derecha) y `m_leaders`
//!   (`Leader`: `m_end`, `m_elbow`, `m_anchor`).
//! - Las cotas derivan de `Dimension`: `m_refPnts` (los puntos acotados),
//!   `m_ArrSegInfo` (`DimSegInfo`: `m_origin`, donde va el numero, y
//!   `m_values[0].m_value`, la medida en pies o radianes), `m_planeNormal`,
//!   `m_styleSymbolId`. `LinearDimString` trae la linea de cota
//!   (`m_pDimLine`, un `GLine`); `RadialDim`, `m_center` y `m_origin`;
//!   `AngularDim`, su arco (`m_pDimArc`); `SpotElevation`, el punto y la
//!   cota (`m_values[0]`), con `m_bendOrPosPtOffset` y
//!   `m_horizLeaderLength`.
//! - `IndependentTag`: `m_symbolId` (el simbolo de la etiqueta),
//!   `m_oTagOrientationCell.m_headLocation` (donde va), `m_rotationAngle`,
//!   y `m_taggedEntitiesCell.m_taggedEntities[].m_taggedId.m_linkInstOrHostId`
//!   (lo etiquetado). `RoomTag`: lo mismo con `m_taggedRoomElemId`.
//! - El rotulo de un simbolo (`FamilySymbol.m_tagNoteData`, `TagNoteData`):
//!   donde va, su alto de caja, su tipo (`m_attrId`, cuya `FontElem` da el
//!   alto de letra) y `m_paramDataFormattingArr`: cada parametro que
//!   escribe (`m_paramId`), con prefijo, sufijo y un texto de muestra.
//! - `FontElem`: `m_ownerId` (el tipo de texto) y `m_pFont` (`m_name`,
//!   `m_size` en pies de papel).
//! - `ScheduleInstance`: una tabla (`m_scheduleId`) puesta en una hoja
//!   (`origin_XYZ`).

use crate::dibujos::{bytes_de, rtf_a_texto};
use crate::geometria::superficie::V3;
use crate::grafo::Acceso;
use crate::grafo::objeto::Valor;

fn tres(v: Vec<f64>) -> Option<V3> {
    (v.len() == 3 && v.iter().all(|x| x.is_finite())).then(|| [v[0], v[1], v[2]])
}

fn id_pos(v: Option<i64>) -> Option<u32> {
    v.filter(|x| *x > 0).and_then(|x| u32::try_from(x).ok())
}

fn xyz(a: &Acceso<'_>, o: u32, campo: &str) -> Option<V3> {
    match a.campo(o, campo)? {
        Valor::Objeto(p) => tres(a.reales(*p, "m_xyz")),
        v => tres(v.como_lista().iter().filter_map(Valor::como_real).collect()),
    }
}

/// La alineacion horizontal de un texto por sus banderas (`m_flags`, sus
/// dos bits bajos: 0 izquierda, 1 centro, 2 derecha; los bits 6 a 8 dicen
/// lo mismo de a uno): aqui 0 izquierda, 1 derecha, 2 centro (como
/// `GRichText`).
fn alineacion_de(flags: i64) -> u8 {
    match flags & 3 {
        1 => 2,
        2 => 1,
        _ => 0,
    }
}

/// La alineacion vertical (`m_flags`: 0x200 arriba, 0x400 al medio, 0x800
/// abajo): 0 arriba, 1 medio, 2 abajo.
fn vertical_de(flags: i64) -> u8 {
    if flags & 0x400 != 0 {
        1
    } else if flags & 0x800 != 0 {
        2
    } else {
        0
    }
}

/// Una flecha de un texto.
#[derive(Debug, Clone, PartialEq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize))]
pub struct Flecha {
    pub punta: V3,
    pub codo: V3,
    pub ancla: V3,
}

/// Una nota de texto de una vista.
#[derive(Debug, Clone, PartialEq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize))]
pub struct Nota {
    pub id: u32,
    pub vista: u32,
    pub texto: String,
    pub origen: V3,
    pub base: V3,
    pub arriba: V3,
    /// El ancho de su caja, en pies de papel.
    pub ancho: f64,
    /// Su tipo (`TextNoteAttributes`): de su `FontElem` sale el alto.
    pub tipo: Option<u32>,
    /// 0 izquierda, 1 derecha, 2 centro.
    pub alineacion: u8,
    pub flechas: Vec<Flecha>,
}

/// Que cota es.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize))]
pub enum ClaseCota {
    Lineal,
    Radial,
    Angular,
    LongitudDeArco,
    Elevacion,
}

/// Un tramo de una cota: donde va su numero y cuanto mide.
#[derive(Debug, Clone, PartialEq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize))]
pub struct TramoCota {
    pub origen: V3,
    /// Pies (o radianes en una angular).
    pub valor: f64,
}

/// Una cota de una vista.
#[derive(Debug, Clone, PartialEq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize))]
pub struct Cota {
    pub id: u32,
    pub vista: u32,
    pub clase: ClaseCota,
    pub estilo: Option<u32>,
    /// Los puntos acotados.
    pub puntos: Vec<V3>,
    pub tramos: Vec<TramoCota>,
    /// Lineal: un punto y la direccion de la linea de cota.
    pub linea: Option<(V3, V3)>,
    /// Radial y angular: el centro.
    pub centro: Option<V3>,
    /// Radial: el punto del arco acotado. Angular: el radio del arco de
    /// cota (en `[0]`).
    pub radio: Option<f64>,
    pub normal: Option<V3>,
    /// Elevacion: del punto al quiebro de su flecha, y lo que sigue en
    /// horizontal.
    pub quiebro: Option<V3>,
    pub tramo_horizontal: Option<f64>,
}

/// Una etiqueta de una vista.
#[derive(Debug, Clone, PartialEq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize))]
pub struct Etiqueta {
    pub id: u32,
    pub vista: u32,
    /// El simbolo que dibuja (`FamilySymbol`).
    pub simbolo: Option<u32>,
    pub cabeza: V3,
    pub giro: f64,
    /// 0 horizontal, 1 vertical… (`m_orientation`).
    pub orientacion: i64,
    /// Lo etiquetado.
    pub etiquetado: Option<u32>,
    /// Si es de una habitacion (`RoomTag`).
    pub de_habitacion: bool,
    /// Con flecha: su punta (el punto del elemento) si se sabe.
    pub flecha: Option<V3>,
}

/// Una tabla puesta en una hoja.
#[derive(Debug, Clone, PartialEq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize))]
pub struct TablaEnHoja {
    pub id: u32,
    pub hoja: u32,
    pub tabla: u32,
    pub origen: V3,
}

/// Lo que escribe un rotulo: un parametro con lo que lleva alrededor.
#[derive(Debug, Clone, PartialEq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize))]
pub struct ParteRotulo {
    pub parametro: i64,
    pub prefijo: String,
    pub sufijo: String,
    /// El texto de muestra de la familia.
    pub muestra: String,
    pub espacios: i64,
    pub salto: bool,
}

/// Un rotulo de un simbolo (el texto que una etiqueta o un cajetin rellena
/// con parametros).
#[derive(Debug, Clone, PartialEq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize))]
pub struct Rotulo {
    pub origen: V3,
    pub base: V3,
    pub arriba: V3,
    /// El alto y el ancho de su caja (pies de papel).
    pub alto_caja: f64,
    pub ancho: f64,
    pub tipo: Option<u32>,
    /// 0 izquierda, 1 derecha, 2 centro.
    pub alineacion: u8,
    /// 0 arriba, 1 medio, 2 abajo.
    pub vertical: u8,
    pub partes: Vec<ParteRotulo>,
}

/// Una letra: la de un tipo de texto.
#[derive(Debug, Clone, PartialEq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize))]
pub struct Letra {
    /// El tipo de texto que la usa (`m_ownerId`).
    pub de: u32,
    pub nombre: String,
    /// Pies de papel.
    pub alto: f64,
}

/// La marca de una seccion: el corte que hace su vista, visto en planta.
#[derive(Debug, Clone, PartialEq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize))]
pub struct MarcaDeSeccion {
    pub id: u32,
    /// La vista que genera.
    pub vista: u32,
    /// Los dos extremos de la linea de corte (`m_frontCut`).
    pub a: V3,
    pub b: V3,
}

/// Como se escribe una medida (`FormatOptions`).
#[derive(Debug, Clone, PartialEq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize))]
pub struct Formato {
    /// `autodesk.unit.unit:millimeters-1.0.1` → `millimeters`.
    pub unidad: String,
    /// El redondeo, en esa unidad (0,01; 1; 5…).
    pub precision: f64,
}

/// Las anotaciones del documento.
#[derive(Debug, Clone, Default, PartialEq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize))]
pub struct Anotaciones {
    pub notas: Vec<Nota>,
    pub cotas: Vec<Cota>,
    pub etiquetas: Vec<Etiqueta>,
    pub tablas_en_hojas: Vec<TablaEnHoja>,
    /// Por simbolo: sus rotulos.
    pub rotulos: Vec<(u32, Vec<Rotulo>)>,
    pub letras: Vec<Letra>,
    pub marcas: Vec<MarcaDeSeccion>,
    /// Como escribe el proyecto las longitudes, las areas y los angulos.
    pub longitud: Option<Formato>,
    pub area: Option<Formato>,
    pub angulo: Option<Formato>,
    /// Los estilos de cota que no usan el formato del proyecto.
    pub formatos_de_cota: Vec<(u32, Formato)>,
}

impl Anotaciones {
    pub(crate) fn juntar(&mut self, o: Anotaciones) {
        self.notas.extend(o.notas);
        self.cotas.extend(o.cotas);
        self.etiquetas.extend(o.etiquetas);
        self.tablas_en_hojas.extend(o.tablas_en_hojas);
        self.rotulos.extend(o.rotulos);
        self.letras.extend(o.letras);
        self.marcas.extend(o.marcas);
        self.longitud = o.longitud.or(self.longitud.take());
        self.area = o.area.or(self.area.take());
        self.angulo = o.angulo.or(self.angulo.take());
        self.formatos_de_cota.extend(o.formatos_de_cota);
    }

    /// Por id, y la ultima copia de cada uno (un elemento puede estar en
    /// varias particiones: vale la de numero mas alto, que llega despues).
    pub(crate) fn ordenar(&mut self) {
        fn unicos<T>(v: &mut Vec<T>, id: impl Fn(&T) -> u32) {
            // Estable: de los iguales, se queda el ultimo que llego.
            v.reverse();
            v.sort_by_key(|x| id(x));
            v.dedup_by_key(|x| id(x));
        }
        unicos(&mut self.notas, |x| x.id);
        unicos(&mut self.cotas, |x| x.id);
        unicos(&mut self.etiquetas, |x| x.id);
        unicos(&mut self.tablas_en_hojas, |x| x.id);
        unicos(&mut self.rotulos, |x| x.0);
        unicos(&mut self.letras, |x| x.de);
        unicos(&mut self.marcas, |x| x.id);
        unicos(&mut self.formatos_de_cota, |x| x.0);
    }

    /// El alto de letra (pies de papel) de un tipo de texto.
    pub fn alto_de(&self, tipo: u32) -> Option<f64> {
        self.letras
            .binary_search_by_key(&tipo, |l| l.de)
            .ok()
            .map(|i| self.letras[i].alto)
    }

    pub fn rotulos_de(&self, simbolo: u32) -> &[Rotulo] {
        self.rotulos
            .binary_search_by_key(&simbolo, |x| x.0)
            .ok()
            .map_or(&[], |i| self.rotulos[i].1.as_slice())
    }
}

/// El formato de un `FormatOptions`, si no remite al del proyecto.
fn formato_de(a: &Acceso<'_>, o: u32) -> Option<Formato> {
    if a.entero(o, "m_bUseDefault").unwrap_or(0) != 0 {
        return None;
    }
    formato_propio(a, o)
}

fn formato_propio(a: &Acceso<'_>, o: u32) -> Option<Formato> {
    let u = a
        .sub(o, "m_unitTypeId")
        .and_then(|u| a.cadena(u, "m_typeId"))?;
    let unidad = u
        .rsplit(':')
        .next()
        .unwrap_or(u)
        .split('-')
        .next()
        .unwrap_or(u);
    if unidad.is_empty() {
        return None;
    }
    Some(Formato {
        unidad: unidad.to_string(),
        precision: a
            .real(o, "m_accuracy")
            .filter(|x| x.is_finite() && *x > 0.0)
            .unwrap_or(0.0),
    })
}

fn rotulo_de(a: &Acceso<'_>, o: u32) -> Option<Rotulo> {
    let flags = a.entero(o, "m_flags").unwrap_or(0);
    let partes: Vec<ParteRotulo> = a
        .lista(o, "m_paramDataFormattingArr")
        .iter()
        .filter_map(|v| match v {
            Valor::Objeto(p) => Some(ParteRotulo {
                parametro: a.id(*p, "m_paramId")?,
                prefijo: a.cadena(*p, "m_prefix").unwrap_or_default().to_string(),
                sufijo: a.cadena(*p, "m_suffix").unwrap_or_default().to_string(),
                muestra: a.cadena(*p, "m_sampleText").unwrap_or_default().to_string(),
                espacios: a.entero(*p, "m_leadingSpaces").unwrap_or(0),
                salto: a.entero(*p, "m_bLeadingLineBreak").unwrap_or(0) != 0,
            }),
            _ => None,
        })
        .collect();
    if partes.is_empty() {
        return None;
    }
    Some(Rotulo {
        origen: tres(a.reales(o, "m_orig"))?,
        base: tres(a.reales(o, "m_baseVec")).unwrap_or([1.0, 0.0, 0.0]),
        arriba: tres(a.reales(o, "m_upVec")).unwrap_or([0.0, 1.0, 0.0]),
        alto_caja: a.real(o, "m_height").unwrap_or(0.0),
        ancho: a.real(o, "m_lineWidth").unwrap_or(0.0),
        tipo: id_pos(a.id(o, "m_attrId")),
        alineacion: alineacion_de(flags),
        vertical: vertical_de(flags),
        partes,
    })
}

fn cota_de(a: &Acceso<'_>, id: u32, vista: u32, clase: &str) -> Option<Cota> {
    let que = match clase {
        "LinearDimString" => ClaseCota::Lineal,
        "RadialDim" => ClaseCota::Radial,
        "AngularDim" => ClaseCota::Angular,
        "ArcLengthDim" => ClaseCota::LongitudDeArco,
        "SpotElevation" => ClaseCota::Elevacion,
        _ => return None,
    };
    let puntos: Vec<V3> = a
        .lista(0, "m_refPnts")
        .iter()
        .filter_map(|v| tres(v.como_lista().iter().filter_map(Valor::como_real).collect()))
        .collect();
    let tramos: Vec<TramoCota> = a
        .lista(0, "m_ArrSegInfo")
        .iter()
        .filter_map(|v| match v {
            Valor::Objeto(s) => {
                let valor = a
                    .lista(*s, "m_values")
                    .first()
                    .and_then(|x| match x {
                        Valor::Objeto(d) => a.real(*d, "m_value"),
                        _ => None,
                    })
                    .or_else(|| a.real(*s, "m_lockedValue"))?;
                Some(TramoCota {
                    origen: tres(a.reales(*s, "m_origin"))?,
                    valor,
                })
            }
            _ => None,
        })
        .collect();
    if tramos.is_empty() {
        return None;
    }
    let linea = a.sub(0, "m_pDimLine").and_then(|l| {
        Some((
            tres(a.reales(l, "m_origin"))?,
            tres(a.reales(l, "m_dirVec"))?,
        ))
    });
    let arco = a.sub(0, "m_pDimArc");
    let centro =
        tres(a.reales(0, "m_center")).or_else(|| arco.and_then(|c| tres(a.reales(c, "m_center"))));
    Some(Cota {
        id,
        vista,
        clase: que,
        estilo: id_pos(a.id(0, "m_styleSymbolId")),
        puntos,
        tramos,
        linea,
        centro,
        radio: arco.and_then(|c| a.real(c, "m_radius")),
        normal: tres(a.reales(0, "m_planeNormal")),
        quiebro: tres(a.reales(0, "m_bendOrPosPtOffset")),
        tramo_horizontal: a.real(0, "m_horizLeaderLength"),
    })
}

/// Lo que un cuerpo aporta a las anotaciones. `vista` es la vista duena
/// (`m_ownerViewId` de su cabecera), si la tiene.
pub fn de_elemento(
    a: &Acceso<'_>,
    id: u32,
    clase: &str,
    vista: Option<u32>,
    out: &mut Anotaciones,
) {
    match clase {
        "TextNote" => {
            let Some(vista) = vista else { return };
            let texto = a
                .sub(0, "m_oSavedRtfData")
                .map(|r| rtf_a_texto(&bytes_de(a.campo(r, "m_arrRtfStream"))))
                .unwrap_or_default();
            let Some(origen) = tres(a.reales(0, "m_orig")) else {
                return;
            };
            if texto.trim().is_empty() {
                return;
            }
            let flechas = a
                .lista(0, "m_leaders")
                .iter()
                .filter_map(|v| match v {
                    Valor::Objeto(l) => Some(Flecha {
                        punta: tres(a.reales(*l, "m_end"))?,
                        codo: tres(a.reales(*l, "m_elbow"))?,
                        ancla: tres(a.reales(*l, "m_anchor"))?,
                    }),
                    _ => None,
                })
                .collect();
            out.notas.push(Nota {
                id,
                vista,
                texto,
                origen,
                base: tres(a.reales(0, "m_baseVec")).unwrap_or([1.0, 0.0, 0.0]),
                arriba: tres(a.reales(0, "m_upVec")).unwrap_or([0.0, 1.0, 0.0]),
                ancho: a.real(0, "m_lineWidth").unwrap_or(0.0),
                tipo: id_pos(a.id(0, "m_attrId")),
                alineacion: alineacion_de(a.entero(0, "m_flags").unwrap_or(0)),
                flechas,
            });
        }
        "LinearDimString" | "RadialDim" | "AngularDim" | "ArcLengthDim" | "SpotElevation" => {
            // Las cotas de un croquis no son de ninguna vista: no se dibujan.
            if let Some(vista) = vista
                && let Some(c) = cota_de(a, id, vista, clase)
            {
                out.cotas.push(c);
            }
        }
        "IndependentTag" | "RoomTag" | "SpaceTag" | "AreaTag" => {
            let Some(vista) = vista else { return };
            let Some(celda) = a.sub(0, "m_oTagOrientationCell") else {
                return;
            };
            let Some(cabeza) = tres(a.reales(celda, "m_headLocation")) else {
                return;
            };
            let de_habitacion = clase != "IndependentTag";
            let etiquetado = if de_habitacion {
                a.sub(0, "m_taggedRoomElemId")
                    .and_then(|r| id_pos(a.id(r, "m_linkInstOrHostId")))
            } else {
                a.sub(0, "m_taggedEntitiesCell").and_then(|c| {
                    a.lista(c, "m_taggedEntities").iter().find_map(|v| match v {
                        Valor::Objeto(t) => a
                            .sub(*t, "m_taggedId")
                            .and_then(|r| id_pos(a.id(r, "m_linkInstOrHostId"))),
                        _ => None,
                    })
                })
            };
            out.etiquetas.push(Etiqueta {
                id,
                vista,
                simbolo: id_pos(a.id(0, "m_symbolId")),
                cabeza,
                giro: a.real(celda, "m_rotationAngle").unwrap_or(0.0),
                orientacion: a.entero(celda, "m_orientation").unwrap_or(0),
                etiquetado,
                de_habitacion,
                flecha: None,
            });
        }
        "ScheduleInstance" => {
            if let (Some(hoja), Some(tabla), Some(origen)) = (
                vista,
                id_pos(a.id(0, "m_scheduleId")),
                xyz(a, 0, "origin_XYZ"),
            ) {
                out.tablas_en_hojas.push(TablaEnHoja {
                    id,
                    hoja,
                    tabla,
                    origen,
                });
            }
        }
        "FontElem" => {
            if let (Some(de), Some(f)) = (id_pos(a.id(0, "m_ownerId")), a.sub(0, "m_pFont"))
                && let Some(alto) = a.real(f, "m_size").filter(|x| x.is_finite() && *x > 0.0)
            {
                out.letras.push(Letra {
                    de,
                    nombre: a.cadena(f, "m_name").unwrap_or_default().to_string(),
                    alto,
                });
            }
        }
        "Section" => {
            let c = a.lista(0, "m_frontCut");
            if let (Some(vista), 2) = (id_pos(a.id(0, "m_dbViewId")), c.len()) {
                let p = |k: usize| {
                    tres(
                        c[k].como_lista()
                            .iter()
                            .filter_map(Valor::como_real)
                            .collect(),
                    )
                };
                if let (Some(pa), Some(pb)) = (p(0), p(1)) {
                    out.marcas.push(MarcaDeSeccion {
                        id,
                        vista,
                        a: pa,
                        b: pb,
                    });
                }
            }
        }
        "UnitsElem" => {
            let Some(u) = a.sub(0, "m_units") else { return };
            for v in a.lista(u, "m_formatOptionsMap") {
                let Valor::Objeto(par) = v else { continue };
                let (Some(k), Some(f)) = (a.sub(*par, "first"), a.sub(*par, "second")) else {
                    continue;
                };
                let especie = a.cadena(k, "m_typeId").unwrap_or_default();
                let especie = especie
                    .rsplit(':')
                    .next()
                    .unwrap_or(especie)
                    .split('-')
                    .next()
                    .unwrap_or(especie);
                let destino = match especie {
                    "length" => &mut out.longitud,
                    "area" => &mut out.area,
                    "angle" => &mut out.angulo,
                    _ => continue,
                };
                *destino = formato_propio(a, f);
            }
        }
        "DimensionStyle" => {
            if let Some(f) = a
                .sub(0, "m_oLinFormatOptions")
                .and_then(|f| formato_de(a, f))
            {
                out.formatos_de_cota.push((id, f));
            }
        }
        _ => {}
    }
    // Los rotulos de un simbolo (una etiqueta, un cajetin).
    if clase != "FamilySymbol" {
        return;
    }
    let rotulos: Vec<Rotulo> = a
        .lista(0, "m_tagNoteData")
        .iter()
        .filter_map(|v| match v {
            Valor::Objeto(t) => rotulo_de(a, *t),
            _ => None,
        })
        .collect();
    if !rotulos.is_empty() {
        out.rotulos.push((id, rotulos));
    }
}
