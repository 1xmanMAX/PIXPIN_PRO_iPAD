//! **Dos aparatos con el mismo iCloud**, con el armario en memoria: las
//! reglas de CloudKit que importan (todo o nada, la etiqueta de cada
//! registro, 1 MB por registro, 2 MB y 400 registros por envio).

use std::collections::BTreeMap;
use std::sync::Mutex;

use super::apple::{
    Ambito, Armario, COMPACTAR, Cabezas, Clase, FalloArmario, Leer, Novedades, Registro, Ronda,
    chat_de_la_zona, presentarse, ronda, ronda_de, zona_de,
};
use super::pruebas::{anadir_trazo, ids, leer_lienzo, mensaje, montar, textos};
use super::sin_conexion::NadaRetenido;
use crate::compartidos::{self, CompartidosEnDisco};
use crate::disco::Disco;
use crate::disco_android::DiscoAndroid;

#[derive(Clone)]
struct Guardado {
    clase: Clase,
    etiqueta: u64,
    cabeza: Option<String>,
    datos: Option<Vec<u8>>,
    fichero: Option<Vec<u8>>,
}

#[derive(Default)]
struct Dentro {
    r: BTreeMap<String, Guardado>,
    n: u64,
    envios: usize,
    lecturas: usize,
    bytes: usize,
    fallo: Option<FalloArmario>,
}

#[derive(Default)]
struct EnMemoria(Mutex<Dentro>);

impl EnMemoria {
    /// Envios, lecturas y bytes subidos desde la ultima vez.
    fn cuenta(&self) -> (usize, usize, usize) {
        let mut d = self.0.lock().unwrap();
        let v = (d.envios, d.lecturas, d.bytes);
        (d.envios, d.lecturas, d.bytes) = (0, 0, 0);
        v
    }
    fn nombres(&self, de: &str) -> Vec<String> {
        let d = self.0.lock().unwrap();
        d.r.keys().filter(|k| k.starts_with(de)).cloned().collect()
    }
    fn fallar(&self, f: Option<FalloArmario>) {
        self.0.lock().unwrap().fallo = f;
    }
}

impl Armario for EnMemoria {
    fn leer(&self, nombres: &[String], que: Leer) -> Result<Vec<Registro>, FalloArmario> {
        let mut d = self.0.lock().unwrap();
        if let Some(f) = &d.fallo {
            return Err(f.clone());
        }
        assert!(nombres.len() <= 400);
        d.lecturas += 1;
        let todo = que == Leer::Todo;
        Ok(nombres
            .iter()
            .filter_map(|n| {
                let g = d.r.get(n)?;
                let fichero = g.fichero.as_ref().filter(|_| todo).map(|b| {
                    let f = std::env::temp_dir().join(format!(
                        "pindesk-armario-{}-{:?}-{n}",
                        std::process::id(),
                        std::thread::current().id()
                    ));
                    std::fs::write(&f, b).unwrap();
                    f
                });
                Some(Registro {
                    nombre: n.clone(),
                    clase: g.clase,
                    etiqueta: Some(g.etiqueta.to_be_bytes().to_vec()),
                    cabeza: g.cabeza.clone(),
                    datos: g.datos.clone().filter(|_| todo),
                    fichero,
                })
            })
            .collect())
    }

    fn guardar(&self, poner: &[Registro], quitar: &[String]) -> Result<Vec<Vec<u8>>, FalloArmario> {
        let mut d = self.0.lock().unwrap();
        if let Some(f) = &d.fallo {
            return Err(f.clone());
        }
        assert!(poner.len() + quitar.len() <= 400, "400 por envio");
        let dentro = |r: &Registro| {
            r.datos.as_ref().map_or(0, Vec::len) + r.cabeza.as_ref().map_or(0, String::len)
        };
        assert!(poner.iter().all(|r| dentro(r) < 1_000_000), "1 MB");
        assert!(poner.iter().map(dentro).sum::<usize>() < 2_000_000, "2 MB");
        for r in poner {
            let hay = d.r.get(&r.nombre).map(|g| g.etiqueta.to_be_bytes().to_vec());
            if hay != r.etiqueta {
                return Err(FalloArmario::Conflicto);
            }
        }
        d.envios += 1;
        let mut v = Vec::new();
        for r in poner {
            d.n += 1;
            let n = d.n;
            let fichero = r.fichero.as_ref().map(|f| std::fs::read(f).unwrap());
            d.bytes += dentro(r) + fichero.as_ref().map_or(0, Vec::len);
            let antes = d.r.remove(&r.nombre);
            let g = Guardado {
                clase: r.clase,
                etiqueta: n,
                cabeza: r.cabeza.clone().or(antes.as_ref().and_then(|a| a.cabeza.clone())),
                datos: r.datos.clone().or(antes.as_ref().and_then(|a| a.datos.clone())),
                fichero: fichero.or(antes.and_then(|a| a.fichero)),
            };
            d.r.insert(r.nombre.clone(), g);
            v.push(n.to_be_bytes().to_vec());
        }
        for q in quitar {
            d.r.remove(q);
        }
        Ok(v)
    }

