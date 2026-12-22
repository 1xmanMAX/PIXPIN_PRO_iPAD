use super::*;

fn apunte(k: &str, r: &str) -> Apunte {
    Apunte {
        sena: k.into(),
        resumen: r.into(),
        ..Default::default()
    }
}

fn base(l: &[(&str, &str)]) -> Base {
    Base {
        mensajes: l
            .iter()
            .map(|(k, v)| (k.to_string(), v.to_string()))
            .collect(),
        ..Default::default()
    }
}

fn dice(l: &[&str]) -> CambiadosDesde {
    CambiadosDesde {
        codigos: l.iter().map(|x| x.to_string()).collect(),
        sin_decir_cual: false,
    }
}

fn conjunto(l: &[&str]) -> BTreeSet<String> {
    l.iter().map(|x| x.to_string()).collect()
}

#[test]
fn lo_distinto_de_la_base_que_el_diario_no_apunto_es_un_hueco() {
    let b = base(&[("a", "1"), ("b", "2"), ("c", "3")]);
    let l = [apunte("a", "1"), apunte("b", "X"), apunte("n", "9")];
    assert_eq!(
        cambiados(&l, &b, Some(&dice(&["b", "n"]))),
        Some(conjunto(&["b", "c", "n"])),
        "tambien lo que ya no esta"
    );
    assert_eq!(cambiados(&l, &b, Some(&dice(&["b"]))), None, "falta n");
    assert_eq!(cambiados(&l, &b, None), None, "sin diario");
    // El cuaderno del PC se apunta entero: vale cualquiera.
    let pc = CambiadosDesde {
        sin_decir_cual: true,
        ..Default::default()
    };
    assert_eq!(
        cambiados(&l, &b, Some(&pc)),
        Some(conjunto(&["b", "c", "n"]))
    );
    // Marcas: las de siempre solo si difieren de la base; las «para siempre»,
    // siempre. Las de antes de los codigos y lo repetido, no.
    let marca = |k: &str, r: &str, fin| Apunte {
        borrado: true,
        fin,
        ..apunte(k, r)
    };
    let b = base(&[("a", "borrado"), ("b", "borrado")]);
    let l = [marca("a", "borrado", false), marca("b", "borrado", true)];
    assert_eq!(cambiados(&l, &b, Some(&dice(&[]))), Some(conjunto(&["b"])));
    let l = [marca("sena:4a", "borrado", false)];
    assert_eq!(cambiados(&l, &b, Some(&dice(&[]))), None);
    let l = [apunte("a", "borrado"), apunte("a", "borrado")];
    assert_eq!(cambiados(&l, &b, Some(&dice(&[]))), None);
}

#[test]
fn responde_solo_si_quedamos_donde_el_otro_cree_y_con_la_misma_base() {
    let b = base(&[("a", "1"), ("b", "2")]);
    let l = [apunte("a", "1"), apunte("b", "X"), apunte("c", "3")];
    let del_diario = dice(&["b", "c"]);
    let sello = b.sello();
    let cursor = Cursor {
        n: 7,
        sello: sello.clone(),
        ..Default::default()
    };
    let va = |cursor: Option<&Cursor>, n: i64, sello: Option<&str>| {
        let suyos = ["a".to_string()];
        let p = Pedido {
            cursor: n,
            sello,
            cambiados: &suyos,
        };
        responder(&l, Some(&b), cursor, &p, 12, Some(&del_diario))
    };
    let (sub, p) = va(Some(&cursor), 7, Some(&sello)).unwrap();
    assert_eq!(sub.len(), 3, "lo suyo y lo que cambio quien pide");
    assert_eq!((p.desde, p.hasta), (7, 12));
    assert_eq!(p.cambiados, ["b", "c"]);
    assert!(va(Some(&cursor), 6, Some(&sello)).is_none(), "un hueco");
    assert!(va(Some(&cursor), 7, Some("otro")).is_none());
    assert!(va(Some(&cursor), 7, None).is_none());
    assert!(va(None, 7, Some(&sello)).is_none());
    let otro = Cursor {
        sello: "z".into(),
        ..cursor
    };
    assert!(va(Some(&otro), 7, Some(&sello)).is_none(), "de otra base");

    // Y quien dirige comprueba lo que llega.
    let mios = conjunto(&["a"]);
    let vale = |p: &Parcial, l: &[Apunte], esperado, s: &str| {
        vale_la_entrega(p, esperado, l, &mios, Some(s), &sello)
    };
    assert!(vale(&p, &sub, 7, &sello));
    assert!(!vale(&p, &sub, 6, &sello) && !vale(&p, &sub, 7, "otro"));
    assert!(!vale(&p, &[apunte("z", "1")], 7, &sello), "algo de mas");
    assert!(!vale(&p, &[apunte("b", "1"), apunte("b", "1")], 7, &sello));
    let atras = Parcial { hasta: 3, ..p };
    assert!(!vale(&atras, &sub, 7, &sello));
}

