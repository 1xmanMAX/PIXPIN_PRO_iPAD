//! **Exportar** (`Exportadores.kt`, `ExportadorXlsx.kt`, §8.4): la vista
//! actual (sus filas ya filtradas y ordenadas, sus columnas visibles) o la
//! coleccion entera, a CSV, Markdown, JSON (la copia completa) o XLSX.

use std::io::{self, Write};

use crate::decimal::Decimal;
use crate::fecha::Instante;
use crate::formulas::Zona;
use crate::modelo::*;
use crate::repositorio::InstantaneaFilas;

use super::formato_json;
use super::libro_de_coleccion::{self, Celda, Hoja};

/// **Que se exporta**: unas filas y unas columnas.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Alcance {
    pub filas: Vec<IdFila>,
    pub columnas: Vec<IdProp>,
}

impl Alcance {
    /// La vista: `filas` es el resultado de su consulta (en orden).
    pub fn de_vista(base: &Base, vista: &Vista, filas: Vec<IdFila>) -> Alcance {
        let mut columnas: Vec<IdProp> = vista
            .visibles
            .iter()
            .map(|c| c.prop.clone())
            .filter(|p| base.propiedad(p).is_some_and(|x| x.borrada.is_none()))
            .collect();
        if columnas.is_empty() {
            columnas = Self::columnas_de(base);
        }
        Alcance { filas, columnas }
    }

    /// Todas las filas por antiguedad y las propiedades que no estan ocultas.
    pub fn entera(base: &Base, filas: &InstantaneaFilas) -> Alcance {
        Alcance {
            filas: filas.ids(),
            columnas: Self::columnas_de(base),
        }
    }

    pub fn columnas_de(base: &Base) -> Vec<IdProp> {
        base.vivas()
            .into_iter()
            .filter(|p| !p.oculta)
            .map(|p| p.id.clone())
            .collect()
    }
}

type TituloDe = Box<dyn Fn(&IdBase, &IdFila) -> Option<String>>;
type NombreDeMensaje = Box<dyn Fn(&str) -> Option<String>>;
type Calculado = Box<dyn Fn(&Fila, &Propiedad) -> Option<String>>;

/// **El texto de una celda al exportar** («las fechas en ISO y las
/// selecciones por su nombre»). Pensado para que se vuelva a importar
/// igual: numeros sin miles y con el `decimal` pedido, fechas ISO (un rango,
/// `inicio/fin`), listas unidas con «, », casillas `true`/`false`, ID con su
/// prefijo. Los calculados los da `calculado`; creado/editado salen de la
/// meta de la fila.
pub struct TextoDeCelda {
    pub decimal: char,
    pub zona: String,
    /// Titulo de una fila de otra coleccion (relaciones); `None` = su id.
    pub titulo_de: TituloDe,
    /// Nombre de un archivo citado por su mensaje; `None` = `msg:<uid>`.
    pub nombre_de_mensaje: NombreDeMensaje,
    pub calculado: Calculado,
}

impl TextoDeCelda {
    pub fn new(decimal: char) -> TextoDeCelda {
        TextoDeCelda {
            decimal,
            zona: "UTC".into(),
            titulo_de: Box::new(|_, _| None),
            nombre_de_mensaje: Box::new(|_| None),
            calculado: Box::new(|_, _| None),
        }
    }

    pub fn de(&self, f: &Fila, p: &Propiedad) -> String {
        if p.tipo.es_calculado() {
            return match p.tipo {
                TipoProp::Creado => self.instante(f.meta.creado),
                TipoProp::Editado => self.instante(f.meta.editado),
                TipoProp::CreadoPor => tras_dos_puntos(f.meta.creado_por.as_deref()),
                TipoProp::EditadoPor => tras_dos_puntos(f.meta.editado_por.as_deref()),
                _ => (self.calculado)(f, p).unwrap_or_default(),
            };
        }
        match f.valores.get(&p.id) {
            Some(v) => self.valor(v, p),
            None if p.tipo == TipoProp::Casilla => "false".into(),
            None => String::new(),
        }
    }

