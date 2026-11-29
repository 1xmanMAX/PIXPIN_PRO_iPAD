//! **Las palabras que el usuario le ensena a la voz** (Android
//! `agente/PalabrasDelUsuario.kt`, `24ca7223`; el dueno: «el reconocedor
//! detecta bien, pero se equivoca en muchas palabras»). Cada una: como se
//! escribe ([`Palabra::texto`]: «DeepSeek», «Civil 3D»), como suena o lo que
//! se suele oir mal ([`Palabra::suena_como`]: «dipsik», «deep sick») y para
//! que sirve ([`Palabra::para_que`]).
//!
//! - **Se ensenan hablando** al agente («aprendete la palabra DeepSeek»,
//!   «cuando oigas dipsik es DeepSeek»: [`orden_de_voz`]).
//! - **Las usan** la correccion de lo oido ([`terminos`], con margen: las
//!   quiso el usuario, `crate::vocabulario`) y la nube (los `terms` de
//!   Soniox).
//! - **Viajan a los aparatos propios** como la memoria del asistente: un
//!   archivo, `guardados/asistente/palabras-de-voz.json` ([`RUTA`]),
//!   senalado por el mensaje `auto-palabras-de-voz` ([`ID_DEL_MENSAJE`]) del
//!   chat «Asistente». El formato es el de Android (`docs/palabras-de-voz.md`):
//!   cada palabra lleva cuando cambio y las borradas quedan como marca
//!   ([`Palabra::borrada`]) para que dos aparatos se junten ([`juntar`]).
//!
//! Puro: las pruebas son las de `PalabrasDelUsuarioTest.kt`.

use serde_json::{Map, Value, json};

use crate::fonetico::compacto;
use crate::vocabulario::Termino;

/// Dentro de `files/` del movil (en el PC, dentro de la carpeta del chat
/// «Asistente», bajo `android/`).
pub const RUTA: &str = "guardados/asistente/palabras-de-voz.json";
/// El id fijo del mensaje que lo senala (de sistema: no es una burbuja).
pub const ID_DEL_MENSAJE: &str = "auto-palabras-de-voz";
/// El texto de ese mensaje (el mismo en Android).
pub const TEXTO_DEL_MENSAJE: &str = "🗣️ Palabras que enseñaste a la voz (solo va a tus aparatos)";
pub const VERSION: u32 = 1;
/// Como mucho, para que el sesgo y la pista no se coman todo.
pub const MAX_PALABRAS: usize = 500;
pub const MAX_LARGO: usize = 60;
pub const MAX_FORMAS: usize = 8;
const MAX_PARA_QUE: usize = 120;

/// Una palabra ensenada.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Palabra {
    pub texto: String,
    pub suena_como: Vec<String>,
    pub para_que: String,
    /// Cuando se puso o cambio (ms de la epoca Unix).
    pub cambiada: i64,
    pub borrada: bool,
}

impl Palabra {
    /// Como se reconoce: sin tildes, mayusculas ni espacios.
    pub fn clave(&self) -> String {
        clave_de(&self.texto)
    }
}

pub fn clave_de(t: &str) -> String {
    compacto(t)
}

/// Sin saltos ni caracteres de control, un espacio entre palabras, sin
/// comillas ni puntuacion a los lados, [`MAX_LARGO`] letras como mucho.
pub fn limpiar(s: &str) -> String {
    let unido = s
        .chars()
        .map(|c| if c.is_control() { ' ' } else { c })
        .collect::<String>()
        .split_whitespace()
        .collect::<Vec<_>>()
        .join(" ");
    let quitar = |c: char| {
        matches!(
            c,
            '"' | '«' | '»' | '“' | '”' | '\'' | '.' | ',' | ';' | ':'
        )
    };
    unido
        .trim_matches(quitar)
        .trim()
        .chars()
        .take(MAX_LARGO)
        .collect()
}

fn recortar(s: &str, n: usize) -> String {
    s.chars().take(n).collect()
}

/// **El archivo** de `palabras` (todas, tambien las borradas: asi viaja la
/// marca).
pub fn a_json(palabras: &[Palabra]) -> String {
    let lista: Vec<Value> = palabras
        .iter()
        .map(|p| {
            let mut o = Map::new();
            o.insert("texto".into(), json!(p.texto));
            if !p.suena_como.is_empty() {
                o.insert("suena_como".into(), json!(p.suena_como));
            }
            if !p.para_que.trim().is_empty() {
                o.insert("para_que".into(), json!(p.para_que));
            }
            o.insert("cambiada".into(), json!(p.cambiada));
            if p.borrada {
                o.insert("borrada".into(), json!(true));
            }
            Value::Object(o)
        })
        .collect();
    serde_json::to_string_pretty(&json!({ "version": VERSION, "palabras": lista }))
        .unwrap_or_default()
}

