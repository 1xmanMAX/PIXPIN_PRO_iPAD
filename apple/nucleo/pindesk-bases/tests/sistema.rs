//! Colecciones del sistema (`ColeccionesDelSistemaTest.kt`, 231537ab3b):
//! filas calculadas, propiedades propias, escrituras que ya existen y
//! puesta al dia incremental.

use std::cell::RefCell;
use std::collections::BTreeSet;
use std::rc::Rc;
use std::sync::Arc;
use std::time::Instant;

use pindesk_bases::consultas::{Consulta, MotorDeConsultas, MotorDeConsultasColumnar};
use pindesk_bases::decimal::Decimal;
use pindesk_bases::formulas::{Ahora, Contexto};
use pindesk_bases::modelo::*;
use pindesk_bases::repositorio::{RepositorioDeBases, RepositorioDeBasesFalso};
use pindesk_bases::servicios::*;
use pindesk_bases::sistema::*;

type Compartida = Rc<RefCell<FotoDelSistema>>;
type Pedido = (IdFila, String, Option<Valor>);

struct Fuente(Compartida);

impl FuenteDelSistema for Fuente {
    fn foto(&self) -> FotoDelSistema {
        self.0.borrow().clone()
    }
}

fn foto(n: usize) -> FotoDelSistema {
    FotoDelSistema {
        chats: vec![
            ChatDelSistema::nuevo(ChatDelSistema::GENERAL, "Mensajes guardados", 1, 1),
            ChatDelSistema::nuevo("p1", "Obra Nave 3", 1_700_000_000_000, 1_700_000_000_000),
        ],
        mensajes: (1..=n)
            .map(|i| {
                let foto = i % 3 == 0;
                MensajeDelSistema {
                    nombre: if foto {
                        format!("foto{i}.jpg")
                    } else {
                        String::new()
                    },
                    cuando: 1_765_000_000_000 + i as i64 * 1000,
                    bytes: if foto { 204_800 } else { 0 },
                    en: if foto {
                        vec![BaseDelSistema::Fotos]
                    } else {
                        Vec::new()
                    },
                    ..MensajeDelSistema::nuevo(
                        &format!("m{i}"),
                        Some(&format!("U{i}")),
                        if i % 2 == 0 {
                            "p1"
                        } else {
                            ChatDelSistema::GENERAL
                        },
                        if foto { "imagen" } else { "nota" },
                        &format!("Nota número {i}\nsegunda línea"),
                    )
                }
            })
            .collect(),
        tareas: vec![
            TareaDelSistema {
                lista: "L1".into(),
                chat: "p1".into(),
                nombre_lista: "Obra".into(),
                indice: 0,
                marca: Some("k7q2".into()),
                texto: "Pedir hormigón ⏫".into(),
                prioridad: Some("alta".into()),
                etiquetas: vec!["compras".into()],
                ..Default::default()
            },
            TareaDelSistema {
                lista: "L1".into(),
                chat: "p1".into(),
                nombre_lista: "Obra".into(),
                indice: 1,
                texto: "Revisar armado".into(),
                hecha: true,
                ..Default::default()
            },
        ],
        de_bases: Vec::new(),
    }
}

fn repo_con(
    f: &Compartida,
    almacen: Box<dyn AlmacenDeLoPropio>,
    escritor: Option<Box<dyn EscritorDelSistema>>,
) -> RepositorioDelSistema {
    RepositorioDelSistema::new(
        Box::new(Fuente(f.clone())),
        almacen,
        escritor,
        Box::new(TextosDelSistemaEs),
        "Europe/Madrid",
        Box::new(|| 1_765_100_000_000),
    )
}

fn repo(f: &Compartida) -> RepositorioDelSistema {
    repo_con(f, Box::new(LoPropioEnMemoria::default()), None)
}

fn k(s: &str) -> IdProp {
    IdProp::new(s)
}

fn fila(s: &str) -> IdFila {
    IdFila::new(s)
}

fn num(n: i64) -> Valor {
    Valor::Numero(Decimal::de_entero(n))
}

fn codigo<T: std::fmt::Debug>(r: Result<T, ErrorDeBase>) -> CodigoDeError {
    r.expect_err("debia fallar").codigo
}

fn poner_prop(b: &IdBase, p: Propiedad) -> Operacion {
    Operacion::EditarEsquema {
        base: b.clone(),
        cambio: CambioEsquema::PonerPropiedad(Box::new(p)),
    }
}