    pub fn valor(&self, v: &Valor, p: &Propiedad) -> String {
        match v {
            Valor::Texto(s) => s.clone(),
            Valor::Numero(n) => self.numero(n),
            Valor::Opcion(id) => p
                .opciones()
                .and_then(|o| o.opcion(id))
                .map(|o| o.nombre.clone())
                .unwrap_or_default(),
            Valor::Opciones(ids) => {
                let Some(ops) = p.opciones() else {
                    return String::new();
                };
                let orden: Vec<&IdOpcion> = ops.vivas().iter().map(|o| &o.id).collect();
                let mut v: Vec<&IdOpcion> = ids.iter().collect();
                v.sort_by_key(|id| orden.iter().position(|x| x == id).unwrap_or(usize::MAX));
                v.iter()
                    .filter_map(|id| ops.opcion(id).map(|o| o.nombre.as_str()))
                    .collect::<Vec<_>>()
                    .join(", ")
            }
            Valor::Fecha { inicio, fin } => {
                let mut s = self.fecha(inicio);
                if let Some(f) = fin {
                    s.push('/');
                    s.push_str(&self.fecha(f));
                }
                s
            }
            Valor::Personas(v) => v
                .iter()
                .map(|x| x.nombre.as_str())
                .collect::<Vec<_>>()
                .join(", "),
            Valor::Casilla(b) => b.to_string(),
            Valor::Archivos(v) => v
                .iter()
                .map(|a| match a {
                    RefArchivo::Enlace(u) => u.clone(),
                    RefArchivo::Mensaje(uid, _) => {
                        (self.nombre_de_mensaje)(uid).unwrap_or_else(|| format!("msg:{uid}"))
                    }
                })
                .collect::<Vec<_>>()
                .join(", "),
            Valor::Relacion(filas) => {
                let destino = match &p.config {
                    ConfigProp::Relacion { destino, .. } => Some(destino),
                    _ => None,
                };
                filas
                    .iter()
                    .map(|r| {
                        destino
                            .and_then(|d| (self.titulo_de)(d, r))
                            .unwrap_or_else(|| r.as_str().to_string())
                    })
                    .collect::<Vec<_>>()
                    .join(", ")
            }
            Valor::Ident(n) => match &p.config {
                ConfigProp::Id { prefijo, digitos } => {
                    format!("{prefijo}{n:0>w$}", w = (*digitos).max(0) as usize)
                }
                _ => n.to_string(),
            },
        }
    }

    pub fn numero(&self, n: &Decimal) -> String {
        let s = n.sin_ceros().texto_plano();
        if self.decimal == '.' {
            s
        } else {
            s.replace('.', &self.decimal.to_string())
        }
    }

    pub fn fecha(&self, i: &Instante) -> String {
        let mut s = i.fecha.to_string();
        if let Some(h) = &i.hora {
            s.push('T');
            if h.segundo == 0 {
                s.push_str(&format!("{:02}:{:02}", h.hora, h.minuto));
            } else {
                s.push_str(&format!("{:02}:{:02}:{:02}", h.hora, h.minuto, h.segundo));
            }
            if i.zona.as_deref() == Some("UTC") {
                s.push('Z');
            }
        }
        s
    }

    /// Un instante (ms) como `LocalDateTime.toString` en la zona.
    fn instante(&self, ms: i64) -> String {
        if ms <= 0 {
            return String::new();
        }
        let z = Zona::de(&self.zona).unwrap_or_else(Zona::utc);
        let (d, h) = z.local(ms.div_euclid(1000));
        let mut s = format!("{d}T{:02}:{:02}", h.hora, h.minuto);
        if h.segundo != 0 {
            s.push_str(&format!(":{:02}", h.segundo));
        }
        s
    }
}

fn tras_dos_puntos(s: Option<&str>) -> String {
    let s = s.unwrap_or("");
    s.split_once(':').map(|(_, r)| r).unwrap_or(s).to_string()
}

fn props<'a>(base: &'a Base, columnas: &[IdProp]) -> Vec<&'a Propiedad> {
    columnas.iter().filter_map(|c| base.propiedad(c)).collect()
}

/// **CSV**: UTF-8 con BOM (para que Excel lo abra con sus tildes), `;` en
/// los idiomas con coma decimal y `,` en los demas, `\r\n`, comillas solo
/// donde hacen falta.
pub struct ExportadorCsv {
    pub separador: char,
    pub textos: TextoDeCelda,
    pub con_bom: bool,
}

