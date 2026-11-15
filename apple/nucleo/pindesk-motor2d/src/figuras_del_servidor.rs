//! **Las figuras de serie, desde el servidor** (Android v0.207.0, 11-nov-2026,
//! el usuario: «que todas las figuras esten en el servidor; que cada uno
//! descargue lo que necesita, elija solo algunas y haga su propia lista»).
//!
//! El servidor de PinDesk (`servidor/pindesk/src/figuras.mjs`, el de Android)
//! reparte las figuras de serie **por paquetes, uno por categoria**:
//!
//! ```text
//! GET /v1/figuras        -> {"version", "paquetes": [{"id", "nombre", "n", "bytes", "sha256"}]}
//! GET /v1/figuras/<id>   -> el paquete: gzip de un JSON con sus figuras (el formato de `figuras.json`)
//! ```
//!
//! Sin cuenta (son de todos) y con un tope por IP. Cada paquete lleva su
//! huella (`sha256` del gzip, que es tambien su `ETag`).
//!
//! Aqui, lo puro, sin red ni disco, para probarlo en Linux: leer el indice,
//! el id de un paquete por su categoria (el mismo `idDePaquete` del
//! servidor), ordenar como el menu, y las dos cosas que se hacen con lo
//! bajado: **descargarlo** (sus figuras entran en la biblioteca por su id,
//! como las de serie que ya trae el PC) y **elegir algunas para «Mias»**
//! (copias con id nuevo y sin la categoria, como `anadirAMias` del movil).
//! El gzip y la huella son de la app (`apps/pindesk`), que ya trae `flate2`
//! y `sha2`.

use serde_json::Value;

use crate::biblioteca::{self, FiguraGuardada};
use crate::figuras_de_serie::{CATEGORIAS, SEPARADOR, categoria_de};

/// La ruta del indice en el servidor.
pub const RUTA: &str = "/v1/figuras";

/// Un paquete del indice: una categoria de las de serie.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Paquete {
    /// `[a-z0-9-]{1,80}`: va tal cual en la ruta y en el nombre del fichero.
    pub id: String,
    /// La categoria («Planta: cocina y baño»).
    pub nombre: String,
    /// Cuantas figuras trae.
    pub n: usize,
    /// Lo que pesa el gzip.
    pub bytes: u64,
    /// La huella del gzip (hex), o vacia si el servidor no la dio.
    pub sha256: String,
}

/// El indice entero.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Indice {
    pub version: String,
    pub paquetes: Vec<Paquete>,
}

impl Indice {
    /// Cuantas figuras hay en todos.
    pub fn figuras(&self) -> usize {
        self.paquetes.iter().map(|p| p.n).sum()
    }
}

/// **Si un id de paquete vale**: el mismo patron que mira el servidor
/// (`^[a-z0-9-]{1,80}$`). Un id que no lo cumple no se pide ni se guarda en
/// el disco: no puede salirse de la carpeta.
pub fn id_valido(id: &str) -> bool {
    (1..=80).contains(&id.len())
        && id
            .bytes()
            .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'-')
}

/// La ruta de un paquete en el servidor, o `None` si el id no vale.
pub fn ruta_de(id: &str) -> Option<String> {
    id_valido(id).then(|| format!("{RUTA}/{id}"))
}

/// **El indice en JSON** a [`Indice`]: lo que no tiene pinta de paquete
/// (sin id, o con uno que no vale) se salta. `None` si no es el JSON del
/// indice.
pub fn leer_indice(texto: &str) -> Option<Indice> {
    let v: Value = serde_json::from_str(texto).ok()?;
    let lista = v.get("paquetes")?.as_array()?;
    let texto_de = |p: &Value, k: &str| p.get(k).and_then(Value::as_str).map(str::to_string);
    let paquetes = lista
        .iter()
        .filter_map(|p| {
            let id = texto_de(p, "id").filter(|i| id_valido(i))?;
            Some(Paquete {
                nombre: texto_de(p, "nombre")
                    .filter(|n| !n.trim().is_empty())
                    .unwrap_or_else(|| id.clone()),
                n: p.get("n").and_then(Value::as_u64).unwrap_or(0) as usize,
                bytes: p.get("bytes").and_then(Value::as_u64).unwrap_or(0),
                sha256: texto_de(p, "sha256")
                    .filter(|h| h.len() == 64 && h.bytes().all(|b| b.is_ascii_hexdigit()))
                    .map(|h| h.to_ascii_lowercase())
                    .unwrap_or_default(),
                id,
            })
        })
        .collect();
    Some(Indice {
        version: texto_de(&v, "version").unwrap_or_default(),
        paquetes,
    })
}

