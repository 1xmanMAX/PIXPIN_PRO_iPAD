//! **El inventario por diferencias da lo mismo que el entero, de verdad**
//! (`desde1`), como `InventarioPorDiferenciasTest.kt` y
//! `RevisionTresAparatosTest.kt` de Android 0.288.0. La que manda es la
//! diferencial: el mismo guion al azar en dos mundos, uno sin la capacidad,
//! y despues de cada vuelta los aparatos de uno estan exactamente como los
//! del otro.

use super::*;
use crate::disco_android::prueba::Reloj;
use crate::medidas::{self, Fase, Registro};

pub(super) fn sin_diferencias() -> Vec<&'static str> {
    crate::CAPACIDADES
        .iter()
        .copied()
        .filter(|c| *c != crate::diferencias::CAPACIDAD)
        .collect()
}

/// Un azar sencillo y fijo.
pub(super) struct Azar(pub(super) u64);

impl Azar {
    pub(super) fn de(&mut self, n: usize) -> usize {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        (self.0 >> 11) as usize % n
    }
}

/// La hora de verdad al empezar, la misma para todos los mundos: la papelera
/// caduca con el reloj de la maquina.
pub(super) fn en_hora(reloj: &Reloj) {
    static HOY: std::sync::OnceLock<i64> = std::sync::OnceLock::new();
    let hoy = *HOY.get_or_init(|| {
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap()
            .as_millis() as i64
    });
    reloj.saltar(hoy - reloj.ahora());
}

fn mundo(p: Par) -> Par {
    en_hora(&p.reloj);
    p.emparejar();
    proyecto(&p.tel, "p1", "Uno");
    proyecto(&p.tel, "p2", "Dos");
    p
}

fn escribe(p: &Par, d: &DiscoAndroid, n: usize, chat: Option<&str>, texto: &str, bytes: usize) {
    let id = format!("m{n}");
    let ruta = (bytes > 0).then(|| {
        let rel = format!("guardados/adj{n}.bin");
        binario(d, &rel, bytes, n as u64);
        d.absoluta(&rel)
    });
    let numero = d
        .leer_mensajes()
        .iter()
        .filter(|m| kotlin::cadena(m, "proyecto") == chat)
        .filter_map(|m| kotlin::numero(m, "numero"))
        .max()
        .unwrap_or(0)
        + 1;
    d.anadir_mensaje(&Json::de_valor(&json!({
        "id": id, "uid": format!("u-{id}"), "cuando": p.reloj.tic(),
        "clase": if bytes > 0 { "ARCHIVO" } else { "NOTA" }, "texto": texto,
        "proyecto": chat, "ruta": ruta, "numero": numero,
        "letra": d.identidad().unwrap().yo.letra,
    })))
    .unwrap();
}

fn ids(d: &DiscoAndroid) -> Vec<String> {
    d.leer_mensajes()
        .iter()
        .filter_map(|m| kotlin::cadena(m, "id").map(str::to_string))
        .collect()
}

fn borra(p: &Par, d: &DiscoAndroid, id: &str) {
    let antes = d.leer_mensajes();
    let (idos, quedan): (Vec<Json>, Vec<Json>) = antes
        .into_iter()
        .partition(|m| kotlin::cadena(m, "id") == Some(id));
    d.escribir_mensajes(&quedan).unwrap();
    let marcas: Vec<Marca> = idos
        .iter()
        .map(|m| Marca {
            chat: kotlin::chat_de(m),
            sena: format!("{}{}", kotlin::numero(m, "numero").unwrap_or(0), "A"),
            cuando: p.reloj.tic(),
            uid: Some(kotlin::unico(m)),
            visto: Some(kotlin::resumen_de(m)),
            ..Default::default()
        })
        .collect();
    d.anotar_borrados(&marcas).unwrap();
}