    fn novedades(&self, marca: &[u8]) -> Result<Novedades, FalloArmario> {
        let mut d = self.0.lock().unwrap();
        if let Some(f) = &d.fallo {
            return Err(f.clone());
        }
        d.lecturas += 1;
        let desde = marca.try_into().map_or(0, u64::from_be_bytes);
        // Una marca de antes de vaciarlo.
        let desde_cero = marca.is_empty() || desde > d.n;
        let desde = if desde_cero { 0 } else { desde };
        Ok(Novedades {
            marca: d.n.to_be_bytes().to_vec(),
            cabezas: d
                .r
                .values()
                .filter(|g| g.clase == Clase::Chat && g.etiqueta > desde)
                .filter_map(|g| g.cabeza.clone())
                .collect(),
            desde_cero,
        })
    }
}

struct Aparato<'a> {
    d: &'a DiscoAndroid,
    c: Cabezas,
}

impl<'a> Aparato<'a> {
    fn de(d: &'a DiscoAndroid) -> Self {
        Aparato {
            d,
            c: Cabezas::default(),
        }
    }
    fn ronda(&self, n: &EnMemoria, ahora: i64) -> Ronda {
        let r = ronda(self.d, n, &self.c, &NadaRetenido, ahora, true, &|_, _| true).unwrap();
        assert_eq!(r.fallo, None);
        r
    }
}

#[test]
fn una_raya_es_un_solo_envio_y_llega_al_otro() {
    let banco = montar("icloud-raya");
    let n = EnMemoria::default();
    let (a, b) = (Aparato::de(&banco.a), Aparato::de(&banco.b));
    assert!(a.ronda(&n, 10).subidos >= 1);
    let (_, _, todo) = n.cuenta();
    assert!(b.ronda(&n, 11).traidos >= 1);
    assert_eq!(textos(&banco.b).len(), 201);
    assert_eq!(ids(&leer_lienzo(&banco.b)).len(), 300);
    // Quietos: nada que mandar.
    a.ronda(&n, 12);
    b.ronda(&n, 12);
    a.ronda(&n, 13);
    b.ronda(&n, 13);
    n.cuenta();
    a.ronda(&n, 14);
    assert_eq!(n.cuenta(), (0, 1, 0), "quieto solo pregunta que hay de nuevo");

    anadir_trazo(&banco.a, "raya");
    // Como al dibujar: sin mirar antes que hay de nuevo.
    let r = ronda(&banco.a, &n, &a.c, &NadaRetenido, 20, false, &|_, _| true).unwrap();
    assert_eq!((r.subidos, r.fallo), (1, None));
    let (envios, lecturas, bytes) = n.cuenta();
    eprintln!("una raya: {bytes} B en {envios} envio, {lecturas} lecturas (el chat: {todo} B)");
    assert_eq!((envios, lecturas), (1, 0));
    assert!(bytes < 4_000, "{bytes}");
    b.ronda(&n, 21);
    assert!(ids(&leer_lienzo(&banco.b)).contains(&"raya".into()));
    let (envios, lecturas, _) = n.cuenta();
    assert_eq!(envios, 0);
    assert!(lecturas <= 3, "{lecturas}");
}

