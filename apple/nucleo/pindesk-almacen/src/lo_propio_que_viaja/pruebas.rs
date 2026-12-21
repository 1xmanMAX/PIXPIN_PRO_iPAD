use super::*;
use pindesk_bases::sistema::{FotoDelSistema, ProveedorDeBaseDelSistema, TextosDelSistemaEs};

fn raiz(nombre: &str) -> PathBuf {
    let d = std::env::temp_dir().join(format!(
        "pindesk-lo-propio-{nombre}-{}-{}",
        std::process::id(),
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap()
            .as_nanos()
    ));
    let _ = std::fs::remove_dir_all(&d);
    d
}

fn ficha(id: &str) -> Ficha {
    Ficha {
        id: id.into(),
        nombre: id.into(),
        uid: Some(format!("u{id}")),
        ..Default::default()
    }
}

fn nota(id: &str, texto: &str) -> Mensaje {
    Mensaje {
        id: id.into(),
        uid: Some(format!("U{id}")),
        cuando: 5,
        clase: None,
        texto: texto.into(),
        ..Default::default()
    }
}

fn lista(id: &str, texto: &str) -> Mensaje {
    Mensaje {
        clase: Some(Clase::MiniApp),
        miniapp: Some(pindesk_proyecto::mini::TAREAS.into()),
        ..nota(id, texto)
    }
}

/// Un almacen con un chat «obra» (una nota y una lista) y los guardados.
fn almacen_de_prueba(nombre: &str) -> PathBuf {
    let r = raiz(nombre);
    let mut g = ficha("g1");
    g.resto
        .insert("guardados".into(), serde_json::Value::Bool(true));
    Indice {
        proyectos: vec![ficha("obra"), g],
        resto: Default::default(),
    }
    .guardar(&r)
    .unwrap();
    let c = almacen::carpeta(&r, "obra");
    cuaderno::anadir(&c, &nota("n1", "hola")).unwrap();
    cuaderno::anadir(&c, &lista("l1", "- [ ] Comprar\n- [ ] Pagar 🔗ab12")).unwrap();
    r
}

fn esquema(b: BaseDelSistema) -> Base {
    let p = ProveedorDeBaseDelSistema::new(Box::new(TextosDelSistemaEs), "UTC");
    let mut e = p.esquema(b, &FotoDelSistema::default());
    e.propiedades.push(Propiedad::nueva(
        IdProp::new("coste"),
        "Coste",
        TipoProp::Texto,
        ConfigProp::texto(),
        Orden::new("zz"),
    ));
    e
}

fn coste(l: &LoPropio, fila: &str) -> Option<Valor> {
    l.valores
        .get(&IdFila::new(fila))
        .and_then(|v| v.get(&IdProp::new("coste")))
        .cloned()
}

fn mensaje(r: &Path, chat: &str, id: &str) -> Mensaje {
    Cuaderno::leer_de(&almacen::carpeta(r, chat))
        .unwrap()
        .mensajes
        .into_iter()
        .find(|m| m.id == id)
        .unwrap()
}

fn con(l: &LoPropio, fila: &str, v: Option<&str>) -> LoPropio {
    let mut l = l.clone();
    let f = l.valores.entry(IdFila::new(fila)).or_default();
    match v {
        Some(v) => f.insert(IdProp::new("coste"), Valor::texto(v)),
        None => f.remove(&IdProp::new("coste")),
    };
    l
}