/// **Ordenados como el menu del PC** ([`CATEGORIAS`]); los que no son de
/// ninguna, detras, en el orden en que llegaron.
pub fn ordenar(paquetes: &mut [Paquete]) {
    paquetes.sort_by_key(|p| {
        CATEGORIAS
            .iter()
            .position(|c| *c == p.nombre)
            .unwrap_or(usize::MAX)
    });
}

/// Sin tildes, para el id (lo que hace `normalize("NFD")` y quitar las
/// marcas en el servidor, para las letras que salen en las categorias).
fn sin_tilde(c: char) -> char {
    match c {
        'á' | 'à' | 'ä' | 'â' | 'ã' | 'Á' | 'À' | 'Ä' | 'Â' | 'Ã' => 'a',
        'é' | 'è' | 'ë' | 'ê' | 'É' | 'È' | 'Ë' | 'Ê' => 'e',
        'í' | 'ì' | 'ï' | 'î' | 'Í' | 'Ì' | 'Ï' | 'Î' => 'i',
        'ó' | 'ò' | 'ö' | 'ô' | 'õ' | 'Ó' | 'Ò' | 'Ö' | 'Ô' | 'Õ' => 'o',
        'ú' | 'ù' | 'ü' | 'û' | 'Ú' | 'Ù' | 'Ü' | 'Û' => 'u',
        'ñ' | 'Ñ' => 'n',
        'ç' | 'Ç' => 'c',
        otra => otra,
    }
}

/// **El id del paquete de una categoria**, el mismo que da el servidor
/// (`idDePaquete`): «Planta: cocina y baño» → «planta-cocina-y-bano».
pub fn id_de(categoria: &str) -> String {
    let mut id = String::new();
    let mut guion = false;
    for c in categoria
        .chars()
        .map(sin_tilde)
        .flat_map(char::to_lowercase)
    {
        if c.is_ascii_lowercase() || c.is_ascii_digit() {
            if guion && !id.is_empty() {
                id.push('-');
            }
            guion = false;
            id.push(c);
        } else {
            guion = true;
        }
    }
    if id.is_empty() { "otras".into() } else { id }
}

/// **Las figuras de un paquete** ya descomprimido (el formato de
/// `figuras.json`, el mismo lector que la biblioteca: nunca falla, salta lo
/// que no entiende).
pub fn leer_paquete(texto: &str) -> Vec<FiguraGuardada> {
    biblioteca::desde_json(texto)
}

/// El nombre sin la categoria («Diario · Gratitud» → «Gratitud»).
pub fn nombre_corto(nombre: &str) -> &str {
    categoria_de(nombre).map_or(nombre, |(_, n)| n)
}

/// **Descargar un paquete**: sus figuras entran en la biblioteca **por su
/// id** (la de serie que ya estaba se sustituye por la del servidor, que es
/// la misma pieza; una nueva va detras). Devuelve cuantas cambiaron.
pub fn fusionar(lista: &mut Vec<FiguraGuardada>, figuras: &[FiguraGuardada]) -> usize {
    let mut cambiadas = 0;
    for f in figuras {
        match lista.iter_mut().find(|x| x.id == f.id) {
            Some(x) if x == f => {}
            Some(x) => {
                *x = f.clone();
                cambiadas += 1;
            }
            None => {
                lista.push(f.clone());
                cambiadas += 1;
            }
        }
    }
    cambiadas
}

/// **Quitar un paquete**: fuera de la biblioteca las figuras con esos ids
/// (las propias no: tienen otro). Devuelve cuantas quito.
pub fn quitar(lista: &mut Vec<FiguraGuardada>, figuras: &[FiguraGuardada]) -> usize {
    let antes = lista.len();
    lista.retain(|x| !figuras.iter().any(|f| f.id == x.id));
    antes - lista.len()
}

