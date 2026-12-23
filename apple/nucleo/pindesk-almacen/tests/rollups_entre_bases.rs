//! **Rollups, formulas y relaciones entre bases** en el almacen de verdad:
//! lo que se ve en la tabla, los filtros, el orden y la pagina de la fila sale
//! de la otra base, se pone al dia cuando esa cambia y nunca se cuelga.

use std::cell::{Cell, RefCell};
use std::collections::BTreeSet;
use std::rc::Rc;
use std::sync::Arc;
use std::sync::atomic::{AtomicUsize, Ordering};

use pindesk_almacen::colecciones::RepositorioDeBasesAlmacen;
use pindesk_almacen::contrato::AlmacenDeMensajes;
use pindesk_bases::consultas::MotorDeConsultasColumnar;
use pindesk_bases::decimal::Decimal;
use pindesk_bases::fecha::{Dia, Hora};
use pindesk_bases::formateador::Formateador;
use pindesk_bases::formulas::{Ahora, MotorDeFormulas, TextosFormulasEs, TipoDato};
use pindesk_bases::interfaz::editor_de_relaciones as ed;
use pindesk_bases::interfaz::relacionadas::LecturaDeBase;
use pindesk_bases::interfaz::{EstadoDeBase, RepoCompartido};
use pindesk_bases::modelo::*;
use pindesk_bases::repositorio::{InstantaneaFilas, RepositorioDeBases};
use pindesk_bases::servicios::*;

fn p(id: &str) -> IdProp {
    IdProp::new(id)
}

fn num(n: i64) -> Valor {
    Valor::Numero(Decimal::de_entero(n))
}

/// Cuenta las veces que se lee una base.
struct Contado {
    de: RepositorioDeBasesAlmacen,
    lecturas: Rc<Cell<usize>>,
}

impl RepositorioDeBases for Contado {
    fn bases(&self) -> Vec<ResumenBase> {
        self.de.bases()
    }
    fn base(&self, id: &IdBase) -> Option<Base> {
        self.lecturas.set(self.lecturas.get() + 1);
        self.de.base(id)
    }
    fn filas(&self, id: &IdBase) -> InstantaneaFilas {
        self.lecturas.set(self.lecturas.get() + 1);
        self.de.filas(id)
    }
    fn aplicar(&mut self, op: &Operacion) -> Result<Aplicado, ErrorDeBase> {
        self.de.aplicar(op)
    }
    fn tomar_cambios(&mut self) -> Vec<CambioEnBase> {
        self.de.tomar_cambios()
    }
    fn crear_base(
        &mut self,
        nombre: &str,
        dentro_de: Option<IdFila>,
        desde: Option<&PlantillaDeBase>,
    ) -> IdBase {
        self.de.crear_base(nombre, dentro_de, desde)
    }
}

/// «Obras» y sus «Gastos», cada una con su relacion a la otra base.
struct Obra {
    raiz: std::path::PathBuf,
    repo: RepoCompartido,
    lecturas: Rc<Cell<usize>>,
    motor: Arc<MotorDeFormulas>,
    obras: IdBase,
    gastos: IdBase,
    /// Norte (100 + 250), Sur (40) y Este (nada).
    filas: Vec<IdFila>,
    facturas: Vec<IdFila>,
}

impl Drop for Obra {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.raiz);
    }
}

fn ahora() -> Ahora {
    Ahora {
        fecha: Dia::nuevo(2026, 12, 23).unwrap(),
        hora: Hora::hm(9, 0),
        zona: "UTC".into(),
    }
}

fn rollup(relacion: &str, prop: Option<&str>, funcion: FuncionResumen) -> ConfigProp {
    ConfigProp::Resumen {
        relacion: p(relacion),
        propiedad: prop.map(p),
        funcion,
        filtro: None,
    }
}

