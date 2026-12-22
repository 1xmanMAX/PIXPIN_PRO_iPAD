//! **Las colecciones y lo que ya hay en PinDesk Windows** (PT9; porte de
//! `bases/conectores/ConectoresAndroid.kt` y
//! `bases/sistema/FuenteDelSistemaAndroid.kt` de Android, 231537ab3b).
//!
//! - [`leer`]: un archivo cualquiera hecho tabla para el importador de
//!   `pindesk_bases::conectores`. CSV, Markdown y JSON los lee el crate de
//!   colecciones; los libros (XLSX, ODS) el lector de hojas de siempre
//!   ([`crate::importar_hojas`]) con sus formulas ya calculadas
//!   ([`valores`]).
//! - [`tabla_de`]: «Convertir tabla en coleccion» desde una tabla del chat.
//! - [`FuenteDelAlmacen`] y [`EscritorDelAlmacen`]: las colecciones del
//!   sistema leen los chats (el indice de proyectos y el `guardados.jsonl`
//!   de cada uno) y las listas de tareas, y escriben con las escrituras de
//!   siempre (`cuaderno::cambiar`, el indice).
//!
//! En Android el «Compartir» de otra app abre la importacion; aqui es
//! soltar el archivo o pegar, y quien lo recoge llama a [`leer`].

use std::path::{Path, PathBuf};

use pindesk_bases::conectores::importador::TablaLeida;
use pindesk_bases::conectores::lector_csv::{self, Tablas};
use pindesk_bases::conectores::{
    TablaImportada, detector_de_tipos, filas_de_fuera::ConvertirEnColeccion, formato_json,
    lector_de_celdas::OrdenFecha, lector_markdown, texto_de_archivo,
};
use pindesk_bases::fecha::{Dia, Hora, Instante};
use pindesk_bases::modelo::{IdFila, Valor};
use pindesk_bases::sistema::{
    BaseDelSistema, ChatDelSistema, EscritorDelSistema, FotoDelSistema, FuenteDelSistema,
    MensajeDelSistema, PropsDelSistema, TareaDelSistema,
};

use crate::almacen::{self, Indice};
use crate::cuaderno::{self, Clase, Cuaderno, Mensaje, Seccion};
use crate::formula::{self, Valor as ValorDeCelda};
use crate::tabla::{FormatoNumero, Ref, Tabla, ref_a};
use crate::{importar_hojas, mini, tabla, tareas_exportar};

// ─────────────────────────────── Leer archivos ───────────────────────────────

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Formato {
    Csv,
    Xlsx,
    Md,
    Json,
    Desconocido,
}

/// El formato por la extension y, si se sabe, el tipo MIME.
pub fn formato_de(nombre: &str, mime: Option<&str>) -> Formato {
    let ext = importar_hojas::extension(nombre);
    let mime = mime.unwrap_or("");
    if ["csv", "tsv", "tab", "txt"].contains(&ext.as_str())
        || mime.starts_with("text/csv")
        || mime == "text/tab-separated-values"
    {
        Formato::Csv
    } else if ["xlsx", "xlsm", "ods", "xlsb", "fods", "ots"].contains(&ext.as_str())
        || mime.contains("spreadsheetml")
        || mime == "application/vnd.oasis.opendocument.spreadsheet"
    {
        Formato::Xlsx
    } else if ext == "md" || ext == "markdown" || mime == "text/markdown" {
        Formato::Md
    } else if ext == "json" || mime == "application/json" {
        Formato::Json
    } else if mime.starts_with("text/") {
        Formato::Csv
    } else {
        Formato::Desconocido
    }
}

/// Lo que no se pudo leer. `Libro` trae el porque del lector de hojas.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum NoSeLee {
    Libro(importar_hojas::NoSeLee),
    /// Ni una tabla dentro (un Markdown sin tablas, un JSON que no es una
    /// lista de objetos).
    SinTabla,
}