/// **Elegir algunas para «Mias»** (`FigurasDelServidor.anadirAMias`): se
/// copian a la lista propia con id nuevo y **sin la categoria** (para que no
/// cuenten como de serie y salgan en «Mis figuras», la lista que viaja al
/// movil como del usuario). Las que ya estan (mismo nombre, sin mirar
/// mayusculas) no se repiten. Devuelve cuantas entraron.
pub fn anadir_a_mias(lista: &mut Vec<FiguraGuardada>, elegidas: &[FiguraGuardada]) -> usize {
    let mut n = 0;
    for f in elegidas {
        let corto = nombre_corto(&f.nombre).trim();
        let corto = if corto.is_empty() { "Figura" } else { corto };
        let ya = lista.iter().any(|x| {
            x.nombre.eq_ignore_ascii_case(corto) || x.nombre.eq_ignore_ascii_case(&f.nombre)
        });
        if ya {
            continue;
        }
        lista.push(FiguraGuardada {
            id: biblioteca::id_nuevo(),
            nombre: corto.chars().take(80).collect(),
            elementos: f.elementos.clone(),
        });
        n += 1;
    }
    n
}

/// Si una figura lleva categoria de serie (su nombre con [`SEPARADOR`]).
pub fn tiene_categoria(f: &FiguraGuardada) -> bool {
    f.nombre.contains(SEPARADOR)
}

#[cfg(test)]
mod pruebas {
    use super::*;
    use crate::elemento::{Elemento, Figura};

    fn figura(id: &str, nombre: &str) -> FiguraGuardada {
        FiguraGuardada {
            id: id.into(),
            nombre: nombre.into(),
            elementos: vec![Elemento {
                figura: Figura::Elipse,
                ancho: 30.0,
                alto: 20.0,
                ..Default::default()
            }],
        }
    }

