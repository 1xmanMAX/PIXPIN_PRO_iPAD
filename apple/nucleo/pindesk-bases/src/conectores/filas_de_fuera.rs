//! **Filas que vienen de fuera de la coleccion** (`FilasDeFuera.kt`): un
//! mensaje del chat (§8.2, «convertir un mensaje en fila»), lo que se suelta
//! en la ventana o se pega del portapapeles (en Android, «Compartir», §8.5)
//! y **convertir en coleccion** lo que ya existe (tareas, tablas del chat;
//! decision 8: se copia y el original se queda).
//!
//! Puro: devuelve la `Operacion::CrearFila` (o la tabla y el plan para el
//! [`Importador`](super::importador::Importador)) y la interfaz la aplica
//! con el repositorio, asi entra en deshacer.

use std::collections::BTreeMap;

use crate::fecha::{Dia, Hora, Instante};
use crate::modelo::*;
use crate::orden;
use crate::repositorio::{Azar, InstantaneaFilas};
use crate::servicios::Operacion;

use super::TablaImportada;
use super::detector_de_tipos;
use super::exportadores::{Alcance, TextoDeCelda};
use super::importador::{Destino, PlanDeImportacion, TablaLeida};
use super::lector_csv::Tablas;
use super::lector_de_celdas::OrdenFecha;
use super::{en_blanco, id_al_azar, largo};

/// Un mensaje del chat, en lo que importa para hacer una fila con el.
/// `uid`: el del mensaje **ya en el chat de la coleccion** (la interfaz
/// copia antes el adjunto si venia de otro chat); `modo`: como se pinta su
/// bloque si la coleccion no tiene propiedad ARCHIVOS (`None` = solo texto).
#[derive(Clone, Debug, PartialEq)]
pub struct MensajeParaFila {
    pub uid: Option<String>,
    pub texto: String,
    pub nombre: String,
    pub modo: Option<ModoMedio>,
}

/// Lo de fuera que no es del modelo: hoy, ahora y quien soy (para las
/// plantillas), y el azar de los ids de bloque.
pub struct Contexto<'a> {
    pub hoy: Dia,
    pub ahora: Hora,
    pub yo: Option<RefPersona>,
    pub azar: &'a mut Azar,
}

pub struct FilasDeFuera;

impl FilasDeFuera {
    pub const LARGO_TITULO: usize = 80;

    /// La fila de un mensaje (§8.2): su texto como titulo (los primeros 80
    /// caracteres de la nota o el nombre del archivo), el resto del texto al
    /// cuerpo y el mensaje en la primera propiedad ARCHIVOS de la coleccion
    /// o, si no tiene, en un bloque del cuerpo.
    pub fn de_mensaje(
        base: &Base,
        m: &MensajeParaFila,
        plantilla: Option<&Plantilla>,
        cx: &mut Contexto,
    ) -> Operacion {
        Self::de_varios(
            base,
            &m.texto,
            &m.nombre,
            std::slice::from_ref(m),
            plantilla,
            cx,
            None,
        )
    }

    /// Lo soltado o pegado (en Android, lo compartido): el texto va al
    /// titulo (su primera linea, hasta 80 caracteres) y al cuerpo; los
    /// archivos (ya guardados como mensajes del chat de la coleccion) a
    /// ARCHIVOS o al cuerpo. `asunto`, si lo hay, manda como titulo.
    pub fn de_compartido(
        base: &Base,
        texto: &str,
        asunto: &str,
        archivos: &[MensajeParaFila],
        plantilla: Option<&Plantilla>,
        cx: &mut Contexto,
    ) -> Operacion {
        let titulo = if asunto.trim().is_empty() {
            texto
        } else {
            asunto.trim()
        };
        let resto = (!en_blanco(asunto)).then_some(texto);
        let nombre = archivos.first().map(|a| a.nombre.as_str()).unwrap_or("");
        Self::de_varios(base, titulo, nombre, archivos, plantilla, cx, resto)
    }