/// Lee `bytes` segun su formato. `op`: separador, codificacion y cabecera de
/// un CSV; `hoja`: la hoja de un libro. El JSON propio de PinDesk sale con
/// [`TablaLeida::coleccion`] (se restaura entero).
pub fn leer(
    bytes: &[u8],
    nombre: &str,
    mime: Option<&str>,
    op: &lector_csv::Opciones,
    hoja: usize,
) -> Result<TablaLeida, NoSeLee> {
    match formato_de(nombre, mime) {
        Formato::Csv | Formato::Desconocido => {
            let l = lector_csv::leer_bytes(bytes, nombre, op);
            let mut t = TablaLeida::nueva(l.tabla, "csv");
            t.separador = Some(l.separador);
            t.codificacion = Some(l.codificacion);
            Ok(t)
        }
        Formato::Md => {
            let texto = texto_de_archivo::leer(bytes, None).texto;
            lector_markdown::leer_texto(&texto, op.con_cabecera)
                .map(|t| TablaLeida::nueva(t, "md"))
                .ok_or(NoSeLee::SinTabla)
        }
        Formato::Json => {
            let texto = texto_de_archivo::leer(bytes, None).texto;
            if let Some(c) = formato_json::leer(&texto) {
                let vivas = c.base.vivas();
                let t = TablaImportada {
                    cabeceras: vivas.iter().map(|p| p.nombre.clone()).collect(),
                    filas: Vec::new(),
                    tipos_sugeridos: vivas.iter().map(|p| p.tipo).collect(),
                };
                let mut leida = TablaLeida::nueva(t, "json");
                leida.coleccion = Some(c);
                return Ok(leida);
            }
            formato_json::tabla(&texto)
                .map(|t| TablaLeida::nueva(t, "json").con_decimal('.'))
                .ok_or(NoSeLee::SinTabla)
        }
        Formato::Xlsx => libro(bytes, nombre, op.con_cabecera, hoja),
    }
}

/// Un libro con el lector de la app: cada hoja, sus valores ya calculados;
/// la fila 1 de cabecera.
fn libro(
    bytes: &[u8],
    nombre: &str,
    con_cabecera: bool,
    hoja: usize,
) -> Result<TablaLeida, NoSeLee> {
    let hojas = importar_hojas::leer_bytes(bytes, nombre, nombre, 0).map_err(NoSeLee::Libro)?;
    if hojas.is_empty() {
        return Err(NoSeLee::Libro(importar_hojas::NoSeLee::SinHojas));
    }
    let i = hoja.min(hojas.len() - 1);
    let crudas = ConvertirEnColeccion::recortar(&valores(&hojas[i].tabla));
    let mut t = Tablas::de_filas(&crudas, con_cabecera);
    t.tipos_sugeridos = detector_de_tipos::sugerir(&t.cabeceras, &t.filas, '.', OrdenFecha::DiaMes);
    let mut leida = TablaLeida::nueva(t, "xlsx").con_decimal('.');
    leida.hojas = hojas.iter().map(|h| h.nombre.clone()).collect();
    leida.hoja = i;
    Ok(leida)
}

/// Los valores de una tabla, ya calculados: numeros con punto, sin miles y
/// con 15 cifras como mucho; fechas `dd/mm/aaaa`; VERDADERO/FALSO como
/// `true`/`false`; los errores, con su texto.
pub fn valores(t: &Tabla) -> Vec<Vec<String>> {
    let calculado = formula::evaluar_todo(t);
    let (columnas, filas) = t.tamano();
    (0..filas)
        .map(|f| {
            (0..columnas)
                .map(|c| {
                    let r = Ref {
                        columna: c,
                        fila: f,
                    };
                    let crudo = t.celda(r);
                    if crudo.is_empty() {
                        return String::new();
                    }
                    let clave = ref_a(r);
                    let fecha = t.estilos.get(&clave).and_then(|e| e.formato_numero())
                        == Some(FormatoNumero::Fecha);
                    match calculado.get(&clave) {
                        Some(ValorDeCelda::Numero(n)) if fecha => {
                            importar_hojas::texto_de_fecha(*n)
                        }
                        Some(ValorDeCelda::Numero(n)) => quince_cifras(*n),
                        Some(ValorDeCelda::Texto(s)) => s.clone(),
                        Some(ValorDeCelda::Logico(b)) => if *b { "true" } else { "false" }.into(),
                        Some(ValorDeCelda::Error(e)) => e.to_string(),
                        None => crudo.to_string(),
                    }
                })
                .collect()
        })
        .collect()
}

