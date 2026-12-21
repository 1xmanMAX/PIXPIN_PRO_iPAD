//! **Filtrar lo de un chat como lo dice el usuario** (Android `4ce6cbcb`,
//! `AccionesDeFiltro` y `FiltroDelAgente`; el dueno: «filtra los archivos de
//! este chat a solo PDF», «enséñame solo los PDF», «mis notas de la semana
//! pasada»).
//!
//! Las mismas secciones del chat ([`Seccion`]: fotos, videos, archivos,
//! enlaces, voz, dibujos) y ademas notas y listas, **el tipo de archivo**
//! (pdf, word, excel, dwg…: [`extensiones_de`]) y **las fechas** (un rango de
//! milisegundos, que la app saca de lo dicho con
//! `pindesk_frase::fechas::rango`) y un texto que buscar. Puro: lo usa la
//! herramienta `filtrar_contenido` del asistente.

use crate::cuaderno::{Clase, Mensaje, Seccion, indices_de_seccion};

/// Lo que se filtra.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Filtro {
    pub seccion: Seccion,
    /// Solo estas clases (notas, listas), si se dice.
    pub clases: Option<Vec<Clase>>,
    /// Las extensiones (en minusculas, sin punto); vacio: cualquiera.
    pub extensiones: Vec<String>,
    /// Desde y hasta (ms UTC; `hasta` no entra).
    pub desde: Option<i64>,
    pub hasta: Option<i64>,
    /// Un texto que tiene que salir en su nombre o en lo escrito.
    pub consulta: Option<String>,
}

fn llano(t: &str) -> String {
    t.trim()
        .to_lowercase()
        .chars()
        .map(|c| match c {
            'á' | 'à' | 'ä' => 'a',
            'é' | 'è' | 'ë' => 'e',
            'í' | 'ì' | 'ï' => 'i',
            'ó' | 'ò' | 'ö' => 'o',
            'ú' | 'ù' | 'ü' => 'u',
            otro => otro,
        })
        .collect()
}

/// **El tipo dicho**, con sus sinonimos: `todo`, `fotos`, `videos`,
/// `archivos`, `enlaces`, `voz`, `dibujos`, `notas` o `listas`.
pub fn tipo_de(dicho: Option<&str>) -> &'static str {
    let t = dicho.map(llano).unwrap_or_default();
    match t.as_str() {
        "" | "todo" | "all" => "todo",
        "fotos" | "foto" | "imagenes" | "imagen" | "photos" | "images" => "fotos",
        "video" | "videos" => "videos",
        "archivos" | "archivo" | "documentos" | "documento" | "files" | "documents" => "archivos",
        "enlaces" | "enlace" | "links" | "link" | "webs" => "enlaces",
        "voz" | "grabaciones" | "grabacion" | "audios" | "audio" | "notas de voz" | "voice"
        | "recordings" => "voz",
        "dibujos" | "dibujo" | "lienzos" | "lienzo" | "canvas" | "drawings" => "dibujos",
        "notas" | "nota" | "apuntes" | "notes" => "notas",
        "listas" | "lista" | "tareas" | "tasks" | "lists" => "listas",
        _ => "todo",
    }
}

/// **Las extensiones de lo dicho**: «pdf», «word» (doc, docx), «excel» (xls,
/// xlsx, xlsm, csv), «dwg» o «planos» (dwg, dxf), «powerpoint», «revit»…;
/// varias separadas por comas o «y». Vacio si no se dice.
pub fn extensiones_de(dicho: Option<&str>) -> Vec<String> {
    let Some(d) = dicho else {
        return Vec::new();
    };
    let mut v: Vec<String> = Vec::new();
    for w in llano(d)
        .split(|c: char| !c.is_alphanumeric())
        .filter(|w| !w.is_empty() && !matches!(*w, "y" | "o" | "and" | "or"))
    {
        let de: &[&str] = match w {
            "word" | "doc" | "docx" | "words" => &["doc", "docx"],
            "excel" | "xls" | "xlsx" | "hojas" | "hoja" => &["xls", "xlsx", "xlsm", "csv"],
            "dwg" | "dxf" | "autocad" | "planos" | "plano" | "cad" => &["dwg", "dxf"],
            "powerpoint" | "ppt" | "pptx" | "presentaciones" => &["ppt", "pptx"],
            "revit" | "rvt" => &["rvt", "rfa"],
            "etabs" => &["e2k", "$et", "edb"],
            "sap2000" | "sap" => &["s2k", "$2k", "sdb"],
            "staad" => &["std"],
            "safe" => &["f2k", "$sf", "fdb"],
            "robot" => &["str", "rtd"],
            "cypecad" | "cype" => &["c3e", "cyp"],
            "tekla" => &["db1"],
            "imagen" | "imagenes" | "jpg" | "png" => &["jpg", "jpeg", "png", "webp", "heic"],
            otra => {
                v.push(otra.trim_start_matches('.').to_string());
                continue;
            }
        };
        v.extend(de.iter().map(|e| e.to_string()));
    }
    v.sort();
    v.dedup();
    v
}