impl ExportadorCsv {
    pub const FORMATO: &'static str = "csv";

    pub fn new(separador: char) -> ExportadorCsv {
        ExportadorCsv {
            separador,
            textos: TextoDeCelda::new(if separador == ';' { ',' } else { '.' }),
            con_bom: true,
        }
    }

    /// El separador para un idioma con ese decimal: `;` si es la coma.
    pub fn separador_para(decimal: char) -> char {
        if decimal == ',' { ';' } else { ',' }
    }

    pub fn escribir<W: Write>(
        &self,
        base: &Base,
        a: &Alcance,
        filas: &InstantaneaFilas,
        w: &mut W,
    ) -> io::Result<()> {
        if self.con_bom {
            w.write_all("\u{feff}".as_bytes())?;
        }
        let ps = props(base, &a.columnas);
        let sep = self.separador.to_string();
        let linea = |celdas: Vec<String>| celdas.join(&sep) + "\r\n";
        w.write_all(linea(ps.iter().map(|p| self.celda(&p.nombre)).collect()).as_bytes())?;
        for id in &a.filas {
            let Some(f) = filas.fila(id) else { continue };
            w.write_all(
                linea(
                    ps.iter()
                        .map(|p| self.celda(&self.textos.de(f, p)))
                        .collect(),
                )
                .as_bytes(),
            )?;
        }
        Ok(())
    }

    pub fn celda(&self, s: &str) -> String {
        let hace = s
            .chars()
            .any(|c| c == self.separador || c == '"' || c == '\n' || c == '\r')
            || s.starts_with(' ')
            || s.ends_with(' ');
        if hace {
            format!("\"{}\"", s.replace('"', "\"\""))
        } else {
            s.to_string()
        }
    }
}

/// **Markdown**: una tabla GFM; `|` se escapa y un salto de linea dentro de
/// la celda va como `<br>`.
pub struct ExportadorMarkdown {
    pub textos: TextoDeCelda,
}

impl Default for ExportadorMarkdown {
    fn default() -> Self {
        ExportadorMarkdown {
            textos: TextoDeCelda::new('.'),
        }
    }
}

impl ExportadorMarkdown {
    pub const FORMATO: &'static str = "md";

    pub fn texto(&self, base: &Base, a: &Alcance, filas: &InstantaneaFilas) -> String {
        let ps = props(base, &a.columnas);
        let celda = |s: &str| {
            s.replace('\\', "\\\\")
                .replace('|', "\\|")
                .replace("\r\n", "\n")
                .replace('\n', "<br>")
        };
        let mut sb = String::new();
        sb.push_str("| ");
        sb.push_str(
            &ps.iter()
                .map(|p| celda(&p.nombre))
                .collect::<Vec<_>>()
                .join(" | "),
        );
        sb.push_str(" |\n|");
        sb.push_str(
            &ps.iter()
                .map(|p| {
                    if matches!(p.tipo, TipoProp::Numero | TipoProp::Id) {
                        " ---: "
                    } else {
                        " --- "
                    }
                })
                .collect::<Vec<_>>()
                .join("|"),
        );
        sb.push_str("|\n");
        for id in &a.filas {
            let Some(f) = filas.fila(id) else { continue };
            sb.push_str("| ");
            sb.push_str(
                &ps.iter()
                    .map(|p| celda(&self.textos.de(f, p)))
                    .collect::<Vec<_>>()
                    .join(" | "),
            );
            sb.push_str(" |\n");
        }
        sb
    }
}

/// **JSON**: la copia completa ([`formato_json`]); el alcance solo decide
/// que filas van.
pub fn exportar_json<W: Write>(
    base: &Base,
    a: &Alcance,
    filas: &InstantaneaFilas,
    w: &mut W,
) -> io::Result<()> {
    formato_json::escribir(base, a.filas.iter().filter_map(|id| filas.fila(id)), w)
}

/// **XLSX** («ExportarExcel»): numeros como numeros con su formato, fechas
/// como fechas de Excel, casillas como VERDADERO/FALSO y lo demas como texto.
/// `hojas`: una hoja por vista (nombre → alcance); vacia, una sola hoja.
pub struct ExportadorXlsx {
    pub textos: TextoDeCelda,
}