#[test]
fn dos_pintan_a_la_vez_y_quedan_las_dos_rayas() {
    let banco = montar("icloud-vez");
    let n = EnMemoria::default();
    let (a, b) = (Aparato::de(&banco.a), Aparato::de(&banco.b));
    a.ronda(&n, 10);
    b.ronda(&n, 11);
    a.ronda(&n, 12);
    anadir_trazo(&banco.a, "de-a");
    anadir_trazo(&banco.b, "de-b");
    mensaje(&banco.b, "n3", "cambiado en b", "NOTA", None);
    // Los dos suben sin haber visto lo del otro.
    for x in [&a, &b, &a, &b] {
        let r = ronda(x.d, &n, &x.c, &NadaRetenido, 20, false, &|_, _| true).unwrap();
        assert_eq!(r.fallo, None);
    }
    a.ronda(&n, 30);
    for d in [&banco.a, &banco.b] {
        let i = ids(&leer_lienzo(d));
        assert_eq!(i.len(), 302);
        assert!(i.contains(&"de-a".into()) && i.contains(&"de-b".into()));
        assert!(textos(d).contains(&"cambiado en b".into()));
    }
}

#[test]
fn se_compacta_tira_lo_que_sobra_y_uno_atrasado_se_pone_al_dia() {
    let banco = montar("icloud-compacta");
    let n = EnMemoria::default();
    let (a, b) = (Aparato::de(&banco.a), Aparato::de(&banco.b));
    a.ronda(&n, 10);
    b.ronda(&n, 11);
    for i in 0..COMPACTAR * 2 + 10 {
        anadir_trazo(&banco.a, &format!("r{i}"));
        mensaje(&banco.a, "n1", &format!("vez {i}"), "NOTA", None);
        a.ronda(&n, 100 + i);
    }
    assert!((n.nombres("m-").len() as i64) < COMPACTAR * 2);
    assert_eq!(n.nombres("i-").len(), 1);
    let objetos = n.nombres("o-").len() as i64;
    assert!(objetos < COMPACTAR * 2, "{objetos} objetos");
    b.ronda(&n, 900);
    assert_eq!(ids(&leer_lienzo(&banco.b)), ids(&leer_lienzo(&banco.a)));
    assert_eq!(textos(&banco.b), textos(&banco.a));
    // Todo lo que nombra el inventario sigue estando.
    let c = DiscoAndroid::nuevo(banco.a.raiz().join("../../c/files"), "c");
    crate::disco_android::prueba::presentar(&c, "id-c", "iPad");
    Aparato::de(&c).ronda(&n, 901);
    assert_eq!(ids(&leer_lienzo(&c)), ids(&leer_lienzo(&banco.a)));
}

#[test]
fn borrar_un_chat_lo_borra_en_el_otro_y_vacia_icloud() {
    let banco = montar("icloud-borra");
    let n = EnMemoria::default();
    let (a, b) = (Aparato::de(&banco.a), Aparato::de(&banco.b));
    a.ronda(&n, 10);
    b.ronda(&n, 11);
    banco.a.borrar_chat("p1", "prueba", 50, "id-a").unwrap();
    a.ronda(&n, 51);
    assert!(n.nombres("o-").is_empty(), "{:?}", n.nombres("o-"));
    b.ronda(&n, 52);
    assert!(!banco.b.chats().unwrap().iter().any(|c| c.id == "p1"));
    // Y no vuelve.
    a.ronda(&n, 53);
    b.ronda(&n, 54);
    assert!(!banco.a.chats().unwrap().iter().any(|c| c.id == "p1"));
}

#[test]
fn lo_que_se_toco_despues_de_borrarlo_en_otro_sigue_vivo() {
    let banco = montar("icloud-vive");
    let n = EnMemoria::default();
    let (a, b) = (Aparato::de(&banco.a), Aparato::de(&banco.b));
    a.ronda(&n, 10);
    b.ronda(&n, 11);
    banco.a.borrar_chat("p1", "prueba", 50, "id-a").unwrap();
    mensaje(&banco.b, "nuevo", "lo sigo usando", "NOTA", None);
    a.ronda(&n, 51);
    b.ronda(&n, 52);
    a.ronda(&n, 53);
    a.ronda(&n, 54);
    for d in [&banco.a, &banco.b] {
        assert!(textos(d).contains(&"lo sigo usando".into()));
        assert_eq!(textos(d).len(), 202);
        assert_eq!(ids(&leer_lienzo(d)).len(), 300);
    }
}