/// `BigDecimal(n).round(MathContext(15)).stripTrailingZeros().toPlainString()`.
pub fn quince_cifras(n: f64) -> String {
    if !n.is_finite() {
        return formula::general(n);
    }
    if n == 0.0 {
        return "0".into();
    }
    let e = format!("{n:.14e}");
    let Some((mantisa, exp)) = e.split_once('e') else {
        return formula::general(n);
    };
    let exp: i32 = exp.parse().unwrap_or(0);
    let negativo = mantisa.starts_with('-');
    let cifras: String = mantisa.chars().filter(|c| c.is_ascii_digit()).collect();
    let cifras = cifras.trim_end_matches('0');
    let cifras = if cifras.is_empty() { "0" } else { cifras };
    // Valor = 0.cifras × 10^(exp+1)
    let punto = exp + 1;
    let mut s = String::new();
    if punto <= 0 {
        s.push_str("0.");
        s.push_str(&"0".repeat((-punto) as usize));
        s.push_str(cifras);
    } else if punto as usize >= cifras.len() {
        s.push_str(cifras);
        s.push_str(&"0".repeat(punto as usize - cifras.len()));
    } else {
        s.push_str(&cifras[..punto as usize]);
        s.push('.');
        s.push_str(&cifras[punto as usize..]);
    }
    if negativo {
        s.insert(0, '-');
    }
    s
}

/// «Convertir tabla en coleccion»: los valores de la tabla del mensaje `m`,
/// listos para el importador; nada si no es una tabla del chat.
pub fn tabla_de(m: &Mensaje) -> Option<Vec<Vec<String>>> {
    if m.clase != Some(Clase::MiniApp) || m.miniapp.as_deref() != Some(tabla::MINIAPP) {
        return None;
    }
    Tabla::leer(&m.texto).ok().map(|t| valores(&t))
}

// ─────────────────────────── Colecciones del sistema ───────────────────────────

/// Si el chat es el de una coleccion: el unico predicado vive en
/// [`crate::almacen::es_chat_de_coleccion`].
pub use crate::almacen::es_chat_de_coleccion;

/// Si el mensaje es un documento de Colecciones (la base, una fila).
pub fn es_documento_de_coleccion(m: &Mensaje) -> bool {
    m.clase == Some(Clase::MiniApp) && matches!(m.miniapp.as_deref(), Some("basedatos" | "fila"))
}

/// **La fuente de verdad de las colecciones del sistema en el PC**: el
/// indice de proyectos (los chats) y el cuaderno de cada uno. La app llama a
/// `RepositorioDelSistema::refrescar` cuando cambian (lo mismo que ya hace
/// para repintar la lista de chats).
pub struct FuenteDelAlmacen {
    pub raiz: PathBuf,
}

impl FuenteDelAlmacen {
    pub fn new(raiz: impl Into<PathBuf>) -> Self {
        FuenteDelAlmacen { raiz: raiz.into() }
    }
}

fn id_de_chat(f: &almacen::Ficha) -> String {
    if f.es_guardados() {
        ChatDelSistema::GENERAL.into()
    } else {
        f.id.clone()
    }
}