    fn de_varios(
        base: &Base,
        texto: &str,
        nombre: &str,
        adjuntos: &[MensajeParaFila],
        plantilla: Option<&Plantilla>,
        cx: &mut Contexto,
        cuerpo_aparte: Option<&str>,
    ) -> Operacion {
        let mut valores = plantilla
            .map(|p| Self::valores_de_plantilla(p, &cx.hoy, &cx.ahora, cx.yo.as_ref()))
            .unwrap_or_default();
        let (titulo, sobra) = Self::partir_titulo(if en_blanco(texto) { nombre } else { texto });
        if let Some(p) = base.titulo()
            && !titulo.is_empty()
        {
            valores.insert(p.id.clone(), Valor::Texto(titulo));
        }
        let mut cuerpo: Vec<Bloque> = plantilla.map(|p| p.cuerpo.clone()).unwrap_or_default();
        let mut orden_ultimo = cuerpo.iter().map(|b| b.orden.clone()).max();
        let nuevo = |clase: ClaseBloque, azar: &mut Azar, orden_ultimo: &mut Option<Orden>| {
            let o = orden::despues(orden_ultimo.as_ref());
            *orden_ultimo = Some(o.clone());
            Bloque {
                id: IdBloque::new(id_al_azar(azar, 8)),
                orden: o,
                sangria: 0,
                clase,
                resto: None,
            }
        };
        let texto_cuerpo = cuerpo_aparte.map(str::to_string).or(sobra);
        if let Some(t) = texto_cuerpo.filter(|t| !en_blanco(t)) {
            for parrafo in partir_parrafos(t.trim()) {
                cuerpo.push(nuevo(
                    ClaseBloque::Texto {
                        estilo: EstiloTexto::Parrafo,
                        md: parrafo.trim().to_string(),
                        hecha: None,
                    },
                    cx.azar,
                    &mut orden_ultimo,
                ));
            }
        }
        let con_archivo: Vec<&MensajeParaFila> = adjuntos
            .iter()
            .filter(|a| a.uid.is_some() && a.modo.is_some())
            .collect();
        let archivos = base
            .vivas()
            .into_iter()
            .find(|p| p.tipo == TipoProp::Archivos);
        if !con_archivo.is_empty() {
            if let Some(a) = archivos {
                let mut previos = match valores.get(&a.id) {
                    Some(Valor::Archivos(v)) => v.clone(),
                    _ => Vec::new(),
                };
                previos.extend(
                    con_archivo
                        .iter()
                        .map(|m| RefArchivo::mensaje(m.uid.clone().expect("uid"))),
                );
                valores.insert(a.id.clone(), Valor::Archivos(previos));
            } else {
                for m in con_archivo {
                    cuerpo.push(nuevo(
                        ClaseBloque::Medio {
                            msg: m.uid.clone().expect("uid"),
                            modo: m.modo.expect("modo"),
                            pagina: None,
                            pie: None,
                        },
                        cx.azar,
                        &mut orden_ultimo,
                    ));
                }
            }
        }
        Operacion::CrearFila {
            base: base.id.clone(),
            valores,
            cuerpo,
            plantilla: plantilla.map(|p| p.id.clone()),
            id: None,
            marca: None,
            padre: None,
        }
    }

    /// Titulo (primera linea, ≤ 80 caracteres, cortado en un espacio si se
    /// puede) y lo que sobra para el cuerpo.
    pub fn partir_titulo(texto: &str) -> (String, Option<String>) {
        let t = texto.replace("\r\n", "\n");
        let t = t.trim();
        if t.is_empty() {
            return (String::new(), None);
        }
        let (primera, resto) = match t.split_once('\n') {
            Some((a, b)) => (a.trim(), Some(b)),
            None => (t, None),
        };
        if largo(primera) <= Self::LARGO_TITULO {
            let sobra = resto
                .map(str::trim)
                .filter(|r| !r.is_empty())
                .map(str::to_string);
            return (primera.to_string(), sobra);
        }
        let c: Vec<char> = primera.chars().collect();
        let tope = Self::LARGO_TITULO.min(c.len());
        let corte = c[..=tope.min(c.len() - 1)]
            .iter()
            .rposition(|&x| x == ' ')
            .filter(|&i| i > Self::LARGO_TITULO / 2)
            .unwrap_or(tope);
        let titulo: String = c[..corte].iter().collect();
        (format!("{}…", titulo.trim_end()), Some(t.to_string()))
    }