#[test]
fn lo_acordado_por_diferencias_es_lo_mismo_que_con_los_inventarios_enteros() {
    let mut x = 88_172_645_463_325_252u64;
    let mut de = |n: usize| {
        x ^= x << 13;
        x ^= x >> 7;
        x ^= x << 17;
        (x >> 11) as usize % n
    };
    let mut distintos = 0;
    for _ in 0..20_000 {
        let mut mapa = |p: usize| -> BTreeMap<String, String> {
            let mut m = BTreeMap::new();
            for i in 0..8 {
                if de(10) < p {
                    m.insert(format!("k{i}"), format!("r{}", de(3)));
                }
            }
            m
        };
        let viejo = mapa(7);
        let pasados = mapa(3);
        let mut lado = || {
            let mut l = viejo.clone();
            for _ in 0..de(4) {
                let k = format!("k{}", de(8));
                if de(3) == 0 {
                    l.remove(&k);
                } else {
                    l.insert(k, format!("r{}", de(3)));
                }
            }
            l
        };
        let (m, s) = (lado(), lado());
        let alias: HashSet<String> = (0..8)
            .filter(|_| de(8) == 0)
            .map(|i| format!("k{i}"))
            .collect();
        let vieja: Mapa = viejo.clone().into_iter().collect();
        // Un alias de un lado esta en la base y no en su inventario: cuenta
        // como cambiado, igual que lo que difiere.
        let c: BTreeSet<String> = (0..8)
            .map(|i| format!("k{i}"))
            .filter(|k| m.get(k) != viejo.get(k) || s.get(k) != viejo.get(k))
            .collect();
        let pasado = |k: &str| pasados.get(k).filter(|_| c.contains(k)).cloned();
        let entero = acordado(&vieja, &m, &s, None, &alias, &pasado);
        let por_dif = acordado(&vieja, &m, &s, Some(&c), &alias, &pasado);
        assert_eq!(entero, por_dif, "{viejo:?} {m:?} {s:?} {c:?}");
        distintos += usize::from(entero != vieja);
    }
    assert!(distintos > 2_000, "{distintos}");
}

#[test]
fn en_el_cable_va_como_en_android() {
    let p = Parcial {
        desde: 3,
        hasta: 9,
        ..Default::default()
    };
    assert_eq!(
        serde_json::to_string(&p).unwrap(),
        r#"{"desde":3,"hasta":9}"#
    );
    let t = r#"{"apuntes":[],"selloDeBase":"s","parcial":{"desde":3,"hasta":9,"cambiados":["a"],"alias":["b"]},"cursor":4,"selloFijo":"f"}"#;
    let r: crate::mensajes::Respuesta = serde_json::from_str(t).unwrap();
    assert_eq!(r.parcial.unwrap().cambiados, ["a"]);
    assert_eq!((r.cursor, r.sello_fijo.as_deref()), (Some(4), Some("f")));
    let q = crate::mensajes::Peticion {
        cursor: Some(5),
        sello_de_base: Some("s".into()),
        ..crate::mensajes::Peticion::sobre("inventario", "c")
    };
    assert_eq!(
        serde_json::to_string(&q).unwrap(),
        r#"{"t":"inventario","chat":"c","cursor":5,"selloDeBase":"s"}"#
    );
}
