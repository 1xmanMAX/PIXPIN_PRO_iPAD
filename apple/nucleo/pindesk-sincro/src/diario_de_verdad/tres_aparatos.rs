//! **Tres aparatos, uno de ellos de antes, y todo lo que les puede pasar**:
//! puerto de `RevisionTresAparatosTest.kt` de Android 0.288.0, con las
//! celdas de las bases de datos y la papelera. Operaciones al azar con semilla
//! fija, cada aparato con su reloj.
//!
//! 1. [diferencial]: el mismo guion en dos mundos, uno sin `desde1`, y tras
//!    cada vuelta los tres aparatos exactamente iguales a los del otro.
//!    Entre medias, cortes en el mismo cambio, cambios del usuario a mitad de
//!    la vuelta, relojes movidos, copias enteras restauradas, aparatos
//!    reinstalados, bases y diarios perdidos.
//! 2. [nada_se_pierde]: solo con lo nuevo, cortes por bytes en los dos
//!    sentidos. Cada cosa solo la cambia su dueno, asi que se sabe cual es la
//!    verdad y se exige al final en los tres.
//!
//! La bateria corre unas pocas semillas; muchas mas, con
//! `cargo test -p pindesk-sincro --lib tres_aparatos -- --ignored --nocapture`
//! (`PINDESK_SEMILLAS` y `PINDESK_PRIMERA` eligen cuales).

use std::collections::{BTreeMap, BTreeSet};
use std::path::Path;
use std::sync::atomic::{AtomicI64, AtomicUsize, Ordering};
use std::sync::{Arc, Mutex, MutexGuard, Weak};

use super::por_diferencias::{Azar, en_hora, sin_diferencias};
use super::*;
use crate::borrados;
use crate::medidas;

const CODIGO: &str = "ABCDE23456";
const NOMBRES: [&str; 3] = ["A", "B", "C"];
/// La coleccion y las otras: las filas van en [COL].
const COL: &str = "colBASE000001";
const CHATS: [&str; 5] = [GENERAL, "p1", "p2", "p3", COL];
const DIA: i64 = 86_400_000;

fn mira<T>(m: &Mutex<T>) -> MutexGuard<'_, T> {
    m.lock().unwrap_or_else(|e| e.into_inner())
}

/// Lo que pasa a mitad de una vuelta, en el cambio numero `en`.
struct Gancho {
    va: usize,
    en: usize,
    hacer: Box<dyn FnOnce(&Mundo) + Send>,
}

struct Ap {
    disco: Mutex<Arc<DiscoAndroid>>,
    /// Cada arranque en su carpeta: las memorias del proceso van por
    /// carpeta, y asi un aparato restaurado arranca de verdad de cero.
    arranques: AtomicUsize,
    vida: AtomicUsize,
    desfase: AtomicI64,
    /// Si es una version de antes (sin `desde1`).
    de_antes: AtomicUsize,
    con_copia: AtomicUsize,
}

#[derive(Default, Clone, Copy)]
struct Cuentas {
    vueltas: i64,
    parciales: i64,
    enteros: i64,
    huecos: i64,
    cortadas: i64,
    a_mitad: i64,
}

struct Mundo {
    raiz: PathBuf,
    reloj: Reloj,
    ap: [Ap; 3],
    /// Si sus aparatos saben de `desde1`.
    nuevo: bool,
    n: AtomicUsize,
    gancho: Mutex<Option<Gancho>>,
    enchufe: Mutex<Option<TcpStream>>,
    cuentas: Mutex<Cuentas>,
}

impl Drop for Mundo {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.raiz);
    }
}

fn copiar(de: &Path, a: &Path, con_fechas: bool) {
    std::fs::create_dir_all(a).unwrap();
    for e in std::fs::read_dir(de).unwrap().flatten() {
        let destino = a.join(e.file_name());
        if e.path().is_dir() {
            copiar(&e.path(), &destino, con_fechas);
        } else {
            std::fs::copy(e.path(), &destino).unwrap();
            if con_fechas {
                let fecha = e.metadata().unwrap().modified().unwrap();
                fechar(&destino, fecha);
            }
        }
    }
}

fn fechar(f: &Path, fecha: std::time::SystemTime) {
    std::fs::OpenOptions::new()
        .write(true)
        .open(f)
        .unwrap()
        .set_modified(fecha)
        .unwrap();
}

/// Los archivos de una carpeta, con su ruta desde `raiz`, en orden.
fn archivos_de(raiz: &Path, carpeta: &str) -> Vec<String> {
    let mut salida = Vec::new();
    let mut quedan = vec![carpeta.to_string()];
    while let Some(c) = quedan.pop() {
        for e in std::fs::read_dir(raiz.join(&c))
            .into_iter()
            .flatten()
            .flatten()
        {
            let rel = format!("{c}/{}", e.file_name().to_string_lossy());
            if e.path().is_dir() {
                quedan.push(rel);
            } else {
                salida.push(rel);
            }
        }
    }
    salida.sort();
    salida
}

fn mensaje_con(d: &DiscoAndroid, id: &str) -> Option<Json> {
    d.leer_mensajes()
        .into_iter()
        .find(|m| kotlin::cadena(m, "id") == Some(id))
}

/// El texto de una fila con el valor de una propiedad puesto.
fn con_celda(texto: &str, prop: &str, valor: serde_json::Value) -> String {
    let mut lineas: Vec<&str> = texto.lines().collect();
    let suya = format!("{{\"id\":\"{prop}\",");
    lineas.retain(|l| !l.starts_with(&suya));
    let nueva = json!({"id": prop, "k": "x", "v": valor}).to_string();
    let i = lineas[1..].partition_point(|l| *l < nueva.as_str()) + 1;
    lineas.insert(i, &nueva);
    lineas.join("\n")
}

