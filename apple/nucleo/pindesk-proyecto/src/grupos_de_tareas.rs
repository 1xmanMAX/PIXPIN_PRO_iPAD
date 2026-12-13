//! **Los grupos (listas) de tareas del Kanban: crearlos, y archivar los
//! terminados** (Android 0.280, `mini/GruposDeTareas.kt`, `c4d23b3e`,
//! 9-dic-2026; el usuario: «no hay como crear un grupo desde el Kanban; y al
//! crearlo quiero elegir si es de un solo uso —cuando todas sus tareas estan
//! hechas se archiva y deja de verse— o de varios usos —no se archiva nunca
//! solo—; cambiarlo despues y poder ver y recuperar los archivados»).
//!
//! **Donde vive cada cosa.** Un grupo es, como siempre, una lista: un mensaje
//! de la mini-app `tareas` con su titulo (`# Nombre`). Uno nuevo nace en
//! «Mensajes guardados», asi que se ve en el chat, viaja y el movil lo lee
//! como cualquier otra lista. **El uso y el archivado se guardan aparte**
//! ([`Estado`]), por la clave de la lista, como los niveles de aviso: el
//! documento solo lleva casillas. Archivar no borra nada.
//!
//! **Mismo formato que Android** (para que lo guardado se pueda llevar de uno
//! a otro): el JSON de `GruposDeTareas.Estado` (`kotlinx.serialization`, sin
//! los campos vacios), la clave de `TodasLasTareas.Lista.clave`
//! (`<proyecto>/<mensaje>`, con el proyecto **vacio** en «Mensajes
//! guardados»: [`clave_de_android`]) y la misma [`firma`] (el `hashCode` de
//! Java del mismo texto, en hexadecimal con signo).
//!
//! **Reglas** (las de `GruposDeTareasTest`, probadas abajo):
//! - **Lo que ya habia es de varios usos**: sin nada guardado, ninguna lista
//!   se archiva sola.
//! - **Un solo uso se archiva al quedar terminado**: con al menos una tarea y
//!   **todas las principales** (las de primer nivel) hechas, **aunque le
//!   queden subtareas pendientes** (Android 0.285, `d8c5873f`, 11-dic-2026,
//!   el usuario; antes hacian falta tambien todas las subtareas). Las
//!   subtareas pendientes no se tocan: siguen ahi al recuperarlo.
//! - **Un solo uso vacio tambien se archiva** (Android 0.284, `e7a1a905`,
//!   11-dic-2026; el usuario: «las tareas que ya estan vacias y que solo
//!   fueron creadas para una sola vez, que se autoarchiven»), pero no uno
//!   recien creado que se va a llenar: solo **si tuvo tareas y se quedo sin
//!   ninguna** (borradas o movidas; [`Estado::con_tareas`]) o **si lleva
//!   vacio [`VACIO_MS`] (24 h)** contadas desde que se creo y desde que este
//!   aparato lo vio vacio ([`Estado::vacias`]). Y nunca mientras es **el
//!   grupo elegido en el tablero** (se le acaba de quitar la ultima o se va a
//!   llenar); en cuanto se mira otro, se va.
//! - **El Inbox nunca** se archiva.
//! - **Recuperar** la devuelve al tablero tal cual y **no se vuelve a archivar
//!   sola mientras siga igual**.
//! - **Si a una archivada le llega algo nuevo pendiente**, vuelve sola (en
//!   una de un solo uso, una tarea principal: una subtarea pendiente sola no
//!   la saca, porque tampoco impide archivarla; si no, volveria y se
//!   archivaria otra vez sin parar). Archivada a mano (varios usos), cualquier
//!   cosa pendiente nueva la devuelve, como siempre.

use std::collections::{BTreeMap, BTreeSet};

use serde::{Deserialize, Serialize};

/// **El respiro antes de archivar** un grupo terminado (ms): el ultimo clic
/// se ve tachado y, si fue sin querer, se destacha antes de que se vaya.
pub const RESPIRO_MS: u64 = 900;

/// **Lo que un grupo de un solo uso puede estar vacio sin haber tenido
/// tareas** antes de archivarse solo (ms): 24 h.
pub const VACIO_MS: i64 = 24 * 60 * 60 * 1000;

/// Lo mas largo que puede ser el nombre de un grupo.
pub const NOMBRE_MAXIMO: usize = 80;

/// Como se llama la lista adonde va lo apuntado sin destino.
pub const INBOX: &str = "Inbox";

/// Donde se guarda, en la carpeta de datos (la clave `grupos` de las
/// preferencias `tareas` del movil).
pub const FICHERO: &str = "grupos-de-tareas.json";