/// La carpeta del chat `chat` (como lo nombran las colecciones del sistema).
fn carpeta_de(raiz: &Path, chat: &str) -> Option<PathBuf> {
    Indice::leer(raiz)
        .proyectos
        .iter()
        .find(|f| id_de_chat(f) == chat)
        .map(|f| almacen::carpeta(raiz, &f.id))
}

impl FuenteDelSistema for FuenteDelAlmacen {
    fn foto(&self) -> FotoDelSistema {
        let mut foto = FotoDelSistema::default();
        for f in Indice::leer(&self.raiz).proyectos {
            if es_chat_de_coleccion(&f.id) {
                // Lo subido a una base: solo para el Inbox.
                if let Ok(c) = Cuaderno::leer_de(&almacen::carpeta(&self.raiz, &f.id)) {
                    foto.de_bases.extend(
                        c.mensajes
                            .iter()
                            .filter(|m| !m.en_buzon && !es_documento_de_coleccion(m))
                            .map(|m| de_mensaje(m, &f.id)),
                    );
                }
                continue;
            }
            if almacen::es_chat_reservado(&f.id) {
                continue;
            }
            let chat = id_de_chat(&f);
            foto.chats.push(ChatDelSistema {
                id: chat.clone(),
                nombre: f.nombre.clone(),
                creado: f.creado,
                tocado: f.tocado,
                archivado: f
                    .resto
                    .get(crate::vista::MARCA_ARCHIVADO)
                    .and_then(|v| v.as_bool())
                    == Some(true),
                compartido: false,
                aparato: f.aparato.clone(),
            });
            let Ok(c) = Cuaderno::leer_de(&almacen::carpeta(&self.raiz, &f.id)) else {
                continue;
            };
            for m in c
                .mensajes
                .iter()
                .filter(|m| !m.en_buzon && !es_documento_de_coleccion(m))
            {
                if m.clase == Some(Clase::MiniApp) && m.miniapp.as_deref() == Some(mini::TAREAS) {
                    foto.tareas.extend(de_tareas(m, &chat));
                }
                foto.mensajes.push(de_mensaje(m, &chat));
            }
        }
        foto
    }
}

fn clase_de(c: &Option<Clase>) -> String {
    match c {
        Some(Clase::Nota) | None => "nota".into(),
        Some(Clase::Imagen) => "imagen".into(),
        Some(Clase::Archivo) => "archivo".into(),
        Some(Clase::Voz) => "voz".into(),
        Some(Clase::Dibujo) => "dibujo".into(),
        Some(Clase::Pagina) => "pagina".into(),
        Some(Clase::Proyecto) => "proyecto".into(),
        Some(Clase::MiniApp) => "miniapp".into(),
        Some(Clase::Otra(s)) => s.to_lowercase(),
    }
}

/// Lo que importa de un mensaje del cuaderno.
pub fn de_mensaje(m: &Mensaje, chat: &str) -> MensajeDelSistema {
    let mut en = Vec::new();
    if cuaderno::esta_en_seccion(m, Seccion::Fotos) {
        en.push(BaseDelSistema::Fotos);
    }
    if cuaderno::esta_en_seccion(m, Seccion::Archivos)
        || cuaderno::esta_en_seccion(m, Seccion::Videos)
    {
        en.push(BaseDelSistema::Archivos);
    }
    if cuaderno::esta_en_seccion(m, Seccion::Dibujos) {
        en.push(BaseDelSistema::Lienzos);
    }
    if m.clase == Some(Clase::Voz) || crate::carpeta_de_paginas::es_grabacion(m) {
        en.push(BaseDelSistema::Grabaciones);
    }
    MensajeDelSistema {
        id: m.id.clone(),
        uid: m.uid.clone(),
        chat: chat.into(),
        clase: clase_de(&m.clase),
        texto: m.texto.clone(),
        nombre: m.nombre.clone(),
        cuando: m.cuando,
        editado: None,
        aparato: m.aparato.clone(),
        bytes: m.bytes,
        emoji: m.emoji.clone(),
        fijado: m.fijado,
        duracion_ms: m.duracion_ms,
        transcrito: m
            .transcripcion
            .as_deref()
            .is_some_and(|t| !t.trim().is_empty()),
        pagina: m.pagina.map(i64::from),
        en,
        enlace: (matches!(m.clase, Some(Clase::Nota) | None))
            .then(|| cuaderno::primer_enlace(&m.texto))
            .flatten(),
        es_video: cuaderno::es_video(m),
    }
}