    const INDICE: &str = r#"{"version":"0123456789abcdef","paquetes":[
        {"id":"diario","nombre":"Diario","n":12,"bytes":3400,"sha256":"AB12ab12ab12ab12ab12ab12ab12ab12ab12ab12ab12ab12ab12ab12ab12ab12"},
        {"id":"planta-cocina-y-bano","nombre":"Planta: cocina y baño","n":20,"bytes":9000,"sha256":"00"},
        {"id":"../servidor.mjs","nombre":"Malo","n":1},
        {"nombre":"Sin id","n":1},
        {"id":"planificacion","n":5,"bytes":100}
    ]}"#;

    #[test]
    fn el_indice_se_lee_y_lo_que_no_es_un_paquete_se_salta() {
        let i = leer_indice(INDICE).unwrap();
        assert_eq!(i.version, "0123456789abcdef");
        let ids: Vec<&str> = i.paquetes.iter().map(|p| p.id.as_str()).collect();
        assert_eq!(ids, ["diario", "planta-cocina-y-bano", "planificacion"]);
        let d = &i.paquetes[0];
        assert_eq!((d.nombre.as_str(), d.n, d.bytes), ("Diario", 12, 3400));
        assert_eq!(d.sha256, "ab12".repeat(16), "la huella, en minusculas");
        // Una huella que no es de 64 hex no se usa (no se compararia nunca).
        assert_eq!(i.paquetes[1].sha256, "");
        // Sin nombre, el id.
        assert_eq!(i.paquetes[2].nombre, "planificacion");
        assert_eq!(i.figuras(), 37);
        // Casos negativos: otra cosa no es un indice.
        assert!(leer_indice("[]").is_none());
        assert!(leer_indice("no es json").is_none());
        assert!(leer_indice(r#"{"error":"sin_figuras"}"#).is_none());
    }

    #[test]
    fn los_paquetes_salen_en_el_orden_del_menu() {
        let mut i = leer_indice(INDICE).unwrap();
        i.paquetes.push(Paquete {
            id: "otras".into(),
            nombre: "Otras".into(),
            n: 1,
            bytes: 1,
            sha256: String::new(),
        });
        ordenar(&mut i.paquetes);
        let nombres: Vec<&str> = i.paquetes.iter().map(|p| p.nombre.as_str()).collect();
        // Planificacion es la primera del menu; «planificacion» sin nombre
        // no es ninguna, y va detras con «Otras».
        assert_eq!(
            nombres,
            ["Diario", "Planta: cocina y baño", "planificacion", "Otras"]
        );
    }

    #[test]
    fn el_id_de_cada_categoria_es_el_del_servidor() {
        // Los de `prueba/figuras.test.mjs`.
        assert_eq!(id_de("Planta: cocina y baño"), "planta-cocina-y-bano");
        assert_eq!(
            id_de("Mapas mentales y organigramas"),
            "mapas-mentales-y-organigramas"
        );
        assert_eq!(id_de("Escala humana"), "escala-humana");
        assert_eq!(id_de("Diario"), "diario");
        assert_eq!(id_de("Física"), "fisica");
        assert_eq!(id_de("Entidad-relación"), "entidad-relacion");
        assert_eq!(id_de("  ¿Qué? "), "que");
        assert_eq!(id_de("···"), "otras");
        // Todas las del menu dan un id que el servidor acepta, y distinto.
        let ids: Vec<String> = CATEGORIAS.iter().map(|c| id_de(c)).collect();
        assert!(ids.iter().all(|i| id_valido(i)), "{ids:?}");
        let mut unicos = ids.clone();
        unicos.sort();
        unicos.dedup();
        assert_eq!(unicos.len(), ids.len());
    }

    #[test]
    fn un_id_que_no_vale_no_hace_ruta() {
        assert_eq!(ruta_de("diario").as_deref(), Some("/v1/figuras/diario"));
        for malo in ["", "../x", "Diario", "a/b", "a b", &"x".repeat(81)] {
            assert!(ruta_de(malo).is_none(), "{malo}");
        }
    }

    #[test]
    fn un_paquete_se_lee_con_el_lector_de_la_biblioteca() {
        let texto = r##"[{"id":"serie-gratitud","nombre":"Diario · Gratitud","propia":true,"elementos":[
            {"id":"a","type":"rectangle","x":10,"y":20,"width":30,"height":10,"strokeColor":"#1e1e1e",
             "backgroundColor":"transparent","opacity":100,"seed":1,"version":1,"isDeleted":false}]},
            {"id":"vacia","nombre":"Diario · Vacia","elementos":[]}]"##;
        let fs = leer_paquete(texto);
        assert_eq!(fs.len(), 1, "la que no tiene piezas no entra");
        assert_eq!(fs[0].id, "serie-gratitud");
        assert_eq!(nombre_corto(&fs[0].nombre), "Gratitud");
        assert!(tiene_categoria(&fs[0]));
        // Normalizada al origen, como toda figura guardada.
        assert_eq!(fs[0].elementos[0].x, 0.0);
        assert!(leer_paquete("{roto").is_empty());
    }

    #[test]
    fn descargar_sustituye_por_id_y_quitar_deja_las_propias() {
        let mut lista = vec![
            figura("mia-1", "Sello"),
            figura("serie-gratitud", "Diario · Gratitud"),
        ];
        let mut nueva = figura("serie-gratitud", "Diario · Gratitud");
        nueva.elementos[0].ancho = 99.0;
        let paquete = vec![nueva, figura("serie-suenos", "Diario · Sueños")];
        assert_eq!(fusionar(&mut lista, &paquete), 2);
        assert_eq!(lista.len(), 3);
        assert_eq!(lista[1].elementos[0].ancho, 99.0, "la del servidor");
        // Otra vez lo mismo: nada cambia.
        assert_eq!(fusionar(&mut lista, &paquete), 0);
        assert_eq!(quitar(&mut lista, &paquete), 2);
        assert_eq!(lista, vec![figura("mia-1", "Sello")]);
    }

    #[test]
    fn elegir_para_mias_copia_sin_categoria_y_sin_repetir() {
        let mut lista = vec![figura("mia-1", "Gratitud")];
        let elegidas = vec![
            figura("serie-gratitud", "Diario · Gratitud"),
            figura("serie-suenos", "Diario · Sueños"),
            figura("serie-suenos", "Diario · Sueños"),
        ];
        assert_eq!(anadir_a_mias(&mut lista, &elegidas), 1);
        assert_eq!(lista.len(), 2);
        let nueva = &lista[1];
        assert_eq!(nueva.nombre, "Sueños");
        assert!(!nueva.id.starts_with("serie-"), "id nuevo: {}", nueva.id);
        assert!(!tiene_categoria(nueva), "va en «Mis figuras»");
        // Caso negativo: nada elegido, nada cambia.
        assert_eq!(anadir_a_mias(&mut lista, &[]), 0);
        assert_eq!(lista.len(), 2);
    }
}
