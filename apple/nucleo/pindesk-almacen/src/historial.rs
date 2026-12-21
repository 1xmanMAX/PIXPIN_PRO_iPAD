//! **El historial de cambios por fila** (especificacion §11.2;
//! `bases/almacen/HistorialDeFilas.kt` de Android):
//! `<raiz>/mesa/historial/<IdBase>.jsonl`, **local** (no viaja), una linea
//! por registro cambiado:
//!
//! `{"fila","k","id","antes","despues","cuando","aparato","origen","choque"?}`
//! (`antes`/`despues` = el registro entero, o null si no estaba / se quito),
//! en JSON canonico como Android.
//!
//! `origen`: [`LOCAL`], [`SINCRO`], [`RESCATE`], [`DESHACER`], [`IA`],
//! [`REGLA`], [`IMPORTACION`]. Se recorta a [`DIAS`] dias (medidos desde la
//! entrada mas nueva, no desde el reloj) y a [`TOPE`] bytes por base (lo mas
//! viejo sale primero); el recorte reescribe con `duradero` (o lo de antes
//! entero o lo recortado entero). **Escribir nunca rompe a quien escribe**:
//! los fallos se tragan. Se apunta sin la llave de los chats (N3).

use std::collections::{BTreeSet, HashMap};
use std::path::{Path, PathBuf};
use std::sync::{Mutex, MutexGuard, OnceLock};

use pindesk_bases::formato::DocumentoDeRegistros;
use pindesk_bases::json::{self, Json, Objeto};

use crate::contrato::Mensaje;

pub const LOCAL: &str = "local";
pub const SINCRO: &str = "sincro";
pub const RESCATE: &str = "rescate";
pub const DESHACER: &str = "deshacer";
pub const IA: &str = "ia";
pub const REGLA: &str = "regla";
pub const IMPORTACION: &str = "importacion";

pub const DIAS: i64 = 90;
pub const TOPE: u64 = 20 * 1024 * 1024;
const DIA_MS: i64 = 86_400_000;

/// Una entrada del historial.
#[derive(Clone, Debug, PartialEq)]
pub struct Entrada {
    pub fila: String,
    pub k: String,
    pub id: String,
    pub antes: Option<Objeto>,
    pub despues: Option<Objeto>,
    pub cuando: i64,
    pub aparato: String,
    pub origen: String,
    pub choque: bool,
}

fn cerrojo() -> MutexGuard<'static, HashMap<PathBuf, i64>> {
    // Cuando se recorto por ultima vez cada archivo en este proceso.
    static C: OnceLock<Mutex<HashMap<PathBuf, i64>>> = OnceLock::new();
    C.get_or_init(Default::default)
        .lock()
        .unwrap_or_else(|e| e.into_inner())
}

fn ahora_ms() -> i64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(0, |d| d.as_millis() as i64)
}

/// El historial de una raiz de datos.
#[derive(Clone, Debug)]
pub struct HistorialDeFilas {
    carpeta: PathBuf,
}

impl HistorialDeFilas {
    pub fn de(raiz: &Path) -> HistorialDeFilas {
        HistorialDeFilas {
            carpeta: raiz.join("mesa").join("historial"),
        }
    }

    fn archivo(&self, base: &str) -> PathBuf {
        let limpio: String = base
            .chars()
            .map(|c| {
                if c.is_ascii_alphanumeric() || c == '_' || c == '-' {
                    c
                } else {
                    '_'
                }
            })
            .collect();
        self.carpeta.join(format!("{limpio}.jsonl"))
    }

    /// Apunta `entradas` en el historial de `base`.
    pub fn apuntar(&self, base: &str, entradas: &[Entrada]) {
        if entradas.is_empty() {
            return;
        }
        let mut recortado = cerrojo();
        let _ = (|| -> std::io::Result<()> {
            std::fs::create_dir_all(&self.carpeta)?;
            let f = self.archivo(base);
            let texto: String = entradas.iter().map(|e| linea(e) + "\n").collect();
            pindesk_sistema::duradero::anadir(&f, texto.as_bytes())?;
            // Por tamano en seguida; por antiguedad, como mucho una vez al
            // dia por coleccion (revision S4, M5).
            let ahora = entradas.iter().map(|e| e.cuando).max().unwrap_or(0);
            let hoy = ahora_ms();
            let largo = std::fs::metadata(&f).map(|m| m.len()).unwrap_or(0);
            if largo > TOPE || hoy - recortado.get(&f).copied().unwrap_or(0) > DIA_MS {
                recortar_archivo(&f, ahora)?;
                recortado.insert(f, hoy);
            }
            Ok(())
        })();
    }