#[test]
fn sin_red_o_sin_sitio_se_dice_y_luego_sigue() {
    let banco = montar("icloud-falla");
    let n = EnMemoria::default();
    let a = Aparato::de(&banco.a);
    for f in [FalloArmario::SinRed, FalloArmario::SinSitio] {
        n.fallar(Some(f.clone()));
        let r = ronda(&banco.a, &n, &a.c, &NadaRetenido, 9, true, &|_, _| true).unwrap();
        assert_eq!(r.fallo, Some(f));
    }
    n.fallar(None);
    a.ronda(&n, 10);
    a.ronda(&n, 11);
    let subido = n.nombres("o-").len();
    // Si la persona vacia su iCloud, lo de aqui vuelve a subir.
    n.0.lock().unwrap().r.clear();
    n.0.lock().unwrap().n = 0;
    a.ronda(&n, 20);
    a.ronda(&n, 21);
    assert_eq!(n.nombres("o-").len(), subido);
}

#[test]
fn un_fichero_grande_va_a_trozos_y_llega_igual() {
    let banco = montar("icloud-grande");
    let n = EnMemoria::default();
    let f = banco.a.raiz().join("pins/files/grande.bin");
    std::fs::create_dir_all(f.parent().unwrap()).unwrap();
    let b: Vec<u8> = (0..super::apple::TROZO + 1_234_567)
        .map(|i| (i.wrapping_mul(2_654_435_761) >> 13) as u8)
        .collect();
    std::fs::write(&f, &b).unwrap();
    mensaje(&banco.a, "g1", "plano", "ARCHIVO", Some("pixpin:files/pins/files/grande.bin"));
    let sale = banco.a.archivos("p1", &Default::default()).unwrap();
    let rel = sale.iter().find(|x| x.bytes == b.len() as i64);
    let rel = &rel.expect("el fichero es del chat").ruta;
    Aparato::de(&banco.a).ronda(&n, 10);
    Aparato::de(&banco.b).ronda(&n, 11);
    assert!(std::fs::read(banco.b.ruta("p1", rel)).unwrap() == b);
    // Lo mismo dos veces no es un conflicto.
    let otro = banco.a.raiz().join("pins/files/copia.bin");
    std::fs::write(&otro, &b[..1000]).unwrap();
    mensaje(&banco.a, "g2", "copia", "ARCHIVO", Some("pixpin:files/pins/files/copia.bin"));
    Aparato::de(&banco.a).ronda(&n, 12);
    let tercero = banco.a.raiz().join("pins/files/copia2.bin");
    std::fs::write(&tercero, &b[..1000]).unwrap();
    mensaje(&banco.a, "g3", "copia", "ARCHIVO", Some("pixpin:files/pins/files/copia2.bin"));
    Aparato::de(&banco.a).ronda(&n, 13);
    Aparato::de(&banco.b).ronda(&n, 14);
    assert_eq!(textos(&banco.b), textos(&banco.a));
}

/// Una ronda del chat compartido `p1`.
fn compartida(x: &Aparato<'_>, n: &EnMemoria, ajeno: bool, ahora: i64) -> Ronda {
    let que = Ambito {
        carpeta: x.d.sincro().join("icloud-chats/p1"),
        solo: Some("p1"),
        ajeno,
        fuera: &Default::default(),
    };
    ronda_de(x.d, n, &que, &x.c, &NadaRetenido, ahora, true, &|_, _| true).unwrap()
}

/// `banco.a` comparte `p1` y `c`, el iPhone de otra persona, entra.
fn dos_personas<'a>(a: &'a DiscoAndroid, c: &'a DiscoAndroid, n: &EnMemoria) -> (Aparato<'a>, Aparato<'a>) {
    crate::disco_android::prueba::presentar(c, "id-c", "iPhone de Ana");
    let yo = |d| CompartidosEnDisco::nuevo(&Disco::raiz(d)).yo_de(d).unwrap();
    CompartidosEnDisco::nuevo(&Disco::raiz(a))
        .poner(&compartidos::crear("p1", "Obra", &yo(a), 5))
        .unwrap();
    let (a, c) = (Aparato::de(a), Aparato::de(c));
    assert_eq!(compartida(&a, n, false, 10).fallo, None);
    let zona = zona_de("p1", 7);
    assert_eq!(chat_de_la_zona(n, &zona).unwrap().as_deref(), Some("p1"));
    assert_eq!(chat_de_la_zona(n, &zona_de("general", 7)).unwrap(), None);
    presentarse(n, &yo(c.d), 11).unwrap();
    compartida(&c, n, true, 12);
    compartida(&a, n, false, 13);
    compartida(&c, n, true, 14);
    (a, c)
}