    /// Los valores que pone una plantilla (§10.3): fijos, hoy, ahora, yo.
    pub fn valores_de_plantilla(
        p: &Plantilla,
        hoy: &Dia,
        ahora: &Hora,
        yo: Option<&RefPersona>,
    ) -> BTreeMap<IdProp, Valor> {
        p.valores
            .iter()
            .filter_map(|(prop, v)| {
                let x = match v {
                    ValorPlantilla::Fijo(v) => v.clone(),
                    ValorPlantilla::Hoy => Valor::fecha(Instante::dia(*hoy)),
                    ValorPlantilla::Ahora => Valor::fecha(Instante::con_hora(
                        *hoy,
                        Hora::hm(ahora.hora, ahora.minuto),
                        None,
                    )),
                    ValorPlantilla::Yo => Valor::Personas(vec![yo?.clone()]),
                    ValorPlantilla::EstaPagina => return None,
                };
                Some((prop.clone(), x))
            })
            .collect()
    }
}

/// `split(Regex("\n{2,}"))`.
fn partir_parrafos(t: &str) -> Vec<String> {
    let mut r = Vec::new();
    let mut actual = String::new();
    let c: Vec<char> = t.chars().collect();
    let mut i = 0;
    while i < c.len() {
        if c[i] == '\n' && c.get(i + 1) == Some(&'\n') {
            r.push(std::mem::take(&mut actual));
            while i < c.len() && c[i] == '\n' {
                i += 1;
            }
            continue;
        }
        actual.push(c[i]);
        i += 1;
    }
    r.push(actual);
    r
}

/// Una tarea de una lista (`TodasLasTareas.Fila`), para «Convertir lista en
/// coleccion» (§8.2).
#[derive(Clone, Debug, PartialEq)]
pub struct TareaParaFila {
    pub lista: String,
    pub texto: String,
    pub hecha: bool,
    pub hora: Option<Instante>,
    pub etiquetas: Vec<String>,
}

/// Los nombres de las cinco propiedades de tareas, ya traducidos.
#[derive(Clone, Debug, PartialEq)]
pub struct NombresDeTareas {
    pub titulo: String,
    pub hecha: String,
    pub lista: String,
    pub hora: String,
    pub etiquetas: String,
}

/// **Convertir en coleccion** lo que ya existe. Todo pasa por el importador
/// con los tipos fijados, para que se comporte igual que una importacion.
pub struct ConvertirEnColeccion;

impl ConvertirEnColeccion {
    /// Tareas → coleccion con Titulo, Hecha, Lista, Hora y Etiquetas.
    pub fn de_tareas(
        tareas: &[TareaParaFila],
        n: &NombresDeTareas,
        nombre_base: &str,
    ) -> (TablaLeida, PlanDeImportacion) {
        let cab = vec![
            n.titulo.clone(),
            n.hecha.clone(),
            n.lista.clone(),
            n.hora.clone(),
            n.etiquetas.clone(),
        ];
        let textos = TextoDeCelda::new('.');
        let filas: Vec<Vec<String>> = tareas
            .iter()
            .map(|t| {
                vec![
                    t.texto.clone(),
                    t.hecha.to_string(),
                    t.lista.clone(),
                    t.hora.as_ref().map(|h| textos.fecha(h)).unwrap_or_default(),
                    t.etiquetas.join(", "),
                ]
            })
            .collect();
        let tipos = vec![
            TipoProp::Titulo,
            TipoProp::Casilla,
            TipoProp::Seleccion,
            TipoProp::Fecha,
            TipoProp::Multi,
        ];
        Self::plan(cab, filas, tipos, "tareas", '.', nombre_base)
    }