/// Como se comporta un grupo al terminarse.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Uso {
    Uno,
    Varios,
}

/// **Lo guardado**, por la clave de Android de cada lista: que listas son de
/// un solo uso, cuales estan archivadas (con la [`firma`] que tenian al
/// archivarlas) y cuales se recuperaron (con la suya al recuperarlas).
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Estado {
    #[serde(rename = "unUso", default, skip_serializing_if = "BTreeSet::is_empty")]
    pub un_uso: BTreeSet<String>,
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub archivadas: BTreeMap<String, String>,
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub recuperadas: BTreeMap<String, String>,
    /// Las de un solo uso que este aparato ha visto con alguna tarea: si se
    /// quedan vacias, es que se vaciaron.
    #[serde(
        rename = "conTareas",
        default,
        skip_serializing_if = "BTreeSet::is_empty"
    )]
    pub con_tareas: BTreeSet<String>,
    /// Las de un solo uso vacias, con cuando las vio vacias este aparato por
    /// primera vez (ms).
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub vacias: BTreeMap<String, i64>,
}

impl Estado {
    /// Olvida lo recordado del tamano de la lista `clave`.
    fn olvidar_tamano(&mut self, clave: &str) {
        self.con_tareas.remove(clave);
        self.vacias.remove(clave);
    }
}

/// Una tarea, como la mira esto: su texto crudo, si esta hecha y sus
/// subtareas (crudo, hecha).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Tarea {
    pub crudo: String,
    pub hecha: bool,
    pub subtareas: Vec<(String, bool)>,
}

/// Una lista, como la mira esto: su clave de Android, si es el Inbox, cuando
/// se creo (ms) y sus tareas de primer nivel.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Lista {
    pub clave: String,
    pub inbox: bool,
    pub cuando: i64,
    pub tareas: Vec<Tarea>,
}

/// **La clave de una lista como la escribe Android**: `<proyecto>/<mensaje>`,
/// y en «Mensajes guardados» (que en el movil no tiene proyecto) `/<mensaje>`.
pub fn clave_de_android(proyecto: &str, guardados: bool, mensaje: &str) -> String {
    if guardados {
        format!("/{mensaje}")
    } else {
        format!("{proyecto}/{mensaje}")
    }
}

impl Estado {
    /// Lo guardado; lo roto o lo que no esta se lee como vacio.
    pub fn leer(texto: &str) -> Estado {
        serde_json::from_str(texto).unwrap_or_default()
    }

    /// El JSON de Android (`{"unUso":[…],"archivadas":{…}}`, sin lo vacio).
    pub fn escribir(&self) -> String {
        serde_json::to_string(self).unwrap_or_else(|_| "{}".to_string())
    }

    pub fn uso(&self, clave: &str) -> Uso {
        if self.un_uso.contains(clave) {
            Uso::Uno
        } else {
            Uso::Varios
        }
    }

    pub fn con_uso(&self, clave: &str, uso: Uso) -> Estado {
        let mut e = self.clone();
        match uso {
            Uso::Uno => {
                e.un_uso.insert(clave.to_string());
            }
            Uso::Varios => {
                e.un_uso.remove(clave);
                e.olvidar_tamano(clave);
            }
        }
        e
    }

    pub fn archivada(&self, clave: &str) -> bool {
        self.archivadas.contains_key(clave)
    }

    /// **Archivar a mano** (el menu del grupo): deja de verse, terminada o
    /// no. El Inbox no.
    pub fn archivar(&self, l: &Lista) -> Estado {
        if l.inbox {
            return self.clone();
        }
        let mut e = self.clone();
        e.archivadas.insert(l.clave.clone(), firma(l));
        e.recuperadas.remove(&l.clave);
        e.olvidar_tamano(&l.clave);
        e
    }

    /// **Recuperar**: vuelve al tablero tal cual y no se archiva sola otra vez
    /// mientras siga igual.
    pub fn recuperar(&self, l: &Lista) -> Estado {
        let mut e = self.clone();
        e.archivadas.remove(&l.clave);
        e.recuperadas.insert(l.clave.clone(), firma(l));
        e
    }
}

/// **El `hashCode` de un `String` de Java**: 31·h + cada unidad UTF-16, con
/// la vuelta de un `Int`.
pub fn hash_de_java(s: &str) -> i32 {
    s.encode_utf16()
        .fold(0i32, |h, c| h.wrapping_mul(31).wrapping_add(i32::from(c)))
}

/// `Int.toString(16)` de Kotlin: en minusculas y con el signo delante.
fn hex_con_signo(n: i32) -> String {
    if n < 0 {
        format!("-{:x}", -(i64::from(n)))
    } else {
        format!("{n:x}")
    }
}