/// El marcador `🔗xxxx` de una linea de tarea.
fn marca_de(texto: &str) -> Option<String> {
    texto.match_indices('🔗').find_map(|(i, s)| {
        let resto: String = texto[i + s.len()..].chars().take(4).collect();
        (resto.chars().count() == 4
            && resto
                .chars()
                .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit()))
        .then_some(resto)
    })
}

/// Las tareas de una lista (`MINIAPP tareas`).
pub fn de_tareas(m: &Mensaje, chat: &str) -> Vec<TareaDelSistema> {
    use pindesk_frase::tarea::Urgencia;
    let lista = tareas_exportar::ListaParaExportar::del_documento(&m.texto, &m.nombre);
    let crudas = mini::leer_tareas(&m.texto);
    lista
        .tareas
        .iter()
        .zip(crudas.iter())
        .enumerate()
        .map(|(i, (t, cruda))| {
            let hora = t.hora.as_ref().and_then(|mo| {
                let (y, me, d) = pindesk_frase::fechas::fecha_de(mo.dia);
                let dia = Dia::nuevo(y as i32, me as u32, d as u32)?;
                Some(Instante::con_hora(
                    dia,
                    Hora::hm(mo.minuto / 60, mo.minuto % 60),
                    None,
                ))
            });
            TareaDelSistema {
                lista: m.uid.clone().unwrap_or_else(|| m.id.clone()),
                chat: chat.into(),
                nombre_lista: lista.titulo.clone(),
                indice: i,
                // `leer_tareas` ya saca el marcador del texto (`Tarea::marca`).
                marca: cruda.marca.clone().or_else(|| marca_de(&cruda.texto)),
                texto: if t.titulo.trim().is_empty() {
                    cruda.texto.clone()
                } else {
                    t.titulo.clone()
                },
                hecha: t.hecha,
                creada: t
                    .creada
                    .as_ref()
                    .and_then(|f| Dia::nuevo(f.anio, f.mes as u32, f.dia as u32)),
                hora,
                prioridad: match t.urgencia {
                    Urgencia::MuyUrgente => Some("alta".into()),
                    Urgencia::Urgente => Some("media".into()),
                    _ => None,
                },
                etiquetas: t.etiquetas.clone(),
                cuando: m.cuando,
            }
        })
        .collect()
}

/// Las escrituras de siempre para lo calculado escribible: etiqueta y
/// fijado de un mensaje y hecha de una tarea (`cuaderno::cambiar`, con el
/// cerrojo del cuaderno) y el nombre de un chat (el indice). «Mensajes
/// guardados» no se renombra.
pub struct EscritorDelAlmacen {
    pub raiz: PathBuf,
}

impl EscritorDelAlmacen {
    pub fn new(raiz: impl Into<PathBuf>) -> Self {
        EscritorDelAlmacen { raiz: raiz.into() }
    }
}