fn poner(b: &IdBase, f: &str, p: &IdProp, v: Option<Valor>) -> Operacion {
    Operacion::PonerValor {
        base: b.clone(),
        fila: fila(f),
        prop: p.clone(),
        v,
    }
}

#[test]
fn cada_coleccion_del_sistema_tiene_sus_filas_y_sus_propiedades_calculadas() {
    let f = Rc::new(RefCell::new(foto(6)));
    let r = repo(&f);
    let resumen = r.bases();
    assert_eq!(resumen.len(), BaseDelSistema::TODAS.len());
    let n = |b: BaseDelSistema| resumen.iter().find(|x| x.id == b.id()).unwrap().filas;
    assert_eq!(n(BaseDelSistema::Chats), 2);
    assert_eq!(n(BaseDelSistema::Mensajes), 6);
    assert_eq!(n(BaseDelSistema::Fotos), 2);
    assert_eq!(n(BaseDelSistema::Tareas), 2);
    let chats = r.filas(&BaseDelSistema::Chats.id());
    assert_eq!(
        chats.fila(&fila("chat:p1")).unwrap().valores[&k(PropsDelSistema::N_MENSAJES)],
        num(3)
    );
    let fotos = r.filas(&BaseDelSistema::Fotos.id());
    let f3 = fotos.fila(&fila("msg:U3")).unwrap();
    assert_eq!(
        f3.valores[&k(PropsDelSistema::TITULO)],
        Valor::texto("foto3.jpg")
    );
    assert_eq!(f3.valores[&k(PropsDelSistema::BYTES)], num(200));
    assert_eq!(
        f3.valores[&k(PropsDelSistema::CHAT)],
        Valor::Relacion([fila("chat:guardados")].into())
    );
    let tareas = r.filas(&BaseDelSistema::Tareas.id());
    assert!(tareas.fila(&fila("tarea:L1#k7q2")).is_some());
    assert!(
        tareas.fila(&fila("tarea:L1#i1")).is_some(),
        "sin marcador, por su posicion"
    );
    let base = r.base(&BaseDelSistema::Tareas.id()).unwrap();
    assert_eq!(base.fuente.as_deref(), Some("sistema:tareas"));
    let lista = base.propiedad(&k(PropsDelSistema::LISTA)).unwrap();
    assert!(
        lista
            .config
            .opciones()
            .unwrap()
            .vivas()
            .iter()
            .any(|o| o.nombre == "Obra")
    );
    // La nota: su primera linea; el chat, con su ultimo mensaje.
    let mensajes = r.filas(&BaseDelSistema::Mensajes.id());
    assert_eq!(
        mensajes.fila(&fila("msg:U1")).unwrap().valores[&k(PropsDelSistema::TITULO)],
        Valor::texto("Nota número 1")
    );
    assert!(
        chats
            .fila(&fila("chat:p1"))
            .unwrap()
            .valores
            .contains_key(&k(PropsDelSistema::TOCADO))
    );
}

#[test]
fn un_mensaje_nuevo_se_ve_enseguida() {
    let f = Rc::new(RefCell::new(foto(2_000)));
    let mut r = repo(&f);
    r.bases();
    r.tomar_cambios();
    for n in 0..5 {
        let t0 = Instant::now();
        f.borrow_mut().mensajes.push(MensajeDelSistema {
            cuando: 1_766_000_000_000 + n,
            ..MensajeDelSistema::nuevo(
                &format!("x{n}"),
                Some(&format!("NUEVO{n}")),
                "p1",
                "nota",
                "Acaba de llegar",
            )
        });
        r.refrescar();
        let cambios = r.tomar_cambios();
        let ms = t0.elapsed().as_millis();
        let m = cambios
            .iter()
            .find(|c| c.base == BaseDelSistema::Mensajes.id())
            .unwrap();
        assert!(m.filas.contains(&fila(&format!("msg:NUEVO{n}"))));
        assert!(ms <= 500, "visible en {ms} ms");
        assert!(
            r.filas(&BaseDelSistema::Mensajes.id())
                .fila(&fila(&format!("msg:NUEVO{n}")))
                .is_some()
        );
    }
}

