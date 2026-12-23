//! **Que se le pide a la IA** (`Esquema.kt`): las propiedades que puede
//! rellenar y las indicaciones para el modelo. Las indicaciones son
//! instrucciones para el modelo, no textos de pantalla: van en espanol en
//! todos los idiomas (como en Android) y piden conservar el idioma del
//! documento en los valores.

use std::collections::BTreeSet;
use std::fmt::Write;

use crate::fecha::Dia;
use crate::formateador::Formateador;
use crate::modelo::*;

use super::TitulosDeRelacion;

/// **Las propiedades que la IA puede rellenar.** Quedan fuera las
/// calculadas y el ID, ARCHIVOS (ahi va el origen), RELACION salvo que haya
/// como buscar la fila por su titulo, y las ocultas y borradas.
pub struct EsquemaParaIa;

impl EsquemaParaIa {
    pub fn campos(base: &Base, con_relaciones: bool, destinos: &[IdBase]) -> Vec<Propiedad> {
        base.vivas()
            .into_iter()
            .filter(|p| {
                !p.oculta
                    && !p.tipo.es_de_solo_lectura()
                    && p.tipo != TipoProp::Archivos
                    && (p.tipo != TipoProp::Relacion
                        || con_relaciones
                        || matches!(&p.config, ConfigProp::Relacion { destino, .. } if destinos.contains(destino)))
            })
            .cloned()
            .collect()
    }

    /// La propiedad ARCHIVOS donde se enlaza el origen: la primera viva y
    /// visible que admita varios, o la primera.
    pub fn propiedad_de_origen(base: &Base) -> Option<Propiedad> {
        let archivos: Vec<&Propiedad> = base
            .vivas()
            .into_iter()
            .filter(|p| p.tipo == TipoProp::Archivos && !p.oculta)
            .collect();
        archivos
            .iter()
            .find(|p| !matches!(p.config, ConfigProp::Archivos { varios: false, .. }))
            .or(archivos.first())
            .map(|p| (*p).clone())
    }
}

/// Que se le pide: filas nuevas, o rellenar las vacias de unas filas.
#[derive(Clone, Debug, PartialEq)]
pub enum ModoIa {
    Crear,
    Rellenar(Vec<Fila>),
}

/// **Las indicaciones para el modelo**: JSON segun el esquema, con las
/// claves de los ids de las propiedades.
pub struct Indicaciones;

impl Indicaciones {
    pub const MAX_FILAS: usize = 200;
    /// Lo que se manda de una fila existente al rellenar, como mucho.
    pub const LARGO_POR_FILA: usize = 1_500;

    pub fn sistema(
        base: &Base,
        campos: &[Propiedad],
        modo: &ModoIa,
        hoy: Dia,
        relaciones: &TitulosDeRelacion,
    ) -> String {
        let mut s = String::new();
        let nombre = if base.nombre.trim().is_empty() {
            "sin nombre"
        } else {
            &base.nombre
        };
        let _ = writeln!(
            s,
            "Eres un extractor de datos para la colección «{nombre}» de PinDesk (una base de datos tipo Notion)."
        );
        match modo {
            ModoIa::Crear => s.push_str("Lee el documento que te da el usuario (una foto, un PDF o unos mensajes) y conviértelo en filas de la colección: una fila por elemento (un acuerdo de un acta, una partida de una medición, un plano de un listado…).\n"),
            ModoIa::Rellenar(_) => s.push_str("Te doy unas filas que ya existen. Rellena SOLO sus propiedades vacías con lo que se deduzca de su título, de su contenido y del documento adjunto, si lo hay. No cambies lo que ya tiene valor.\n"),
        }
        s.push('\n');
        s.push_str("Contesta ÚNICAMENTE con un objeto JSON válido, sin texto antes ni después y sin bloques de código, con esta forma:\n");
        if matches!(modo, ModoIa::Rellenar(_)) {
            s.push_str("{\"filas\":[{\"_fila\":\"<id de la fila>\", \"<clave>\": <valor>, …}]}\n");
        } else {
            s.push_str("{\"filas\":[{\"<clave>\": <valor>, …}]}\n");
        }
        s.push('\n');
        s.push_str("Propiedades (clave · nombre · tipo · cómo escribir el valor):\n");
        for p in campos {
            let nombre = if p.nombre.trim().is_empty() {
                "(sin nombre)"
            } else {
                &p.nombre
            };
            let nota = p
                .descripcion
                .as_deref()
                .filter(|d| !d.trim().is_empty())
                .map(|d| format!(" · nota: {}", d.chars().take(200).collect::<String>()))
                .unwrap_or_default();
            let _ = writeln!(
                s,
                "- {} · {} · {}{}",
                p.id.as_str(),
                nombre,
                Self::descripcion(p, relaciones),
                nota
            );
        }
        s.push('\n');
        s.push_str("Reglas:\n");
        s.push_str("- Usa solo esas claves. Si un dato no aparece en el documento, omite la clave (no inventes nada).\n");
        s.push_str("- Para las selecciones usa exactamente uno de los nombres de opción indicados; si ninguno encaja, omite la clave.\n");
        let _ = writeln!(
            s,
            "- Fechas en formato AAAA-MM-DD (o AAAA-MM-DDTHH:MM si hay hora). Hoy es {hoy}. Si el documento dice «el viernes» o «en dos semanas», calcula la fecha."
        );
        s.push_str(
            "- Números como número JSON con punto decimal, sin unidades ni separadores de miles.\n",
        );
        s.push_str("- Los textos en el idioma del documento, tal cual, sin resumir de más.\n");
        let _ = writeln!(s, "- Como mucho {} filas.", Self::MAX_FILAS);
        s
    }