/// Todo lo que cuenta de un aparato, en texto.
fn foto(d: &DiscoAndroid, otro: &str) -> String {
    let mut l: Vec<String> = d.leer_mensajes().iter().map(|m| m.a_texto()).collect();
    l.sort();
    let mut marcas: Vec<String> = d.marcas().iter().map(|m| format!("{m:?}")).collect();
    marcas.sort();
    let mut tirados: Vec<String> = crate::borrados::papelera(d)
        .iter()
        .map(|t| format!("{t:?}"))
        .collect();
    tirados.sort();
    let mut ps: Vec<String> = d.leer_proyectos().iter().map(|p| p.a_texto()).collect();
    ps.sort();
    let mut adjuntos: Vec<String> = std::fs::read_dir(d.raiz().join("guardados"))
        .into_iter()
        .flatten()
        .flatten()
        .map(|e| {
            let b = std::fs::read(e.path()).unwrap();
            format!(
                "{} {}",
                e.file_name().to_string_lossy(),
                crate::canonico::sha256_hex(&b)
            )
        })
        .collect();
    adjuntos.sort();
    let bases: Vec<String> = [GENERAL, "p1", "p2"]
        .iter()
        .map(|c| {
            d.base(otro, c).map_or(String::new(), |b| {
                format!(
                    "{c} {:?} {:?} {:?}",
                    b.mensajes.a_btree(),
                    b.archivos.a_btree(),
                    b.proyecto
                )
            })
        })
        .collect();
    [l, marcas, tirados, ps, adjuntos, bases]
        .map(|v| v.join("\n"))
        .join("\n--\n")
        .replace(d.prefijo(), "@/")
}

fn lados(p: &Par, del_tel: bool) -> (&DiscoAndroid, &DiscoAndroid) {
    if del_tel {
        (&p.tel, &p.tab)
    } else {
        (&p.tab, &p.tel)
    }
}

/// Una vuelta de uno al otro y lo que midio quien dirige.
fn va(p: &Par, del_tel: bool, caps_tel: &[&str], caps_tab: &[&str]) -> Registro {
    let (a, b) = lados(p, del_tel);
    let (dirige, responde) = if del_tel {
        (caps_tel, caps_tab)
    } else {
        (caps_tab, caps_tel)
    };
    let como = Como {
        caps_responde: responde,
        caps_dirige: dirige,
        ..Como::default()
    };
    p.vuelta_de(a, b, como).unwrap();
    medidas::ultima(&a.raiz()).unwrap()
}

/// Lo que hace el usuario en un paso, igual en los dos mundos.
fn paso(p: &Par, x: &mut Azar, n: &mut usize) {
    let chats = [None, Some("p1"), Some("p2")];
    for del_tel in [true, false] {
        for _ in 0..x.de(3) {
            let (d, otro) = lados(p, del_tel);
            let (q, chat, b) = (x.de(14), chats[x.de(3)], x.de(1000));
            let hay = ids(d);
            let id = (!hay.is_empty()).then(|| hay[b % hay.len()].clone());
            match (q, id) {
                (0..=3, _) => {
                    *n += 1;
                    escribe(p, d, *n, chat, &format!("nota {b}\n\nsegundo {b}"), 0);
                }
                (4, _) => {
                    *n += 1;
                    escribe(p, d, *n, chat, "", [900, 90_000][b % 2]);
                }
                (5 | 6, Some(id)) => retocar(d, &id, &format!("editada {b}\n\nsegundo")),
                (7 | 8, Some(id)) => borra(p, d, &id),
                (9, Some(id)) => {
                    // Lo mismo en los dos antes de verse: se fusiona.
                    retocar(d, &id, &format!("de aqui {b}\n\nsegundo"));
                    retocar(otro, &id, &format!("primero\n\nde alli {b}"));
                }
                (10, _) => {
                    let mut ps = d.leer_proyectos();
                    if let Some(q) = ps.first_mut() {
                        kotlin::poner(q, "nombre", Json::cadena(format!("Chat {b}")));
                        kotlin::poner(q, "tocado", Json::numero(p.reloj.tic()));
                        d.guardar_proyecto(q).unwrap();
                    }
                }
                (11..=13, _) => {
                    let mut l = crate::borrados::papelera(d);
                    l.sort_by_key(|t| t.uid.clone());
                    if !l.is_empty() {
                        let t = &l[b % l.len()];
                        if q == 11 {
                            crate::borrados::borrar_para_siempre(d, &t.chat, &t.uid).unwrap();
                        } else {
                            crate::borrados::devolver(d, &t.chat, &t.uid, p.reloj.tic()).unwrap();
                        }
                    }
                }
                _ => {}
            }
        }
    }
}

