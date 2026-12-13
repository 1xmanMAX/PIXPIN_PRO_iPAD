//! **Lo que hay en la bandeja**: cada elemento con su historia y el orden
//! en que se ve.

use serde::{Deserialize, Serialize};

/// De donde vino un elemento (lo que se lee debajo de su nombre).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "kebab-case")]
pub enum Origen {
    /// Soltado encima de la bandeja (un fichero del Explorador, una imagen o
    /// un texto arrastrados desde otra aplicacion).
    #[default]
    Soltado,
    /// Una captura de pantalla de PinDesk (se anade sola).
    Captura,
    /// Lo exportado o compartido desde PinDesk (la ventanita de la Salida).
    Exportado,
    /// Un marco de un documento, arrastrado desde la barra del visor.
    Marco,
    /// El documento abierto en un visor («este archivo»).
    Archivo,
    /// Copiado al portapapeles de Windows en cualquier aplicacion (13-dic-2026:
    /// «toda captura de pantalla y cosas que copie al clipboard se muestre
    /// ahi»).
    Copiado,
}

impl Origen {
    /// La clave estable (la del JSON), para los textos de la interfaz.
    pub fn clave(self) -> &'static str {
        match self {
            Origen::Soltado => "soltado",
            Origen::Captura => "captura",
            Origen::Exportado => "exportado",
            Origen::Marco => "marco",
            Origen::Archivo => "archivo",
            Origen::Copiado => "copiado",
        }
    }
}

/// Que clase de cosa es, por su extension: decide la miniatura y si se
/// copia tambien como imagen.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Tipo {
    Imagen,
    Pdf,
    Texto,
    Carpeta,
    /// Una tanda de capturas agrupadas (ver [`Elemento::piezas`]).
    Grupo,
    Otro,
}

impl Tipo {
    /// El tipo de un nombre de fichero (sin mirar el disco).
    pub fn de_nombre(nombre: &str) -> Tipo {
        let ext = nombre
            .rsplit_once('.')
            .map(|(_, e)| e.to_ascii_lowercase())
            .unwrap_or_default();
        match ext.as_str() {
            "png" | "jpg" | "jpeg" | "bmp" | "gif" | "webp" | "tif" | "tiff" | "heic" => {
                Tipo::Imagen
            }
            "pdf" => Tipo::Pdf,
            "txt" | "md" | "csv" | "json" | "log" => Tipo::Texto,
            _ => Tipo::Otro,
        }
    }
}

/// **Un elemento de la bandeja.**
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct Elemento {
    /// Unico y creciente: el `n` de su carpeta `elementos/n/`.
    pub id: u64,
    /// El nombre del fichero (el que se ve y el que lleva al soltarlo).
    pub nombre: String,
    pub origen: Origen,
    /// La ruta de donde se tomo, si fue un fichero (para no guardarlo dos
    /// veces y para «mostrar en la carpeta» un enlace).
    pub desde: Option<String>,
    /// Si es un **enlace** al fichero de `desde` en vez de una copia: lo
    /// muy grande y las carpetas no se copian (ver [`crate::Limites`]).
    pub enlace: bool,
    /// Cuando entro y cuando se volvio a guardar (lo de arriba es lo ultimo
    /// guardado), en ms desde 1970.
    pub creado_ms: u64,
    pub usado_ms: u64,
    /// Lo que pesa la copia (0 en un enlace: no ocupa sitio de la bandeja).
    pub bytes: u64,
    /// Fijado: no se va al limpiar ni al vaciar el historial.
    pub fijado: bool,
    /// Si tiene su miniatura guardada (`miniaturas/n.png`).
    pub miniatura: bool,
    /// **Lo que se lee de un texto** (sus primeras palabras): la fila de un
    /// texto copiado ensena esto en vez de «Texto 2026-12-13 ...».
    pub extracto: Option<String>,
    /// La huella de lo que trae (texto o imagen copiados, sin ruta de la
    /// que fiarse): copiar lo mismo otra vez solo lo sube arriba.
    pub huella: Option<u64>,
    /// **Una tanda de capturas** (13-dic-2026, la pila de capturas fundida
    /// con la bandeja): los nombres de sus ficheros, todos en la carpeta del
    /// elemento (`elementos/<id>/`). Vacia, un elemento corriente. Con dos o
    /// mas, el elemento es un grupo: se copia, se arrastra y se abre entero,
    /// y se puede desplegar para sacar una sola.
    pub piezas: Vec<String>,
}