    pub fn usuario(
        base: &Base,
        campos: &[Propiedad],
        modo: &ModoIa,
        texto_del_origen: Option<&str>,
        formateador: &Formateador,
        hoy: Dia,
    ) -> String {
        let mut s = String::new();
        if let ModoIa::Rellenar(filas) = modo {
            s.push_str("Filas que rellenar:\n");
            for f in filas.iter().take(Self::MAX_FILAS) {
                let mut o: Vec<(String, String)> = vec![("_fila".into(), f.id.as_str().into())];
                for p in base.vivas() {
                    let Some(v) = f.valores.get(&p.id) else {
                        continue;
                    };
                    if p.tipo.es_de_solo_lectura() || p.tipo == TipoProp::Archivos {
                        continue;
                    }
                    o.push((
                        p.id.as_str().into(),
                        formateador.valor(p, Some(v), &hoy, &|_| None),
                    ));
                }
                let cuerpo: String = Self::texto_del_cuerpo(f)
                    .chars()
                    .take(Self::LARGO_POR_FILA)
                    .collect();
                if !cuerpo.trim().is_empty() {
                    o.push(("_contenido".into(), cuerpo));
                }
                let partes: Vec<String> = o
                    .iter()
                    .map(|(k, v)| format!("\"{}\": \"{}\"", escapar(k), escapar(v)))
                    .collect();
                let _ = writeln!(s, "{{{}}}", partes.join(", "));
            }
            let vacias: Vec<&str> = campos.iter().map(|p| p.id.as_str()).collect();
            let _ = writeln!(s, "Claves que puedes rellenar: {}", vacias.join(", "));
            s.push('\n');
        }
        match texto_del_origen.filter(|t| !t.trim().is_empty()) {
            Some(t) => {
                s.push_str(if matches!(modo, ModoIa::Rellenar(_)) {
                    "Documento adjunto:\n"
                } else {
                    "Documento:\n"
                });
                s.push_str("<<<\n");
                s.push_str(t.trim());
                s.push_str("\n>>>\n");
            }
            None if *modo == ModoIa::Crear => {
                s.push_str("El documento va adjunto (imagen o PDF).\n")
            }
            None => {}
        }
        s
    }