#[test]
fn solo_cambian_las_filas_que_cambiaron() {
    let f = Rc::new(RefCell::new(foto(10)));
    let mut r = repo(&f);
    r.bases();
    r.tomar_cambios();
    let antes = r.filas(&BaseDelSistema::Mensajes.id());
    for m in f.borrow_mut().mensajes.iter_mut().filter(|m| m.id == "m4") {
        m.emoji = Some("📌".into());
        m.fijado = true;
    }
    r.refrescar();
    let emitidos = r.tomar_cambios();
    let m = emitidos
        .iter()
        .find(|c| c.base == BaseDelSistema::Mensajes.id())
        .unwrap();
    assert_eq!(m.filas, [fila("msg:U4")].into());
    let despues = r.filas(&BaseDelSistema::Mensajes.id());
    assert!(despues.version > antes.version);
    assert_eq!(
        despues.fila(&fila("msg:U4")).unwrap().valores[&k(PropsDelSistema::ETIQUETA)],
        Valor::texto("📌")
    );
    assert!(
        emitidos
            .iter()
            .all(|c| c.base != BaseDelSistema::Fotos.id()),
        "las fotos no cambiaron"
    );
}

#[test]
fn propiedades_propias_valores_y_vistas_se_guardan_y_se_deshacen() {
    let dir = std::env::temp_dir().join(format!(
        "pt9-sistema-{}-{}",
        std::process::id(),
        Instant::now().elapsed().as_nanos()
    ));
    let _ = std::fs::remove_dir_all(&dir);
    let f = Rc::new(RefCell::new(foto(6)));
    let mut r = repo_con(&f, Box::new(LoPropioEnDisco::new(&dir)), None);
    let id = BaseDelSistema::Mensajes.id();
    let obra = Propiedad::nueva(
        k("obra01"),
        "Revisado",
        TipoProp::Casilla,
        ConfigProp::Ninguna,
        Orden::new("zz"),
    );
    r.aplicar(&poner_prop(&id, obra.clone())).unwrap();
    let a2 = r
        .aplicar(&poner(&id, "msg:U2", &obra.id, Some(Valor::Casilla(true))))
        .unwrap();
    assert_eq!(
        r.filas(&id).fila(&fila("msg:U2")).unwrap().valores[&obra.id],
        Valor::Casilla(true)
    );
    // Renombrar y ocultar una calculada si; cambiarle el tipo no.
    let tipo = r
        .base(&id)
        .unwrap()
        .propiedad(&k(PropsDelSistema::TIPO))
        .unwrap()
        .clone();
    let renombrada = Propiedad {
        nombre: "Clase".into(),
        oculta: true,
        ..tipo.clone()
    };
    r.aplicar(&poner_prop(&id, renombrada)).unwrap();
    let mala = Propiedad {
        tipo: TipoProp::Texto,
        config: ConfigProp::texto(),
        ..tipo.clone()
    };
    assert_eq!(
        codigo(r.aplicar(&poner_prop(&id, mala))),
        CodigoDeError::PropiedadCalculada
    );
    // Otro repositorio (otra vez la app) lee lo guardado.
    let f2 = Rc::new(RefCell::new(foto(6)));
    let mut r2 = repo_con(&f2, Box::new(LoPropioEnDisco::new(&dir)), None);
    let b2 = r2.base(&id).unwrap();
    let t2 = b2.propiedad(&k(PropsDelSistema::TIPO)).unwrap();
    assert_eq!(t2.nombre, "Clase");
    assert!(t2.oculta);
    assert_eq!(
        r2.filas(&id).fila(&fila("msg:U2")).unwrap().valores[&obra.id],
        Valor::Casilla(true)
    );
    // Deshacer el valor.
    r2.aplicar(&a2.inversa).unwrap();
    assert!(
        !r2.filas(&id)
            .fila(&fila("msg:U2"))
            .unwrap()
            .valores
            .contains_key(&obra.id)
    );
    // Una vista nueva.
    let v = Vista {
        id: IdVista::new("mia001"),
        nombre: "Solo fijados".into(),
        orden: Orden::new("k"),
        ..b2.vistas_vivas()[0].clone()
    };
    r2.aplicar(&Operacion::EditarVista {
        base: id.clone(),
        id: v.id.clone(),
        vista: Some(Box::new(v)),
    })
    .unwrap();
    assert_eq!(r2.base(&id).unwrap().vistas_vivas().len(), 2);
    let _ = std::fs::remove_dir_all(&dir);
}

struct Escritor {
    foto: Compartida,
    pedidos: Rc<RefCell<Vec<Pedido>>>,
}

impl EscritorDelSistema for Escritor {
    fn poner(
        &mut self,
        _b: BaseDelSistema,
        fila: &IdFila,
        prop: &str,
        v: Option<&Valor>,
        _foto: &FotoDelSistema,
    ) -> bool {
        self.pedidos
            .borrow_mut()
            .push((fila.clone(), prop.into(), v.cloned()));
        for m in self.foto.borrow_mut().mensajes.iter_mut() {
            if m.fila() == fila.as_str() {
                m.fijado = v == Some(&Valor::Casilla(true));
            }
        }
        true
    }
}