impl Default for Elemento {
    fn default() -> Self {
        Elemento {
            id: 0,
            nombre: String::new(),
            origen: Origen::Soltado,
            desde: None,
            enlace: false,
            creado_ms: 0,
            usado_ms: 0,
            bytes: 0,
            fijado: false,
            miniatura: false,
            extracto: None,
            huella: None,
            piezas: Vec::new(),
        }
    }
}

impl Elemento {
    /// Si es una tanda de capturas (dos o mas piezas).
    pub fn es_grupo(&self) -> bool {
        self.piezas.len() > 1
    }

    pub fn tipo(&self) -> Tipo {
        if self.es_grupo() {
            return Tipo::Grupo;
        }
        if self.enlace && !self.nombre.contains('.') {
            return Tipo::Carpeta;
        }
        Tipo::de_nombre(&self.nombre)
    }
}

/// La version del formato de `bandeja.json`.
pub const VERSION: u32 = 1;

/// **El historial entero**, tal cual va al JSON.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct Historial {
    pub version: u32,
    /// El id del proximo elemento.
    pub siguiente: u64,
    pub elementos: Vec<Elemento>,
}

impl Default for Historial {
    fn default() -> Self {
        Historial {
            version: VERSION,
            siguiente: 1,
            elementos: Vec::new(),
        }
    }
}

impl Historial {
    /// Lee el JSON; `None` si no se entiende (quien llama lo aparta y
    /// empieza de cero: no se pierde, pero tampoco tumba la bandeja).
    pub fn de_json(texto: &str) -> Option<Historial> {
        let mut h: Historial = serde_json::from_str(texto).ok()?;
        // Un id repetido o mayor que `siguiente` (un fichero editado a
        // mano) no puede pisar a otro al guardar el siguiente.
        let mayor = h.elementos.iter().map(|e| e.id).max().unwrap_or(0);
        h.siguiente = h.siguiente.max(mayor + 1);
        let mut vistos = std::collections::HashSet::new();
        h.elementos.retain(|e| e.id != 0 && vistos.insert(e.id));
        Some(h)
    }

    pub fn a_json(&self) -> String {
        serde_json::to_string_pretty(self).unwrap_or_else(|_| "{}".into())
    }

    /// Un id nuevo.
    pub fn nuevo_id(&mut self) -> u64 {
        let id = self.siguiente.max(1);
        self.siguiente = id + 1;
        id
    }

    pub fn get(&self, id: u64) -> Option<&Elemento> {
        self.elementos.iter().find(|e| e.id == id)
    }

    pub fn get_mut(&mut self, id: u64) -> Option<&mut Elemento> {
        self.elementos.iter_mut().find(|e| e.id == id)
    }

    /// Mete un elemento (si ya estaba su id, lo reemplaza).
    pub fn meter(&mut self, e: Elemento) {
        self.siguiente = self.siguiente.max(e.id + 1);
        match self.get_mut(e.id) {
            Some(viejo) => *viejo = e,
            None => self.elementos.push(e),
        }
    }

    /// Lo vuelve a poner arriba (guardado otra vez).
    pub fn tocar(&mut self, id: u64, ahora_ms: u64) -> bool {
        match self.get_mut(id) {
            Some(e) => {
                e.usado_ms = e.usado_ms.max(ahora_ms);
                true
            }
            None => false,
        }
    }

    /// Lo quita del historial (el fichero lo borra el almacen).
    pub fn quitar(&mut self, id: u64) -> Option<Elemento> {
        let i = self.elementos.iter().position(|e| e.id == id)?;
        Some(self.elementos.remove(i))
    }

    pub fn fijar(&mut self, id: u64, si: bool) -> bool {
        match self.get_mut(id) {
            Some(e) => {
                e.fijado = si;
                true
            }
            None => false,
        }
    }