impl EscritorDelSistema for EscritorDelAlmacen {
    fn poner(
        &mut self,
        _b: BaseDelSistema,
        fila: &IdFila,
        prop: &str,
        v: Option<&Valor>,
        foto: &FotoDelSistema,
    ) -> bool {
        let f = fila.as_str();
        if f.starts_with("msg:")
            && (prop == PropsDelSistema::ETIQUETA || prop == PropsDelSistema::FIJADO)
        {
            let Some(m) = foto.mensajes.iter().find(|m| m.fila() == f) else {
                return false;
            };
            let Some(carpeta) = carpeta_de(&self.raiz, &m.chat) else {
                return false;
            };
            let etiqueta = prop == PropsDelSistema::ETIQUETA;
            let r = cuaderno::cambiar(&carpeta, &m.id, |x| {
                if etiqueta {
                    x.emoji = match v {
                        Some(Valor::Texto(t)) if !t.trim().is_empty() => Some(t.trim().to_string()),
                        _ => None,
                    };
                } else {
                    x.fijado = v == Some(&Valor::Casilla(true));
                }
                true
            });
            return matches!(r, Ok(Some(_)));
        }
        if f.starts_with("tarea:") && prop == PropsDelSistema::HECHA {
            let Some(t) = foto.tareas.iter().find(|t| t.fila() == f) else {
                return false;
            };
            let Some(carpeta) = carpeta_de(&self.raiz, &t.chat) else {
                return false;
            };
            let Ok(c) = Cuaderno::leer_de(&carpeta) else {
                return false;
            };
            let Some(lista) = c
                .mensajes
                .iter()
                .find(|m| m.uid.as_deref().unwrap_or(&m.id) == t.lista)
            else {
                return false;
            };
            let hecha = v == Some(&Valor::Casilla(true));
            let indice = t.indice;
            let r = cuaderno::cambiar(&carpeta, &lista.id, |x| {
                match mini::leer_tareas(&x.texto).get(indice) {
                    Some(tarea) if tarea.hecha != hecha => {
                        x.texto = mini::alternar(&x.texto, indice);
                        true
                    }
                    _ => false,
                }
            });
            return matches!(r, Ok(Some(_)));
        }
        if let Some(id) = f.strip_prefix("chat:") {
            if prop != PropsDelSistema::TITULO || id == ChatDelSistema::GENERAL {
                return false;
            }
            let Some(nombre) = (match v {
                Some(Valor::Texto(t)) if !t.trim().is_empty() => Some(t.trim().to_string()),
                _ => None,
            }) else {
                return false;
            };
            let r = Indice::cambiar_ficha(&self.raiz, id, |f| f.nombre = nombre);
            return matches!(r, Ok(Some(_)));
        }
        false
    }
}

#[cfg(test)]
mod pruebas {
    use super::*;

    #[test]
    fn formato_por_extension_y_mime() {
        assert_eq!(formato_de("datos.CSV", None), Formato::Csv);
        assert_eq!(formato_de("libro.xlsx", None), Formato::Xlsx);
        assert_eq!(
            formato_de("x", Some("application/vnd.oasis.opendocument.spreadsheet")),
            Formato::Xlsx
        );
        assert_eq!(formato_de("notas.md", None), Formato::Md);
        assert_eq!(formato_de("copia.json", None), Formato::Json);
        assert_eq!(formato_de("raro", Some("text/plain")), Formato::Csv);
        assert_eq!(formato_de("foto.png", None), Formato::Desconocido);
    }

    #[test]
    fn quince_cifras_como_bigdecimal() {
        assert_eq!(quince_cifras(3.0), "3");
        assert_eq!(quince_cifras(0.1 + 0.2), "0.3");
        assert_eq!(quince_cifras(-1250.5), "-1250.5");
        assert_eq!(quince_cifras(1e20), "100000000000000000000");
        assert_eq!(quince_cifras(0.000125), "0.000125");
        assert_eq!(quince_cifras(2.0 / 3.0), "0.666666666666667");
    }

    #[test]
    fn valores_calculados_de_una_tabla() {
        let mut t = Tabla::default();
        let r = |c, f| Ref {
            columna: c,
            fila: f,
        };
        t.poner(r(0, 0), "Partida");
        t.poner(r(1, 0), "Importe");
        t.poner(r(2, 0), "Fecha");
        t.poner(r(0, 1), "Hormigon");
        t.poner(r(1, 1), "1200.5");
        t.poner(r(2, 1), "46000");
        t.estilos.insert(
            "C2".into(),
            crate::tabla::EstiloDeCelda {
                nf: Some("fecha".into()),
                ..Default::default()
            },
        );
        t.poner(r(0, 2), "Total");
        t.poner(r(1, 2), "=B2*2");
        t.poner(r(2, 2), "=1>2");
        let v = valores(&t);
        assert_eq!(v[1], ["Hormigon", "1200.5", "09/12/2025"]);
        assert_eq!(v[2], ["Total", "2401", "false"]);
    }