#[test]
fn lo_propio_viaja_en_los_mensajes_y_en_las_fichas() {
    let r = almacen_de_prueba("viaja");
    let mut a = LoPropioQueViaja::new(SitioEnElAlmacen::new(&r), None);
    assert!(a.leer(BaseDelSistema::Mensajes).is_none());
    let l = LoPropio {
        esquema: esquema(BaseDelSistema::Mensajes),
        valores: Default::default(),
    };
    a.guardar(BaseDelSistema::Mensajes, &con(&l, "msg:Un1", Some("12 €")));

    // El esquema, en Mesa; el valor, en el mensaje.
    let doc = mensaje(&r, sistema::CHAT, "base-Mesa0mensajes");
    assert_eq!(doc.miniapp.as_deref(), Some(basedatos::DOC));
    assert!(
        Indice::leer(&r)
            .proyectos
            .iter()
            .any(|f| f.id == sistema::CHAT)
    );
    let n1 = mensaje(&r, "obra", "n1");
    assert_eq!(
        n1.resto[PROPIEDADES]["sistema:mensajes"]["coste"],
        serde_json::json!("12 €")
    );

    // Otro aparato (otra instancia) lo lee igual.
    let b = LoPropioQueViaja::new(SitioEnElAlmacen::new(&r), None);
    let leido = b.leer(BaseDelSistema::Mensajes).unwrap();
    assert_eq!(coste(&leido, "msg:Un1"), Some(Valor::texto("12 €")));
    assert!(leido.esquema.propiedad(&IdProp::new("coste")).is_some());

    // Quitar el ultimo valor deja el mensaje sin `propiedades`.
    let mut b = b;
    b.guardar(BaseDelSistema::Mensajes, &con(&leido, "msg:Un1", None));
    assert!(!mensaje(&r, "obra", "n1").resto.contains_key(PROPIEDADES));

    // Chats: el de «obra» en su ficha; los guardados, en la de Mesa.
    let lc = LoPropio {
        esquema: esquema(BaseDelSistema::Chats),
        valores: Default::default(),
    };
    let lc = con(
        &con(&lc, "chat:obra", Some("A")),
        "chat:guardados",
        Some("B"),
    );
    b.guardar(BaseDelSistema::Chats, &lc);
    let i = Indice::leer(&r);
    let obra = i.proyectos.iter().find(|f| f.id == "obra").unwrap();
    assert_eq!(
        obra.resto[PROPIEDADES]["sistema:chats"]["coste"],
        serde_json::json!("A")
    );
    let mesa = i.proyectos.iter().find(|f| f.id == sistema::CHAT).unwrap();
    assert_eq!(
        mesa.resto[PROPIEDADES][sistema::GUARDADOS]["coste"],
        serde_json::json!("B")
    );
    let leido = LoPropioQueViaja::new(SitioEnElAlmacen::new(&r), None)
        .leer(BaseDelSistema::Chats)
        .unwrap();
    assert_eq!(coste(&leido, "chat:obra"), Some(Valor::texto("A")));
    assert_eq!(coste(&leido, "chat:guardados"), Some(Valor::texto("B")));
    let _ = std::fs::remove_dir_all(&r);
}

/// `filaEstable`: la tarea nombrada por su posicion (`#i0`) recibe su
/// marcador al ponerle su primer valor, y el valor se guarda con el.
#[test]
fn las_tareas_guardan_por_marcador_y_no_por_posicion() {
    let r = almacen_de_prueba("tareas");
    let mut a = LoPropioQueViaja::new(SitioEnElAlmacen::new(&r), None);
    let l = LoPropio {
        esquema: esquema(BaseDelSistema::Tareas),
        valores: Default::default(),
    };
    let l = con(
        &con(&l, "tarea:Ul1#ab12", Some("x")),
        "tarea:Ul1#i0",
        Some("y"),
    );
    a.guardar(BaseDelSistema::Tareas, &l);
    let l1 = mensaje(&r, "obra", "l1");
    let props = l1.resto[PROPIEDADES].as_object().unwrap();
    assert_eq!(props.len(), 2);
    assert_eq!(
        props["sistema:tareas#ab12"]["coste"],
        serde_json::json!("x")
    );
    // «Comprar» ya lleva su marcador en la lista, y su valor con el.
    let marcas: Vec<String> = marcador::en_documento(&l1.texto).keys().cloned().collect();
    assert_eq!(marcas.len(), 2, "{}", l1.texto);
    let nueva = marcas.iter().find(|m| m.as_str() != "ab12").unwrap();
    assert_eq!(
        props[&format!("sistema:tareas#{nueva}")]["coste"],
        serde_json::json!("y")
    );
    let leido = a.leer(BaseDelSistema::Tareas).unwrap();
    assert_eq!(coste(&leido, "tarea:Ul1#ab12"), Some(Valor::texto("x")));
    assert_eq!(
        coste(&leido, &format!("tarea:Ul1#{nueva}")),
        Some(Valor::texto("y"))
    );
    assert_eq!(coste(&leido, "tarea:Ul1#i0"), None);
    let _ = std::fs::remove_dir_all(&r);
}