    /// El elemento ya guardado de la misma ruta y el mismo peso, si lo hay
    /// (arrastrar o exportar lo mismo otra vez no lo duplica).
    pub fn de_la_ruta(&self, desde: &str, bytes: u64) -> Option<u64> {
        self.elementos
            .iter()
            .filter(|e| e.desde.as_deref().is_some_and(|d| mismo_camino(d, desde)))
            .filter(|e| e.enlace || e.bytes == bytes)
            .max_by_key(|e| e.usado_ms)
            .map(|e| e.id)
    }

    /// **El duplicado de un fichero** (13-dic-2026, el dueno: «si dos
    /// archivos son duplicados, mismo peso y mismo nombre, no se pongan los
    /// dos, solo se omita»): el elemento corriente (no un grupo) con el mismo
    /// nombre, sin mirar mayusculas, y el mismo peso. Un enlace no cuenta
    /// (no pesa en la bandeja: se mira por su ruta, [`Historial::de_la_ruta`]).
    pub fn mismo_nombre_y_peso(&self, nombre: &str, bytes: u64) -> Option<u64> {
        let nombre = nombre_valido(nombre).to_lowercase();
        self.elementos
            .iter()
            .filter(|e| !e.enlace && !e.es_grupo() && e.bytes == bytes)
            .filter(|e| e.nombre.to_lowercase() == nombre)
            .max_by_key(|e| e.usado_ms)
            .map(|e| e.id)
    }

    /// El elemento con esa huella (lo mismo copiado otra vez), si lo hay.
    pub fn de_la_huella(&self, huella: u64) -> Option<u64> {
        self.elementos
            .iter()
            .filter(|e| e.huella == Some(huella))
            .max_by_key(|e| e.usado_ms)
            .map(|e| e.id)
    }

    /// Lo que pesa todo lo copiado.
    pub fn bytes(&self) -> u64 {
        self.elementos.iter().map(|e| e.bytes).sum()
    }

    /// **El orden en que se ve**: lo fijado arriba y luego lo demas, lo
    /// ultimo guardado primero (a igual hora, el id mas alto). Devuelve los
    /// ids.
    pub fn orden(&self) -> Vec<u64> {
        let mut v: Vec<&Elemento> = self.elementos.iter().collect();
        v.sort_by(|a, b| {
            b.fijado
                .cmp(&a.fijado)
                .then(b.usado_ms.cmp(&a.usado_ms))
                .then(b.id.cmp(&a.id))
        });
        v.into_iter().map(|e| e.id).collect()
    }

    /// Los elementos en el orden en que se ven.
    pub fn en_orden(&self) -> Vec<Elemento> {
        self.orden()
            .into_iter()
            .filter_map(|id| self.get(id).cloned())
            .collect()
    }
}

/// **La huella de unos bytes** (FNV-1a de 64 bits): no es para nada
/// secreto, solo para reconocer lo mismo copiado otra vez.
pub fn huella(bytes: &[u8]) -> u64 {
    let mut h: u64 = 0xcbf2_9ce4_8422_2325;
    for b in bytes {
        h ^= u64::from(*b);
        h = h.wrapping_mul(0x0100_0000_01b3);
    }
    h
}

/// **Lo que se lee de un texto** en su fila: las primeras palabras, con los
/// saltos y los espacios repetidos hechos uno, de `tope` caracteres como
/// mucho (y «…» detras si se corto). Vacio si no hay nada que leer.
pub fn extracto(texto: &str, tope: usize) -> String {
    let mut s = String::new();
    let mut cortado = false;
    for palabra in texto.split_whitespace() {
        let n = s.chars().count() + usize::from(!s.is_empty()) + palabra.chars().count();
        if n > tope {
            if s.is_empty() {
                s = palabra.chars().take(tope.saturating_sub(1)).collect();
            }
            cortado = true;
            break;
        }
        if !s.is_empty() {
            s.push(' ');
        }
        s.push_str(palabra);
    }
    if cortado {
        s.push('…');
    }
    s
}

