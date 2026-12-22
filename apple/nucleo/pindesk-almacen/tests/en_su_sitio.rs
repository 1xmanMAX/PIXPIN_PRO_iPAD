//! Paso 8, fase A (`EnSuSitioTest.kt`, `CambiarUnoTest.kt` de Android
//! 0.288.0): las transacciones en su sitio dejan el cuaderno byte a byte como
//! el camino de siempre, y lo recordado es lo que se leeria de cero.

use std::collections::{BTreeSet, HashMap};
use std::path::PathBuf;
use std::sync::Arc;

use pindesk_almacen::codec;
use pindesk_almacen::contrato::{AlmacenDeMensajes, Espera, Mensaje, cambiar_uno, transaccion};
use pindesk_almacen::jsonl::AlmacenJsonl;
use pindesk_almacen::resumen::resumidor_simple;
use pindesk_almacen::sqlite::AlmacenSqlite;
use pindesk_proyecto::cuaderno::Clase;

struct Raiz(PathBuf);

impl Drop for Raiz {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

fn raiz(n: &str) -> Raiz {
    let d = std::env::temp_dir().join(format!("pindesk-sitio-{n}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&d);
    std::fs::create_dir_all(&d).unwrap();
    Raiz(d)
}

struct Azar(u64);

impl Azar {
    fn de(&mut self, n: usize) -> usize {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        (self.0 >> 11) as usize % n
    }
}

fn msj(uid: &str, texto: &str) -> Mensaje {
    Mensaje {
        id: format!("m-{uid}"),
        cuando: 5,
        clase: Some(Clase::Nota),
        texto: texto.into(),
        uid: Some(uid.into()),
        ..Default::default()
    }
}

/// Mensajes, sus lineas y las ilegibles con el mensaje de delante.
type Leido = (Vec<Mensaje>, Vec<String>, Vec<(Option<String>, String)>);

/// El almacen de antes de la fase A: entiende el texto entero, cambia la
/// lista y la vuelve a escribir.
#[derive(Default)]
struct DeSiempre {
    texto: String,
}

impl DeSiempre {
    fn leer(&self) -> Leido {
        let (mut ms, mut ls, mut il) = (Vec::new(), Vec::new(), Vec::new());
        let mut ancla = None;
        for l in self.texto.lines().filter(|l| !l.trim().is_empty()) {
            match codec::mensaje_de(l) {
                Some(m) => {
                    ancla = Some(m.codigo_unico());
                    ms.push(m);
                    ls.push(l.to_string());
                }
                None => il.push((ancla.clone(), l.to_string())),
            }
        }
        (ms, ls, il)
    }

    fn escribir(&mut self, nuevos: &[Mensaje]) {
        let (ms, ls, il) = self.leer();
        let mut viejas: HashMap<String, Vec<(String, String)>> = HashMap::new();
        for (m, l) in ms.iter().zip(ls) {
            let v = viejas.entry(m.codigo_unico()).or_default();
            v.push((l, codec::linea_de(m)));
        }
        let claves: BTreeSet<String> = nuevos.iter().map(Mensaje::codigo_unico).collect();
        let mut puestas = BTreeSet::new();
        let mut t = String::new();
        let mut tras = |t: &mut String, a: Option<String>| {
            if puestas.insert(a.clone()) {
                for (_, l) in il.iter().filter(|(b, _)| *b == a) {
                    t.push_str(&format!("{l}\n"));
                }
            }
        };
        tras(&mut t, None);
        for m in nuevos {
            let nueva = codec::linea_de(m);
            let l = viejas
                .get(&m.codigo_unico())
                .and_then(|v| v.iter().find(|(_, s)| *s == nueva))
                .map_or(nueva, |(l, _)| l.clone());
            t.push_str(&format!("{l}\n"));
            tras(&mut t, Some(m.codigo_unico()));
        }
        for (_, l) in il
            .iter()
            .filter(|(a, _)| a.as_ref().is_some_and(|a| !claves.contains(a)))
        {
            t.push_str(&format!("{l}\n"));
        }
        self.texto = t;
    }

    fn anadir(&mut self, nuevos: &[Mensaje]) {
        if !self.texto.is_empty() && !self.texto.ends_with('\n') {
            self.texto.push('\n');
        }
        for m in nuevos {
            self.texto.push_str(&codec::linea_de(m));
            self.texto.push('\n');
        }
    }
}

#[derive(Clone)]
enum Hacer {
    Poner(Box<Mensaje>),
    Anadir(Vec<Mensaje>),
    Quitar(BTreeSet<String>),
}

fn aplicar(l: &mut Vec<Mensaje>, h: &Hacer) {
    match h {
        Hacer::Poner(m) => {
            let u = m.codigo_unico();
            let mut estaba = false;
            for x in l.iter_mut().filter(|x| x.codigo_unico() == u) {
                *x = (**m).clone();
                estaba = true;
            }
            if !estaba {
                l.push((**m).clone());
            }
        }
        Hacer::Anadir(v) => l.extend(v.iter().cloned()),
        Hacer::Quitar(u) => l.retain(|m| !u.contains(&m.codigo_unico())),
    }
}

#[test]
fn al_azar_el_cuaderno_queda_byte_a_byte_como_por_el_camino_entero() {
    for semilla in 1..=12u64 {
        let r = raiz(&format!("azar{semilla}"));
        let a = AlmacenJsonl::new(&r.0, resumidor_simple());
        let sombra = AlmacenSqlite::abrir(&r.0, resumidor_simple()).unwrap();
        let ruta = a.ruta("c");
        std::fs::create_dir_all(ruta.parent().unwrap()).unwrap();
        let mut x = Azar(semilla * 7919);
        // Lineas de otra version, ilegibles, una clave repetida, y en unas
        // semillas codigos repetidos.
        let mut v = DeSiempre::default();
        for i in 0..20 {
            let l = codec::linea_de(&msj(&format!("U{i}"), &format!("hola {i}")));
            v.texto.push_str(&match i {
                3 => l.replace("{", "{ \"clave_nueva\" : [1, 2],  "),
                7 => format!("{{\"no se\" entiende\n{l}"),
                9 => l.replacen('{', "{\"origen\":\"x\",", 1),
                11 if semilla % 3 == 0 => format!("{l}\n{l}\r"),
                _ => l,
            });
            v.texto.push('\n');
        }
        if semilla % 2 == 0 {
            v.texto.pop();
        }
        std::fs::write(&ruta, &v.texto).unwrap();
        sombra
            .importar("c", &a.lineas_de("c").unwrap(), Vec::new())
            .unwrap();
        let mut n = 100;
        for paso in 0..60 {
            if x.de(8) == 0 {
                // Alguien escribe el cuaderno por su cuenta.
                let m = msj(&format!("F{paso}"), "de fuera");
                v.anadir(std::slice::from_ref(&m));
                std::fs::write(&ruta, &v.texto).unwrap();
                sombra
                    .importar("c", &a.lineas_de("c").unwrap(), Vec::new())
                    .unwrap();
            }
            let (hay, _, _) = v.leer();
            let mut que: Vec<Hacer> = Vec::new();
            for _ in 0..1 + x.de(4) {
                let uno = hay.get(x.de(hay.len().max(1)));
                que.push(match (x.de(12), uno) {
                    (0..=6, Some(m)) => Hacer::Poner(Box::new(Mensaje {
                        texto: format!("cambiado {}", x.de(3)),
                        ..m.clone()
                    })),
                    (7, Some(m)) => Hacer::Poner(Box::new(m.clone())),
                    (8, Some(m)) => Hacer::Quitar([m.codigo_unico()].into()),
                    (9, Some(m)) if semilla % 4 == 0 => Hacer::Anadir(vec![m.clone()]),
                    (q, _) => {
                        n += 1;
                        let m = msj(&format!("N{n}"), "nuevo");
                        if q == 10 {
                            Hacer::Poner(Box::new(m))
                        } else {
                            Hacer::Anadir(vec![m, msj(&format!("O{n}"), "otro")])
                        }
                    }
                });
            }
            let hacer = |b: &dyn AlmacenDeMensajes| {
                transaccion(b, "c", Espera::Agrupada, |t| {
                    for h in &que {
                        match h.clone() {
                            Hacer::Poner(m) => {
                                t.poner(*m);
                            }
                            Hacer::Anadir(l) => t.anadir(l),
                            Hacer::Quitar(u) => {
                                t.quitar(&u);
                            }
                        }
                    }
                    Ok(())
                })
                .unwrap();
            };
            let mut l = hay;
            for h in &que {
                aplicar(&mut l, h);
            }
            if que.iter().all(|h| matches!(h, Hacer::Anadir(_))) {
                for h in &que {
                    if let Hacer::Anadir(m) = h {
                        v.anadir(m);
                    }
                }
            } else {
                v.escribir(&l);
            }
            hacer(&a);
            hacer(&sombra);
            let donde = format!("semilla {semilla}, paso {paso}");
            let texto = std::fs::read_to_string(&ruta).unwrap();
            assert!(texto == v.texto, "{donde}\n{texto}\n==\n{}", v.texto);
            // Lo recordado, lo leido de cero y la sombra dicen lo mismo.
            let de_cero = AlmacenJsonl::new(&r.0, resumidor_simple());
            let lineas =
                |l: Arc<Vec<Mensaje>>| -> Vec<String> { l.iter().map(codec::linea_de).collect() };
            let bien = lineas(de_cero.del_chat("c").unwrap());
            assert_eq!(lineas(a.del_chat("c").unwrap()), bien, "{donde}");
            assert_eq!(lineas(sombra.del_chat("c").unwrap()), bien, "{donde}");
            assert_eq!(
                a.resumenes("c").unwrap(),
                de_cero.resumenes("c").unwrap(),
                "{donde}"
            );
            for m in de_cero.del_chat("c").unwrap().iter() {
                let u = m.codigo_unico();
                let primero = a.por_uid("c", &u).unwrap().unwrap();
                let bien = de_cero.del_chat("c").unwrap();
                let bien = bien.iter().find(|m| m.codigo_unico() == u).unwrap();
                assert_eq!(codec::linea_de(&primero), codec::linea_de(bien), "{donde}");
            }
        }
        sombra.vaciar().unwrap();
        sombra.soltar_cache();
        assert_eq!(
            sombra.resumenes("c").unwrap(),
            a.resumenes("c").unwrap(),
            "semilla {semilla}"
        );
    }
}

#[test]
fn cambiar_uno_es_lo_mismo_que_cambiar_la_lista_y_sin_nadie_no_escribe() {
    let (r, q) = (raiz("uno"), raiz("lista"));
    let a = AlmacenJsonl::new(&r.0, resumidor_simple());
    let b = AlmacenJsonl::new(&q.0, resumidor_simple());
    let mut l: Vec<Mensaje> = (0..10).map(|i| msj(&format!("U{i}"), "hola")).collect();
    // Un `id` repetido y un codigo repetido (datos antiguos).
    l[4].id = l[3].id.clone();
    l[7].uid = l[6].uid.clone();
    for x in [&a, &b] {
        transaccion(x, "c", Espera::Duradera, |t| {
            t.anadir(l.clone());
            Ok(())
        })
        .unwrap();
    }
    let casos: [(&str, bool); 5] = [
        ("m-U1", false),
        ("m-U3", false),
        ("m-U6", false),
        ("m-U7", false),
        // Con otro codigo unico.
        ("m-U8", true),
    ];
    for (id, otro_uid) in casos {
        let cambio = |m: &Mensaje| Mensaje {
            texto: format!("{} y {id}", m.texto),
            uid: if otro_uid {
                Some("NUEVO".into())
            } else {
                m.uid.clone()
            },
            ..m.clone()
        };
        assert!(cambiar_uno(&a, "c", id, Espera::Duradera, &cambio).unwrap());
        transaccion(&b, "c", Espera::Duradera, |t| {
            let l = t.mensajes().iter();
            let l = l.map(|m| if m.id == id { cambio(m) } else { m.clone() });
            let l = l.collect();
            t.reemplazar_todo(l);
            Ok(())
        })
        .unwrap();
        assert_eq!(
            std::fs::read_to_string(a.ruta("c")).unwrap(),
            std::fs::read_to_string(b.ruta("c")).unwrap(),
            "{id}"
        );
    }
    let antes = (
        std::fs::metadata(a.ruta("c")).unwrap().modified().unwrap(),
        a.version(),
    );
    assert!(!cambiar_uno(&a, "c", "no-esta", Espera::Duradera, &|m| m.clone()).unwrap());
    let ahora = std::fs::metadata(a.ruta("c")).unwrap().modified().unwrap();
    assert_eq!((ahora, a.version()), antes, "no se escribio");
}

#[test]
fn el_final_es_el_del_chat_entero_sin_cargarlo() {
    let r = raiz("final");
    let a = AlmacenJsonl::new(&r.0, resumidor_simple());
    assert!(a.final_del_chat("c", 20).unwrap().is_empty(), "no existe");
    let ruta = a.ruta("c");
    std::fs::create_dir_all(ruta.parent().unwrap()).unwrap();
    let mut x = Azar(77);
    for vuelta in 0..60 {
        let mut t = String::new();
        for i in 0..x.de(60) {
            let largo = [3, 200, 9_000, 90_000][x.de(4)];
            let texto = "ñandú 👷 ".repeat(largo / 10 + 1);
            t.push_str(&codec::linea_de(&msj(&format!("U{i}"), &texto)));
            t.push_str(["\n", "\r\n", "\n\n", "\n{rota ñ\n"][x.de(4)]);
        }
        if x.de(2) == 0 {
            t.pop();
        }
        std::fs::write(&ruta, &t).unwrap();
        for n in [0, 1, 20, 100] {
            a.soltar_cache();
            let corto: Vec<String> = a
                .final_del_chat("c", n)
                .unwrap()
                .iter()
                .map(codec::linea_de)
                .collect();
            let todo = a.del_chat("c").unwrap();
            let bien: Vec<String> = todo[todo.len().saturating_sub(n)..]
                .iter()
                .map(codec::linea_de)
                .collect();
            assert!(corto == bien, "vuelta {vuelta}, {n}");
            let recordado = a.final_del_chat("c", n).unwrap();
            assert_eq!(recordado.len(), bien.len());
        }
    }
    // «No se pudo leer» no es «vacio».
    std::fs::remove_file(&ruta).unwrap();
    std::fs::create_dir(&ruta).unwrap();
    a.soltar_cache();
    assert!(a.final_del_chat("c", 20).is_err());
}

#[test]
fn lo_quitado_de_la_sombra_no_queda_legible() {
    let r = raiz("legible");
    let s = AlmacenSqlite::abrir(&r.0, resumidor_simple()).unwrap();
    let secreto = "palabrasecretisima ".repeat(400);
    transaccion(&s, "c", Espera::Duradera, |t| {
        t.anadir((0..30).map(|i| msj(&format!("U{i}"), &secreto)).collect());
        Ok(())
    })
    .unwrap();
    transaccion(&s, "c", Espera::Duradera, |t| {
        t.quitar(&(0..30).map(|i| format!("U{i}")).collect());
        Ok(())
    })
    .unwrap();
    s.vaciar().unwrap();
    s.cerrar();
    drop(s);
    for n in ["pindesk.db", "pindesk.db-wal"] {
        if let Ok(b) = std::fs::read(r.0.join(n)) {
            let hay = b.windows(18).any(|w| w == b"palabrasecretisima");
            assert!(!hay, "{n}");
        }
    }
}