#[test]
fn no_se_crean_ni_se_borran_filas_y_lo_calculado_no_se_edita_salvo_lo_escribible() {
    let f = Rc::new(RefCell::new(foto(6)));
    let pedidos = Rc::new(RefCell::new(Vec::new()));
    let escritor = Escritor {
        foto: f.clone(),
        pedidos: pedidos.clone(),
    };
    let mut r = repo_con(
        &f,
        Box::new(LoPropioEnMemoria::default()),
        Some(Box::new(escritor)),
    );
    let id = BaseDelSistema::Mensajes.id();
    let crear = Operacion::crear_fila(id.clone(), Default::default(), Vec::new());
    assert_eq!(codigo(r.aplicar(&crear)), CodigoDeError::SinPermiso);
    let borrar = Operacion::BorrarFilas {
        base: id.clone(),
        filas: [fila("msg:U1")].into(),
    };
    assert_eq!(codigo(r.aplicar(&borrar)), CodigoDeError::SinPermiso);
    let bytes = poner(&id, "msg:U1", &k(PropsDelSistema::BYTES), Some(num(1)));
    assert_eq!(codigo(r.aplicar(&bytes)), CodigoDeError::PropiedadCalculada);
    let fijado = k(PropsDelSistema::FIJADO);
    let a = r
        .aplicar(&poner(&id, "msg:U1", &fijado, Some(Valor::Casilla(true))))
        .unwrap();
    assert_eq!(
        *pedidos.borrow(),
        vec![(
            fila("msg:U1"),
            PropsDelSistema::FIJADO.to_string(),
            Some(Valor::Casilla(true))
        )]
    );
    assert_eq!(
        r.filas(&id).fila(&fila("msg:U1")).unwrap().valores[&fijado],
        Valor::Casilla(true)
    );
    assert_eq!(a.inversa, poner(&id, "msg:U1", &fijado, None));
}

#[test]
fn el_repositorio_combinado_reparte_por_id() {
    let (propio, id_propia) =
        RepositorioDeBasesFalso::con_ejemplos(Box::new(|| 1_765_100_000_000), 7);
    let f = Rc::new(RefCell::new(foto(3)));
    let mut c = RepositorioConSistema::new(propio, repo(&f));
    let todas = c.bases();
    assert!(todas.iter().any(|b| b.id == id_propia));
    assert!(todas.iter().any(|b| b.id == BaseDelSistema::Chats.id()));
    assert_eq!(c.base(&id_propia).unwrap().nombre, "Registro de planos");
    assert_eq!(c.base(&BaseDelSistema::Chats.id()).unwrap().nombre, "Chats");
    assert_eq!(c.filas(&id_propia).tamano(), 6);
    let nueva = c.crear_base("Nueva", None, None);
    assert!(!nueva.es_del_sistema());
    assert!(c.base(&nueva).is_some());
}

#[test]
fn veinte_mil_mensajes_se_montan_rapido() {
    let f = Rc::new(RefCell::new(foto(20_000)));
    let r = repo(&f);
    let t0 = Instant::now();
    r.bases();
    let ms = t0.elapsed().as_millis();
    f.borrow_mut().mensajes.push(MensajeDelSistema::nuevo(
        "n",
        Some("N"),
        "p1",
        "nota",
        "nuevo",
    ));
    let t1 = Instant::now();
    r.refrescar();
    let ms2 = t1.elapsed().as_millis();
    println!("20.000 mensajes: primera lectura {ms} ms; un mensaje nuevo {ms2} ms");
    // En depuracion es mas lento que en Android (JIT); el limite es el de
    // la prueba de Android multiplicado por el margen de una compilacion
    // sin optimizar.
    let limite = if cfg!(debug_assertions) { 5_000 } else { 500 };
    assert!(ms2 <= limite, "un mensaje nuevo con 20.000: {ms2} ms");
}