/// Dos rutas de Windows iguales sin mirar mayusculas ni el separador.
pub fn mismo_camino(a: &str, b: &str) -> bool {
    let n = |s: &str| s.replace('/', "\\").to_lowercase();
    n(a) == n(b)
}

/// **Un nombre que vale como fichero** en Windows: sin `\ / : * ? " < > |`
/// ni caracteres de control, sin punto ni espacio al final, sin los nombres
/// reservados (`CON`, `NUL`...) y de 120 caracteres como mucho (se recorta
/// el nombre, no la extension). Vacio, `elemento`.
pub fn nombre_valido(nombre: &str) -> String {
    let limpio: String = nombre
        .chars()
        .map(|c| {
            if c.is_control() || "\\/:*?\"<>|".contains(c) {
                '_'
            } else {
                c
            }
        })
        .collect();
    let limpio = limpio.trim().trim_end_matches(['.', ' ']).to_string();
    let (base, ext) = match limpio.rsplit_once('.') {
        Some((b, e)) if !b.is_empty() && !e.is_empty() && e.chars().count() <= 10 => {
            (b.to_string(), format!(".{e}"))
        }
        _ => (limpio.clone(), String::new()),
    };
    let base: String = base.chars().take(120 - ext.chars().count()).collect();
    let base = base.trim_end_matches(['.', ' ']).to_string();
    let base = if base.is_empty() {
        "elemento".to_string()
    } else {
        base
    };
    let reservado = {
        let b = base.to_ascii_uppercase();
        matches!(b.as_str(), "CON" | "PRN" | "AUX" | "NUL")
            || ((b.starts_with("COM") || b.starts_with("LPT"))
                && b.len() == 4
                && b.as_bytes()[3].is_ascii_digit())
    };
    if reservado {
        format!("{base}_{ext}")
    } else {
        format!("{base}{ext}")
    }
}

/// **Cuando**, dicho corto para la fila: la hora si es de hoy, «ayer», o el
/// dia y el mes. `desfase_min` es lo que la hora local va por delante de
/// UTC.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Cuando {
    Hoy { hora: u32, minuto: u32 },
    Ayer,
    Dia { dia: u32, mes: u32 },
}

const MS_DIA: i64 = 86_400_000;

/// El dia (desde 1970) y los minutos del dia de `ms` en la hora local.
fn dia_y_minuto(ms: u64, desfase_min: i32) -> (i64, i64) {
    let local = ms as i64 + desfase_min as i64 * 60_000;
    (local.div_euclid(MS_DIA), local.rem_euclid(MS_DIA) / 60_000)
}

/// El dia del mes y el mes (1-12) de un dia desde 1970 (calendario civil).
fn fecha_de_dia(dias: i64) -> (u32, u32) {
    let (_, m, d) = fecha_completa(dias);
    (d, m)
}

/// **El ano, el mes (1-12) y el dia** de un dia desde 1970 (calendario
/// civil): para el nombre de lo que llega sin nombre propio.
pub fn fecha_completa(dias: i64) -> (i64, u32, u32) {
    // Howard Hinnant, `civil_from_days`.
    let z = dias + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z - era * 146_097;
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = doy - (153 * mp + 2) / 5 + 1;
    let m = if mp < 10 { mp + 3 } else { mp - 9 };
    let ano = yoe + era * 400 + i64::from(m <= 2);
    (ano, m as u32, d as u32)
}

pub fn cuando(ms: u64, ahora_ms: u64, desfase_min: i32) -> Cuando {
    let (dia, minuto) = dia_y_minuto(ms, desfase_min);
    let (hoy, _) = dia_y_minuto(ahora_ms, desfase_min);
    if dia >= hoy {
        Cuando::Hoy {
            hora: (minuto / 60) as u32,
            minuto: (minuto % 60) as u32,
        }
    } else if dia == hoy - 1 {
        Cuando::Ayer
    } else {
        let (d, m) = fecha_de_dia(dia);
        Cuando::Dia { dia: d, mes: m }
    }
}

#[cfg(test)]
mod pruebas {
    use super::*;

    fn el(id: u64, usado: u64, fijado: bool) -> Elemento {
        Elemento {
            id,
            nombre: format!("{id}.png"),
            usado_ms: usado,
            creado_ms: usado,
            fijado,
            bytes: 10,
            ..Elemento::default()
        }
    }