impl Mundo {
    fn nuevo(etiqueta: &str, nuevo: bool) -> Arc<Mundo> {
        let raiz = std::env::temp_dir().join(format!(
            "pindesk-tres-aparatos-{etiqueta}-{}",
            std::process::id()
        ));
        let _ = std::fs::remove_dir_all(&raiz);
        let ap = NOMBRES.map(|x| Ap {
            disco: Mutex::new(Arc::new(DiscoAndroid::nuevo(raiz.join(x).join("0"), x))),
            arranques: AtomicUsize::new(0),
            vida: AtomicUsize::new(0),
            desfase: AtomicI64::new(0),
            de_antes: AtomicUsize::new(0),
            con_copia: AtomicUsize::new(0),
        });
        let m = Arc::new(Mundo {
            raiz,
            reloj: Reloj::nuevo(),
            ap,
            nuevo,
            n: AtomicUsize::new(0),
            gancho: Mutex::default(),
            enchufe: Mutex::default(),
            cuentas: Mutex::default(),
        });
        en_hora(&m.reloj);
        for (x, nombre) in NOMBRES.iter().enumerate() {
            m.enganchar(x);
            presentar(&*m.d(x), &m.id(x), nombre);
        }
        crear_grupo(&*m.d(0), CODIGO, m.reloj.ahora());
        m.unir(1, 0);
        m.unir(2, 0);
        for (id, nombre) in [("p1", "Uno"), ("p2", "Dos"), (COL, "Clientes")] {
            m.proyecto(0, id, nombre);
        }
        m.pon_en(
            0,
            COL,
            json!({"id": "base", "uid": "BASE000001", "clase": "MINIAPP", "miniapp": "basedatos",
                "texto": r#"{"doc":"basedatos","formato":1,"k":"cab","nombre":"Clientes"}"#}),
        );
        // El tercero es de antes: nunca dice `desde1`.
        m.ap[2].de_antes.store(1, Ordering::SeqCst);
        m
    }

    fn d(&self, x: usize) -> Arc<DiscoAndroid> {
        mira(&self.ap[x].disco).clone()
    }

    fn id(&self, x: usize) -> String {
        let vida = self.ap[x].vida.load(Ordering::SeqCst);
        format!("id-{}-{vida}", NOMBRES[x])
    }

    fn ahora(&self, x: usize) -> i64 {
        self.reloj.ahora() + self.ap[x].desfase.load(Ordering::SeqCst)
    }

    fn enganchar(self: &Arc<Mundo>, x: usize) {
        let yo: Weak<Mundo> = Arc::downgrade(self);
        *mira(&self.d(x).al_cambiar) = Some(Arc::new(move |c| {
            if let Some(m) = yo.upgrade().filter(|_| c == disco::Cambio::Mensajes) {
                m.toque();
            }
        }));
    }

    /// La sincronizacion dejo puesto un cambio en algun aparato.
    fn toque(&self) {
        let mut g = mira(&self.gancho);
        let Some(mut h) = g.take() else {
            return;
        };
        h.va += 1;
        if h.va < h.en {
            *g = Some(h);
        } else {
            drop(g);
            (h.hacer)(self);
        }
    }

    fn cortar(&self) {
        mira(&self.cuentas).cortadas += 1;
        if let Some(e) = &*mira(&self.enchufe) {
            let _ = e.shutdown(Shutdown::Both);
        }
    }

    /// Otro arranque del aparato, con lo que `cambio` deje en la carpeta
    /// nueva (ya existe la de antes, que se tira).
    fn arrancar(self: &Arc<Mundo>, x: usize, cambio: impl FnOnce(&Path, &Path)) {
        let antes = self.d(x).raiz();
        let n = self.ap[x].arranques.fetch_add(1, Ordering::SeqCst) + 1;
        let carpeta = self.raiz.join(NOMBRES[x]).join(n.to_string());
        cambio(&antes, &carpeta);
        let _ = std::fs::remove_dir_all(&antes);
        *mira(&self.ap[x].disco) = Arc::new(DiscoAndroid::nuevo(carpeta, NOMBRES[x]));
        self.enganchar(x);
    }

    fn hacer_copia(&self, x: usize) {
        let copia = self.raiz.join(format!("copia-{x}"));
        let _ = std::fs::remove_dir_all(&copia);
        copiar(&self.d(x).raiz(), &copia, true);
        self.ap[x].con_copia.store(1, Ordering::SeqCst);
    }

    fn restaurar(self: &Arc<Mundo>, x: usize, con_fechas: bool) -> bool {
        let hay = self.ap[x].con_copia.load(Ordering::SeqCst) == 1;
        if hay {
            let copia = self.raiz.join(format!("copia-{x}"));
            self.arrancar(x, |_, a| copiar(&copia, a, con_fechas));
        }
        hay
    }

    fn reinstalar(self: &Arc<Mundo>, x: usize) {
        self.arrancar(x, |_, _| {});
        self.ap[x].con_copia.store(0, Ordering::SeqCst);
        self.ap[x].vida.fetch_add(1, Ordering::SeqCst);
        presentar(&*self.d(x), &self.id(x), NOMBRES[x]);
        self.unir(x, (x + 1) % 3);
    }

    fn sabe(&self, x: usize) -> Vec<&'static str> {
        if self.nuevo && self.ap[x].de_antes.load(Ordering::SeqCst) == 0 {
            crate::CAPACIDADES.to_vec()
        } else {
            sin_diferencias()
        }
    }

    fn unir(&self, x: usize, dentro: usize) {
        let (a, b) = (self.d(x), self.d(dentro));
        let como = Como {
            caps_dirige: &self.sabe(x),
            caps_responde: &self.sabe(dentro),
            desfase_dirige: self.ahora(x) - self.reloj.ahora(),
            desfase_responde: self.ahora(dentro) - self.reloj.ahora(),
            ..Como::default()
        };
        conectado(&a, &b, true, Some(CODIGO), &self.reloj, como, |_| Ok(())).unwrap();
    }

    /// Una vuelta de `x` a `y`, con el corte por bytes que toque.
    fn vuelta(&self, x: usize, y: usize, corte: [Option<u64>; 2]) -> Resultado<()> {
        let (a, b) = (self.d(x), self.d(y));
        let desfases = [x, y].map(|k| self.ahora(k) - self.reloj.ahora());
        let como = Como {
            caps_dirige: &self.sabe(x),
            caps_responde: &self.sabe(y),
            cortar_dirige_tras: corte[0],
            cortar_responde_tras: corte[1],
            desfase_dirige: desfases[0],
            desfase_responde: desfases[1],
            enchufe: Some(&self.enchufe),
        };
        let medida = a.raiz().join("sincro/ultima-vuelta.json");
        let _ = std::fs::remove_file(&medida);
        let r = conectado(&a, &b, false, None, &self.reloj, como, |s| {
            let ahora = || self.reloj.ahora() + desfases[0];
            let mut hecho = Hecho::default();
            crate::vuelta::una(s, None, &mut hecho, "", &ahora, &mut |_| {}).map(|_| ())
        });
        let mut c = mira(&self.cuentas);
        c.vueltas += 1;
        if let Some(r) = medidas::ultima(&a.raiz()) {
            c.parciales += r.parciales as i64;
            c.enteros += r.enteros as i64;
            c.huecos += r.huecos as i64;
        }
        r
    }

    // Lo que hace el usuario.

    fn proyecto(&self, x: usize, id: &str, nombre: &str) {
        self.reloj.tic();
        self.d(x)
            .guardar_proyecto(&Json::de_valor(
                &json!({"id": id, "nombre": nombre, "tocado": self.ahora(x)}),
            ))
            .unwrap();
    }

    fn pon_en(&self, x: usize, chat: &str, mut v: serde_json::Value) {
        self.reloj.tic();
        let d = self.d(x);
        let numero = d
            .leer_mensajes()
            .iter()
            .filter(|m| kotlin::chat_de(m) == chat)
            .filter_map(|m| kotlin::numero(m, "numero"))
            .max()
            .unwrap_or(0)
            + 1;
        v["proyecto"] = json!((chat != GENERAL).then_some(chat));
        v["cuando"] = json!(self.ahora(x));
        v["numero"] = json!(numero);
        v["letra"] = json!(d.identidad().unwrap().yo.letra);
        d.anadir_mensaje(&Json::de_valor(&v)).unwrap();
    }

    fn otro_id(&self) -> usize {
        self.n.fetch_add(1, Ordering::SeqCst) + 1
    }

    fn escribe(&self, x: usize, chat: &str, texto: &str) -> String {
        let id = format!("m{}", self.otro_id());
        self.pon_en(
            x,
            chat,
            json!({"id": id, "uid": format!("u-{id}"), "clase": "NOTA", "texto": texto}),
        );
        id
    }

    fn adjunta(&self, x: usize, chat: &str, bytes: usize, semilla: u64) -> (String, String) {
        let n = self.otro_id();
        let (id, rel) = (format!("m{n}"), format!("guardados/adj{n}.bin"));
        let d = self.d(x);
        binario(&d, &rel, bytes, semilla);
        self.pon_en(
            x,
            chat,
            json!({"id": id, "uid": format!("u-{id}"), "clase": "ARCHIVO", "texto": "",
                "ruta": d.absoluta(&rel)}),
        );
        (id, rel)
    }

    fn fila(&self, x: usize) -> String {
        let id = format!("fila-{}", self.otro_id());
        self.pon_en(
            x,
            COL,
            json!({"id": id, "uid": format!("u-{id}"), "clase": "MINIAPP", "miniapp": "fila",
                "texto": r#"{"base":"BASE000001","doc":"fila","formato":1,"k":"cab"}"#}),
        );
        id
    }

    fn celda(&self, x: usize, fila: &str, prop: &str, valor: serde_json::Value) {
        self.reloj.tic();
        let d = self.d(x);
        if let Some(m) = mensaje_con(&d, fila) {
            let texto = con_celda(kotlin::cadena(&m, "texto").unwrap(), prop, valor);
            retocar(&d, fila, &texto);
        }
    }

    /// Como borra el chat: con su marca y a la papelera.
    fn borra(&self, x: usize, id: &str) {
        self.reloj.tic();
        let d = self.d(x);
        if let Some(m) = mensaje_con(&d, id) {
            let (chat, uid) = (kotlin::chat_de(&m), kotlin::unico(&m));
            borrados::borrar_mensaje(&*d, &chat, &uid, self.ahora(x)).unwrap();
        }
    }

    fn mueve(&self, x: usize, id: &str, chat: &str) {
        self.reloj.tic();
        let d = self.d(x);
        let mut l = d.leer_mensajes();
        let Some(m) = l.iter_mut().find(|m| kotlin::cadena(m, "id") == Some(id)) else {
            return;
        };
        let de = kotlin::chat_de(m);
        if de == chat {
            return;
        }
        let yo = d.identidad().unwrap().yo;
        let marcas = disco::marcas_de_quien(&de, std::slice::from_ref(m), self.ahora(x), Some(&yo));
        let destino = if chat == GENERAL {
            Json::Nulo
        } else {
            Json::cadena(chat)
        };
        kotlin::poner(m, "proyecto", destino);
        d.escribir_mensajes(&l).unwrap();
        d.anotar_borrados(&marcas).unwrap();
    }

    fn papelera(&self, x: usize) -> Vec<borrados::Tirado> {
        let mut l = borrados::papelera(&*self.d(x));
        l.sort_by(|a, b| (&a.chat, &a.uid).cmp(&(&b.chat, &b.uid)));
        l
    }

    /// Todo lo que cuenta de un aparato, en texto.
    fn foto(&self, x: usize) -> String {
        let d = self.d(x);
        let en_orden = |mut v: Vec<String>| {
            v.sort();
            v
        };
        let mut l = vec!["== mensajes".to_string()];
        l.extend(en_orden(
            d.leer_mensajes().iter().map(|m| m.a_texto()).collect(),
        ));
        l.push("== marcas".into());
        l.extend(en_orden(
            d.marcas().iter().map(|m| format!("{m:?}")).collect(),
        ));
        l.push("== papelera".into());
        l.extend(self.papelera(x).iter().map(|t| format!("{t:?}")));
        l.push("== lapidas y avisos".into());
        l.extend(en_orden(
            d.lapidas().iter().map(|m| format!("{m:?}")).collect(),
        ));
        l.extend(en_orden(
            borrados::avisos(&*d)
                .iter()
                .map(|m| format!("{m:?}"))
                .collect(),
        ));
        l.push("== proyectos".into());
        l.extend(en_orden(
            d.leer_proyectos().iter().map(|p| p.a_texto()).collect(),
        ));
        l.push("== archivos".into());
        for c in ["guardados", "pins", "papelera"] {
            for rel in archivos_de(&d.raiz(), c) {
                let b = std::fs::read(d.raiz().join(&rel)).unwrap();
                l.push(format!("{rel} {}", crate::canonico::sha256_hex(&b)));
            }
        }
        l.push("== acordado".into());
        for o in (0..3).filter(|o| *o != x) {
            for c in CHATS {
                if let Some(b) = d.base(&self.id(o), c) {
                    let (m, a) = (b.mensajes.a_btree(), b.archivos.a_btree());
                    l.push(format!("{o} {c} {m:?} {a:?} {:?}", b.proyecto));
                }
            }
        }
        l.join("\n").replace(d.prefijo(), "@/")
    }
}

/// Un paso del usuario. Todo sale de `x` y del estado: en dos mundos iguales
/// hace lo mismo. Con `solo_chat`, lo que puede hacer a mitad de una vuelta.
fn paso(m: &Mundo, x: &mut Azar, solo_chat: bool) -> Option<fn(&Arc<Mundo>, usize, usize)> {
    let quien = x.de(3);
    let (chat, b) = (CHATS[x.de(3)], x.de(1 << 20));
    let q = x.de(if solo_chat { 74 } else { 100 });
    let d = m.d(quien);
    let todos = d.leer_mensajes();
    let de = |clase: Option<&str>| -> Option<String> {
        let l: Vec<&str> = todos
            .iter()
            .filter(|m| kotlin::cadena(m, "miniapp") == clase)
            .filter_map(|m| kotlin::cadena(m, "id"))
            .collect();
        (!l.is_empty()).then(|| l[b % l.len()].to_string())
    };
    let alguno = de(None);
    match (q, &alguno) {
        (0..=15, _) => {
            m.escribe(quien, chat, &format!("nota {}\n\nmas {}", b % 997, b % 31));
        }
        (16..=25, Some(id)) => retocar(&d, id, &format!("editada {}\n\nmas", b % 997)),
        (26..=33, Some(id)) => m.borra(quien, id),
        (34..=38, Some(id)) => m.mueve(quien, id, chat),
        (39..=43, Some(id)) => {
            // Lo mismo tocado en los tres.
            for k in 0..3 {
                let v = |i: usize, n: usize| if i == k { b % n } else { 0 };
                let t = format!("p{}\n\nq{}\n\nr{}", v(0, 97), v(1, 89), v(2, 83));
                retocar(&m.d(k), id, &t);
            }
        }
        (44..=47, Some(id)) => {
            // Editado aqui y borrado alli.
            retocar(&d, id, &format!("contra {}", b % 97));
            m.borra((quien + 1) % 3, id);
        }
        (48..=53, _) => {
            m.adjunta(quien, chat, [70_000, 900][b % 2], b as u64);
        }
        (54..=58, _) => {
            // Un adjunto reescrito, con otra fecha o con la misma.
            let l = archivos_de(&d.raiz(), "guardados");
            if let Some(rel) = (!l.is_empty()).then(|| &l[b % l.len()]) {
                let f = d.raiz().join(rel);
                let antes = std::fs::metadata(&f).unwrap();
                binario(&d, rel, antes.len() as usize, b as u64 + 7);
                if b % 3 == 0 {
                    fechar(&f, antes.modified().unwrap());
                }
            }
        }
        (59..=61, _) => {
            let id = format!("m{}", m.otro_id());
            dibujo(&d, &id, &format!("t{b}"));
            m.pon_en(
                quien,
                chat,
                json!({"id": id, "uid": format!("u-{id}"), "clase": "DIBUJO", "texto": "",
                    "referencia": id}),
            );
        }
        (62..=64, _) => {
            m.fila(quien);
        }
        (65..=73, _) => {
            if let Some(f) = de(Some("fila")) {
                let valor = match b % 4 {
                    // Una que enlaza el archivo de un chat.
                    0 => json!([{"m": alguno.map(|a| format!("u-{a}"))}]),
                    1 => json!([format!("o{}", b % 3), format!("o{}", b % 5)]),
                    _ => json!(format!("valor {}", b % 997)),
                };
                m.celda(quien, &f, &format!("prop{}", b % 7), valor);
            }
        }
        (74..=76, _) => {
            let id = CHATS[1 + b % 3];
            if d.lapidas().iter().all(|l| l.chat != id) {
                m.proyecto(quien, id, &format!("Chat {}", b % 101));
            }
        }
        (77..=78, _) => {
            let id = CHATS[1 + b % 4];
            if d.proyecto_portatil(id).unwrap().is_some() {
                m.reloj.tic();
                let yo = m.id(quien);
                d.borrar_chat(id, "prueba", m.ahora(quien), &yo).unwrap();
            }
        }
        (79..=83, _) => {
            let l = m.papelera(quien);
            if let Some(t) = (!l.is_empty()).then(|| &l[b % l.len()]) {
                m.reloj.tic();
                if b % 2 == 0 {
                    borrados::borrar_para_siempre(&*d, &t.chat, &t.uid).unwrap();
                } else {
                    borrados::devolver(&*d, &t.chat, &t.uid, m.ahora(quien)).unwrap();
                }
            }
        }
        (84..=86, _) => {
            let l = [0, 3_600_000, -7_200_000, 40 * DIA, -40 * DIA, 1_500];
            m.ap[quien].desfase.store(l[b % 6], Ordering::SeqCst);
        }
        (87, _) => m.reloj.saltar((b % 70) as i64 * DIA),
        (88..=90, _) => m.hacer_copia(quien),
        (91..=92, _) => {
            return Some(|m, x, b| {
                m.restaurar(x, b.is_multiple_of(2));
            });
        }
        (93, _) => return Some(|m, x, _| m.reinstalar(x)),
        (94, _) => {
            // El diario perdido, o con el final a medias.
            return Some(|m, x, b| {
                m.arrancar(x, |antes, a| {
                    std::fs::rename(antes, a).unwrap();
                    let f = a.join("sincro/diario/diario.jsonl");
                    if b.is_multiple_of(2) {
                        let _ = std::fs::remove_file(f);
                    } else if let Ok(t) = std::fs::read(&f) {
                        std::fs::write(&f, &t[..t.len().saturating_sub(7)]).unwrap();
                    }
                });
            });
        }
        (95, _) => {
            let l = archivos_de(&d.raiz(), "sincro/base");
            if !l.is_empty() {
                std::fs::remove_file(d.raiz().join(&l[b % l.len()])).unwrap();
            }
        }
        (96, _) => {
            // Se actualiza, o vuelve a la de antes.
            m.ap[quien].de_antes.fetch_xor(1, Ordering::SeqCst);
        }
        (97.., _) => {
            for o in (0..3).filter(|o| *o != quien) {
                d.diario().cambiar_cursores(&m.id(o), |mut c| {
                    c.verificado = 1;
                    c
                });
            }
        }
        _ => {}
    }
    None
}

fn paso_entero(m: &Arc<Mundo>, x: &mut Azar) {
    let mut suyo = Azar(x.de(1 << 30) as u64 * 2 + 1);
    let mut igual = Azar(suyo.0);
    if let Some(f) = paso(m, &mut suyo, false) {
        let quien = igual.de(3);
        igual.de(3);
        f(m, quien, igual.de(1 << 20));
    }
}

/// Una vuelta entre dos con, a veces, algo a mitad (el usuario toca algo o se
/// corta) y un lado que pierde lo ultimo acordado (muerto entre los dos
/// cierres).
fn vuelta_al_azar(m: &Mundo, x: &mut Azar) -> String {
    let a = x.de(3);
    let b = (a + 1 + x.de(2)) % 3;
    let (c, que, en) = (x.de(14), x.de(6), 1 + x.de(5));
    let mut rg = Azar(x.de(1 << 30) as u64 * 2 + 1);
    let pierde = match c {
        0..=2 => Some(m.d(a).raiz()),
        3 | 4 => Some(m.d(b).raiz()),
        _ => None,
    };
    let previo = m.raiz.join("previo");
    let guardado = ["sincro/diario/cursores", "sincro/base"];
    if let Some(p) = &pierde {
        let _ = std::fs::remove_dir_all(&previo);
        for g in guardado.iter().filter(|g| p.join(g).is_dir()) {
            copiar(&p.join(g), &previo.join(g), true);
        }
    }
    if que < 3 {
        *mira(&m.gancho) = Some(Gancho {
            va: 0,
            en,
            hacer: Box::new(move |m| {
                if que == 0 {
                    m.cortar();
                } else {
                    mira(&m.cuentas).a_mitad += 1;
                    for _ in 0..1 + rg.de(2) {
                        paso(m, &mut rg, true);
                    }
                }
            }),
        });
    }
    let cortadas = mira(&m.cuentas).cortadas;
    let r = m.vuelta(a, b, [None, None]);
    *mira(&m.gancho) = None;
    let cortada = mira(&m.cuentas).cortadas > cortadas;
    // Borrar algo en el instante en que llega puede hacer fallar la vuelta:
    // cuenta como un corte.
    assert!(
        r.is_ok() || que < 3,
        "una vuelta sin corte fallo: {r:?} ({})",
        m.raiz.display()
    );
    if let Some(p) = &pierde {
        // Lo acordado y el cursor, o solo el cursor.
        let cuantos = if c == 1 || c == 4 { 1 } else { 2 };
        for g in &guardado[..cuantos] {
            let _ = std::fs::remove_dir_all(p.join(g));
            if previo.join(g).is_dir() {
                copiar(&previo.join(g), &p.join(g), true);
            }
        }
    }
    format!("{a}->{b} que={que} en={en} c={c} cortada={cortada} {r:?}")
}

fn semillas(normal: u64) -> std::ops::Range<u64> {
    let de = |n: &str, si_no: u64| {
        std::env::var(n)
            .ok()
            .and_then(|s| s.parse().ok())
            .unwrap_or(si_no)
    };
    let primera = de("PINDESK_PRIMERA", 1);
    primera..primera + de("PINDESK_SEMILLAS", normal)
}

/// Lo primero que difiere, para no tener que leer las dos fotos enteras.
fn que_difiere(a: &str, b: &str) -> String {
    let (la, lb): (BTreeSet<&str>, BTreeSet<&str>) = (a.lines().collect(), b.lines().collect());
    let l: Vec<String> = la
        .difference(&lb)
        .map(|l| format!("- {l}"))
        .chain(lb.difference(&la).map(|l| format!("+ {l}")))
        .map(|l| l.chars().take(700).collect())
        .collect();
    l.join("\n")
}

fn diferencial(rango: std::ops::Range<u64>, pasos: usize) {
    let _fila = EN_FILA.lock().unwrap_or_else(|e| e.into_inner());
    diario::poner_activo(true);
    let t = std::time::Instant::now();
    let mut fallos = Vec::new();
    let mut todo = Cuentas::default();
    let cuantas = rango.end - rango.start;
    for semilla in rango {
        let mundos = [
            Mundo::nuevo(&format!("v{semilla}"), false),
            Mundo::nuevo(&format!("n{semilla}"), true),
        ];
        let mut azar = [Azar(semilla * 7919), Azar(semilla * 7919)];
        'guion: for i in 0..pasos {
            let mut veces = 0;
            for (m, x) in mundos.iter().zip(&mut azar) {
                for _ in 0..x.de(4) {
                    paso_entero(m, x);
                }
                veces = 1 + x.de(2);
            }
            for _ in 0..veces {
                let dicho: Vec<String> = mundos
                    .iter()
                    .zip(&mut azar)
                    .map(|(m, x)| vuelta_al_azar(m, x))
                    .collect();
                for (x, nombre) in NOMBRES.iter().enumerate() {
                    let (v, n) = (mundos[0].foto(x), mundos[1].foto(x));
                    if v != n {
                        fallos.push(format!(
                            "semilla {semilla}, paso {i}, aparato {nombre}\n{}\n{}\n{}",
                            dicho[0],
                            dicho[1],
                            que_difiere(&v, &n)
                        ));
                        break 'guion;
                    }
                }
            }
        }
        assert_eq!(mira(&mundos[0].cuentas).parciales, 0, "el de siempre");
        let c = *mira(&mundos[1].cuentas);
        todo.vueltas += c.vueltas;
        todo.parciales += c.parciales;
        todo.enteros += c.enteros;
        todo.huecos += c.huecos;
        todo.cortadas += c.cortadas;
        todo.a_mitad += c.a_mitad;
    }
    println!(
        "== tres aparatos, guion: {cuantas} semillas, {} vueltas, {} chats por diferencias, {} enteros, {} huecos, {} cortadas, {} con cambios a mitad, {:?}",
        todo.vueltas,
        todo.parciales,
        todo.enteros,
        todo.huecos,
        todo.cortadas,
        todo.a_mitad,
        t.elapsed()
    );
    let n = fallos.len();
    assert!(fallos.is_empty(), "{n} fallos\n{}", fallos.join("\n\n"));
    assert!(todo.parciales as u64 > cuantas, "{}", todo.parciales);
}

/// Lo que tiene que haber al final, segun lo dejo el dueno de cada cosa.
#[derive(Default)]
struct Verdad {
    /// Mensaje → (dueno, chat, texto, si vive).
    mensajes: BTreeMap<String, (usize, String, String, bool)>,
    /// Mensaje → (ruta, resumen del archivo).
    adjuntos: BTreeMap<String, (String, String)>,
    /// (fila, propiedad) → valor. Cada celda se escribe una sola vez.
    celdas: BTreeMap<(String, String), String>,
    /// Lo que volvio alguna vez de la papelera. No se borra otra vez: si un
    /// aparato aun tiene la version de antes, ese borrado no la vio y la
    /// regla es que se queda (lo que se comprueba aqui es que nada se pierde).
    devueltos: BTreeSet<String>,
}

fn usuario(m: &Mundo, v: &Mutex<Verdad>, k: usize, x: &mut Azar) {
    let (q, chat, b) = (x.de(10), CHATS[x.de(3)], x.de(1 << 20));
    let mut v = mira(v);
    let mios = |v: &Verdad, vive: bool| -> Option<String> {
        let l: Vec<&String> = v
            .mensajes
            .iter()
            .filter(|(_, m)| m.0 == k && m.3 == vive)
            .map(|(id, _)| id)
            .collect();
        (!l.is_empty()).then(|| l[b % l.len()].clone())
    };
    match q {
        0..=2 => {
            let t = format!("n{b}");
            let id = m.escribe(k, chat, &t);
            v.mensajes.insert(id, (k, chat.into(), t, true));
        }
        3 | 4 => {
            let (id, rel) = m.adjunta(
                k,
                chat,
                if b % 4 == 0 { 1_300_000 } else { 80_000 },
                b as u64,
            );
            let datos = std::fs::read(m.d(k).raiz().join(&rel)).unwrap();
            let sha = crate::canonico::sha256_hex(&datos);
            v.adjuntos.insert(id.clone(), (rel, sha));
            v.mensajes.insert(id, (k, chat.into(), String::new(), true));
        }
        5 => {
            // Recien restaurado puede no tenerlo aun: entonces no lo borra.
            if let Some(id) = mios(&v, true)
                .filter(|id| !v.devueltos.contains(id) && mensaje_con(&m.d(k), id).is_some())
            {
                m.borra(k, &id);
                v.mensajes.get_mut(&id).unwrap().3 = false;
            }
        }
        6 => {
            // De la papelera, lo suyo que sigue en ella.
            if let Some(id) = mios(&v, false) {
                let uid = format!("u-{id}");
                m.reloj.tic();
                if let Some(t) = m.papelera(k).iter().find(|t| t.uid == uid)
                    && borrados::devolver(&*m.d(k), &t.chat, &uid, m.ahora(k)).unwrap()
                {
                    v.mensajes.get_mut(&id).unwrap().3 = true;
                    v.devueltos.insert(id);
                }
            }
        }
        _ => {
            // Una celda sin escribir de cualquier fila, o una fila nueva.
            let l: Vec<String> = m
                .d(k)
                .leer_mensajes()
                .iter()
                .filter(|m| kotlin::cadena(m, "miniapp") == Some("fila"))
                .filter_map(|m| kotlin::cadena(m, "id").map(str::to_string))
                .collect();
            let fila = if l.is_empty() || q == 7 {
                m.fila(k)
            } else {
                l[b % l.len()].clone()
            };
            let (prop, valor) = (format!("prop{}", m.otro_id()), format!("v{b}"));
            m.celda(k, &fila, &prop, json!(valor));
            v.celdas.insert((fila, prop), valor);
        }
    }
}

/// Vueltas en anillo, sin cortes, hasta que lo de todos llego a todos.
fn al_dia(m: &Mundo) {
    for _ in 0..3 {
        for x in 0..3 {
            m.vuelta(x, (x + 1) % 3, [None, None]).unwrap();
        }
    }
}

fn comprobar(m: &Mundo, v: &Verdad) -> Result<(), String> {
    for (x, nombre) in NOMBRES.iter().enumerate() {
        let d = m.d(x);
        let l = d.leer_mensajes();
        let mut hay = BTreeMap::new();
        let mut celdas = BTreeMap::new();
        for j in &l {
            let c = |k: &str| kotlin::cadena(j, k).unwrap_or_default().to_string();
            match kotlin::cadena(j, "miniapp") {
                None => {
                    if hay
                        .insert(c("id"), (kotlin::chat_de(j), c("texto")))
                        .is_some()
                    {
                        return Err(format!("{nombre}: repetido {}", c("id")));
                    }
                }
                Some("fila") => {
                    for r in c("texto").lines().skip(1) {
                        let r: serde_json::Value = serde_json::from_str(r).unwrap();
                        let t = |k: &str| r[k].as_str().unwrap_or_default().to_string();
                        celdas.insert((c("id"), t("id")), t("v"));
                    }
                }
                _ => {}
            }
        }
        let vivos: BTreeMap<String, (String, String)> = v
            .mensajes
            .iter()
            .filter(|(_, m)| m.3)
            .map(|(id, m)| (id.clone(), (m.1.clone(), m.2.clone())))
            .collect();
        for (id, m) in &vivos {
            if hay.get(id) != Some(m) {
                return Err(format!("{nombre}: {id} {m:?} y hay {:?}", hay.get(id)));
            }
        }
        if let Some(id) = hay.keys().find(|id| !vivos.contains_key(*id)) {
            return Err(format!("{nombre}: sobra {id}"));
        }
        if celdas != v.celdas {
            let faltan: Vec<_> = v
                .celdas
                .iter()
                .filter(|(k, _)| !celdas.contains_key(k))
                .collect();
            return Err(format!("{nombre}: celdas, faltan {faltan:?}"));
        }
        for (id, (rel, sha)) in v.adjuntos.iter().filter(|(id, _)| vivos.contains_key(*id)) {
            let b = std::fs::read(d.raiz().join(rel)).unwrap_or_default();
            if crate::canonico::sha256_hex(&b) != *sha {
                return Err(format!("{nombre}: el archivo de {id}, {} bytes", b.len()));
            }
        }
        // Y lo borrado, recuperable en quien lo borro (salvo que su papelera
        // se fuera al restaurarle una copia de antes).
        if m.ap[x].arranques.load(Ordering::SeqCst) > 0 {
            continue;
        }
        for (id, _) in v.mensajes.iter().filter(|(_, m)| !m.3 && m.0 == x) {
            let uid = format!("u-{id}");
            if m.papelera(x).iter().all(|t| t.uid != uid) {
                return Err(format!("{nombre}: {id} no esta en la papelera"));
            }
        }
    }
    Ok(())
}

fn nada_se_pierde(rango: std::ops::Range<u64>, pasos: usize) {
    let _fila = EN_FILA.lock().unwrap_or_else(|e| e.into_inner());
    diario::poner_activo(true);
    let t = std::time::Instant::now();
    let mut fallos = Vec::new();
    let (mut parciales, mut cortadas, mut a_mitad, mut copias) = (0, 0, 0, 0);
    let cuantas = rango.end - rango.start;
    for semilla in rango {
        // Para saber si algo ya pasaba: el mismo guion sin `desde1`.
        let nuevo = std::env::var_os("PINDESK_SIN_DESDE1").is_none();
        let m = Mundo::nuevo(&format!("c{semilla}"), nuevo);
        let v = Arc::new(Mutex::new(Verdad::default()));
        let mut x = Azar(semilla * 104_729);
        al_dia(&m);
        for i in 0..pasos {
            for _ in 0..x.de(5) {
                let k = x.de(3);
                usuario(&m, &v, k, &mut x);
            }
            if x.de(6) == 0 {
                let l = [0, 3_600_000, -7_200_000, 5 * DIA, -5 * DIA];
                m.ap[x.de(3)].desfase.store(l[x.de(5)], Ordering::SeqCst);
            }
            if i == pasos / 3 {
                m.hacer_copia(x.de(3));
            }
            if i == pasos * 2 / 3 {
                // Lo que no viajo se pierde con el aparato: antes, al dia.
                al_dia(&m);
                for k in 0..3 {
                    copias += usize::from(m.restaurar(k, x.de(2) == 0));
                }
            }
            let a = x.de(3);
            let b = (a + 1 + x.de(2)) % 3;
            let mut corte = [None, None];
            let (cual, tope) = (x.de(2), (1 + x.de(60_000)) >> x.de(6));
            if x.de(3) == 0 {
                corte[cual] = Some(tope as u64);
            }
            let (si, en) = (x.de(2) == 0, 1 + x.de(4));
            let mut rg = Azar(x.de(1 << 30) as u64 * 2 + 1);
            if si {
                let v = v.clone();
                *mira(&m.gancho) = Some(Gancho {
                    va: 0,
                    en,
                    hacer: Box::new(move |m| {
                        mira(&m.cuentas).a_mitad += 1;
                        for _ in 0..1 + rg.de(2) {
                            usuario(m, &v, [a, b][rg.de(2)], &mut rg);
                        }
                    }),
                });
            }
            let r = m.vuelta(a, b, corte);
            *mira(&m.gancho) = None;
            if let Err(e) = r {
                assert!(corte != [None, None], "semilla {semilla}, paso {i}: {e:?}");
                cortadas += 1;
            }
        }
        // Sin forzar la verificacion entera: lo que no viaje se ve aqui.
        al_dia(&m);
        if let Err(e) = comprobar(&m, &mira(&v)) {
            fallos.push(format!("semilla {semilla}: {e}"));
        }
        let c = mira(&m.cuentas);
        parciales += c.parciales;
        a_mitad += c.a_mitad;
    }
    println!(
        "== tres aparatos, nada se pierde: {cuantas} semillas, {parciales} chats por diferencias, {cortadas} cortadas, {a_mitad} con cambios a mitad, {copias} copias restauradas, {:?}",
        t.elapsed()
    );
    let n = fallos.len();
    assert!(fallos.is_empty(), "{n} fallos\n{}", fallos.join("\n"));
    let sin = std::env::var_os("PINDESK_SIN_DESDE1").is_some();
    assert!(sin || parciales as u64 > cuantas, "{parciales}");
}

fn en_todos(m: &Mundo, que: &str, vale: impl Fn(&DiscoAndroid) -> bool) {
    for (x, nombre) in NOMBRES.iter().enumerate() {
        assert!(vale(&m.d(x)), "{que}, en {nombre}");
    }
}

/// Lo que se escribe en una fila mientras una vuelta la lleva, en cualquiera
/// de los dos lados y en cualquier momento, no lo pisa la vuelta siguiente.
#[test]
fn una_celda_escrita_a_mitad_de_la_vuelta_no_se_pierde() {
    let _fila = EN_FILA.lock().unwrap_or_else(|e| e.into_inner());
    diario::poner_activo(true);
    for nuevo in [true, false] {
        for quien in 0..2 {
            let en = 1 + usize::from(nuevo);
            let m = Mundo::nuevo(&format!("mitad{nuevo}{quien}{en}"), nuevo);
            let fila = m.fila(0);
            al_dia(&m);
            m.celda(0, &fila, "deA", json!("a"));
            m.escribe(1, "p1", "de B");
            let suya = fila.clone();
            *mira(&m.gancho) = Some(Gancho {
                va: 0,
                en,
                hacer: Box::new(move |m| m.celda(quien, &suya, "mitad", json!("m"))),
            });
            m.vuelta(0, 1, [None, None]).unwrap();
            assert!(mira(&m.gancho).take().is_none(), "no llego a {en}");
            al_dia(&m);
            en_todos(&m, &format!("{nuevo} {quien} {en}"), |d| {
                let f = mensaje_con(d, &fila).unwrap();
                let t = kotlin::cadena(&f, "texto").unwrap();
                t.contains("\"deA\"") && t.contains("\"mitad\"")
            });
        }
    }
}

/// Un aparato restaurado de una copia de cuando algo estaba borrado no lo
/// vuelve a borrar en los demas si despues se saco de la papelera.
#[test]
fn una_copia_vieja_no_vuelve_a_borrar_lo_devuelto() {
    let _fila = EN_FILA.lock().unwrap_or_else(|e| e.into_inner());
    diario::poner_activo(true);
    for nuevo in [true, false] {
        let dirige = usize::from(nuevo);
        let m = Mundo::nuevo(&format!("devuelto{nuevo}{dirige}"), nuevo);
        let id = m.escribe(0, "p1", "una nota");
        al_dia(&m);
        m.borra(0, &id);
        al_dia(&m);
        m.hacer_copia(1);
        m.reloj.tic();
        let uid = format!("u-{id}");
        assert!(borrados::devolver(&*m.d(0), "p1", &uid, m.ahora(0)).unwrap());
        al_dia(&m);
        assert!(m.restaurar(1, true));
        m.vuelta(dirige, 1 - dirige, [None, None]).unwrap();
        al_dia(&m);
        en_todos(&m, &format!("{nuevo} {dirige}"), |d| {
            mensaje_con(d, &id).is_some()
        });
    }
}

/// Un archivo citado en dos chats y distinto en los dos aparatos va una vez
/// por trozos, no dos a la vez: el segundo paraba la vuelta.
#[test]
fn un_archivo_de_dos_chats_distinto_en_los_dos_lados_no_para_la_vuelta() {
    let _fila = EN_FILA.lock().unwrap_or_else(|e| e.into_inner());
    diario::poner_activo(true);
    let m = Mundo::nuevo("dos-chats", true);
    let (_, rel) = m.adjunta(0, "p1", 1_300_000, 1);
    m.pon_en(
        0,
        "p2",
        json!({"id": "otro", "uid": "u-otro", "clase": "ARCHIVO", "texto": "",
            "ruta": m.d(0).absoluta(&rel)}),
    );
    al_dia(&m);
    binario(&m.d(1), &rel, 1_200_000, 2);
    m.reloj.tic();
    let nuevo = binario(&m.d(0), &rel, 1_300_000, 3);
    m.vuelta(0, 1, [None, None]).unwrap();
    al_dia(&m);
    en_todos(&m, "el archivo", |d| {
        std::fs::read(d.raiz().join(&rel)).unwrap() == nuevo
    });
}

#[test]
fn tres_aparatos_por_diferencias_quedan_como_por_el_inventario_entero() {
    diferencial(semillas(1), 25);
}

#[test]
fn con_cortes_relojes_y_una_copia_restaurada_no_se_pierde_nada() {
    nada_se_pierde(semillas(1), 25);
}

#[test]
#[ignore = "larga: muchas semillas"]
fn tres_aparatos_muchas_semillas() {
    diferencial(semillas(150), 25);
}

#[test]
#[ignore = "larga: muchas semillas"]
fn nada_se_pierde_muchas_semillas() {
    nada_se_pierde(semillas(150), 25);
}