    #[test]
    fn leer_csv_markdown_y_json() {
        let op = lector_csv::Opciones::default();
        let t = leer(b"a;b\n1;2\n", "x.csv", None, &op, 0).unwrap();
        assert_eq!(t.tabla.cabeceras, ["a", "b"]);
        assert_eq!(t.separador, Some(';'));
        let md = "| A | B |\n|---|---|\n| 1 | 2 |\n";
        assert_eq!(
            leer(md.as_bytes(), "t.md", None, &op, 0)
                .unwrap()
                .tabla
                .filas,
            [["1", "2"]]
        );
        assert_eq!(
            leer(b"sin tablas", "t.md", None, &op, 0).err(),
            Some(NoSeLee::SinTabla)
        );
        let j = leer(br#"[{"Nombre":"Ana","Edad":3}]"#, "p.json", None, &op, 0).unwrap();
        assert_eq!(j.decimal, '.');
        assert_eq!(j.tabla.cabeceras, ["Nombre", "Edad"]);
    }

    #[test]
    fn leer_un_libro_con_sus_hojas() {
        let mut t = Tabla::default();
        t.poner(
            Ref {
                columna: 0,
                fila: 0,
            },
            "Codigo",
        );
        t.poner(
            Ref {
                columna: 1,
                fila: 0,
            },
            "Cantidad",
        );
        t.poner(
            Ref {
                columna: 0,
                fila: 1,
            },
            "P-01",
        );
        t.poner(
            Ref {
                columna: 1,
                fila: 1,
            },
            "=2+3",
        );
        let hoja = crate::tabla_xlsx::HojaParaVer {
            nombre: "Hoja1",
            tabla: &t,
            valores: None,
        };
        let xlsx = crate::tabla_xlsx::a_xlsx(&[hoja], 0).unwrap();
        let op = lector_csv::Opciones::default();
        let l = leer(&xlsx, "libro.xlsx", None, &op, 0).unwrap();
        assert_eq!(l.origen, "xlsx");
        assert_eq!(l.tabla.cabeceras, ["Codigo", "Cantidad"]);
        assert_eq!(l.tabla.filas, [["P-01", "5"]]);
        assert_eq!(l.hojas.len(), 1);
    }

    #[test]
    fn marcas_y_chats_de_coleccion() {
        assert_eq!(marca_de("Pedir hormigon 🔗k7q2").as_deref(), Some("k7q2"));
        assert_eq!(marca_de("sin marca"), None);
        assert!(es_chat_de_coleccion("colAbCdE12345"));
        assert!(!es_chat_de_coleccion("proyecto1"));
    }

    #[test]
    fn las_colecciones_del_sistema_leen_y_escriben_el_almacen() {
        use pindesk_bases::repositorio::RepositorioDeBases;
        use pindesk_bases::servicios::Operacion;
        use pindesk_bases::sistema::{
            LoPropioEnMemoria, RepositorioDelSistema, TextosDelSistemaEs,
        };
        let raiz = std::env::temp_dir().join(format!("pt9-almacen-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&raiz);
        let mut general = almacen::Ficha {
            id: "g1".into(),
            nombre: almacen::NOMBRE_GUARDADOS.into(),
            ..Default::default()
        };
        general
            .resto
            .insert("guardados".into(), serde_json::Value::Bool(true));
        let obra = almacen::Ficha {
            id: "obra".into(),
            nombre: "Obra Nave 3".into(),
            creado: 1_700_000_000_000,
            ..Default::default()
        };
        Indice {
            proyectos: vec![general, obra],
            ..Default::default()
        }
        .guardar(&raiz)
        .unwrap();
        let sello = |cuando, proyecto: &str| cuaderno::Sello {
            cuando,
            numero: 1,
            aparato: "K7Q2".into(),
            proyecto: proyecto.into(),
        };
        let nota = Mensaje::nota("Revisar ferralla\nmañana", &sello(1_000, "g1"));
        cuaderno::anadir(&almacen::carpeta(&raiz, "g1"), &nota).unwrap();
        let lista = Mensaje::miniapp(
            mini::TAREAS,
            "Obra",
            &mini::escribir_tareas(
                "Obra",
                &[mini::Tarea::nueva("Pedir hormigon ⏫ 🔗k7q2", false)],
            ),
            &sello(2_000, "obra"),
        );
        cuaderno::anadir(&almacen::carpeta(&raiz, "obra"), &lista).unwrap();
        let mut r = RepositorioDelSistema::new(
            Box::new(FuenteDelAlmacen::new(&raiz)),
            Box::new(LoPropioEnMemoria::default()),
            Some(Box::new(EscritorDelAlmacen::new(&raiz))),
            Box::new(TextosDelSistemaEs),
            "UTC",
            Box::new(|| 0),
        );
        let chats = r.filas(&BaseDelSistema::Chats.id());
        assert_eq!(chats.tamano(), 2);
        assert!(chats.fila(&IdFila::new("chat:guardados")).is_some());
        let msg = format!("msg:{}", nota.uid.clone().unwrap());
        let mensajes = r.filas(&BaseDelSistema::Mensajes.id());
        assert_eq!(
            mensajes.fila(&IdFila::new(&msg)).unwrap().valores
                [&pindesk_bases::modelo::IdProp::new(PropsDelSistema::TITULO)],
            Valor::texto("Revisar ferralla")
        );
        let tareas = r.filas(&BaseDelSistema::Tareas.id());
        let fila_tarea = format!("tarea:{}#k7q2", lista.uid.clone().unwrap());
        assert!(tareas.fila(&IdFila::new(&fila_tarea)).is_some());
        // Fijar el mensaje y marcar la tarea: por las escrituras de siempre.
        let poner = |fila: &str, prop: &str| Operacion::PonerValor {
            base: if fila.starts_with("msg:") {
                BaseDelSistema::Mensajes.id()
            } else {
                BaseDelSistema::Tareas.id()
            },
            fila: IdFila::new(fila),
            prop: pindesk_bases::modelo::IdProp::new(prop),
            v: Some(Valor::Casilla(true)),
        };
        r.aplicar(&poner(&msg, PropsDelSistema::FIJADO)).unwrap();
        r.aplicar(&poner(&fila_tarea, PropsDelSistema::HECHA))
            .unwrap();
        let c = Cuaderno::leer_de(&almacen::carpeta(&raiz, "g1")).unwrap();
        assert!(c.mensajes[0].fijado);
        let c = Cuaderno::leer_de(&almacen::carpeta(&raiz, "obra")).unwrap();
        assert!(mini::leer_tareas(&c.mensajes[0].texto)[0].hecha);
        // Renombrar un chat; «Mensajes guardados» no.
        let renombrar = |id: &str| Operacion::PonerValor {
            base: BaseDelSistema::Chats.id(),
            fila: IdFila::new(format!("chat:{id}")),
            prop: pindesk_bases::modelo::IdProp::new(PropsDelSistema::TITULO),
            v: Some(Valor::texto("Nave 3")),
        };
        r.aplicar(&renombrar("obra")).unwrap();
        assert!(r.aplicar(&renombrar("guardados")).is_err());
        assert_eq!(Indice::leer(&raiz).proyectos[1].nombre, "Nave 3");
        let _ = std::fs::remove_dir_all(&raiz);
    }
}