#[test]
fn compartir_un_chat_lleva_ese_y_ninguno_mas_y_todos_saben_quien_es_quien() {
    let banco = montar("icloud-juntos");
    let n = EnMemoria::default();
    let c = DiscoAndroid::nuevo(banco.a.raiz().join("../../c/files"), "c");
    let (a, c) = dos_personas(&banco.a, &c, &n);
    assert_eq!(n.nombres("c-").len(), 1, "solo el compartido");
    assert!(banco.a.chats().unwrap().len() > 1, "y hay mas");
    assert_eq!(textos(c.d), textos(a.d));
    for d in [a.d, c.d] {
        let l = CompartidosEnDisco::nuevo(&d.raiz()).de("p1").unwrap();
        assert!(l.personas.len() == 2 && l.personas.iter().all(|p| p.dentro()), "{l:?}");
    }
    // Una tarea que pone la otra persona, aqui; y al tacharla, alli.
    mensaje(c.d, "t1", "- [ ] Comprar cemento ⏰ 2027-01-05 09:00", "NOTA", None);
    compartida(&c, &n, true, 20);
    compartida(&a, &n, false, 21);
    assert!(textos(a.d).iter().any(|t| t.contains("cemento")));
    mensaje(a.d, "t1", "- [x] Comprar cemento ⏰ 2027-01-05 09:00", "NOTA", None);
    compartida(&a, &n, false, 22);
    compartida(&c, &n, true, 23);
    assert!(textos(c.d).iter().any(|t| t.starts_with("- [x] Comprar")));
    // Quieto, solo pregunta.
    compartida(&a, &n, false, 24);
    n.cuenta();
    compartida(&a, &n, false, 25);
    assert_eq!(n.cuenta(), (0, 1, 0));
    // A quien quitan no vuelve a entrar por lo que dejo escrito.
    let cd = CompartidosEnDisco::nuevo(&a.d.raiz());
    let sin = compartidos::quitar(&cd.de("p1").unwrap(), &cd.yo_de(a.d).unwrap(), "id-c", 30).unwrap();
    cd.poner(&sin).unwrap();
    std::fs::remove_dir_all(a.d.sincro().join("icloud-chats/p1")).unwrap();
    compartida(&a, &n, false, 31);
    assert!(!compartidos::dentro(&cd.de("p1").unwrap(), "id-c"));
}

#[test]
fn irse_no_borra_el_chat_a_los_demas_y_si_lo_borra_el_dueno_queda_la_copia() {
    let banco = montar("icloud-irse");
    let n = EnMemoria::default();
    let c = DiscoAndroid::nuevo(banco.a.raiz().join("../../c/files"), "c");
    let (a, c) = dos_personas(&banco.a, &c, &n);
    c.d.borrar_chat("p1", "prueba", 50, "id-c").unwrap();
    let r = compartida(&c, &n, true, 51);
    assert!(r.me_voy && r.fallo.is_none());
    compartida(&a, &n, false, 52);
    assert_eq!(textos(a.d).len(), 201);

    let otro = DiscoAndroid::nuevo(banco.a.raiz().join("../../d/files"), "d");
    crate::disco_android::prueba::presentar(&otro, "id-d", "iPad de Luis");
    let otro = Aparato::de(&otro);
    compartida(&otro, &n, true, 60);
    a.d.borrar_chat("p1", "prueba", 70, "id-a").unwrap();
    assert!(compartida(&a, &n, false, 71).enterrado);
    assert_eq!(compartida(&otro, &n, true, 72).fallo, Some(FalloArmario::Cerrado));
    assert_eq!(textos(otro.d).len(), 201, "su copia se queda");
}

#[test]
fn lo_que_va_por_su_zona_no_va_tambien_con_lo_demas() {
    let banco = montar("icloud-fuera");
    let n = EnMemoria::default();
    let c = Cabezas::default();
    let que = Ambito {
        carpeta: banco.a.sincro().join("icloud"),
        solo: None,
        ajeno: false,
        fuera: &["p1".to_string()].into(),
    };
    let r = ronda_de(&banco.a, &n, &que, &c, &NadaRetenido, 9, true, &|_, _| true).unwrap();
    assert_eq!((r.fallo, r.quedan), (None, 0));
    let h = zona_de("p1", 0);
    let h = h.trim_start_matches("chat-").trim_end_matches("-0");
    assert!(!n.nombres("c-").contains(&format!("c-{h}")));
}