impl Default for ExportadorXlsx {
    fn default() -> Self {
        ExportadorXlsx {
            textos: TextoDeCelda::new('.'),
        }
    }
}

impl ExportadorXlsx {
    pub const FORMATO: &'static str = "xlsx";

    pub fn libro(
        &self,
        base: &Base,
        hojas: &[(String, Alcance)],
        filas: &InstantaneaFilas,
    ) -> Vec<u8> {
        libro_de_coleccion::escribir(
            &hojas
                .iter()
                .map(|(n, a)| self.hoja(n, base, a, filas))
                .collect::<Vec<_>>(),
        )
    }

    /// Una sola hoja con el nombre de la coleccion.
    pub fn escribir(&self, base: &Base, a: &Alcance, filas: &InstantaneaFilas) -> Vec<u8> {
        let nombre = if base.nombre.trim().is_empty() {
            "Hoja1".to_string()
        } else {
            base.nombre.clone()
        };
        self.libro(base, &[(nombre, a.clone())], filas)
    }

    pub fn hoja(&self, nombre: &str, base: &Base, a: &Alcance, filas: &InstantaneaFilas) -> Hoja {
        let ps = props(base, &a.columnas);
        let mut anchos: Vec<f64> = ps
            .iter()
            .map(|p| p.nombre.chars().count() as f64 + 4.0)
            .collect();
        // Los anchos salen de las primeras 200 filas (lo que se ve al abrir).
        for id in a.filas.iter().take(200) {
            let Some(f) = filas.fila(id) else { continue };
            for (i, p) in ps.iter().enumerate() {
                let t = self.textos.de(f, p);
                let m = t.lines().map(|l| l.chars().count()).max().unwrap_or(0) as f64 + 2.0;
                if m > anchos[i] {
                    anchos[i] = m;
                }
            }
        }
        Hoja {
            nombre: nombre.into(),
            cabeceras: ps.iter().map(|p| p.nombre.clone()).collect(),
            filas: a
                .filas
                .iter()
                .filter_map(|id| filas.fila(id))
                .map(|f| ps.iter().map(|p| self.celda(f, p)).collect())
                .collect(),
            anchos: Some(anchos),
        }
    }

    fn celda(&self, f: &Fila, p: &Propiedad) -> Celda {
        let v = f.valores.get(&p.id);
        match (p.tipo, v) {
            (TipoProp::Numero, Some(Valor::Numero(n))) => {
                Celda::Numero(*n, formato_numero(&p.config))
            }
            (TipoProp::Fecha, Some(Valor::Fecha { inicio, fin: None })) => Celda::Fecha(
                libro_de_coleccion::serie(&inicio.fecha, inicio.hora.as_ref()),
                if inicio.hora.is_none() {
                    "yyyy-mm-dd".into()
                } else {
                    "yyyy-mm-dd hh:mm".into()
                },
            ),
            (TipoProp::Casilla, _) => Celda::Logico(matches!(v, Some(Valor::Casilla(true)))),
            _ => {
                let t = self.textos.de(f, p);
                if t.is_empty() {
                    Celda::Vacia
                } else {
                    Celda::Texto(t)
                }
            }
        }
    }
}

fn formato_numero(c: &ConfigProp) -> Option<String> {
    let ConfigProp::Numero {
        formato,
        decimales,
        miles,
        unidad,
        moneda,
    } = c
    else {
        return None;
    };
    let dec = if *decimales > 0 {
        format!(".{}", "0".repeat(*decimales as usize))
    } else {
        String::new()
    };
    let m = if *miles { "#,##0" } else { "0" };
    Some(match formato {
        FormatoNumero::Entero => m.to_string(),
        FormatoNumero::Decimal => format!("{m}{dec}"),
        FormatoNumero::Porcentaje => format!("0{dec}%"),
        FormatoNumero::Moneda => format!(
            "{m}{} \"{}\"",
            if *decimales > 0 { dec.as_str() } else { ".00" },
            moneda.as_deref().unwrap_or("€").replace('"', "")
        ),
        FormatoNumero::Unidad => format!(
            "{m}{dec}{}",
            unidad
                .as_ref()
                .map(|u| format!(" \"{}\"", u.replace('"', "")))
                .unwrap_or_default()
        ),
    })
}