#[test]
fn el_mismo_guion_por_los_dos_caminos_deja_los_aparatos_exactamente_igual() {
    let semillas: u64 = std::env::var("PINDESK_SEMILLAS")
        .ok()
        .and_then(|s| s.parse().ok())
        .unwrap_or(24);
    let (mut parciales, mut huecos, mut enteros) = (0, 0, 0);
    let antes = sin_diferencias();
    for semilla in 1..=semillas {
        let viejo = mundo(montar(&format!("dif-v{semilla}")));
        let nuevo = mundo(montar_otro(&format!("dif-n{semilla}")));
        // Uno de cada tres, con un par sin borrados con testigo.
        let falta = |c: &[&'static str]| -> Vec<&'static str> {
            c.iter()
                .copied()
                .filter(|c| semilla % 3 != 2 || *c != crate::BORRADOS)
                .collect()
        };
        let (tab_v, tab_n) = (falta(&antes), falta(&crate::CAPACIDADES));
        va(&viejo, true, &antes, &tab_v);
        va(&nuevo, true, &crate::CAPACIDADES, &tab_n);
        let (mut xv, mut xn) = (Azar(semilla * 7919), Azar(semilla * 7919));
        let (mut nv, mut nn) = (0, 0);
        for i in 0..14 {
            paso(&viejo, &mut xv, &mut nv);
            paso(&nuevo, &mut xn, &mut nn);
            let sentido = xv.de(3);
            xn.de(3);
            for del_tel in [true, false] {
                if sentido == usize::from(del_tel) {
                    continue;
                }
                let r = va(&viejo, del_tel, &antes, &tab_v);
                assert_eq!(r.parciales, 0, "el camino de siempre");
                let r = va(&nuevo, del_tel, &crate::CAPACIDADES, &tab_n);
                parciales += r.parciales;
                huecos += r.huecos;
                enteros += r.enteros;
                for (a, b, otro) in [
                    (&viejo.tel, &nuevo.tel, "id-tab"),
                    (&viejo.tab, &nuevo.tab, "id-tel"),
                ] {
                    let (a, b) = (foto(a, otro), foto(b, otro));
                    assert!(
                        a == b,
                        "semilla {semilla}, paso {i}\n== siempre\n{a}\n== diferencias\n{b}"
                    );
                }
            }
        }
    }
    println!("parciales {parciales}, huecos {huecos}, enteros {enteros}");
    assert!(parciales > 40, "{parciales} parciales, {huecos} huecos");
    assert!(huecos * 5 < parciales, "{parciales} y {huecos} huecos");
}

#[test]
fn un_cambio_en_un_chat_grande_manda_mucho_menos_y_da_igual_quien_llame() {
    let p = mundo(montar("dif-grande"));
    let l: Vec<Json> = (0..600)
        .map(|i| {
            Json::de_valor(&json!({
                "id": format!("g{i}"), "uid": format!("u-g{i}"), "cuando": 1000 + i,
                "clase": "NOTA", "texto": format!("nota {i}"), "proyecto": "p1",
                "numero": i + 1, "letra": "A",
            }))
        })
        .collect();
    p.tel.escribir_mensajes(&l).unwrap();
    let c = &crate::CAPACIDADES;
    va(&p, true, c, c);
    retocar(&p.tel, "g5", "otra");
    let v = p.vuelta_de(&p.tel, &p.tab, Como::default()).unwrap();
    let r = medidas::ultima(&p.tel.raiz()).unwrap();
    assert_eq!((r.parciales, r.enteros, r.huecos), (1, 0, 0), "{r:?}");
    retocar(&p.tel, "g6", "otra mas");
    let antes = sin_diferencias();
    let como = Como {
        caps_responde: &antes,
        ..Como::default()
    };
    let entera = p.vuelta_de(&p.tel, &p.tab, como).unwrap();
    assert!(v.bytes * 4 < entera.bytes, "{} y {}", v.bytes, entera.bytes);
    assert!(tiene(&p.tab, "otra") && tiene(&p.tab, "otra mas"));
    // Con el de antes se perdio el numero del otro: la siguiente es entera y
    // desde ahi, por diferencias llame quien llame, tambien la primera vez
    // que llama el otro.
    retocar(&p.tab, "g7", "de la tableta");
    va(&p, true, c, c);
    retocar(&p.tab, "g8", "de la tableta tambien");
    let r = va(&p, false, c, c);
    assert_eq!((r.parciales, r.enteros), (1, 0), "{r:?}");
    assert!(tiene(&p.tel, "de la tableta") && tiene(&p.tel, "de la tableta tambien"));
    // Y sin tocar nada, ni eso.
    let r = va(&p, true, c, c);
    assert_eq!(
        (r.parciales, r.enteros, r.quietos),
        (0, 0, r.chats),
        "{r:?}"
    );
}

#[test]
fn un_hueco_en_el_cursor_del_otro_cae_al_entero_y_deja_lo_mismo() {
    let p = mundo(montar("dif-hueco"));
    escribe(&p, &p.tel, 1, Some("p1"), "uno", 0);
    let c = &crate::CAPACIDADES;
    va(&p, true, c, c);
    // El otro cree que quedamos en otro sitio.
    let diario = p.tab.diario();
    let mut cursor = diario.cursores("id-tel").chats["p1"].clone();
    cursor.n -= 1;
    diario.poner_cursor("id-tel", "p1", Some(cursor));
    retocar(&p.tel, "m1", "dos");
    let r = va(&p, true, c, c);
    assert!(r.huecos >= 1 && r.parciales == 0 && r.enteros == 1, "{r:?}");
    assert!(tiene(&p.tab, "dos"));
    // Curado: la siguiente, por diferencias.
    retocar(&p.tab, "m1", "tres");
    let r = va(&p, true, c, c);
    assert_eq!((r.parciales, r.huecos), (1, 0), "{r:?}");
    assert!(tiene(&p.tel, "tres"));
    // Un cursor que no es de la base de ahora no vale.
    let diario = p.tel.diario();
    let mut cursor = diario.cursores("id-tab").chats["p1"].clone();
    cursor.sello = "otro".into();
    diario.poner_cursor("id-tab", "p1", Some(cursor));
    retocar(&p.tel, "m1", "cuatro");
    let r = va(&p, true, c, c);
    assert_eq!((r.parciales, r.enteros), (0, 1), "{r:?}");
    assert!(tiene(&p.tab, "cuatro"));
}

#[test]
fn lo_escrito_a_escondidas_se_ve_igual() {
    let p = mundo(montar("dif-escondidas"));
    escribe(&p, &p.tel, 1, Some("p1"), "uno", 0);
    escribe(&p, &p.tel, 2, Some("p1"), "dos", 0);
    let c = &crate::CAPACIDADES;
    va(&p, true, c, c);
    retocar_a_escondidas(&p.tel, "m1", "uno a escondidas");
    retocar_a_escondidas(&p.tab, "m2", "dos a escondidas");
    va(&p, true, c, c);
    for d in [&p.tel, &p.tab] {
        assert!(tiene(d, "uno a escondidas") && tiene(d, "dos a escondidas"));
    }
}

#[test]
fn con_un_movil_o_un_pc_de_antes_el_camino_de_siempre() {
    let antes = sin_diferencias();
    for (n, caps) in [("m287", &antes[..]), ("sin-nada", &[][..])] {
        let p = mundo(montar(&format!("dif-{n}")));
        let c = &crate::CAPACIDADES;
        escribe(&p, &p.tel, 1, Some("p1"), "uno", 0);
        va(&p, true, c, caps);
        retocar(&p.tel, "m1", "dos");
        escribe(&p, &p.tab, 2, Some("p1"), "de B", 0);
        let mut r = va(&p, true, c, caps).parciales;
        retocar(&p.tab, "m2", "de B, editado");
        r += va(&p, false, c, caps).parciales + va(&p, true, c, caps).parciales;
        assert_eq!(r, 0, "{n}");
        for d in [&p.tel, &p.tab] {
            assert!(tiene(d, "dos") && tiene(d, "de B, editado"), "{n}");
        }
    }
}

#[test]
fn cortada_en_cualquier_punto_no_deja_nada_mal() {
    let c = &crate::CAPACIDADES;
    let cambios = |p: &Par, n: &mut usize| {
        for chat in [None, Some("p1"), Some("p2")] {
            *n += 1;
            escribe(p, &p.tel, *n, chat, &format!("de A {n}"), 0);
        }
        *n += 1;
        escribe(p, &p.tab, *n, Some("p1"), &format!("de B {n}"), 90_000);
    };
    // Cuanto habla cada uno en una vuelta asi, para cortar por todo lo largo.
    let (dice, contesta) = {
        let p = mundo(montar("dif-medida"));
        let mut n = 0;
        cambios(&p, &mut n);
        va(&p, true, c, c);
        cambios(&p, &mut n);
        let v = p.vuelta_de(&p.tel, &p.tab, Como::default()).unwrap();
        (v.enviados, v.bytes - v.enviados)
    };
    for k in 0..24u64 {
        let p = mundo(montar(&format!("dif-corte{k}")));
        let mut n = 0;
        cambios(&p, &mut n);
        va(&p, true, c, c);
        cambios(&p, &mut n);
        retocar(&p.tel, "m1", "editada antes del corte");
        // La mitad de las veces calla quien dirige y la otra, quien responde.
        let como = if k % 2 == 0 {
            Como {
                cortar_dirige_tras: Some(400 + dice * k / 24),
                ..Como::default()
            }
        } else {
            Como {
                cortar_responde_tras: Some(400 + contesta * k / 24),
                ..Como::default()
            }
        };
        let _ = p.vuelta_de(&p.tel, &p.tab, como);
        va(&p, true, c, c);
        va(&p, false, c, c);
        va(&p, true, c, c);
        let mut esperados: Vec<String> = (1..=n).map(|i| format!("m{i}")).collect();
        esperados.sort();
        for d in [&p.tel, &p.tab] {
            let mut hay = ids(d);
            hay.sort();
            assert_eq!(hay, esperados, "corte {k}");
            assert!(tiene(d, "editada antes del corte"), "corte {k}");
        }
        // Y se vuelve a ir por diferencias.
        retocar(&p.tel, "m1", "despues");
        let r = va(&p, true, c, c);
        assert!(r.parciales >= 1, "corte {k}: {r:?}");
    }
}

#[test]
fn lo_mismo_en_otro_orden_vale_hasta_saber_si_el_otro_lo_guardo() {
    let p = montar("dif-orden");
    let d = &p.tel;
    let base = |claves: Vec<usize>, r: &str| crate::base::Base {
        mensajes: claves
            .iter()
            .map(|k| (format!("k{k}"), r.to_string()))
            .collect(),
        ..Default::default()
    };
    let x = base((0..40).collect(), "r");
    let y = base((0..40).rev().collect(), "r");
    let z = base((0..40).collect(), "s");
    d.guardar_base("o", "c", &x).unwrap();
    assert!(d.es_otro_orden("o", "c", &y));
    assert!(!d.es_otro_orden("o", "c", &z) && !d.es_otro_orden("o", "c", &x));
    d.guardar_otro_orden("o", "c", &y).unwrap();
    let mia = d.base("o", "c").unwrap();
    assert_eq!(mia.sello(), x.sello());
    let vale = |s: &crate::base::Base| d.misma_base("o", "c", &mia, Some(&s.sello()), None);
    assert!(vale(&x) && vale(&y) && !vale(&z));
    assert!(!d.misma_base("o", "c", &mia, Some(&z.sello()), Some(&z.sello_fijo())));
    assert!(d.misma_base("o", "c", &mia, Some("otro"), Some(&y.sello_fijo())));
    assert!(!d.misma_base("o", "c", &mia, None, None));
    d.confirmar_otro_orden("o", "c").unwrap();
    let mia = d.base("o", "c").unwrap();
    assert_eq!(mia.sello(), y.sello());
    assert!(!d.misma_base("o", "c", &mia, Some(&x.sello()), None));
    // Una base nueva olvida lo que quedo por confirmar.
    d.guardar_otro_orden("o", "c", &x).unwrap();
    d.guardar_base("o", "c", &z).unwrap();
    let mia = d.base("o", "c").unwrap();
    assert!(!d.misma_base("o", "c", &mia, Some(&x.sello()), None));
}

#[test]
fn tres_aparatos_con_uno_de_antes_quedan_como_si_todos_lo_fueran() {
    let c = &crate::CAPACIDADES;
    let antes = sin_diferencias();
    let mut parciales = 0;
    for semilla in 1..=8u64 {
        let uno = mundo(montar(&format!("dif-tres-v{semilla}")));
        let mundos = [uno, mundo(montar_otro(&format!("dif-tres-n{semilla}")))];
        let terceros = mundos.each_ref().map(|p| {
            let t = DiscoAndroid::nuevo(p.dir.join("tercero/files"), "ter");
            presentar(&t, "id-ter", "Tercero");
            let codigo = Some("ABCDE23456");
            conectado(&t, &p.tel, true, codigo, &p.reloj, Como::default(), |_| {
                Ok(())
            })
            .unwrap();
            t
        });
        let mut x = Azar(semilla * 104_729);
        let mut n = 0;
        for paso in 0..25 {
            let cambios: Vec<[usize; 3]> = (0..x.de(4))
                .map(|_| [x.de(3), x.de(8), x.de(1000)])
                .collect();
            let a = x.de(3);
            let b = (a + 1 + x.de(2)) % 3;
            let mut fotos = Vec::new();
            for (i, p) in mundos.iter().enumerate() {
                let todos = [&p.tel, &p.tab, &terceros[i]];
                for (k, [d, q, v]) in cambios.iter().enumerate() {
                    let d = todos[*d];
                    let hay = ids(d);
                    if *q < 4 || hay.is_empty() {
                        let bytes = if *q == 0 { 90_000 } else { 0 };
                        escribe(p, d, n + k + 1, Some("p1"), &format!("t{v}"), bytes);
                    } else if *q < 7 {
                        retocar(d, &hay[v % hay.len()], &format!("e{v}"));
                    } else {
                        borra(p, d, &hay[v % hay.len()]);
                    }
                }
                // En el segundo mundo, solo el tercero es de antes.
                let sabe = |d: usize| if i == 0 || d == 2 { &antes[..] } else { &c[..] };
                let como = Como {
                    caps_dirige: sabe(a),
                    caps_responde: sabe(b),
                    ..Como::default()
                };
                p.vuelta_de(todos[a], todos[b], como).unwrap();
                if i == 1 {
                    parciales += medidas::ultima(&todos[a].raiz()).unwrap().parciales;
                }
                let ids = ["id-tel", "id-tab", "id-ter"];
                let l: Vec<String> = (0..3).map(|d| foto(todos[d], ids[(d + 1) % 3])).collect();
                fotos.push(l);
            }
            n += cambios.len();
            assert!(fotos[0] == fotos[1], "semilla {semilla}, paso {paso}");
        }
    }
    assert!(parciales > 20, "{parciales}");
}

#[test]
fn las_medidas_quedan_guardadas_sin_nada_del_usuario() {
    let p = mundo(montar("dif-medidas"));
    escribe(&p, &p.tel, 1, Some("p1"), "Una nota privadisima", 0);
    let c = &crate::CAPACIDADES;
    va(&p, true, c, c);
    retocar(&p.tel, "m1", "Otra nota privadisima");
    let r = va(&p, true, c, c);
    assert_eq!(r.parciales, 1);
    assert_eq!(r.fases.len(), Fase::TODAS.len());
    assert!(!r.cortada && r.chats >= 1);
    let leer = |n: &str| std::fs::read_to_string(p.tel.raiz().join("sincro").join(n)).unwrap();
    let texto = leer("ultima-vuelta.json") + &leer("vueltas.jsonl");
    for privado in ["privad", "Uno", "p1", "id-tab", "Tableta"] {
        assert!(!texto.contains(privado), "{privado}: {texto}");
    }
    assert!(medidas::historia(&p.tel.raiz()).len() >= 2);
}

#[test]
fn lo_danado_en_el_disco_no_sale_y_se_repone_con_la_copia_buena() {
    let p = mundo(montar("dif-danado"));
    escribe(&p, &p.tel, 1, Some("p1"), "", 90_000);
    let c = &crate::CAPACIDADES;
    va(&p, true, c, c);
    let rel = "guardados/adj1.bin";
    let buena = std::fs::read(p.tab.raiz().join(rel)).unwrap();
    // Un byte estropeado sin que el sistema lo sepa.
    let f = p.tel.raiz().join(rel);
    let mut mala = buena.clone();
    mala[500] ^= 0x40;
    std::fs::write(&f, &mala).unwrap();
    p.tel
        .resumenes()
        .fingir_dano(&f, &crate::canonico::sha256_hex(&buena));
    let ahora = p.reloj.ahora();
    let vio = p.tel.resumenes().verificar_muestra(8, 1 << 30, ahora);
    assert_eq!(vio, [rel]);
    p.tel.diario().archivos(&vio);
    assert!(p.tel.danado("p1", rel));
    for _ in 0..2 {
        va(&p, true, c, c);
    }
    assert!(std::fs::read(&f).unwrap() == buena, "vuelve la buena");
    assert!(std::fs::read(p.tab.raiz().join(rel)).unwrap() == buena);
    let apartados: Vec<_> = std::fs::read_dir(p.tel.raiz().join("copias/danados"))
        .unwrap()
        .flatten()
        .collect();
    assert_eq!(apartados.len(), 1);
    assert!(std::fs::read(apartados[0].path()).unwrap() == mala);
}

#[test]
fn al_acabar_la_vuelta_solo_se_tira_lo_que_ya_no_nombra_ninguna_base() {
    let p = mundo(montar("dif-objetos"));
    escribe(&p, &p.tel, 1, Some("p1"), "uno", 0);
    escribe(&p, &p.tel, 2, Some("p2"), "dos", 0);
    let c = &crate::CAPACIDADES;
    va(&p, true, c, c);
    let objetos = |d: &DiscoAndroid| {
        std::fs::read_dir(d.raiz().join("sincro/objetos"))
            .unwrap()
            .count()
    };
    let antes = objetos(&p.tel);
    retocar(&p.tel, "m1", "uno editado");
    va(&p, true, c, c);
    assert_eq!(objetos(&p.tel), antes, "el viejo se fue y entro el nuevo");
    let r = |t: &str| {
        let m = p.tel.leer_mensajes();
        let m = m
            .iter()
            .find(|m| kotlin::cadena(m, "texto") == Some(t))
            .unwrap();
        kotlin::resumen_de(m)
    };
    assert!(p.tel.hay_objeto(&r("uno editado")) && p.tel.hay_objeto(&r("dos")));
    // Una vez al dia se mira entero; con una base ilegible, no se tira nada.
    let suelto = p
        .tel
        .raiz()
        .join("sincro/objetos")
        .join("a".repeat(64) + ".gz");
    std::fs::write(&suelto, b"x").unwrap();
    let ahora = p.reloj.ahora() + 3_600_000;
    p.tel.recoger_objetos_sueltos(ahora);
    assert!(suelto.exists(), "hoy ya se miro entero");
    let rota = p.tel.raiz().join("sincro/base/otro/c.json");
    std::fs::create_dir_all(rota.parent().unwrap()).unwrap();
    std::fs::write(&rota, r#"{"mensajes":{"a":"#).unwrap();
    p.tel.recoger_objetos_sueltos(ahora + 25 * 3_600_000);
    assert!(suelto.exists());
    std::fs::remove_file(&rota).unwrap();
    p.tel.recoger_objetos_sueltos(ahora + 25 * 3_600_000);
    assert!(!suelto.exists() && p.tel.hay_objeto(&r("dos")));
}

/// **Tras un apagon** un objeto puede quedar vacio, a medias o de ceros. No
/// se da por bueno: ni se fusiona con el, ni impide que el siguiente cierre
/// de su chat lo vuelva a escribir.
#[test]
fn un_objeto_roto_por_un_apagon_no_vale_y_se_reescribe_al_cerrar() {
    let p = mundo(montar("dif-apagon"));
    for (n, t) in ["uno", "dos", "tres", "cuatro"].iter().enumerate() {
        escribe(&p, &p.tel, n + 1, Some("p1"), t, 0);
    }
    let c = &crate::CAPACIDADES;
    va(&p, true, c, c);
    let r: Vec<String> = p
        .tel
        .leer_mensajes()
        .iter()
        .filter(|m| kotlin::cadena(m, "proyecto") == Some("p1"))
        .map(kotlin::resumen_de)
        .collect();
    assert!(r.len() >= 4);
    let f = |r: &str| p.tel.raiz().join(format!("sincro/objetos/{r}.gz"));
    let bueno = std::fs::read(f(&r[0])).unwrap();
    let otro = std::fs::read(f(&r[1])).unwrap();
    std::fs::write(f(&r[0]), b"").unwrap();
    std::fs::write(f(&r[1]), vec![0u8; otro.len()]).unwrap();
    std::fs::write(f(&r[2]), &bueno[..bueno.len() / 2]).unwrap();
    // Entero, pero de otro mensaje.
    std::fs::write(f(&r[3]), &bueno).unwrap();
    disco::olvidar_objetos_buenos(&p.tel.raiz());
    for x in &r[..4] {
        assert!(!p.tel.hay_objeto(x) && p.tel.objeto(x).is_none());
    }
    // Cualquier cambio en el chat lo cierra otra vez.
    escribe(&p, &p.tel, 9, Some("p1"), "nueve", 0);
    va(&p, true, c, c);
    disco::olvidar_objetos_buenos(&p.tel.raiz());
    for x in &r {
        assert!(p.tel.hay_objeto(x) && p.tel.objeto(x).is_some());
    }
}

/// **Lo que una base nombra se escribe antes que ella**: si no se llega a
/// guardar la base, sus objetos ya estan.
#[test]
fn los_objetos_van_al_disco_antes_que_la_base_que_los_nombra() {
    let p = mundo(montar("dif-orden"));
    // En todos: se corta al cerrar el primero, sea cual sea.
    for (n, chat) in [Some("p1"), Some("p2"), None].into_iter().enumerate() {
        escribe(&p, &p.tel, n + 1, chat, &format!("nota {n}"), 0);
    }
    // Donde irian las bases con la tableta hay un archivo: no se pueden
    // guardar, y la vuelta se corta justo ahi.
    let base = p.tel.raiz().join("sincro/base");
    let _ = std::fs::remove_dir_all(&base);
    std::fs::create_dir_all(&base).unwrap();
    std::fs::write(base.join("id-tab"), b"x").unwrap();
    // Que al soltar no se barra (hoy ya se barrio): en un apagon no hay quien.
    std::fs::write(p.tel.raiz().join("sincro/objetos-recogidos"), b"").unwrap();
    assert!(p.vuelta_de(&p.tel, &p.tab, Como::default()).is_err());
    let hay =
        std::fs::read_dir(p.tel.raiz().join("sincro/objetos")).map_or(0, |l| l.flatten().count());
    assert!(hay > 0, "los objetos del chat que se estaba cerrando");
}