impl Filtro {
    /// **El filtro de lo dicho**: un tipo de archivo sin tipo es «archivos».
    pub fn de(
        tipo: Option<&str>,
        extension: Option<&str>,
        desde: Option<i64>,
        hasta: Option<i64>,
        consulta: Option<&str>,
    ) -> Filtro {
        let extensiones = extensiones_de(extension);
        let mut t = tipo_de(tipo);
        if !extensiones.is_empty() && t == "todo" {
            t = "archivos";
        }
        let (seccion, clases) = match t {
            "fotos" => (Seccion::Fotos, None),
            "videos" => (Seccion::Videos, None),
            "archivos" => (Seccion::Archivos, None),
            "enlaces" => (Seccion::Enlaces, None),
            "voz" => (Seccion::Voz, None),
            "dibujos" => (Seccion::Dibujos, None),
            "notas" => (Seccion::Todo, Some(vec![Clase::Nota])),
            "listas" => (Seccion::Archivos, Some(vec![Clase::MiniApp])),
            _ => (Seccion::Todo, None),
        };
        Filtro {
            seccion,
            clases,
            extensiones,
            desde,
            hasta,
            consulta: consulta
                .map(str::trim)
                .filter(|c| !c.is_empty())
                .map(str::to_string),
        }
    }

    /// Si un mensaje pasa.
    pub fn deja(&self, m: &Mensaje) -> bool {
        if let Some(c) = &self.clases
            && !m.clase.as_ref().is_some_and(|x| c.contains(x))
        {
            return false;
        }
        if !self.extensiones.is_empty() {
            let ext = m
                .nombre
                .rsplit_once('.')
                .map(|(_, e)| e.to_ascii_lowercase())
                .unwrap_or_default();
            if !self.extensiones.contains(&ext) {
                return false;
            }
        }
        if self.desde.is_some_and(|d| m.cuando < d) || self.hasta.is_some_and(|h| m.cuando >= h) {
            return false;
        }
        if let Some(q) = &self.consulta {
            let q = llano(q);
            // El marcador de una tarea (`🔗xxxx`) no se ve y no se busca.
            let texto = pindesk_frase::marcador::visible(&m.texto);
            if !llano(&m.nombre).contains(&q) && !llano(&texto).contains(&q) {
                return false;
            }
        }
        true
    }
}

/// **Lo que pasa el filtro** en `mensajes`, por su posicion.
pub fn filtrar(mensajes: &[Mensaje], f: &Filtro) -> Vec<usize> {
    indices_de_seccion(mensajes, f.seccion)
        .into_iter()
        .filter(|&i| f.deja(&mensajes[i]))
        .collect()
}

#[cfg(test)]
mod pruebas {
    use super::*;

    fn m(clase: Clase, nombre: &str, cuando: i64, texto: &str) -> Mensaje {
        Mensaje {
            id: format!("m{cuando}"),
            clase: Some(clase),
            nombre: nombre.into(),
            cuando,
            texto: texto.into(),
            ..Default::default()
        }
    }

    #[test]
    fn solo_los_pdf_de_unas_fechas() {
        let v = vec![
            m(Clase::Archivo, "Plano.pdf", 100, ""),
            m(Clase::Archivo, "Costos.xlsx", 150, ""),
            m(Clase::Nota, "", 160, "comprar yeso"),
            m(Clase::Archivo, "Informe.PDF", 300, ""),
            m(Clase::Imagen, "foto.jpg", 200, ""),
        ];
        let pdf = Filtro::de(None, Some("pdf"), None, None, None);
        assert_eq!(pdf.seccion, Seccion::Archivos);
        assert_eq!(filtrar(&v, &pdf), vec![0, 3]);
        let antes = Filtro::de(None, Some("PDF"), Some(50), Some(300), None);
        assert_eq!(filtrar(&v, &antes), vec![0]);
        let excel = Filtro::de(Some("archivos"), Some("excel y word"), None, None, None);
        assert!(excel.extensiones.contains(&"docx".to_string()));
        assert_eq!(filtrar(&v, &excel), vec![1]);
        let notas = Filtro::de(Some("apuntes"), None, None, None, Some("YESO"));
        assert_eq!(filtrar(&v, &notas), vec![2]);
        assert_eq!(
            filtrar(&v, &Filtro::de(Some("imágenes"), None, None, None, None)),
            vec![4]
        );
    }
}