/// **Lo que distingue a la lista tal como esta**: sus casillas y si estan
/// hechas (`GruposDeTareas.firma`). Cambia con cualquier tarea nueva o tocada.
pub fn firma(l: &Lista) -> String {
    let texto = l
        .tareas
        .iter()
        .map(|t| {
            let mut s = String::from(if t.hecha { "x " } else { "  " });
            s.push_str(&t.crudo);
            for (crudo, hecha) in &t.subtareas {
                s.push('\n');
                s.push_str(if *hecha { " x " } else { "   " });
                s.push_str(crudo);
            }
            s
        })
        .collect::<Vec<_>>()
        .join("\n");
    format!("{}:{}", hex_con_signo(hash_de_java(&texto)), l.tareas.len())
}

/// Con al menos una tarea y **todas las principales hechas** (Android
/// 0.285): las subtareas pendientes no cuentan.
pub fn terminada(l: &Lista) -> bool {
    !l.tareas.is_empty() && l.tareas.iter().all(|t| t.hecha)
}

fn tiene_pendiente(l: &Lista) -> bool {
    l.tareas
        .iter()
        .any(|t| !t.hecha || t.subtareas.iter().any(|(_, h)| !*h))
}

/// **Si tiene algo por hacer que cuente para el archivado**: en una de un
/// solo uso, solo una tarea principal (las subtareas pendientes no impiden
/// archivarla, asi que tampoco la sacan de archivadas ni le quitan lo de
/// recuperada); en una de varios usos, cualquier cosa, como siempre.
fn pendiente_que_cuenta(l: &Lista, un_uso: bool) -> bool {
    if un_uso {
        l.tareas.iter().any(|t| !t.hecha)
    } else {
        tiene_pendiente(l)
    }
}

/// **El resultado de [`repasar`]**: el estado nuevo, las claves de las que se
/// acaban de archivar y las de las que han vuelto solas.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Repaso {
    pub estado: Estado,
    pub archivadas: Vec<String>,
    pub vueltas: Vec<String>,
    /// Si hay que guardar algo.
    pub cambio: bool,
}

/// **Repasa las listas** tal como estan ahora (`ahora`, en ms): archiva las
/// de un solo uso terminadas y las vacias que ya toca (ver arriba; nunca la
/// `elegida`, la clave del grupo que se mira en el tablero), devuelve al
/// tablero las archivadas a las que llego algo pendiente y olvida las
/// recuperadas que ya volvieron a tener algo por hacer.
pub fn repasar(e: &Estado, listas: &[Lista], ahora: i64, elegida: Option<&str>) -> Repaso {
    let mut nuevo = e.clone();
    let mut archivadas = Vec::new();
    let mut vueltas = Vec::new();
    for l in listas {
        let k = &l.clave;
        let f = firma(l);
        if l.inbox {
            // El Inbox, nunca: si algo lo dejo de un solo uso o archivado, se
            // corrige.
            nuevo.un_uso.remove(k);
            nuevo.archivadas.remove(k);
            nuevo.recuperadas.remove(k);
            nuevo.olvidar_tamano(k);
            continue;
        }
        let un_uso = nuevo.un_uso.contains(k);
        if let Some(guardada) = nuevo.archivadas.get(k) {
            if *guardada != f && pendiente_que_cuenta(l, un_uso) {
                nuevo.archivadas.remove(k);
                vueltas.push(k.clone());
            }
            continue;
        }
        if nuevo.recuperadas.contains_key(k) && pendiente_que_cuenta(l, un_uso) {
            nuevo.recuperadas.remove(k);
        }
        if !nuevo.un_uso.contains(k) {
            nuevo.olvidar_tamano(k);
            continue;
        }
        // Lo que se recuerda de su tamano: que tuvo tareas, o desde cuando
        // se la ve vacia.
        let vacia = l.tareas.is_empty();
        if vacia {
            nuevo.vacias.entry(k.clone()).or_insert(ahora);
        } else {
            nuevo.con_tareas.insert(k.clone());
            nuevo.vacias.remove(k);
        }
        let toca = if nuevo.recuperadas.get(k) == Some(&f) {
            false
        } else if terminada(l) {
            true
        } else if !vacia || elegida == Some(k.as_str()) {
            false
        } else if nuevo.con_tareas.contains(k) {
            true
        } else {
            let vista = nuevo.vacias.get(k).copied().unwrap_or(ahora);
            ahora - l.cuando.max(vista) >= VACIO_MS
        };
        if toca {
            nuevo.archivadas.insert(k.clone(), f);
            nuevo.recuperadas.remove(k);
            nuevo.olvidar_tamano(k);
            archivadas.push(k.clone());
        }
    }
    let cambio = nuevo != *e;
    Repaso {
        estado: nuevo,
        archivadas,
        vueltas,
        cambio,
    }
}