    /// Apunta lo que cambio de un documento de registros (fila, base,
    /// pagina) de `antes` a `despues`, registro a registro.
    pub fn apuntar_mensaje(
        &self,
        antes: Option<&Mensaje>,
        despues: &Mensaje,
        origen: &str,
        aparato: &str,
        cuando: i64,
        choque: bool,
    ) {
        let Some(d) = DocumentoDeRegistros::leer(&despues.texto) else {
            return;
        };
        let a = antes.and_then(|m| DocumentoDeRegistros::leer(&m.texto));
        let fila = despues.codigo_unico();
        let Some(base) = base_de(&d, &fila) else {
            return;
        };
        self.apuntar(
            &base,
            &diferencias(&fila, a.as_ref(), &d, cuando, aparato, origen, choque),
        );
    }

    /// Las entradas de `base`, de la mas vieja a la mas nueva; las de
    /// `fila` si se da.
    pub fn entradas(&self, base: &str, fila: Option<&str>) -> Vec<Entrada> {
        let _c = cerrojo();
        std::fs::read_to_string(self.archivo(base))
            .map(|t| {
                t.lines()
                    .filter_map(leer)
                    .filter(|e| fila.is_none_or(|f| e.fila == f))
                    .collect()
            })
            .unwrap_or_default()
    }

    /// Quita lo que pasa de [`DIAS`] dias y deja el archivo por debajo de
    /// [`TOPE`].
    pub fn recortar(&self, base: &str, ahora: i64) -> std::io::Result<()> {
        let _c = cerrojo();
        let f = self.archivo(base);
        if f.is_file() {
            recortar_archivo(&f, ahora)?;
        }
        Ok(())
    }
}

fn recortar_archivo(f: &Path, ahora: i64) -> std::io::Result<()> {
    let limite = ahora - DIAS * DIA_MS;
    let texto = std::fs::read_to_string(f)?;
    let lineas: Vec<&str> = texto
        .lines()
        .filter(|l| leer(l).is_some_and(|e| e.cuando >= limite))
        .collect();
    let mut bytes: u64 = lineas.iter().map(|l| l.len() as u64 + 1).sum();
    let mut desde = 0;
    while bytes > TOPE * 3 / 4 && desde < lineas.len() {
        bytes -= lineas[desde].len() as u64 + 1;
        desde += 1;
    }
    let salida: String = lineas[desde..].iter().map(|l| format!("{l}\n")).collect();
    pindesk_sistema::duradero::escribir(f, salida.as_bytes())
}

/// La coleccion de un documento: `cab.base` en una fila; el codigo del
/// propio mensaje en una `basedatos`; `paginas` en una pagina.
pub fn base_de(d: &DocumentoDeRegistros, uid: &str) -> Option<String> {
    match d.tipo()? {
        "basedatos" => Some(uid.to_string()),
        "fila" => d
            .cabecera
            .get("base")
            .and_then(Json::como_texto)
            .map(str::to_string),
        "pagina" => Some("paginas".into()),
        _ => None,
    }
}

/// Registro a registro (tambien la cabecera, como `("cab","cab")`), lo que
/// cambio de `a` a `d`, en el orden de Android (por `k` y luego por `id`).
pub fn diferencias(
    fila: &str,
    a: Option<&DocumentoDeRegistros>,
    d: &DocumentoDeRegistros,
    cuando: i64,
    aparato: &str,
    origen: &str,
    choque: bool,
) -> Vec<Entrada> {
    let entrada = |k: &str, id: &str, antes: Option<Objeto>, despues: Option<Objeto>| Entrada {
        fila: fila.into(),
        k: k.into(),
        id: id.into(),
        antes,
        despues,
        cuando,
        aparato: aparato.into(),
        origen: origen.into(),
        choque,
    };
    let mut salida = Vec::new();
    if a.is_none_or(|a| a.cabecera != d.cabecera) {
        salida.push(entrada(
            "cab",
            "cab",
            a.map(|a| a.cabecera.clone()),
            Some(d.cabecera.clone()),
        ));
    }
    let mapa = |doc: Option<&DocumentoDeRegistros>| -> HashMap<(String, String), Objeto> {
        let mut m = HashMap::new();
        for r in doc.map(|d| d.registros.as_slice()).unwrap_or_default() {
            // `associate`: el ultimo con la misma clave gana.
            m.insert((r.k.clone(), r.id.clone()), r.json.clone());
        }
        m
    };
    let antes = mapa(a);
    let despues = mapa(Some(d));
    let mut claves: Vec<&(String, String)> = antes
        .keys()
        .chain(despues.keys())
        .collect::<BTreeSet<_>>()
        .into_iter()
        .collect();
    claves.sort_by(|x, y| {
        json::comparar_utf16(&x.0, &y.0).then_with(|| json::comparar_utf16(&x.1, &y.1))
    });
    for c in claves {
        let x = antes.get(c);
        let y = despues.get(c);
        if x != y {
            salida.push(entrada(&c.0, &c.1, x.cloned(), y.cloned()));
        }
    }
    salida
}