/// **Lee el archivo** (lo que no se entiende se salta; nunca falla).
pub fn de_json(t: &str) -> Vec<Palabra> {
    let Ok(raiz) = serde_json::from_str::<Value>(t) else {
        return Vec::new();
    };
    raiz.get("palabras")
        .and_then(Value::as_array)
        .into_iter()
        .flatten()
        .filter_map(|e| {
            let o = e.as_object()?;
            let texto = limpiar(o.get("texto")?.as_str()?);
            if texto.is_empty() {
                return None;
            }
            let suena_como = o
                .get("suena_como")
                .and_then(Value::as_array)
                .into_iter()
                .flatten()
                .filter_map(Value::as_str)
                .map(limpiar)
                .filter(|f| !f.is_empty())
                .take(MAX_FORMAS)
                .collect();
            Some(Palabra {
                texto,
                suena_como,
                para_que: recortar(
                    &limpiar(o.get("para_que").and_then(Value::as_str).unwrap_or("")),
                    MAX_PARA_QUE,
                ),
                cambiada: o.get("cambiada").and_then(Value::as_i64).unwrap_or(0),
                borrada: o.get("borrada").and_then(Value::as_bool) == Some(true),
            })
        })
        .collect()
}

/// **Junta dos listas** (dos aparatos que cambiaron a la vez): por cada
/// palabra, la que cambio mas tarde, aunque sea una marca de borrado.
pub fn juntar(a: &[Palabra], b: &[Palabra]) -> Vec<Palabra> {
    let mut r: Vec<Palabra> = Vec::new();
    for p in a.iter().chain(b) {
        let k = p.clave();
        if k.is_empty() {
            continue;
        }
        match r.iter_mut().find(|x| x.clave() == k) {
            Some(antes) if p.cambiada >= antes.cambiada => *antes = p.clone(),
            Some(_) => {}
            None => r.push(p.clone()),
        }
    }
    r
}

/// **Pone (o cambia) una palabra** en `lista`. Las formas se juntan con las
/// que ya tenia, sin repetir ni poner la palabra misma.
pub fn poner(
    lista: &[Palabra],
    texto: &str,
    suena_como: &[String],
    para_que: &str,
    ahora: i64,
) -> Vec<Palabra> {
    let t = limpiar(texto);
    let k = clave_de(&t);
    if k.is_empty() {
        return lista.to_vec();
    }
    let antes = lista.iter().find(|p| p.clave() == k && !p.borrada);
    let mut formas: Vec<String> = Vec::new();
    for f in antes
        .map(|p| p.suena_como.as_slice())
        .unwrap_or_default()
        .iter()
        .chain(suena_como)
    {
        let l = limpiar(f);
        if !l.is_empty() && clave_de(&l) != k && !formas.iter().any(|x| clave_de(x) == clave_de(&l))
        {
            formas.push(l);
        }
    }
    let sobra = formas.len().saturating_sub(MAX_FORMAS);
    formas.drain(..sobra);
    let para_que = match recortar(&limpiar(para_que), MAX_PARA_QUE) {
        p if p.is_empty() => antes.map(|a| a.para_que.clone()).unwrap_or_default(),
        p => p,
    };
    let mut r: Vec<Palabra> = lista.iter().filter(|p| p.clave() != k).cloned().collect();
    r.push(Palabra {
        texto: t,
        suena_como: formas,
        para_que,
        cambiada: ahora,
        borrada: false,
    });
    if r.iter().filter(|p| !p.borrada).count() > MAX_PALABRAS {
        r.remove(0);
    }
    r
}

/// **Quita una palabra**: queda su marca de borrado, que viaja. `None` si no
/// estaba.
pub fn quitar(lista: &[Palabra], texto: &str, ahora: i64) -> Option<Vec<Palabra>> {
    let k = clave_de(texto);
    if !lista.iter().any(|p| p.clave() == k && !p.borrada) {
        return None;
    }
    Some(
        lista
            .iter()
            .map(|p| {
                if p.clave() == k {
                    Palabra {
                        borrada: true,
                        cambiada: ahora,
                        ..p.clone()
                    }
                } else {
                    p.clone()
                }
            })
            .collect(),
    )
}