#[test]
fn migra_el_archivo_local_una_vez_y_sin_perder_nada() {
    let r = almacen_de_prueba("migra");
    let viejo = carpeta_de_antes(&r);
    let mut disco = LoPropioEnDisco::new(&viejo);
    let l = LoPropio {
        esquema: esquema(BaseDelSistema::Tareas),
        valores: Default::default(),
    };
    disco.guardar(
        BaseDelSistema::Tareas,
        &con(
            &con(&l, "tarea:Ul1#i0", Some("pos")),
            "tarea:Ul1#ab12",
            Some("marca"),
        ),
    );
    let lm = LoPropio {
        esquema: esquema(BaseDelSistema::Mensajes),
        valores: Default::default(),
    };
    disco.guardar(BaseDelSistema::Mensajes, &con(&lm, "msg:Un1", Some("7")));

    let mut azar = 0;
    let a =
        LoPropioQueViaja::new(SitioEnElAlmacen::new(&r), Some(viejo.clone())).con_azar(move |n| {
            azar += 1;
            azar % n
        });
    let t = a.leer(BaseDelSistema::Tareas).unwrap();
    assert!(viejo.join("tareas.json.migrado").is_file());
    assert!(!viejo.join("tareas.json").exists());
    assert_eq!(a.sin_sitio(), 0);
    // La tarea por posicion recibio su marcador y su valor va con el.
    let l1 = mensaje(&r, "obra", "l1");
    let marcas = marcador::en_documento(&l1.texto);
    assert_eq!(marcas.len(), 2);
    let nueva = marcas.keys().find(|m| *m != "ab12").unwrap().clone();
    assert_eq!(
        coste(&t, &format!("tarea:Ul1#{nueva}")),
        Some(Valor::texto("pos"))
    );
    assert_eq!(coste(&t, "tarea:Ul1#ab12"), Some(Valor::texto("marca")));
    assert_eq!(marcador::visible(&l1.texto), "- [ ] Comprar\n- [ ] Pagar");
    let m = a.leer(BaseDelSistema::Mensajes).unwrap();
    assert_eq!(coste(&m, "msg:Un1"), Some(Valor::texto("7")));

    // Repetir (o otro aparato con su propio archivo) no duplica ni pisa.
    std::fs::rename(
        viejo.join("mensajes.json.migrado"),
        viejo.join("mensajes.json"),
    )
    .unwrap();
    let antes =
        std::fs::read_to_string(almacen::carpeta(&r, "obra").join("guardados.jsonl")).unwrap();
    let b = LoPropioQueViaja::new(SitioEnElAlmacen::new(&r), Some(viejo.clone()));
    let m2 = b.leer(BaseDelSistema::Mensajes).unwrap();
    assert_eq!(coste(&m2, "msg:Un1"), Some(Valor::texto("7")));
    let despues =
        std::fs::read_to_string(almacen::carpeta(&r, "obra").join("guardados.jsonl")).unwrap();
    assert_eq!(antes, despues);
    let _ = std::fs::remove_dir_all(&r);
}

#[test]
fn la_puerta_aplaza_las_tareas_que_necesitan_marcador() {
    let r = almacen_de_prueba("puerta");
    let viejo = carpeta_de_antes(&r);
    let l = LoPropio {
        esquema: esquema(BaseDelSistema::Tareas),
        valores: Default::default(),
    };
    LoPropioEnDisco::new(&viejo)
        .guardar(BaseDelSistema::Tareas, &con(&l, "tarea:Ul1#i0", Some("p")));
    let a =
        LoPropioQueViaja::new(SitioEnElAlmacen::new(&r), Some(viejo.clone())).con_puerta(|_| false);
    let _ = a.leer(BaseDelSistema::Tareas);
    assert!(viejo.join("tareas.json").is_file());
    assert!(!marcador::visible(&mensaje(&r, "obra", "l1").texto).contains('🔗'));
    assert_eq!(
        marcador::en_documento(&mensaje(&r, "obra", "l1").texto).len(),
        1
    );
    let _ = std::fs::remove_dir_all(&r);
}

#[test]
fn con_cambios_nunca_deja_un_objeto_vacio() {
    let mut c = BTreeMap::new();
    c.insert(IdProp::new("p"), Some(Valor::texto("v")));
    let p = con_cambios(None, "sistema:mensajes", &c).unwrap();
    c.insert(IdProp::new("p"), None);
    assert_eq!(con_cambios(Some(&p), "sistema:mensajes", &c), None);
}