fn linea(e: &Entrada) -> String {
    let mut o = Objeto::new();
    o.insert("fila".into(), Json::texto(&e.fila));
    o.insert("k".into(), Json::texto(&e.k));
    o.insert("id".into(), Json::texto(&e.id));
    o.insert(
        "antes".into(),
        e.antes.clone().map_or(Json::Nulo, Json::Objeto),
    );
    o.insert(
        "despues".into(),
        e.despues.clone().map_or(Json::Nulo, Json::Objeto),
    );
    o.insert("cuando".into(), Json::entero(e.cuando));
    o.insert("aparato".into(), Json::texto(&e.aparato));
    o.insert("origen".into(), Json::texto(&e.origen));
    if e.choque {
        o.insert("choque".into(), Json::Logico(true));
    }
    json::escribir_objeto(&o)
}

fn leer(l: &str) -> Option<Entrada> {
    let o = json::objeto(l)?;
    let t = |k: &str| o.get(k).and_then(Json::como_texto).map(str::to_string);
    Some(Entrada {
        fila: t("fila")?,
        k: t("k")?,
        id: t("id")?,
        antes: o.get("antes").and_then(Json::como_objeto).cloned(),
        despues: o.get("despues").and_then(Json::como_objeto).cloned(),
        cuando: o
            .get("cuando")
            .and_then(Json::contenido)
            .and_then(|c| c.parse().ok())
            .unwrap_or(0),
        aparato: t("aparato").unwrap_or_default(),
        origen: t("origen").unwrap_or_default(),
        choque: matches!(o.get("choque"), Some(Json::Logico(true))),
    })
}

#[cfg(test)]
mod pruebas {
    use super::*;

    fn carpeta() -> PathBuf {
        let d = std::env::temp_dir().join(format!(
            "pindesk-historial-{}-{}",
            std::process::id(),
            ahora_ms()
        ));
        let _ = std::fs::remove_dir_all(&d);
        d
    }

    fn e(fila: &str, cuando: i64) -> Entrada {
        Entrada {
            fila: fila.into(),
            k: "x".into(),
            id: "p1".into(),
            antes: None,
            despues: Some(Objeto::from([("v".to_string(), Json::entero(1))])),
            cuando,
            aparato: "A1".into(),
            origen: LOCAL.into(),
            choque: false,
        }
    }

    #[test]
    fn apunta_lee_y_recorta_por_dias() {
        let d = carpeta();
        let h = HistorialDeFilas::de(&d);
        let ahora = 100 * DIA_MS;
        h.apuntar("b/1", &[e("f1", ahora - 1), e("f2", ahora)]);
        assert_eq!(h.entradas("b/1", None).len(), 2);
        assert_eq!(h.entradas("b/1", Some("f2")).len(), 1);
        // Al apuntar ya se recorta lo de hace mas de 90 dias de lo ultimo.
        h.apuntar("b/2", &[e("f1", 1), e("f2", ahora)]);
        assert_eq!(h.entradas("b/2", None).len(), 1);
        h.recortar("b/1", ahora + DIAS * DIA_MS).unwrap();
        let quedan = h.entradas("b/1", None);
        assert_eq!(quedan.len(), 1);
        assert_eq!(quedan[0], e("f2", ahora));
        assert!(d.join("mesa/historial/b_1.jsonl").is_file());
        let _ = std::fs::remove_dir_all(&d);
    }

    #[test]
    fn diferencias_registro_a_registro() {
        let a = DocumentoDeRegistros::leer(
            "{\"k\":\"cab\",\"id\":\"cab\",\"doc\":\"fila\",\"base\":\"B\"}\n{\"k\":\"x\",\"id\":\"p1\",\"v\":1}\n{\"k\":\"x\",\"id\":\"p2\",\"v\":2}",
        )
        .unwrap();
        let d = DocumentoDeRegistros::leer(
            "{\"k\":\"cab\",\"id\":\"cab\",\"doc\":\"fila\",\"base\":\"B\"}\n{\"k\":\"x\",\"id\":\"p1\",\"v\":3}\n{\"k\":\"x\",\"id\":\"p3\",\"v\":4}",
        )
        .unwrap();
        assert_eq!(base_de(&d, "F").as_deref(), Some("B"));
        let l = diferencias("F", Some(&a), &d, 5, "A1", LOCAL, false);
        let ids: Vec<&str> = l.iter().map(|e| e.id.as_str()).collect();
        assert_eq!(ids, ["p1", "p2", "p3"]);
        assert!(l[1].despues.is_none() && l[2].antes.is_none());
        // Sin antes: tambien la cabecera.
        assert_eq!(diferencias("F", None, &d, 5, "A1", LOCAL, false).len(), 3);
        // La linea es JSON canonico y se vuelve a leer igual.
        assert_eq!(leer(&linea(&l[0])).unwrap(), l[0]);
    }
}