/// Por que un nombre no vale.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Fallo {
    Vacio,
    EsElInbox,
}

/// **El nombre de un grupo nuevo**, limpio (en una linea, sin almohadillas
/// delante, recortado a [`NOMBRE_MAXIMO`]), o por que no vale: vacio, o
/// «Inbox» (se juntaria con el Inbox).
pub fn nombre(escrito: &str) -> Result<String, Fallo> {
    let una = escrito.replace("\r\n", " ").replace(['\r', '\n'], " ");
    let limpio: String = una
        .trim()
        .trim_start_matches(['#', ' '])
        .trim()
        .chars()
        .take(NOMBRE_MAXIMO)
        .collect();
    let limpio = limpio.trim().to_string();
    if limpio.is_empty() {
        Err(Fallo::Vacio)
    } else if limpio.eq_ignore_ascii_case(INBOX) {
        Err(Fallo::EsElInbox)
    } else {
        Ok(limpio)
    }
}

#[cfg(test)]
mod pruebas {
    use super::*;

    fn t(crudo: &str, hecha: bool) -> Tarea {
        Tarea {
            crudo: crudo.into(),
            hecha,
            subtareas: Vec::new(),
        }
    }

    /// Una hora cualquiera (inventada) como «ahora».
    const T0: i64 = 1_800_000_000_000;
    const H: i64 = 60 * 60 * 1000;

    fn lista(clave: &str, tareas: Vec<Tarea>) -> Lista {
        lista_de(clave, tareas, T0)
    }

    fn lista_de(clave: &str, tareas: Vec<Tarea>, cuando: i64) -> Lista {
        Lista {
            clave: clave.into(),
            inbox: false,
            cuando,
            tareas,
        }
    }

    #[test]
    fn la_firma_es_la_de_android() {
        // El hashCode de Java: "x a" = 120*31² + 32*31 + 97.
        assert_eq!(hash_de_java("x a"), 120 * 961 + 32 * 31 + 97);
        assert_eq!(hash_de_java(""), 0);
        // Desborda como un Int y sale con signo, como Int.toString(16).
        assert_eq!(hash_de_java("polygenelubricants"), i32::MIN);
        assert_eq!(hex_con_signo(i32::MIN), "-80000000");
        assert_eq!(hex_con_signo(-255), "-ff");
        // Fuera del BMP cuenta en unidades UTF-16 (dos para un emoticono).
        assert_eq!(hash_de_java("😀"), 0xD83D * 31 + 0xDE00);
        let l = lista(
            "/m1",
            vec![Tarea {
                crudo: "a".into(),
                hecha: true,
                subtareas: vec![("b".into(), false)],
            }],
        );
        let texto = "x a\n   b";
        assert_eq!(
            firma(&l),
            format!("{}:1", hex_con_signo(hash_de_java(texto)))
        );
    }