impl Obra {
    fn nueva(nombre: &str) -> Obra {
        let raiz = std::env::temp_dir().join(format!("pd-rollup-{nombre}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&raiz);
        std::fs::create_dir_all(&raiz).unwrap();
        let reloj = Rc::new(Cell::new(1_765_000_000_000_i64));
        let de = RepositorioDeBasesAlmacen::new(
            &raiz,
            pindesk_almacen::del_proceso(&raiz),
            "PC01",
            Box::new(move || {
                reloj.set(reloj.get() + 1000);
                reloj.get()
            }),
            7,
        );
        let lecturas = Rc::new(Cell::new(0));
        let mut r = Contado {
            de,
            lecturas: lecturas.clone(),
        };
        let gastos = r.crear_base("Gastos", None, None);
        let obras = r.crear_base("Obras", None, None);
        let mut o = Obra {
            raiz,
            repo: Rc::new(RefCell::new(r)),
            lecturas,
            motor: Arc::new(MotorDeFormulas::new(
                Formateador::default(),
                Arc::new(TextosFormulasEs),
            )),
            obras,
            gastos,
            filas: Vec::new(),
            facturas: Vec::new(),
        };
        let g = o.gastos.clone();
        o.propiedad(
            &g,
            "imp",
            "Importe",
            TipoProp::Numero,
            ConfigProp::numero(FormatoNumero::Decimal),
        );
        for (t, n) in [("Hormigón", 100), ("Acero", 250), ("Vallas", 40)] {
            let f = o.fila(&g, t, vec![(p("imp"), num(n))]);
            o.facturas.push(f);
        }
        let b = o.obras.clone();
        let rel = ConfigProp::relacion(g, true, true, None);
        o.propiedad(&b, "rel", "Gastos", TipoProp::Relacion, rel);
        let suma = rollup("rel", Some("imp"), FuncionResumen::Suma);
        o.propiedad(&b, "tot", "Total", TipoProp::Resumen, suma);
        let doble = ConfigProp::Formula {
            fuente: "[Total] * 2".into(),
        };
        o.propiedad(&b, "dob", "Doble", TipoProp::Formula, doble);
        let l = o.facturas.clone();
        for (t, suyas) in [("Norte", &l[..2]), ("Sur", &l[2..]), ("Este", &[][..])] {
            let v = if suyas.is_empty() {
                Vec::new()
            } else {
                let s: BTreeSet<IdFila> = suyas.iter().cloned().collect();
                vec![(p("rel"), Valor::Relacion(s))]
            };
            let f = o.fila(&b, t, v);
            o.filas.push(f);
        }
        o
    }

    fn aplicar(&self, op: Operacion) -> Aplicado {
        self.repo.borrow_mut().aplicar(&op).unwrap()
    }

    fn propiedad(&self, b: &IdBase, id: &str, nombre: &str, t: TipoProp, c: ConfigProp) {
        let x = Propiedad::nueva(p(id), nombre, t, c, Orden::new(format!("z{id}")));
        self.aplicar(Operacion::EditarEsquema {
            base: b.clone(),
            cambio: CambioEsquema::PonerPropiedad(Box::new(x)),
        });
    }

    fn fila(&self, b: &IdBase, titulo: &str, mut v: Vec<(IdProp, Valor)>) -> IdFila {
        let t = self.repo.borrow().base(b).unwrap();
        v.push((t.titulo().unwrap().id.clone(), Valor::texto(titulo)));
        let op = Operacion::crear_fila(b.clone(), v.into_iter().collect(), Vec::new());
        self.aplicar(op).creadas[0].clone()
    }

    fn poner(&self, b: &IdBase, f: &IdFila, prop: &str, v: Option<Valor>) {
        self.aplicar(Operacion::PonerValor {
            base: b.clone(),
            fila: f.clone(),
            prop: p(prop),
            v,
        });
    }

    /// La pantalla de «Obras», como la abre la Mesa.
    fn abrir(&self) -> EstadoDeBase {
        let motor =
            MotorDeConsultasColumnar::new(Formateador::default()).con_formulas(self.motor.clone());
        let mut e = EstadoDeBase::new(self.obras.clone(), self.repo.clone(), Box::new(ahora))
            .con_motor(Box::new(motor));
        e.recargar();
        e
    }

    fn celda(&self, e: &EstadoDeBase, fila: usize, prop: &str) -> Dato {
        let v = e.valores(self.motor.clone(), 0).unwrap();
        let f = e.filas().fila(&self.filas[fila]).unwrap();
        v.calculado(f, e.base().unwrap().propiedad(&p(prop)).unwrap())
    }

    fn titulos(&self, e: &EstadoDeBase) -> Vec<String> {
        let v = e.valores(self.motor.clone(), 0).unwrap();
        e.resultado()
            .filas()
            .iter()
            .map(|f| v.titulo_de(f).unwrap())
            .collect()
    }
}

fn n(x: i64) -> Dato {
    Dato::Num(Decimal::de_entero(x))
}

#[test]
fn el_rollup_se_calcula_con_la_otra_base_en_la_tabla_los_filtros_y_el_orden() {
    let o = Obra::nueva("tabla");
    let mut e = o.abrir();
    assert_eq!([n(350), n(40)], [0, 1].map(|i| o.celda(&e, i, "tot")));
    assert_eq!([n(700), n(80)], [0, 1].map(|i| o.celda(&e, i, "dob")));
    let mut v = e.vista().unwrap().clone();
    let orden = |prop: &str, asc| CriterioOrden {
        ruta: RutaProp::de(p(prop)),
        asc,
    };
    v.ordenes = vec![orden("tot", true)];
    e.cambiar_vista(v.clone());
    assert_eq!(["Este", "Sur", "Norte"], *o.titulos(&e), "sin gastos, cero");
    v.ordenes = vec![orden("dob", false)];
    let al_menos = |n: i64| Filtro::Grupo {
        todas: true,
        hijos: vec![Filtro::Condicion {
            ruta: RutaProp::de(p("tot")),
            op: Operador::MayorIgual,
            valor: Some(Operando::Lit(num(n))),
        }],
    };
    v.filtro = Some(al_menos(40));
    e.cambiar_vista(v);
    assert_eq!(["Norte", "Sur"], *o.titulos(&e));
    // El filtro que se esta escribiendo cuenta con lo mismo.
    assert_eq!(1, e.contar(Some(&al_menos(100)), None));
    // La relacion ensena los titulos de la otra base.
    let v = e.valores(o.motor.clone(), 0).unwrap();
    let f = e.filas().fila(&o.filas[1]).unwrap();
    let rel = e.base().unwrap().propiedad(&p("rel")).unwrap();
    assert_eq!("Vallas", v.texto(f, rel));
}

#[test]
fn al_cambiar_la_otra_base_se_pone_al_dia_y_pintar_no_lee_nada() {
    let o = Obra::nueva("cambios");
    let mut e = o.abrir();
    let mut v = e.vista().unwrap().clone();
    v.ordenes = vec![CriterioOrden {
        ruta: RutaProp::de(p("tot")),
        asc: false,
    }];
    e.cambiar_vista(v);
    assert_eq!("Norte", o.titulos(&e)[0]);
    let _ = o.repo.borrow_mut().tomar_cambios();
    // Pintar muchas veces: ni una lectura, y lo calculado se recuerda.
    o.celda(&e, 0, "tot");
    let antes = o.lecturas.get();
    let recordado = o.motor.tamano_cache();
    for _ in 0..50 {
        assert_eq!(n(350), o.celda(&e, 0, "tot"));
        o.titulos(&e);
    }
    assert_eq!(antes, o.lecturas.get());
    assert_eq!(recordado, o.motor.tamano_cache());
    // Cambia una factura en la otra base.
    o.poner(&o.gastos, &o.facturas[2], "imp", Some(num(900)));
    let cambios = o.repo.borrow_mut().tomar_cambios();
    assert!(e.escuchar(&cambios), "es de una base que mira");
    assert_eq!(n(900), o.celda(&e, 1, "tot"));
    assert_eq!("Sur", o.titulos(&e)[0], "y se reordena");
    // Una base que no tiene que ver no la hace recargar.
    let otra = o.repo.borrow_mut().crear_base("Otra", None, None);
    o.fila(&otra, "x", Vec::new());
    let cambios = o.repo.borrow_mut().tomar_cambios();
    assert!(cambios.iter().any(|c| c.base == otra));
    assert!(!e.escuchar(&cambios));
}

/// Borrada, ilegible, sin la propiedad que resume: un error a la vista o
/// vacio, y lo demas de la tabla sigue.
#[test]
fn sin_la_otra_base_hay_un_error_a_la_vista_y_no_se_pierde_la_relacion() {
    let o = Obra::nueva("borrada");
    let esquema = o.repo.borrow().base(&o.gastos).unwrap();
    let mut imp = esquema.propiedad(&p("imp")).unwrap().clone();
    imp.borrada = Some(1);
    let op = |x: Propiedad| Operacion::EditarEsquema {
        base: o.gastos.clone(),
        cambio: CambioEsquema::PonerPropiedad(Box::new(x)),
    };
    o.aplicar(op(imp.clone()));
    assert!(matches!(o.celda(&o.abrir(), 0, "tot"), Dato::Error(_)));
    imp.borrada = None;
    o.aplicar(op(imp));
    let mut e = o.abrir();
    assert_eq!(n(350), o.celda(&e, 0, "tot"));
    // La base entera, borrada para siempre: se quita su mensaje.
    let chat = esquema.chat.clone();
    let almacen = pindesk_almacen::del_proceso(&o.raiz);
    let suyos: std::collections::HashSet<String> = almacen
        .del_chat(&chat)
        .unwrap()
        .iter()
        .map(|m| m.codigo_unico())
        .collect();
    pindesk_almacen::contrato::transaccion(
        almacen.as_ref(),
        &chat,
        pindesk_almacen::Espera::Duradera,
        |t| {
            t.quitar(&suyos.iter().cloned().collect());
            Ok(())
        },
    )
    .unwrap();
    assert!(o.repo.borrow().base(&o.gastos).is_none());
    e.recargar();
    for i in 0..3 {
        let d = o.celda(&e, i, "tot");
        assert!(matches!(d, Dato::Error(_) | Dato::Vacio), "{d:?}");
    }
    assert_eq!(3, o.titulos(&e).len());
    // Los valores de la relacion siguen en la fila.
    let f = e.filas().fila(&o.filas[0]).unwrap();
    assert!(matches!(f.valores.get(&p("rel")), Some(Valor::Relacion(l)) if l.len() == 2));
    // Y si vuelve a aparecer, se nota: estaba entre las que mira.
    assert!(e.escuchar(&[CambioEnBase {
        base: o.gastos.clone(),
        filas: BTreeSet::new(),
        esquema: true,
    }]));
}

/// Dos bases que se resumen la una a la otra, y una formula que se lee a si
/// misma: error, nunca un cuelgue.
#[test]
fn los_ciclos_dan_un_error() {
    let o = Obra::nueva("ciclo");
    let g = o.gastos.clone();
    let vuelta = ConfigProp::relacion(o.obras.clone(), true, true, None);
    o.propiedad(&g, "obr", "Obra", TipoProp::Relacion, vuelta);
    let f = ConfigProp::Formula {
        fuente: "suma_de([Obra]; \"Total\")".into(),
    };
    o.propiedad(&g, "cic", "Ciclo", TipoProp::Formula, f);
    let suma = rollup("rel", Some("cic"), FuncionResumen::Suma);
    o.propiedad(&o.obras, "tot", "Total", TipoProp::Resumen, suma);
    let obra = Valor::Relacion([o.filas[0].clone()].into());
    o.poner(&g, &o.facturas[0], "obr", Some(obra));
    let e = o.abrir();
    assert!(matches!(o.celda(&e, 0, "tot"), Dato::Error(_)));
    assert!(matches!(o.celda(&e, 0, "dob"), Dato::Error(_)));
    // Al escribirla se dice antes de guardar.
    let mut doble = e.base().unwrap().propiedad(&p("dob")).unwrap().clone();
    doble.config = ConfigProp::Formula {
        fuente: "[Doble] + 1".into(),
    };
    assert_eq!("E-CICLO", e.comprobar(&o.motor, &doble).unwrap_err().codigo);
}

#[test]
fn la_formula_se_comprueba_antes_de_guardar() {
    let o = Obra::nueva("comprobar");
    let mut e = o.abrir();
    let mut nueva = Propiedad::nueva(
        p("nue"),
        "Nueva",
        TipoProp::Formula,
        ConfigProp::Formula {
            fuente: String::new(),
        },
        Orden::new("zz"),
    );
    e.preparar_edicion(&nueva);
    let lecturas = o.lecturas.get();
    let mut con = |fuente: &str| {
        nueva.config = ConfigProp::Formula {
            fuente: fuente.into(),
        };
        e.comprobar(&o.motor, &nueva)
    };
    assert_eq!(Ok(Some(TipoDato::Vacio)), con(""));
    assert_eq!(Ok(Some(TipoDato::Numero)), con("1 + 2"));
    let mal = con("[Totl] * 3").unwrap_err();
    assert_eq!("E-PROP", mal.codigo);
    assert!(mal.mensaje.contains("Total"), "sugiere: {}", mal.mensaje);
    assert_eq!("E-SINTAXIS", con("1 +").unwrap_err().codigo);
    assert!(con("suma_de([Gastos]; \"Importe\")").is_ok());
    assert_eq!(lecturas, o.lecturas.get(), "no lee con cada letra");
    // Una con error se guarda igual, como en Android, y se ve en la celda.
    nueva.config = ConfigProp::Formula {
        fuente: "[Totl]".into(),
    };
    assert!(e.guardar_propiedad(&nueva, &|n| n.to_string()));
    assert!(matches!(o.celda(&e, 0, "nue"), Dato::Error(_)));
    // Y la fuente queda tal cual en el disco.
    let guardada = o.repo.borrow().base(&o.obras).unwrap();
    assert_eq!(nueva.config, guardada.propiedad(&p("nue")).unwrap().config);
}

/// Una relacion guardada no cambia de base; si pasa a texto, van los titulos.
#[test]
fn una_relacion_con_filas_no_cambia_de_base_ni_pierde_nada() {
    let o = Obra::nueva("destino");
    let mut e = o.abrir();
    let guardada = e.base().unwrap().propiedad(&p("rel")).unwrap().clone();
    let valores = e.filas().fila(&o.filas[0]).unwrap().valores.clone();
    let mut otra = guardada.clone();
    otra.config = ed::con_destino(&guardada.config, &o.obras);
    let igual = |n: &str| n.to_string();
    assert!(!e.guardar_propiedad(&otra, &igual));
    assert!(e.error().is_some());
    assert_eq!(valores, e.filas().fila(&o.filas[0]).unwrap().valores);
    e.olvidar_error();
    let mut texto = guardada.clone();
    texto.tipo = TipoProp::Texto;
    texto.config = ConfigProp::texto();
    assert!(e.guardar_propiedad(&texto, &igual));
    let t = match e.filas().fila(&o.filas[0]).unwrap().valores.get(&p("rel")) {
        Some(Valor::Texto(t)) => t.clone(),
        otro => panic!("{otro:?}"),
    };
    assert!(t.contains("Hormigón") && t.contains("Acero"), "{t}");
    assert!(e.deshacer());
    assert_eq!(valores, e.filas().fila(&o.filas[0]).unwrap().valores);
}

#[test]
fn lo_que_se_ofrece_al_configurar_un_rollup() {
    let o = Obra::nueva("editor");
    let b = o.repo.borrow().base(&o.obras).unwrap();
    let g = o.repo.borrow().base(&o.gastos).unwrap();
    assert_eq!(1, ed::relaciones(&b).len());
    assert!(ed::resumibles(&b).iter().all(|x| x.id != p("tot")));
    let c = ed::rollup_de(&p("rel"));
    assert_eq!(rollup("rel", None, FuncionResumen::Contar), c);
    let c = ed::con_propiedad(&c, g.propiedad(&p("imp")));
    assert_eq!(rollup("rel", Some("imp"), FuncionResumen::Suma), c);
    let c = ed::con_funcion(&c, FuncionResumen::Distintos);
    // El calculo se queda si le vale a la nueva; si no, el suyo.
    let c = ed::con_propiedad(&c, g.titulo());
    let ConfigProp::Resumen { funcion, .. } = &c else {
        unreachable!()
    };
    assert_eq!(FuncionResumen::Distintos, *funcion);
    let c = ed::con_funcion(&c, FuncionResumen::Contar);
    assert_eq!(
        rollup("rel", None, FuncionResumen::Contar),
        ed::con_propiedad(&c, None)
    );
    for t in TipoProp::TODOS {
        let l = ed::funciones(Some(*t));
        assert!(
            l.contains(&FuncionResumen::Mostrar) && l.len() >= 5,
            "{t:?}"
        );
    }
    assert_eq!(vec![FuncionResumen::Contar], ed::funciones(None));
}

/// La vista enlazada: cada tres segundos se vuelve a leer, y sin cambios no
/// se vuelve a calcular. Con uno, aunque sea en una base que solo mira el
/// filtro del rollup, si.
#[test]
fn releer_una_vista_enlazada_sin_cambios_no_recalcula_los_rollups() {
    let o = Obra::nueva("enlazada");
    // Gastos → Partes (horas), y Obras cuenta sus gastos con 5 horas o mas.
    let partes = o.repo.borrow_mut().crear_base("Partes", None, None);
    let c = ConfigProp::numero(FormatoNumero::Decimal);
    o.propiedad(&partes, "hor", "Horas", TipoProp::Numero, c);
    let l = [9, 1].map(|n| o.fila(&partes, "Parte", vec![(p("hor"), num(n))]));
    let rel = ConfigProp::relacion(partes.clone(), true, true, None);
    o.propiedad(&o.gastos, "par", "Partes", TipoProp::Relacion, rel);
    let suma = rollup("par", Some("hor"), FuncionResumen::Suma);
    o.propiedad(&o.gastos, "sum", "Suma de horas", TipoProp::Resumen, suma);
    for (gasto, parte) in o.facturas.iter().zip(&l) {
        let v = Valor::Relacion([parte.clone()].into());
        o.poner(&o.gastos, gasto, "par", Some(v));
    }
    let cuenta = ConfigProp::Resumen {
        relacion: p("rel"),
        propiedad: None,
        funcion: FuncionResumen::Contar,
        filtro: Some(Filtro::Grupo {
            todas: true,
            hijos: vec![Filtro::Condicion {
                ruta: RutaProp::de(p("sum")),
                op: Operador::MayorIgual,
                valor: Some(Operando::Lit(num(5))),
            }],
        }),
    };
    o.propiedad(&o.obras, "cta", "Con horas", TipoProp::Resumen, cuenta);

    // Cada celda que se calcula mira el reloj al empezar.
    let veces = Arc::new(AtomicUsize::new(0));
    let v = veces.clone();
    let motor = MotorDeFormulas::default().con_reloj(move || {
        v.fetch_add(1, Ordering::Relaxed);
        0
    });
    let leer =
        |antes: Option<&LecturaDeBase>| LecturaDeBase::leer(&*o.repo.borrow(), &o.obras, antes);
    // Lo de «Norte», y cuantas celdas se han calculado.
    let calcular = |l: &LecturaDeBase| {
        veces.store(0, Ordering::Relaxed);
        let r = o.repo.borrow();
        let (b, ctx) = (r.base(&o.obras).unwrap(), l.contexto(ahora()));
        let f = motor.compilar_propiedad_en(&p("cta"), &b.propiedades, &ctx);
        let filas = r.filas(&o.obras);
        let datos = o
            .filas
            .iter()
            .map(|x| motor.evaluar(&f, filas.fila(x).unwrap(), &ctx));
        let datos: Vec<Dato> = datos.map(|v| v.dato).collect();
        (datos[0].clone(), veces.load(Ordering::Relaxed))
    };
    let uno = leer(None);
    let (d, primera) = calcular(&uno);
    assert_eq!(n(1), d);
    assert!(primera >= 3);
    // Como se hacia, leyendo de cero: todo otra vez.
    let de_cero = leer(None);
    assert!(calcular(&de_cero).1 >= 3);
    let dos = leer(Some(&de_cero));
    assert_eq!((n(1), 0), calcular(&dos), "nada ha cambiado");
    o.poner(&partes, &l[1], "hor", Some(num(7)));
    assert_eq!(n(2), calcular(&leer(Some(&dos))).0);
}