    /// Una tabla del chat (sus valores ya calculados, fila a fila) →
    /// coleccion: la fila 1 son las propiedades, con los tipos que sugiere el
    /// conector. Las filas y columnas vacias de los bordes no cuentan.
    pub fn de_tabla(
        valores: &[Vec<String>],
        nombre_base: &str,
        decimal: char,
    ) -> (TablaLeida, PlanDeImportacion) {
        let recortada = Self::recortar(valores);
        let ancho = recortada.iter().map(Vec::len).max().unwrap_or(0);
        let cab = Tablas::cabeceras_limpias(
            &(0..ancho)
                .map(|i| {
                    recortada
                        .first()
                        .and_then(|f| f.get(i))
                        .cloned()
                        .unwrap_or_default()
                })
                .collect::<Vec<_>>(),
        );
        let filas: Vec<Vec<String>> = recortada
            .iter()
            .skip(1)
            .map(|f| {
                (0..ancho)
                    .map(|i| f.get(i).cloned().unwrap_or_default())
                    .collect::<Vec<_>>()
            })
            .filter(|f| f.iter().any(|c| !en_blanco(c)))
            .collect();
        let tipos = detector_de_tipos::sugerir(&cab, &filas, decimal, OrdenFecha::DiaMes);
        Self::plan(cab, filas, tipos, "tabla", decimal, nombre_base)
    }

    fn plan(
        cab: Vec<String>,
        filas: Vec<Vec<String>>,
        tipos: Vec<TipoProp>,
        origen: &str,
        decimal: char,
        nombre_base: &str,
    ) -> (TablaLeida, PlanDeImportacion) {
        let destinos = cab
            .iter()
            .zip(&tipos)
            .map(|(c, t)| Destino::Nueva {
                nombre: c.clone(),
                tipo: *t,
            })
            .collect();
        let leida = TablaLeida::nueva(
            TablaImportada {
                cabeceras: cab,
                filas,
                tipos_sugeridos: tipos,
            },
            origen,
        )
        .con_decimal(decimal);
        (
            leida,
            PlanDeImportacion {
                destinos,
                clave: None,
                nombre_base: nombre_base.into(),
            },
        )
    }

    /// Quita las filas y columnas vacias de los bordes.
    pub fn recortar(v: &[Vec<String>]) -> Vec<Vec<String>> {
        let vacia = |f: &Vec<String>| f.iter().all(|c| en_blanco(c));
        let ini = v.iter().position(|f| !vacia(f));
        let fin = v.iter().rposition(|f| !vacia(f));
        let (Some(ini), Some(fin)) = (ini, fin) else {
            return Vec::new();
        };
        let filas = &v[ini..=fin];
        let ancho = filas.iter().map(Vec::len).max().unwrap_or(0);
        let usada = |c: usize| {
            filas
                .iter()
                .any(|f| f.get(c).is_some_and(|x| !en_blanco(x)))
        };
        let Some(primera) = (0..ancho).find(|&c| usada(c)) else {
            return Vec::new();
        };
        let ultima = (0..ancho).rev().find(|&c| usada(c)).unwrap_or(primera);
        filas
            .iter()
            .map(|f| {
                (primera..=ultima)
                    .map(|i| f.get(i).cloned().unwrap_or_default())
                    .collect()
            })
            .collect()
    }

    /// Coleccion → valores de una tabla del chat («Exportar a tabla del
    /// chat»): cabecera y filas, como texto.
    pub fn a_tabla(
        base: &Base,
        alcance: &Alcance,
        filas: &InstantaneaFilas,
        textos: &TextoDeCelda,
    ) -> Vec<Vec<String>> {
        let ps: Vec<&Propiedad> = alcance
            .columnas
            .iter()
            .filter_map(|c| base.propiedad(c))
            .collect();
        let mut r = vec![ps.iter().map(|p| p.nombre.clone()).collect::<Vec<_>>()];
        r.extend(
            alcance
                .filas
                .iter()
                .filter_map(|id| filas.fila(id))
                .map(|f| ps.iter().map(|p| textos.de(f, p)).collect()),
        );
        r
    }
}