    /// Como se describe cada tipo al modelo (con las opciones, en su orden).
    pub fn descripcion(p: &Propiedad, relaciones: &TitulosDeRelacion) -> String {
        match p.tipo {
            TipoProp::Titulo => {
                "título (texto corto de una línea; obligatorio en cada fila nueva)".into()
            }
            TipoProp::Texto => "texto".into(),
            TipoProp::Numero => match &p.config {
                ConfigProp::Numero {
                    formato,
                    unidad,
                    moneda,
                    ..
                } => match formato {
                    FormatoNumero::Porcentaje => {
                        "número (porcentaje como fracción: 25 % = 0.25)".into()
                    }
                    FormatoNumero::Moneda => format!(
                        "número (importe{}, sin el símbolo)",
                        moneda
                            .as_deref()
                            .map(|m| format!(" en {m}"))
                            .unwrap_or_default()
                    ),
                    FormatoNumero::Unidad => format!(
                        "número{}",
                        unidad
                            .as_deref()
                            .map(|u| format!(" (en {u}, sin escribir la unidad)"))
                            .unwrap_or_default()
                    ),
                    FormatoNumero::Entero => "número entero".into(),
                    FormatoNumero::Decimal => "número".into(),
                },
                _ => "número".into(),
            },
            TipoProp::Seleccion => format!("selección, una de: {}", opciones(p)),
            TipoProp::Estado => format!("estado, uno de: {}", opciones(p)),
            TipoProp::Multi => format!("varias, lista JSON de nombres entre: {}", opciones(p)),
            TipoProp::Fecha => {
                let (con_hora, rango) = match &p.config {
                    ConfigProp::Fecha {
                        con_hora, rango, ..
                    } => (*con_hora, *rango),
                    _ => (false, false),
                };
                let mut d = if con_hora {
                    "fecha (AAAA-MM-DD o AAAA-MM-DDTHH:MM)".to_string()
                } else {
                    "fecha (AAAA-MM-DD)".to_string()
                };
                if rango {
                    d.push_str("; si es un plazo con inicio y fin: {\"inicio\":…,\"fin\":…}");
                }
                d
            }
            TipoProp::Persona => {
                if matches!(p.config, ConfigProp::Persona { varias: true }) {
                    "personas, lista JSON de nombres".into()
                } else {
                    "persona, un nombre".into()
                }
            }
            TipoProp::Casilla => "casilla, true o false".into(),
            TipoProp::Url => "dirección web".into(),
            TipoProp::Correo => "correo electrónico".into(),
            TipoProp::Telefono => "teléfono".into(),
            TipoProp::Lugar => "lugar (nombre o dirección; si se conocen las coordenadas, detrás y entre paréntesis: «Nombre (40.416800, -3.703800)»)".into(),
            TipoProp::Relacion => {
                let (varias, titulos) = match &p.config {
                    ConfigProp::Relacion {
                        destino, varias, ..
                    } => (
                        *varias,
                        relaciones.titulos(destino, TitulosDeRelacion::MAX_EN_INDICACIONES),
                    ),
                    _ => (true, Vec::new()),
                };
                let mut d = if !varias {
                    "relación, una lista JSON con el título de UNA fila".to_string()
                } else {
                    "relación, lista JSON de títulos de filas".to_string()
                };
                if titulos.is_empty() {
                    d.push_str(" de otra colección");
                } else {
                    let l: Vec<String> = titulos.iter().map(|t| format!("«{t}»")).collect();
                    d.push_str(", exactamente entre: ");
                    d.push_str(&l.join(", "));
                }
                d
            }
            _ => "texto".into(),
        }
    }

    /// El texto del cuerpo de una fila (sus bloques de texto).
    pub fn texto_del_cuerpo(f: &Fila) -> String {
        let mut cuerpo: Vec<&Bloque> = f.cuerpo.iter().collect();
        cuerpo.sort_by(|a, b| a.orden.cmp(&b.orden));
        cuerpo
            .iter()
            .filter_map(|b| match &b.clase {
                ClaseBloque::Texto { md, .. } if !md.trim().is_empty() => Some(md.as_str()),
                _ => None,
            })
            .collect::<Vec<_>>()
            .join("\n")
    }

    /// Las claves de las propiedades vacias de `f` entre `campos`.
    pub fn vacias(f: &Fila, campos: &[Propiedad]) -> BTreeSet<IdProp> {
        campos
            .iter()
            .filter(|p| !f.valores.contains_key(&p.id))
            .map(|p| p.id.clone())
            .collect()
    }
}

fn opciones(p: &Propiedad) -> String {
    let l: Vec<String> = p
        .config
        .opciones()
        .map(|o| {
            o.vivas()
                .iter()
                .map(|x| format!("«{}»", x.nombre))
                .collect()
        })
        .unwrap_or_default();
    if l.is_empty() {
        "(ninguna)".into()
    } else {
        l.join(", ")
    }
}

fn escapar(s: &str) -> String {
    s.replace('\\', "\\\\")
        .replace('"', "\\\"")
        .replace('\n', "\\n")
}