/// Las de verdad (sin las borradas), las ultimas primero.
pub fn vigentes(lista: &[Palabra]) -> Vec<Palabra> {
    let mut v: Vec<Palabra> = lista.iter().filter(|p| !p.borrada).cloned().collect();
    v.sort_by_key(|p| std::cmp::Reverse(p.cambiada));
    v
}

/// **Los terminos** para la correccion de lo oido (con margen: las ensenó el
/// usuario).
pub fn terminos(lista: &[Palabra]) -> Vec<Termino> {
    vigentes(lista)
        .iter()
        .map(|p| {
            let formas: Vec<&str> = p.suena_como.iter().map(String::as_str).collect();
            Termino::nuevo(&p.texto, &formas, true)
        })
        .collect()
}

// ------------------------------------------------------------ las ordenes habladas

/// Lo que pide una orden hablada: aprender `palabra` (con lo que se oye
/// mal), u olvidarla.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Orden {
    pub palabra: String,
    pub suena_como: Vec<String>,
    pub para_que: String,
    pub olvidar: bool,
}

/// Una palabra de lo dicho: tal cual y para comparar (minusculas, sin
/// la puntuacion de los lados).
struct Pieza<'a> {
    tal_cual: &'a str,
    llana: String,
}

fn piezas(t: &str) -> Vec<Pieza<'_>> {
    t.split_whitespace()
        .map(|w| Pieza {
            tal_cual: w,
            llana: w
                .trim_matches(|c: char| !c.is_alphanumeric() && c != '\'')
                .to_lowercase(),
        })
        .collect()
}