    #[test]
    fn el_json_es_el_de_kotlinx() {
        assert_eq!(Estado::default().escribir(), "{}");
        let e = Estado::default().con_uso("/m1", Uso::Uno);
        assert_eq!(e.escribir(), r#"{"unUso":["/m1"]}"#);
        let l = lista("p/m2", vec![t("a", true)]);
        let e = e.archivar(&l);
        let leido = Estado::leer(&e.escribir());
        assert_eq!(leido, e);
        // Lo que escribe Android, con claves que no conocemos, se lee.
        let android = r#"{"unUso":["/a"],"archivadas":{"/a":"1f:2"},"otra":1}"#;
        let e = Estado::leer(android);
        assert!(e.archivada("/a"));
        assert_eq!(e.uso("/a"), Uso::Uno);
        // Lo roto, vacio.
        assert_eq!(Estado::leer("{no"), Estado::default());
        assert_eq!(clave_de_android("guardados-id", true, "m"), "/m");
        assert_eq!(clave_de_android("p", false, "m"), "p/m");
    }

    #[test]
    fn un_solo_uso_se_archiva_al_terminar_y_varios_nunca() {
        let e = Estado::default().con_uso("p/uno", Uso::Uno);
        let uno = lista("p/uno", vec![t("a", true), t("b", true)]);
        let varios = lista("p/varios", vec![t("a", true)]);
        let vacia = lista("p/vacia", vec![]);
        let e2 = e.con_uso("p/vacia", Uso::Uno);
        let r = repasar(&e2, &[uno.clone(), varios.clone(), vacia], T0, None);
        assert_eq!(r.archivadas, vec!["p/uno".to_string()]);
        assert!(r.cambio);
        assert!(r.estado.archivada("p/uno"));
        assert!(!r.estado.archivada("p/varios"));
        assert!(!r.estado.archivada("p/vacia"));
        // Con una principal pendiente no esta terminada.
        let medio = lista("p/uno", vec![t("a", true), t("b", false)]);
        // A medias, nada (solo se recuerda que tiene tareas).
        let r = repasar(&e, std::slice::from_ref(&medio), T0, None);
        assert!(r.archivadas.is_empty());
        assert!(!r.estado.archivada("p/uno"));
        assert!(r.estado.con_tareas.contains("p/uno"));
        assert!(!repasar(&r.estado, &[medio], T0, None).cambio);
    }

    #[test]
    fn el_inbox_nunca_y_recuperar_no_vuelve_a_archivar_mientras_siga_igual() {
        let inbox = Lista {
            clave: "/inbox".into(),
            inbox: true,
            cuando: T0,
            tareas: vec![t("a", true)],
        };
        let e = Estado::default()
            .con_uso("/inbox", Uso::Uno)
            .archivar(&inbox);
        assert!(!e.archivada("/inbox"));
        let r = repasar(&e, &[inbox], T0, None);
        assert!(r.estado.un_uso.is_empty());

        let uno = lista("p/uno", vec![t("a", true)]);
        let e = Estado::default().con_uso("p/uno", Uso::Uno);
        let e = repasar(&e, std::slice::from_ref(&uno), T0, None).estado;
        assert!(e.archivada("p/uno"));
        let e = e.recuperar(&uno);
        let r = repasar(&e, std::slice::from_ref(&uno), T0, None);
        assert!(
            r.archivadas.is_empty(),
            "recuperada y sin cambios, se queda"
        );
        assert!(!repasar(&r.estado, std::slice::from_ref(&uno), T0, None).cambio);
        // Llega algo pendiente: se olvida la recuperacion; terminada otra vez,
        // se archiva de nuevo.
        let con_algo = lista("p/uno", vec![t("a", true), t("b", false)]);
        let e = repasar(&e, &[con_algo], T0, None).estado;
        assert!(e.recuperadas.is_empty());
        let otra_vez = lista("p/uno", vec![t("a", true), t("b", true)]);
        assert_eq!(repasar(&e, &[otra_vez], T0, None).archivadas.len(), 1);
    }

    #[test]
    fn una_archivada_vuelve_sola_si_le_llega_algo_pendiente() {
        let l = lista("p/x", vec![t("a", false)]);
        // Archivada a mano con algo pendiente: se queda mientras no cambie.
        let e = Estado::default().archivar(&l);
        assert!(!repasar(&e, std::slice::from_ref(&l), T0, None).cambio);
        let nueva = lista("p/x", vec![t("a", false), t("b", false)]);
        let r = repasar(&e, &[nueva], T0, None);
        assert_eq!(r.vueltas, vec!["p/x".to_string()]);
        assert!(!r.estado.archivada("p/x"));
    }

    // ---- Los vacios (Android 0.284, `GruposDeTareasTest`, 11-dic-2026)

    fn un_uso(listas: &[&Lista]) -> Estado {
        listas
            .iter()
            .fold(Estado::default(), |e, l| e.con_uso(&l.clave, Uso::Uno))
    }

    #[test]
    fn un_solo_uso_que_tuvo_tareas_y_se_quedo_vacio_se_archiva() {
        let llena = lista("/l-mudanza", vec![t("Cajas", false)]);
        let vacia = lista("/l-mudanza", vec![]);
        let e = repasar(&un_uso(&[&llena]), std::slice::from_ref(&llena), T0, None).estado;
        assert!(e.con_tareas.contains(&llena.clave));
        // Borrada (o movida) la unica: se archiva al momento, aunque sea
        // recien creada.
        let r = repasar(&e, std::slice::from_ref(&vacia), T0 + 60_000, None);
        assert_eq!(r.archivadas, vec![vacia.clave.clone()]);
        assert!(r.estado.archivada(&vacia.clave));
        assert!(
            r.estado.con_tareas.is_empty() && r.estado.vacias.is_empty(),
            "lo recordado se limpia"
        );
    }

    #[test]
    fn un_solo_uso_recien_creado_y_vacio_no_se_archiva() {
        let nueva = lista("/l-nueva", vec![]);
        let mut e = un_uso(&[&nueva]);
        for ahora in [T0, T0 + H, T0 + 23 * H] {
            let r = repasar(&e, std::slice::from_ref(&nueva), ahora, None);
            assert!(
                r.archivadas.is_empty(),
                "a las {} h sigue",
                (ahora - T0) / H
            );
            e = r.estado;
        }
        assert_eq!(
            e.vacias.get(&nueva.clave),
            Some(&T0),
            "vacia desde que se vio"
        );
        // Se llena: se olvida desde cuando estaba vacia.
        let llena = lista("/l-nueva", vec![t("Algo", false)]);
        assert!(
            repasar(&e, &[llena], T0 + 25 * H, None)
                .estado
                .vacias
                .is_empty()
        );
    }

    #[test]
    fn un_solo_uso_vacio_mas_de_24_horas_se_archiva() {
        let nueva = lista("/l-nueva", vec![]);
        let e = repasar(&un_uso(&[&nueva]), std::slice::from_ref(&nueva), T0, None).estado;
        let nuevas = std::slice::from_ref(&nueva);
        assert!(
            repasar(&e, nuevas, T0 + VACIO_MS - 1, None)
                .archivadas
                .is_empty()
        );
        assert_eq!(
            repasar(&e, nuevas, T0 + VACIO_MS, None).archivadas,
            vec![nueva.clave.clone()]
        );
        // Una vieja que este aparato acaba de ver vacia (pudo vaciarse en el
        // movil hace un momento): 24 h desde que se vio.
        let vieja = lista_de("/l-vieja", vec![], T0 - 30 * 24 * H);
        let viejas = std::slice::from_ref(&vieja);
        let ev = repasar(&un_uso(&[&vieja]), viejas, T0, None).estado;
        assert!(!ev.archivada(&vieja.clave));
        assert_eq!(
            repasar(&ev, viejas, T0 + 24 * H, None).archivadas,
            vec![vieja.clave.clone()]
        );
    }

    #[test]
    fn el_grupo_elegido_en_el_tablero_no_se_archiva_por_vacio_hasta_que_se_mira_otro() {
        let llena = lista("/l-mudanza", vec![t("Cajas", false)]);
        let vaciada = lista("/l-mudanza", vec![]);
        let nueva = lista("/l-nueva", vec![]);
        let e0 = repasar(
            &un_uso(&[&llena, &nueva]),
            &[llena.clone(), nueva.clone()],
            T0,
            None,
        )
        .estado;
        let tarde = T0 + 48 * H;
        let ambas = [vaciada.clone(), nueva.clone()];
        // Mirando cada una, esa no se va: ni la que se acaba de vaciar ni la
        // vacia de hace dos dias.
        assert_eq!(
            repasar(&e0, &ambas, tarde, Some(&vaciada.clave)).archivadas,
            vec![nueva.clave.clone()]
        );
        assert_eq!(
            repasar(&e0, &ambas, tarde, Some(&nueva.clave)).archivadas,
            vec![vaciada.clave.clone()]
        );
        // Sin mirar ninguna (otra elegida, o el horario): las dos.
        let mut dos = repasar(&e0, &ambas, tarde, Some("/otra")).archivadas;
        dos.sort();
        assert_eq!(dos, vec![vaciada.clave.clone(), nueva.clave.clone()]);
        assert_eq!(repasar(&e0, &ambas, tarde, None).archivadas.len(), 2);
        // Uno terminado se archiva aunque sea el elegido (como siempre).
        let hecha = lista("/l-mudanza", vec![t("Cajas", true)]);
        assert_eq!(
            repasar(&e0, std::slice::from_ref(&hecha), T0, Some(&hecha.clave)).archivadas,
            vec![hecha.clave.clone()]
        );
    }

    #[test]
    fn varios_usos_y_el_inbox_vacios_no_se_archivan_nunca() {
        let varios = lista("/l-casa", vec![]);
        let vaciado_varios = lista("/l-casa", vec![t("Regar", false)]);
        let inbox = Lista {
            clave: "/l-inbox".into(),
            inbox: true,
            cuando: T0,
            tareas: Vec::new(),
        };
        // El Inbox, aunque algo lo dejara de un solo uso.
        let mut e = Estado::default().con_uso(&inbox.clave, Uso::Uno);
        e = repasar(&e, &[vaciado_varios.clone(), inbox.clone()], T0, None).estado;
        for ahora in [T0, T0 + 2 * VACIO_MS] {
            let r = repasar(&e, &[varios.clone(), inbox.clone()], ahora, None);
            assert!(r.archivadas.is_empty());
            assert!(
                r.estado.con_tareas.is_empty() && r.estado.vacias.is_empty(),
                "de varios usos no se recuerda nada"
            );
            e = r.estado;
        }
        assert_eq!(e.uso(&inbox.clave), Uso::Varios);
        // Pasar uno a varios usos olvida lo recordado de el.
        let u = repasar(
            &un_uso(&[&vaciado_varios]),
            std::slice::from_ref(&vaciado_varios),
            T0,
            None,
        )
        .estado;
        let v = u.con_uso(&vaciado_varios.clave, Uso::Varios);
        assert!(v.con_tareas.is_empty());
        assert!(repasar(&v, &[varios], T0, None).archivadas.is_empty());
    }

    #[test]
    fn un_vacio_archivado_se_recupera_y_no_se_va_mientras_siga_vacio_y_vuelve_si_le_llega_algo() {
        let llena = lista("/l-mudanza", vec![t("Cajas", false)]);
        let vacia = lista("/l-mudanza", vec![]);
        let llenas = std::slice::from_ref(&llena);
        let vacias = std::slice::from_ref(&vacia);
        let e0 = repasar(&un_uso(&[&llena]), llenas, T0, None).estado;
        let archivada = repasar(&e0, vacias, T0, None).estado;
        assert!(archivada.archivada(&vacia.clave));
        // «Deshacer» o «Recuperar»: de vuelta, y vacia no se va otra vez, ni
        // pasadas 24 h.
        let e = archivada.recuperar(&vacia);
        assert!(!e.archivada(&vacia.clave));
        let mut r = repasar(&e, vacias, T0, None);
        assert!(r.archivadas.is_empty());
        r = repasar(&r.estado, vacias, T0 + 3 * VACIO_MS, None);
        assert!(r.archivadas.is_empty());
        // Se usa otra vez y se vacia: se archiva de nuevo.
        r = repasar(&r.estado, llenas, T0 + 4 * VACIO_MS, None);
        assert_eq!(
            repasar(&r.estado, vacias, T0 + 4 * VACIO_MS, None).archivadas,
            vec![vacia.clave.clone()]
        );
        // Archivada vacia a la que llega algo por hacer (del chat, del
        // movil): vuelve sola.
        let vuelta = repasar(&archivada, llenas, T0 + H, None);
        assert_eq!(vuelta.vueltas, vec![llena.clave.clone()]);
        assert!(!vuelta.estado.archivada(&llena.clave));
    }

    #[test]
    fn lo_guardado_antes_de_los_vacios_se_sigue_leyendo_y_lo_nuevo_es_el_json_de_android() {
        let viejo = r#"{"unUso":["/l-a"],"archivadas":{"/l-b":"f:1"},"recuperadas":{}}"#;
        let e = Estado::leer(viejo);
        assert_eq!(e.un_uso.iter().collect::<Vec<_>>(), vec!["/l-a"]);
        assert!(e.con_tareas.is_empty() && e.vacias.is_empty());
        // Los campos nuevos, con los nombres de Kotlin.
        let mut e = Estado::default().con_uso("/a", Uso::Uno);
        e.con_tareas.insert("/a".into());
        e.vacias.insert("/b".into(), 5);
        assert_eq!(
            e.escribir(),
            r#"{"unUso":["/a"],"conTareas":["/a"],"vacias":{"/b":5}}"#
        );
        assert_eq!(Estado::leer(&e.escribir()), e);
    }

    #[test]
    fn el_nombre_de_un_grupo_nuevo() {
        assert_eq!(nombre("  ## Obra\nnorte "), Ok("Obra norte".to_string()));
        assert_eq!(nombre("   "), Err(Fallo::Vacio));
        assert_eq!(nombre("#"), Err(Fallo::Vacio));
        assert_eq!(nombre("inbox"), Err(Fallo::EsElInbox));
        assert_eq!(nombre(&"a".repeat(200)).map(|s| s.len()), Ok(80));
    }

    // **Regla de Android 0.285** (`GruposDeTareasTest`): un solo uso con todas
    // las principales hechas se archiva aunque le queden subtareas.
    /// Una tarea de prueba: su texto, si esta hecha y sus subtareas.
    type ConSubs<'a> = (&'a str, bool, &'a [(&'a str, bool)]);

    fn con_subs(tareas: &[ConSubs<'_>]) -> Lista {
        lista(
            "/mudanza",
            tareas
                .iter()
                .map(|(c, h, s)| Tarea {
                    crudo: (*c).into(),
                    hecha: *h,
                    subtareas: s.iter().map(|(c, h)| ((*c).into(), *h)).collect(),
                })
                .collect(),
        )
    }

    fn mudanza_con_sub() -> Lista {
        con_subs(&[
            ("Cajas", true, &[("Libros", false), ("Platos", true)]),
            ("Llaves", true, &[]),
        ])
    }

    fn mudanza_a_medias() -> Lista {
        con_subs(&[
            ("Cajas", true, &[("Libros", false), ("Platos", true)]),
            ("Llaves", false, &[]),
        ])
    }

    #[test]
    fn un_solo_uso_con_las_principales_hechas_se_archiva_aunque_queden_subtareas() {
        let hecha = mudanza_con_sub();
        assert!(terminada(&hecha));
        assert!(!terminada(&mudanza_a_medias()));
        let e = Estado::default().con_uso(&hecha.clave, Uso::Uno);
        assert!(
            repasar(&e, &[mudanza_a_medias()], T0, None)
                .archivadas
                .is_empty(),
            "con una principal pendiente, no"
        );
        let r = repasar(&e, std::slice::from_ref(&hecha), T0, None);
        assert_eq!(r.archivadas, vec![hecha.clave.clone()]);
        // La subtarea pendiente sola no la devuelve al tablero, ni aunque
        // cambie otra subtarea en otro aparato.
        let otra_sub = con_subs(&[
            ("Cajas", true, &[("Libros", false), ("Platos", false)]),
            ("Llaves", true, &[]),
        ]);
        let r2 = repasar(&r.estado, &[otra_sub], T0, None);
        assert!(r2.vueltas.is_empty());
        assert!(r2.estado.archivada(&hecha.clave));
        // Una principal nueva por hacer, si.
        let con_nueva = con_subs(&[
            ("Cajas", true, &[("Libros", false), ("Platos", true)]),
            ("Llaves", true, &[]),
            ("Limpiar", false, &[]),
        ]);
        assert_eq!(
            repasar(&r.estado, &[con_nueva], T0, None).vueltas,
            vec![hecha.clave.clone()]
        );
    }

    #[test]
    fn recuperada_con_subtareas_pendientes_las_conserva_y_no_se_vuelve_a_archivar() {
        let hecha = mudanza_con_sub();
        let e0 = Estado::default().con_uso(&hecha.clave, Uso::Uno);
        let archivada = repasar(&e0, std::slice::from_ref(&hecha), T0, None).estado;
        let e = archivada.recuperar(&hecha);
        assert!(!e.archivada(&hecha.clave));
        // Recuperar no toca el documento: la subtarea pendiente sigue ahi.
        assert_eq!(hecha.tareas[0].subtareas.len(), 2);
        assert!(!hecha.tareas[0].subtareas[0].1);
        let r = repasar(&e, std::slice::from_ref(&hecha), T0, None);
        assert!(
            r.archivadas.is_empty(),
            "la subtarea pendiente no le quita lo de recuperada"
        );
        assert!(!repasar(&r.estado, std::slice::from_ref(&hecha), T0, None).cambio);
        // Con una principal pendiente se olvida lo de recuperada y, al
        // terminarla, se archiva de nuevo.
        let r1 = repasar(&r.estado, &[mudanza_a_medias()], T0, None);
        assert!(r1.estado.recuperadas.is_empty());
        assert_eq!(
            repasar(&r1.estado, std::slice::from_ref(&hecha), T0, None).archivadas,
            vec![hecha.clave.clone()]
        );
    }

    #[test]
    fn varios_usos_terminado_no_se_archiva_y_a_mano_vuelve_por_una_subtarea_nueva() {
        let hecha = mudanza_con_sub();
        assert!(
            repasar(&Estado::default(), std::slice::from_ref(&hecha), T0, None)
                .archivadas
                .is_empty()
        );
        let a_mano = Estado::default().archivar(&hecha);
        let con_sub_nueva = con_subs(&[
            (
                "Cajas",
                true,
                &[("Libros", false), ("Platos", true), ("Cinta", false)],
            ),
            ("Llaves", true, &[]),
        ]);
        assert_eq!(
            repasar(&a_mano, &[con_sub_nueva], T0, None).vueltas,
            vec![hecha.clave.clone()],
            "en varios usos, cualquier cosa pendiente nueva la devuelve"
        );
    }

    #[test]
    fn el_grupo_elegido_terminado_con_subtareas_pendientes_se_archiva() {
        // Lo del grupo elegido solo vale para los vacios.
        let hecha = mudanza_con_sub();
        let e = Estado::default().con_uso(&hecha.clave, Uso::Uno);
        assert_eq!(
            repasar(&e, std::slice::from_ref(&hecha), T0, Some(&hecha.clave)).archivadas,
            vec![hecha.clave.clone()]
        );
    }
}