    #[test]
    fn lo_fijado_va_arriba_y_luego_lo_ultimo_guardado() {
        let mut h = Historial::default();
        h.meter(el(1, 100, false));
        h.meter(el(2, 300, false));
        h.meter(el(3, 50, true));
        h.meter(el(4, 300, false));
        assert_eq!(h.orden(), vec![3, 4, 2, 1]);
        // Volver a guardarlo lo sube.
        assert!(h.tocar(1, 400));
        assert_eq!(h.orden(), vec![3, 1, 4, 2]);
        // Caso negativo: tocar lo que no esta no cambia nada.
        assert!(!h.tocar(99, 500));
        assert_eq!(h.orden(), vec![3, 1, 4, 2]);
    }

    #[test]
    fn el_json_va_y_vuelve_y_aguanta_lo_raro() {
        let mut h = Historial::default();
        let id = h.nuevo_id();
        h.meter(Elemento {
            id,
            nombre: "Plano A-01.pdf".into(),
            origen: Origen::Exportado,
            desde: Some(r"C:\obra\Plano A-01.pdf".into()),
            fijado: true,
            ..Elemento::default()
        });
        let de_vuelta = Historial::de_json(&h.a_json()).unwrap();
        assert_eq!(de_vuelta, h);
        // Campos que no conoce y que le faltan: se leen igual.
        let raro = r#"{"siguiente":2,"elementos":[{"id":7,"nombre":"a.txt","nuevo":1},
            {"id":7,"nombre":"repetido.txt"},{"id":0,"nombre":"sin id"}]}"#;
        let h = Historial::de_json(raro).unwrap();
        assert_eq!(h.elementos.len(), 1, "el repetido y el sin id, fuera");
        assert_eq!(h.siguiente, 8, "el siguiente no pisa a uno que ya esta");
        assert_eq!(h.elementos[0].origen, Origen::Soltado);
        // Caso negativo: lo que no es JSON no se lee.
        assert!(Historial::de_json("no es json").is_none());
    }

    #[test]
    fn la_misma_ruta_y_el_mismo_peso_es_el_mismo_elemento() {
        let mut h = Historial::default();
        h.meter(Elemento {
            id: 1,
            desde: Some(r"C:\Obra\Foto.PNG".into()),
            bytes: 20,
            ..Elemento::default()
        });
        assert_eq!(h.de_la_ruta("c:/obra/foto.png", 20), Some(1));
        // Caso negativo: el mismo nombre con otro peso es otro (se cambio).
        assert_eq!(h.de_la_ruta(r"C:\Obra\Foto.PNG", 21), None);
        assert_eq!(h.de_la_ruta(r"C:\Otra\Foto.PNG", 20), None);
    }

    #[test]
    fn los_nombres_valen_como_fichero() {
        assert_eq!(nombre_valido("Plano: A/01?.pdf"), "Plano_ A_01_.pdf");
        assert_eq!(nombre_valido("  nota.  "), "nota");
        assert_eq!(nombre_valido(""), "elemento");
        assert_eq!(nombre_valido("con.txt"), "con_.txt");
        assert_eq!(nombre_valido("COM1"), "COM1_");
        let largo = format!("{}.png", "x".repeat(300));
        let n = nombre_valido(&largo);
        assert!(n.ends_with(".png") && n.chars().count() == 120, "{n}");
        // Caso negativo: un nombre normal no se toca.
        assert_eq!(nombre_valido("Captura 12-dic.png"), "Captura 12-dic.png");
    }

    #[test]
    fn el_mismo_nombre_y_el_mismo_peso_es_un_duplicado() {
        let mut h = Historial::default();
        h.meter(Elemento {
            id: 1,
            nombre: "Plano A-01.pdf".into(),
            bytes: 500,
            usado_ms: 10,
            ..Elemento::default()
        });
        assert_eq!(h.mismo_nombre_y_peso("plano a-01.PDF", 500), Some(1));
        // Caso negativo: otro peso u otro nombre no es el mismo.
        assert_eq!(h.mismo_nombre_y_peso("Plano A-01.pdf", 501), None);
        assert_eq!(h.mismo_nombre_y_peso("Plano A-02.pdf", 500), None);
        // Un enlace (no pesa) tampoco cuenta por nombre y peso.
        h.meter(Elemento {
            id: 2,
            nombre: "video.mp4".into(),
            enlace: true,
            ..Elemento::default()
        });
        assert_eq!(h.mismo_nombre_y_peso("video.mp4", 0), None);
    }

    #[test]
    fn la_huella_y_el_extracto() {
        assert_eq!(huella(b"hola"), huella(b"hola"));
        assert_ne!(huella(b"hola"), huella(b"hola "));
        let mut h = Historial::default();
        h.meter(Elemento {
            id: 3,
            huella: Some(huella(b"hola")),
            ..Elemento::default()
        });
        assert_eq!(h.de_la_huella(huella(b"hola")), Some(3));
        assert_eq!(h.de_la_huella(huella(b"adios")), None);
        assert_eq!(
            extracto("  Losa   aligerada\n\nde 20 cm ", 80),
            "Losa aligerada de 20 cm"
        );
        assert_eq!(extracto("uno dos tres cuatro", 12), "uno dos tres…");
        assert_eq!(extracto("uno dos tres cuatro", 11), "uno dos…");
        assert_eq!(extracto(&"x".repeat(50), 10), format!("{}…", "x".repeat(9)));
        // Caso negativo: solo espacios no dan nada que leer.
        assert_eq!(extracto(" \n\t ", 80), "");
    }

    #[test]
    fn un_grupo_es_de_dos_o_mas_piezas() {
        let mut e = Elemento {
            nombre: "a.png".into(),
            piezas: vec!["a.png".into()],
            ..Elemento::default()
        };
        assert!(!e.es_grupo());
        assert_eq!(e.tipo(), Tipo::Imagen);
        e.piezas.push("b.png".into());
        assert!(e.es_grupo());
        assert_eq!(e.tipo(), Tipo::Grupo);
    }

    #[test]
    fn el_tipo_sale_de_la_extension() {
        assert_eq!(Tipo::de_nombre("a.JPG"), Tipo::Imagen);
        assert_eq!(Tipo::de_nombre("informe.pdf"), Tipo::Pdf);
        assert_eq!(Tipo::de_nombre("nota.txt"), Tipo::Texto);
        assert_eq!(Tipo::de_nombre("LEEME"), Tipo::Otro);
        let carpeta = Elemento {
            nombre: "Obra".into(),
            enlace: true,
            ..Elemento::default()
        };
        assert_eq!(carpeta.tipo(), Tipo::Carpeta);
    }

    #[test]
    fn la_fecha_completa_de_un_dia() {
        assert_eq!(fecha_completa(0), (1970, 1, 1));
        // 12-dic-2026 y el 29 de febrero de 2024.
        assert_eq!(fecha_completa(20_799), (2026, 12, 12));
        assert_eq!(fecha_completa(19_782), (2024, 2, 29));
    }

    #[test]
    fn cuando_dice_la_hora_ayer_o_el_dia() {
        // 12-dic-2026 15:30 UTC.
        let ahora = 1_797_089_400_000u64;
        assert_eq!(
            cuando(ahora - 60_000, ahora, 0),
            Cuando::Hoy {
                hora: 15,
                minuto: 29
            }
        );
        // En Lima (UTC-5) son las 10:29.
        assert_eq!(
            cuando(ahora - 60_000, ahora, -300),
            Cuando::Hoy {
                hora: 10,
                minuto: 29
            }
        );
        assert_eq!(cuando(ahora - MS_DIA as u64, ahora, 0), Cuando::Ayer);
        assert_eq!(
            cuando(ahora - 3 * MS_DIA as u64, ahora, 0),
            Cuando::Dia { dia: 9, mes: 12 }
        );
        // Caso negativo: una hora del futuro (otro reloj) cuenta como hoy.
        assert!(matches!(
            cuando(ahora + MS_DIA as u64, ahora, 0),
            Cuando::Hoy { .. }
        ));
    }
}