fn unir(p: &[Pieza<'_>]) -> String {
    p.iter().map(|x| x.tal_cual).collect::<Vec<_>>().join(" ")
}

/// Si en `p[i..]` empieza una de `frases` (cada una, palabras separadas por
/// espacios): cuantas palabras ocupa.
fn empieza(p: &[Pieza<'_>], i: usize, frases: &[&str]) -> Option<usize> {
    frases.iter().find_map(|f| {
        let w: Vec<&str> = f.split(' ').collect();
        (i + w.len() <= p.len() && w.iter().enumerate().all(|(k, x)| p[i + k].llana == *x))
            .then_some(w.len())
    })
}

/// Lo de delante que no cuenta («oye», «agente», «por favor»).
fn cortesia(p: &[Pieza<'_>]) -> usize {
    empieza(p, 0, &["por favor", "oye", "agente"]).unwrap_or(0)
}

const OLVIDA: &[&str] = &[
    "olvidate de",
    "olvídate de",
    "olvida",
    "borra",
    "quita",
    "forget",
    "remove",
    "delete",
];
const APRENDE: &[&str] = &[
    "apréndete",
    "aprendete",
    "aprende",
    "aprénde",
    "aprender",
    "memoriza",
    "recuerda",
    "añade",
    "anade",
    "agrega",
    "learn",
    "remember",
    "add",
];
const ARTICULOS: &[&str] = &["la", "el", "esta", "the", "this"];
const NOMBRE: &[&str] = &[
    "palabra", "término", "termino", "nombre", "word", "term", "name",
];
const CUANDO: &[&str] = &["cuando", "si"];
const OIGAS: &[&str] = &[
    "te digo",
    "oigas",
    "escuches",
    "oyes",
    "escuchas",
    "entiendas",
    "digo",
    "diga",
];
const ES: &[&str] = &[
    "quiero decir",
    "me refiero a",
    "es",
    "son",
    "escribe",
    "significa",
    "pon",
];
const WHEN: &[&str] = &["when", "if"];
const HEAR: &[&str] = &["you hear", "i say"];
const ITS: &[&str] = &[
    "it is", "i mean", "it's", "its", "write", "means", "that's", "thats",
];
const QUE_ES: &[&str] = &[
    "que es",
    "que sirve para",
    "que significa",
    "which is",
    "that is",
    "it's a",
];
const SUENA: &[&str] = &[
    "que suena como",
    "que suena",
    "suena como",
    "suena",
    "se oye como",
    "se oye",
    "se pronuncia",
    "sounds like",
    "pronounced",
];

/// La primera vez, desde `desde` (y tras al menos una palabra), que empieza
/// una de `frases`: donde y cuantas palabras ocupa.
fn buscar(p: &[Pieza<'_>], desde: usize, frases: &[&str]) -> Option<(usize, usize)> {
    (desde + 1..p.len()).find_map(|i| empieza(p, i, frases).map(|n| (i, n)))
}

/// «DeepSeek, que es un modelo de IA»: la palabra y para que sirve.
fn partir_para_que(p: &[Pieza<'_>]) -> (String, String) {
    match buscar(p, 0, QUE_ES) {
        Some((i, n)) if i + n < p.len() => (
            limpiar(&unir(&p[..i])),
            recortar(&limpiar(&unir(&p[i + n..])), MAX_PARA_QUE),
        ),
        _ => (limpiar(&unir(p)), String::new()),
    }
}

/// «oido» → «palabra»: lo de una orden «cuando oigas X es Y».
fn de_oido_a_palabra(oido: &[Pieza<'_>], palabra: &[Pieza<'_>]) -> Option<Orden> {
    let oido = limpiar(&unir(oido));
    let (palabra, para_que) = partir_para_que(palabra);
    if palabra.is_empty() {
        return None;
    }
    let suena_como = if oido.is_empty() || clave_de(&oido) == clave_de(&palabra) {
        Vec::new()
    } else {
        vec![oido]
    };
    Some(Orden {
        palabra,
        suena_como,
        para_que,
        olvidar: false,
    })
}

/// **La orden hablada de `texto`**, si es ensenar u olvidar una palabra.
pub fn orden_de_voz(texto: &str) -> Option<Orden> {
    let t = texto.trim();
    if t.is_empty() || t.chars().count() > 200 {
        return None;
    }
    let p = piezas(t);
    let i = cortesia(&p);
    // Olvidar: «olvida la palabra Revit».
    if let Some(n) = empieza(&p, i, OLVIDA) {
        let mut j = i + n;
        j += empieza(&p, j, &["la", "el", "the"]).unwrap_or(0);
        if let Some(m) = empieza(&p, j, &["palabra", "término", "termino", "word", "term"]) {
            let palabra = limpiar(&unir(&p[j + m..]));
            return (!palabra.is_empty()).then(|| Orden {
                palabra,
                olvidar: true,
                ..Default::default()
            });
        }
    }
    // «cuando oigas dipsik es DeepSeek».
    if let Some(n) = empieza(&p, i, CUANDO)
        && let Some(m) = empieza(&p, i + n, OIGAS)
    {
        let desde = i + n + m;
        if let Some((k, l)) = buscar(&p, desde, ES)
            && k + l < p.len()
        {
            return de_oido_a_palabra(&p[desde..k], &p[k + l..]);
        }
    }
    // «when you hear deep sick it's DeepSeek».
    if let Some(n) = empieza(&p, i, WHEN)
        && let Some(m) = empieza(&p, i + n, HEAR)
    {
        let desde = i + n + m;
        if let Some((k, l)) = buscar(&p, desde, ITS)
            && k + l < p.len()
        {
            return de_oido_a_palabra(&p[desde..k], &p[k + l..]);
        }
    }
    // «Aprendete la palabra DeepSeek, que suena dipsik».
    if let Some(n) = empieza(&p, i, APRENDE) {
        let mut j = i + n;
        j += empieza(&p, j, ARTICULOS).unwrap_or(0);
        if let Some(m) = empieza(&p, j, NOMBRE) {
            let resto = &p[j + m..];
            let (antes, suena_como) = match buscar(resto, 0, SUENA) {
                Some((k, l)) if k + l < resto.len() => {
                    let formas = unir(&resto[k + l..]);
                    let formas: Vec<String> = formas
                        .split(',')
                        .flat_map(|f| {
                            f.split(" o ")
                                .flat_map(|g| g.split(" or "))
                                .map(str::to_string)
                                .collect::<Vec<_>>()
                        })
                        .map(|f| limpiar(&f))
                        .filter(|f| !f.is_empty())
                        .collect();
                    (&resto[..k], formas)
                }
                _ => (resto, Vec::new()),
            };
            let (palabra, para_que) = partir_para_que(antes);
            return (!palabra.is_empty()).then_some(Orden {
                palabra,
                suena_como,
                para_que,
                olvidar: false,
            });
        }
    }
    // «DeepSeek se escribe así»: «dipsik se escribe DeepSeek».
    if let Some((k, l)) = buscar(&p, i, &["se escribe"])
        && k + l < p.len()
    {
        return de_oido_a_palabra(&p[i..k], &p[k + l..]);
    }
    None
}

#[cfg(test)]
mod pruebas {
    //! Las de `PalabrasDelUsuarioTest.kt` que no son del telefono.
    use super::*;

    fn orden(palabra: &str, suena: &[&str], para_que: &str) -> Option<Orden> {
        Some(Orden {
            palabra: palabra.into(),
            suena_como: suena.iter().map(|s| s.to_string()).collect(),
            para_que: para_que.into(),
            olvidar: false,
        })
    }

    #[test]
    fn las_ordenes_habladas_para_ensenar_una_palabra() {
        assert_eq!(
            orden_de_voz("Apréndete la palabra DeepSeek"),
            orden("DeepSeek", &[], "")
        );
        assert_eq!(
            orden_de_voz("cuando oigas dipsik es DeepSeek"),
            orden("DeepSeek", &["dipsik"], "")
        );
        assert_eq!(
            orden_de_voz("Cuando escuches dipsik, escribe DeepSeek."),
            orden("DeepSeek", &["dipsik"], "")
        );
        assert_eq!(
            orden_de_voz("si oyes civil tres de es Civil 3D"),
            orden("Civil 3D", &["civil tres de"], "")
        );
        assert_eq!(
            orden_de_voz("aprende la palabra Kubernetes, que suena kuber netis"),
            orden("Kubernetes", &["kuber netis"], "")
        );
        assert_eq!(
            orden_de_voz("apréndete el nombre Juliaca, que es la obra de cimentación"),
            orden("Juliaca", &[], "la obra de cimentación")
        );
        assert_eq!(
            orden_de_voz("when you hear deep sick it's DeepSeek"),
            orden("DeepSeek", &["deep sick"], "")
        );
        assert_eq!(
            orden_de_voz("learn the word Revit"),
            orden("Revit", &[], "")
        );
        assert_eq!(
            orden_de_voz("olvida la palabra Revit"),
            Some(Orden {
                palabra: "Revit".into(),
                olvidar: true,
                ..Default::default()
            })
        );
        // Lo demas no es ensenar palabras.
        assert_eq!(
            orden_de_voz("busca el paper de DeepSeek en guardados"),
            None
        );
        assert_eq!(orden_de_voz("recuerda comprar pan mañana"), None);
        assert_eq!(orden_de_voz("cuando llegue a casa avísame"), None);
    }

    #[test]
    fn lo_ensenado_lo_usa_la_correccion() {
        use crate::vocabulario::corregir;
        assert_eq!(corregir("abre kuber netis", &[]).texto, "abre kuber netis");
        let l = poner(&[], "Kubernetes", &["kuber netis".into()], "", 1);
        let t = terminos(&l);
        assert_eq!(corregir("abre kuber netis", &t).texto, "abre Kubernetes");
    }

    #[test]
    fn el_archivo_ida_y_vuelta_y_juntar_dos_aparatos() {
        let a = poner(
            &[],
            "DeepSeek",
            &["dipsik".into(), "deep sick".into()],
            "modelo de IA",
            10,
        );
        assert_eq!(de_json(&a_json(&a)), a);
        // Lo mismo dos veces, con otra forma: se juntan sin repetir.
        let b = poner(
            &a,
            "deepseek",
            &["dipsik".into(), "dip seek".into()],
            "",
            20,
        );
        assert_eq!(b.len(), 1);
        assert_eq!(b[0].suena_como, ["dipsik", "deep sick", "dip seek"]);
        assert_eq!(b[0].para_que, "modelo de IA");
        // Quitar deja la marca, que viaja; juntar se queda con lo mas nuevo.
        let quitada = quitar(&b, "DeepSeek", 30).unwrap();
        assert!(vigentes(&quitada).is_empty());
        assert!(de_json(&a_json(&quitada))[0].borrada);
        assert!(quitar(&quitada, "DeepSeek", 40).is_none());
        let otro = poner(&[], "Civil 3D", &[], "", 25);
        let mut otro_y_b = otro.clone();
        otro_y_b.extend(b);
        let junto = juntar(&quitada, &otro_y_b);
        let v: Vec<String> = vigentes(&junto).into_iter().map(|p| p.texto).collect();
        assert_eq!(v, ["Civil 3D"]);
        // Lo que no se entiende, fuera (sin fallar).
        assert!(de_json("no es json").is_empty());
        let ok = de_json(r#"{"palabras":[{"texto":""},{"texto":"Ok","cambiada":"x"},5]}"#);
        assert_eq!(ok.len(), 1);
        assert_eq!(ok[0].texto, "Ok");
        // El formato de Android.
        let j = a_json(&a);
        assert!(
            j.contains(r#""suena_como""#) && j.contains(r#""version": 1"#),
            "{j}"
        );
    }
}