#[test]
fn se_consultan_con_el_motor_filtrando_y_ordenando_por_propiedades_propias_y_calculadas() {
    let f = Rc::new(RefCell::new(foto(12)));
    let mut r = repo(&f);
    let id = BaseDelSistema::Mensajes.id();
    let revisado = Propiedad::nueva(
        k("rev001"),
        "Revisado",
        TipoProp::Casilla,
        ConfigProp::Ninguna,
        Orden::new("zy"),
    );
    let prioridad = Propiedad::nueva(
        k("pri001"),
        "Prioridad",
        TipoProp::Numero,
        ConfigProp::numero(FormatoNumero::Entero),
        Orden::new("zz"),
    );
    r.aplicar(&poner_prop(&id, revisado.clone())).unwrap();
    r.aplicar(&poner_prop(&id, prioridad.clone())).unwrap();
    for (u, n) in [("U2", 5), ("U4", 1), ("U6", 9), ("U8", 3)] {
        let f = format!("msg:{u}");
        r.aplicar(&poner(&id, &f, &revisado.id, Some(Valor::Casilla(true))))
            .unwrap();
        r.aplicar(&poner(&id, &f, &prioridad.id, Some(num(n))))
            .unwrap();
    }
    r.aplicar(&poner(&id, "msg:U3", &prioridad.id, Some(num(7))))
        .unwrap();
    let base = r.base(&id).unwrap();
    let filas = r.filas(&id);
    let motor = MotorDeConsultasColumnar::default();
    let (id1, filas1) = (id.clone(), Arc::new(filas.clone()));
    let (id2, base2) = (id.clone(), Arc::new(base.clone()));
    let ctx = Contexto::new(
        Ahora::leer("2026-12-09T10:00:00[Europe/Madrid]").unwrap(),
        Arc::new(move |b| (b == &id1).then(|| filas1.clone())),
        Arc::new(move |b| (b == &id2).then(|| base2.clone())),
    );
    let consulta = |filtro: Option<Filtro>, ordenes: Vec<CriterioOrden>| {
        let vista = Vista {
            filtro,
            ordenes,
            ..base.vistas_vivas()[0].clone()
        };
        let c = Consulta {
            base: base.clone(),
            vista,
            filtro_extra: None,
            busqueda: None,
        };
        motor
            .ejecutar(&c, &filas, &ctx)
            .filas()
            .into_iter()
            .map(|f| f.as_str().to_string())
            .collect::<Vec<_>>()
    };
    let cond = |p: &IdProp, op: Operador, v: Option<Valor>| Filtro::Condicion {
        ruta: RutaProp::de(p.clone()),
        op,
        valor: v.map(Operando::Lit),
    };
    // Propia: revisadas, por prioridad descendente.
    let r1 = consulta(
        Some(Filtro::Grupo {
            todas: true,
            hijos: vec![cond(&revisado.id, Operador::Marcada, None)],
        }),
        vec![CriterioOrden {
            ruta: RutaProp::de(prioridad.id.clone()),
            asc: false,
        }],
    );
    assert_eq!(r1, ["msg:U6", "msg:U2", "msg:U8", "msg:U4"]);
    // Calculada y propia juntas: fotos con prioridad >= 3.
    let r2 = consulta(
        Some(Filtro::Grupo {
            todas: true,
            hijos: vec![
                cond(
                    &k(PropsDelSistema::TIPO),
                    Operador::Es,
                    Some(Valor::Opcion(IdOpcion::new("imagen"))),
                ),
                cond(&prioridad.id, Operador::MayorIgual, Some(num(3))),
            ],
        }),
        Vec::new(),
    );
    let r2: BTreeSet<String> = r2.into_iter().collect();
    assert_eq!(r2, ["msg:U3".to_string(), "msg:U6".to_string()].into());
}

#[test]
fn los_textos_por_claves_estan_en_los_catalogos() {
    let ftl = std::fs::read_to_string(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../pindesk-store/i18n/en-US/main.ftl"
    ))
    .unwrap();
    let hay = |k: &str| ftl.lines().any(|l| l.starts_with(&format!("{k} =")));
    let pedidas = Rc::new(RefCell::new(Vec::new()));
    let p2 = pedidas.clone();
    let textos = TextosDelSistemaPorClaves::new(Box::new(move |k| {
        p2.borrow_mut().push(k.to_string());
        format!("[{k}]")
    }));
    let proveedor = ProveedorDeBaseDelSistema::new(Box::new(textos), "UTC");
    let f = foto(3);
    for b in BaseDelSistema::TODAS {
        let base = proveedor.esquema(b, &f);
        assert!(base.nombre.starts_with("[col-sis-") || base.nombre == "[mesa-inbox]");
        assert!(base.propiedades.iter().all(|p| p.nombre.starts_with('[')));
    }
    let pedidas = pedidas.borrow();
    assert!(pedidas.len() > 40);
    for k in pedidas.iter() {
        assert!(hay(k), "falta {k} en el catalogo");
    }
}
