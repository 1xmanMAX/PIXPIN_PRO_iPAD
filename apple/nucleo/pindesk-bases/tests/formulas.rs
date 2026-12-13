//! `FormulasTest.kt` (Android de139b00): equivalencias, idiomas, ciclos,
//! cache, E-TIEMPO, dependencias, accesos, zonas, filtros y textos. Mismos
//! casos; `assertSame` de Kotlin se comprueba con el tamano de la cache.

mod comun;

use std::sync::Arc;
use std::sync::atomic::{AtomicI64, AtomicUsize, Ordering};

use pindesk_bases::decimal::Decimal;
use pindesk_bases::fecha::{Dia, Hora, Instante};
use pindesk_bases::formulas::*;
use pindesk_bases::modelo::*;
use pindesk_bases::repositorio::InstantaneaFilas;
use pindesk_bases::servicios::{CambioEnBase, Dato, ErrorDeFormula};

use comun::*;

fn n(v: &str) -> Dato {
    Dato::Num(Decimal::leer(v).unwrap())
}

struct Prueba {
    juego: Juego,
    motor: MotorDeFormulas,
}

impl Prueba {
    fn new() -> Prueba {
        Prueba {
            juego: cargar(),
            motor: MotorDeFormulas::default(),
        }
    }

    fn planos(&self) -> &Coleccion {
        &self.juego.colecciones[0]
    }

    fn obras(&self) -> &Coleccion {
        &self.juego.colecciones[1]
    }

    fn esquema(&self) -> Vec<Propiedad> {
        self.planos().base.propiedades.clone()
    }

    fn fila(&self, id: &str) -> Fila {
        self.planos().filas.fila(&IdFila::new(id)).unwrap().clone()
    }

    fn ev_con(&self, f: &str, fila: &str, m: &MotorDeFormulas, esq: &[Propiedad]) -> Dato {
        let c = m.compilar(f, esq, &self.juego.resolver());
        assert!(c.errores.is_empty(), "{f}: {:?}", c.errores);
        m.evaluar(&c, &self.fila(fila), &self.juego.contexto()).dato
    }

    fn ev(&self, f: &str) -> Dato {
        self.ev_con(f, "f1", &self.motor, &self.esquema())
    }

    fn error_con(&self, f: &str, m: &MotorDeFormulas, esq: &[Propiedad]) -> ErrorDeFormula {
        m.compilar(f, esq, &self.juego.resolver()).errores[0].clone()
    }

    fn propiedad(&self, id: &str, esq: &[Propiedad]) -> Arc<FormulaCompilada> {
        self.motor
            .compilar_propiedad(&IdProp::new(id), esq, &self.juego.resolver())
    }
}

fn unico(c: &FormulaCompilada) -> &ErrorDeFormula {
    assert_eq!(c.errores.len(), 1, "{:?}", c.errores);
    &c.errores[0]
}

fn error_de(d: Dato) -> ErrorDeFormula {
    match d {
        Dato::Error(e) => e,
        d => panic!("se esperaba un error y da {d:?}"),
    }
}

fn motor_de(idioma: &str) -> MotorDeFormulas {
    MotorDeFormulas::con_idioma(idioma, Arc::new(TextosFormulasEs))
}

// ─────────────── Equivalencias (§13.2) ───────────────

#[test]
fn corchetes_y_prop_dan_lo_mismo_en_todas_las_filas() {
    let p = Prueba::new();
    let r = p.juego.resolver();
    let ctx = p.juego.contexto();
    for nombre in [
        "Hojas",
        "Estado",
        "Etiquetas",
        "Inicio",
        "Aprobado",
        "Total",
        "% hechas",
        "Obra",
    ] {
        let a = p.motor.compilar(&format!("[{nombre}]"), &p.esquema(), &r);
        let b = p
            .motor
            .compilar(&format!("prop(\"{nombre}\")"), &p.esquema(), &r);
        assert_eq!(a.dependencias, b.dependencias, "{nombre}");
        assert_eq!(a.tipo, b.tipo, "{nombre}");
        for f in p.planos().filas.filas() {
            assert_eq!(
                p.motor.evaluar(&a, f, &ctx).dato,
                p.motor.evaluar(&b, f, &ctx).dato,
                "{nombre} en {}",
                f.id
            );
        }
    }
}

#[test]
fn coma_decimal_y_separadores_segun_el_idioma() {
    let p = Prueba::new();
    let esq = p.esquema();
    for idioma in [
        "es-ES", "fr-FR", "de-DE", "it-IT", "pt-BR", "ru-RU", "tr-TR", "id-ID",
    ] {
        let m = motor_de(idioma);
        assert_eq!(n("2.5"), p.ev_con("1,5 + 1", "f1", &m, &esq), "{idioma}");
        assert_eq!(n("2.5"), p.ev_con("1.5 + 1", "f1", &m, &esq), "{idioma}");
        assert_eq!(n("1.5"), p.ev_con("suma(1,5)", "f1", &m, &esq), "{idioma}");
        assert_eq!(
            "E-SINTAXIS",
            p.error_con("si(verdadero, 1, 2)", &m, &esq).codigo,
            "{idioma}"
        );
    }
    for idioma in ["en-US", "ja-JP", "zh-CN", "ko-KR", "hi-IN"] {
        let m = motor_de(idioma);
        assert_eq!(n("6"), p.ev_con("suma(1,5)", "f1", &m, &esq), "{idioma}");
        assert_eq!(n("6"), p.ev_con("suma(1;5)", "f1", &m, &esq), "{idioma}");
        assert_eq!(
            n("2"),
            p.ev_con("si(verdadero, 2, 3)", "f1", &m, &esq),
            "{idioma}"
        );
        assert_eq!(
            p.ev_con("si(verdadero; 2; 3)", "f1", &m, &esq),
            p.ev_con("si(verdadero, 2, 3)", "f1", &m, &esq)
        );
        assert_eq!(
            "E-ARGS",
            p.error_con("si(verdadero; 1,5; 2; 3)", &m, &esq).codigo,
            "{idioma}"
        );
    }
}

#[test]
fn palabras_sin_tildes_ni_mayusculas() {
    let p = Prueba::new();
    assert_eq!(
        p.ev("dias_entre(hoy(); fecha(2026; 12; 20))"),
        p.ev("DÍAS_ENTRE(HOY(); FECHA(2026; 12; 20))")
    );
    assert_eq!(Dato::Logico(true), p.ev("Verdadero Y No Falso"));
    assert_eq!(p.ev("[Código]"), p.ev("[codigo]"));
    assert_eq!(p.ev("[Número]"), p.ev("[  numero ]"));
}

// ─────────────── Ciclos (§7.1, §7.4) ───────────────

#[test]
fn los_ciclos_se_detectan_desde_cada_propiedad() {
    let p = Prueba::new();
    let esq = p.esquema();
    let ca = p.propiedad("cya", &esq);
    let a = unico(&ca);
    assert_eq!("E-CICLO", a.codigo);
    assert_eq!(
        "Esta fórmula depende de sí misma a través de \"Ciclo B\" → \"Ciclo A\".",
        a.mensaje
    );
    assert_eq!((0, 9), (a.desde, a.hasta));
    let cb = p.propiedad("cyb", &esq);
    assert_eq!(
        "Esta fórmula depende de sí misma a través de \"Ciclo A\" → \"Ciclo B\".",
        unico(&cb).mensaje
    );
    assert_eq!(
        "Esta fórmula depende de sí misma a través de \"Yo\".",
        unico(&p.propiedad("yo", &esq)).mensaje
    );
    // Las que no estan en un ciclo compilan.
    assert!(p.propiedad("cos", &esq).errores.is_empty());
}

fn formula(id: &str, nombre: &str, fuente: &str, orden: &str) -> Propiedad {
    Propiedad::nueva(
        IdProp::new(id),
        nombre,
        TipoProp::Formula,
        ConfigProp::Formula {
            fuente: fuente.into(),
        },
        Orden::new(orden),
    )
}

#[test]
fn ciclo_de_tres_y_ciclo_a_traves_de_un_resumen_de_la_misma_base() {
    let p = Prueba::new();
    let mut tres = p.esquema();
    tres.push(formula("x1", "X1", "[X2] + 1", "Z1"));
    tres.push(formula("x2", "X2", "[X3] + 1", "Z2"));
    tres.push(formula("x3", "X3", "[X1] + 1", "Z3"));
    assert_eq!(
        "Esta fórmula depende de sí misma a través de \"X2\" → \"X3\" → \"X1\".",
        unico(&p.propiedad("x1", &tres)).mensaje
    );
    assert_eq!("E-CICLO", p.error_con("[X3] * 2", &p.motor, &tres).codigo);
    // «Suma de subtareas» = resumen de su propia columna en los subelementos.
    let mut arbol = p.esquema();
    arbol.push(Propiedad::nueva(
        IdProp::new("ss"),
        "Suma sub",
        TipoProp::Resumen,
        ConfigProp::Resumen {
            relacion: IdProp::new("sub"),
            propiedad: Some(IdProp::new("tt")),
            funcion: FuncionResumen::Suma,
            filtro: None,
        },
        Orden::new("Z4"),
    ));
    arbol.push(formula("tt", "Total árbol", "[Hojas] + [Suma sub]", "Z5"));
    let ct = p.propiedad("tt", &arbol);
    let e = unico(&ct);
    assert_eq!("E-CICLO", e.codigo);
    assert_eq!(
        "Esta fórmula depende de sí misma a través de \"Suma sub\" → \"Total árbol\".",
        e.mensaje
    );
    assert_eq!(
        "Esta fórmula depende de sí misma a través de \"Total árbol\" → \"Suma sub\".",
        unico(&p.propiedad("ss", &arbol)).mensaje
    );
}

// ─────────────── Cache e invalidacion (§7.5) ───────────────

#[test]
fn la_cache_guarda_por_fila_y_se_invalida_al_cambiar() {
    let p = Prueba::new();
    let m = MotorDeFormulas::default();
    let c = m.compilar("[Hojas] * 2", &p.esquema(), &p.juego.resolver());
    let ctx = p.juego.contexto();
    let f1 = p.fila("f1");
    let a = m.evaluar(&c, &f1, &ctx);
    assert_eq!(a, m.evaluar(&c, &f1, &ctx));
    assert_eq!(1, m.tamano_cache());
    // Misma fila con otro valor: se recalcula.
    let mut cambiada = f1.clone();
    cambiada
        .valores
        .insert(IdProp::new("hoj"), Valor::Numero(Decimal::de_entero(5)));
    assert_eq!(n("10"), m.evaluar(&c, &cambiada, &ctx).dato);
    // Copia identica: vale lo guardado.
    let copia = cambiada.clone();
    assert_eq!(m.evaluar(&c, &cambiada, &ctx), m.evaluar(&c, &copia, &ctx));
    assert_eq!(1, m.tamano_cache());
    m.invalidar(&CambioEnBase {
        base: p.planos().base.id.clone(),
        filas: [f1.id.clone()].into(),
        esquema: false,
    });
    assert_eq!(0, m.tamano_cache());
}

#[test]
fn la_cache_mira_las_filas_relacionadas_y_el_dia() {
    let p = Prueba::new();
    let m = MotorDeFormulas::default();
    let r = p.juego.resolver();
    let c = m.compilar("suma_de([Obra]; \"Presupuesto\")", &p.esquema(), &r);
    let f1 = p.fila("f1");
    assert_eq!(n("150000"), m.evaluar(&c, &f1, &p.juego.contexto()).dato);
    let mut o1 = p.obras().filas.fila(&IdFila::new("o1")).unwrap().clone();
    o1.valores
        .insert(IdProp::new("pre"), Valor::Numero(Decimal::UNO));
    let otras = Arc::new(p.obras().filas.con(&[o1], &Default::default()));
    let mut ctx2 = p.juego.contexto();
    let planos = p.planos().filas.clone();
    let id_obras = p.obras().base.id.clone();
    ctx2.otras = Arc::new(move |b: &IdBase| {
        if *b == id_obras {
            Some(otras.clone())
        } else {
            Some(planos.clone())
        }
    });
    assert_eq!(n("1"), m.evaluar(&c, &f1, &ctx2).dato);
    let h = m.compilar("dias_entre([Inicio]; hoy())", &p.esquema(), &r);
    assert_eq!(n("12"), m.evaluar(&h, &f1, &p.juego.contexto()).dato);
    let mut manana = p.juego.ahora.clone();
    manana.fecha = manana.fecha.mas_dias(1);
    assert_eq!(
        n("13"),
        m.evaluar(&h, &f1, &p.juego.contexto_en(manana)).dato
    );
    // Un cambio en Obras suelta lo que la leia.
    let antes = m.tamano_cache();
    m.invalidar(&CambioEnBase {
        base: p.obras().base.id.clone(),
        filas: [IdFila::new("o1")].into(),
        esquema: false,
    });
    assert!(m.tamano_cache() < antes);
}

// ─────────────── Limite de tiempo (§7.5) ───────────────

#[test]
fn una_formula_que_tarda_demasiado_da_e_tiempo() {
    let p = Prueba::new();
    let t = Arc::new(AtomicI64::new(0));
    let t2 = t.clone();
    // Cada mirada al reloj, 1 ms mas.
    let m = MotorDeFormulas::default()
        .con_reloj(move || t2.fetch_add(1_000_000, Ordering::Relaxed) + 1_000_000);
    let mut muchas: std::collections::BTreeSet<IdFila> = [IdFila::new("o1")].into();
    muchas.extend((0..3000).map(|i| IdFila::new(format!("x{i}"))));
    let mut f = p.fila("f1");
    f.valores
        .insert(IdProp::new("obr"), Valor::Relacion(muchas));
    let o1 = p.obras().filas.fila(&IdFila::new("o1")).unwrap().clone();
    let copias: Vec<Fila> = (0..3000)
        .map(|i| {
            let mut x = o1.clone();
            x.id = IdFila::new(format!("x{i}"));
            x
        })
        .collect();
    let todas = Arc::new(p.obras().filas.con(&copias, &Default::default()));
    let mut ctx = p.juego.contexto();
    let planos = p.planos().filas.clone();
    let id_obras = p.obras().base.id.clone();
    ctx.otras = Arc::new(move |b: &IdBase| {
        if *b == id_obras {
            Some(todas.clone())
        } else {
            Some(planos.clone())
        }
    });
    let c = m.compilar(
        "suma_de([Obra]; \"Presupuesto\") + contar([Obra]) * 0 + suma_de([Obra]; \"Presupuesto\")",
        &p.esquema(),
        &p.juego.resolver(),
    );
    let e = error_de(m.evaluar(&c, &f, &ctx).dato);
    assert_eq!("E-TIEMPO", e.codigo);
    assert_eq!("La fórmula tarda demasiado.", e.mensaje);
    // Con el reloj de verdad, la misma formula sobre pocas filas no se corta.
    assert!(matches!(
        p.ev("suma_de([Obra]; \"Presupuesto\")"),
        Dato::Num(_)
    ));
    let _ = t;
}

// ─────────────── Dependencias, tipos, propiedades borradas, accesos ───────────────

#[test]
fn dependencias_y_tipo() {
    let p = Prueba::new();
    let r = p.juego.resolver();
    let esq = p.esquema();
    let c = p.motor.compilar("[Coste] & \"\"", &esq, &r);
    let deps: std::collections::BTreeSet<&str> =
        c.dependencias.iter().map(|x| x.as_str()).collect();
    assert_eq!(deps, ["cos", "tot", "hoj", "pre"].into());
    assert_eq!(Some(TipoDato::Texto), c.tipo);
    let tipo = |f: &str| p.motor.compilar(f, &esq, &r).tipo;
    assert_eq!(Some(TipoDato::Numero), tipo("[Total]"));
    assert_eq!(Some(TipoDato::Lista), tipo("[Etiquetas]"));
    assert_eq!(Some(TipoDato::Filas), tipo("[Obra]"));
    assert_eq!(Some(TipoDato::Logico), tipo("[Hojas] > 2"));
    assert_eq!(Some(TipoDato::Fecha), tipo("sumar_dias(hoy(); 1)"));
    assert_eq!(None, tipo("elegir(1; 2; \"a\")"));
    assert_eq!(None, tipo("1 +"));
    let d = p.motor.compilar("[% hechas]", &esq, &r);
    assert!(
        d.dependencias.contains(&IdProp::new("rsh"))
            && d.dependencias.contains(&IdProp::new("sub"))
    );
}

#[test]
fn propiedad_borrada_da_e_prop_y_opcion_borrada_cuenta_como_vacia() {
    let p = Prueba::new();
    let borrada: Vec<Propiedad> = p
        .esquema()
        .into_iter()
        .map(|mut x| {
            if x.id.as_str() == "hoj" {
                x.borrada = Some(1);
            }
            x
        })
        .collect();
    assert_eq!(
        "E-PROP",
        p.error_con("[Hojas] + 1", &p.motor, &borrada).codigo
    );
    // La formula «Total» usa Hojas: tambien da error al usarla.
    assert_eq!(
        "La fórmula de \"Total\" tiene un error.",
        p.error_con("[Total]", &p.motor, &borrada).mensaje
    );
    let sin_hecho: Vec<Propiedad> = p
        .esquema()
        .into_iter()
        .map(|mut x| {
            if x.id.as_str() == "est"
                && let ConfigProp::Opciones(o) = &mut x.config
            {
                for op in &mut o.opciones {
                    if op.id.as_str() == "hec" {
                        op.borrada = Some(1);
                    }
                }
            }
            x
        })
        .collect();
    assert_eq!(
        Dato::Logico(true),
        p.ev_con("vacio([Estado])", "f1", &p.motor, &sin_hecho)
    );
}

#[test]
fn sin_acceso_a_la_coleccion_relacionada() {
    let p = Prueba::new();
    let ciego = |_: &IdBase| -> Option<Arc<Vec<Propiedad>>> { None };
    let esq = p.esquema();
    let c = p
        .motor
        .compilar("relacion([Obra]; \"Nombre\")", &esq, &ciego);
    assert_eq!(
        "No hay ninguna propiedad llamada \"Nombre\".",
        unico(&c).mensaje
    );
    // contar() no necesita el esquema; sin las filas de la otra base cuenta lo guardado.
    let c = p.motor.compilar("contar([Obra])", &esq, &ciego);
    let mut sin = p.juego.contexto();
    sin.otras = Arc::new(|_: &IdBase| None);
    assert_eq!(n("1"), p.motor.evaluar(&c, &p.fila("f1"), &sin).dato);
    // La relacion con la propia base se reconoce aunque el resolvedor no de nada.
    let c = p.motor.compilar("contar([Subelementos])", &esq, &ciego);
    assert_eq!(
        n("2"),
        p.motor.evaluar(&c, &p.fila("f1"), &p.juego.contexto()).dato
    );
}

#[test]
fn filas_relacionadas_que_aun_no_han_llegado_no_cuentan() {
    let p = Prueba::new();
    let mut f = p.fila("f1");
    f.valores
        .insert(IdProp::new("obr"), Valor::relacion(["o1", "zz-falta"]));
    let c = p.motor.compilar(
        "contar([Obra]) & \"/\" & contar_lista([Obra])",
        &p.esquema(),
        &p.juego.resolver(),
    );
    assert_eq!(
        Dato::Txt("1/2".into()),
        p.motor.evaluar(&c, &f, &p.juego.contexto()).dato
    );
}

#[test]
fn una_hora_de_otra_zona_se_cuenta_en_el_dia_del_aparato() {
    let p = Prueba::new();
    let mut f = p.fila("f2");
    f.valores.insert(
        IdProp::new("ini"),
        Valor::fecha(Instante::con_hora(
            Dia::nuevo(2026, 12, 10).unwrap(),
            Hora::hm(23, 30),
            Some("America/New_York"),
        )),
    );
    let c = p.motor.compilar(
        "dia([Inicio]) & \" \" & dias_entre([Inicio]; hoy())",
        &p.esquema(),
        &p.juego.resolver(),
    );
    assert_eq!(
        Dato::Txt("11 2".into()),
        p.motor.evaluar(&c, &f, &p.juego.contexto()).dato
    );
}

// ─────────────── Resumenes con filtro, textos ───────────────

struct Propio(AtomicUsize);

impl FiltradorDeFilas for Propio {
    fn filtrar<'f>(&self, _: &Filtro, _: &Base, _: Vec<&'f Fila>, _: &Contexto) -> Vec<&'f Fila> {
        self.0.fetch_add(1, Ordering::Relaxed);
        Vec::new()
    }
}

#[test]
fn resumen_con_filtro_y_filtrador_propio() {
    let p = Prueba::new();
    let r15 = IdProp::new("r15");
    let o1 = p.obras().filas.fila(&IdFila::new("o1")).unwrap();
    let esq = p.obras().base.propiedades.clone();
    let c = p.motor.compilar_propiedad(&r15, &esq, &p.juego.resolver());
    assert_eq!(n("1"), p.motor.evaluar(&c, o1, &p.juego.contexto()).dato);
    let filtrador = Arc::new(Propio(AtomicUsize::new(0)));
    let propio = MotorDeFormulas::default().con_filtrador(filtrador.clone());
    let c = propio.compilar_propiedad(&r15, &esq, &p.juego.resolver());
    assert_eq!(n("0"), propio.evaluar(&c, o1, &p.juego.contexto()).dato);
    assert_eq!(1, filtrador.0.load(Ordering::Relaxed));
}

/// En Android, `MotorDeConsultasSencillo` filtra por una formula con este
/// evaluador (PT3, sin portar). Aqui: el filtro de serie de los resumenes
/// evalua la formula «Total» (f1: 12 × 2,5 = 30; f2: 8 × 3 = 24).
#[test]
fn el_filtro_de_los_resumenes_usa_las_formulas() {
    let p = Prueba::new();
    let r = p.juego.resolver();
    let ctx = p.juego.contexto();
    let mut esq = p.esquema();
    let filtro = Filtro::Grupo {
        todas: true,
        hijos: vec![Filtro::Condicion {
            ruta: RutaProp::de(IdProp::new("tot")),
            op: Operador::Mayor,
            valor: Some(Operando::Lit(Valor::Numero(Decimal::de_entero(25)))),
        }],
    };
    esq.push(Propiedad::nueva(
        IdProp::new("gr"),
        "Grandes",
        TipoProp::Resumen,
        ConfigProp::Resumen {
            relacion: IdProp::new("sub"),
            propiedad: None,
            funcion: FuncionResumen::Contar,
            filtro: Some(filtro),
        },
        Orden::new("Z9"),
    ));
    // Lo esperado, contado a mano: subelementos de cada fila con Total > 25.
    let total = p.motor.compilar("[Total]", &esq, &r);
    let sub = p
        .motor
        .compilar("relacion([Subelementos]; \"Total\")", &esq, &r);
    let c = p.motor.compilar("[Grandes]", &esq, &r);
    assert!(c.errores.is_empty(), "{:?}", c.errores);
    let mut alguna = false;
    for f in p.planos().filas.filas() {
        let esperado = match p.motor.evaluar(&sub, f, &ctx).dato {
            Dato::Lista(l) => l
                .iter()
                .filter(|d| matches!(d, Dato::Num(x) if *x > Decimal::de_entero(25)))
                .count(),
            _ => 0,
        };
        alguna |= esperado > 0;
        assert_eq!(
            Dato::Num(Decimal::de_entero(esperado as i64)),
            p.motor.evaluar(&c, f, &ctx).dato,
            "{}",
            f.id
        );
    }
    assert_eq!(n("30"), p.motor.evaluar(&total, &p.fila("f1"), &ctx).dato);
    let _ = alguna;
}

#[test]
fn los_mensajes_salen_de_los_textos_que_se_den() {
    let p = Prueba::new();
    let textos = |clave: &str, datos: &[Arg]| {
        format!(
            "{clave}({})",
            datos
                .iter()
                .map(ToString::to_string)
                .collect::<Vec<_>>()
                .join(",")
        )
    };
    let m = MotorDeFormulas::new(Default::default(), Arc::new(textos));
    let esq = p.esquema();
    assert_eq!(
        "col_formula_div0()",
        error_de(p.ev_con("1 / 0", "f1", &m, &esq)).mensaje
    );
    assert_eq!(
        "col_formula_prop_sugerencia(Hojass,Hojas)",
        p.error_con("[Hojass]", &m, &esq).mensaje
    );
}

#[test]
fn se_puede_evaluar_en_paralelo() {
    let p = Prueba::new();
    let m = MotorDeFormulas::default();
    let c = m.compilar(
        "[Hojas] * [Precio] + contar([Subelementos])",
        &p.esquema(),
        &p.juego.resolver(),
    );
    let ctx = p.juego.contexto();
    let f1 = p.fila("f1");
    let esperado = m.evaluar(&c, &f1, &ctx).dato;
    assert_ne!(esperado, Dato::Vacio);
    std::thread::scope(|s| {
        let hilos: Vec<_> = (0..4)
            .map(|_| {
                s.spawn(|| {
                    for _ in 0..50 {
                        m.vaciar_cache();
                        assert_eq!(esperado, m.evaluar(&c, &f1, &ctx).dato);
                    }
                })
            })
            .collect();
        for h in hilos {
            h.join().unwrap();
        }
    });
}

#[test]
fn una_instantanea_vacia_no_rompe_nada() {
    let p = Prueba::new();
    let mut ctx = p.juego.contexto();
    let vacia = Arc::new(InstantaneaFilas::vacia(p.obras().base.id.clone()));
    ctx.otras = Arc::new(move |_: &IdBase| Some(vacia.clone()));
    let c = p.motor.compilar(
        "suma_de([Obra]; \"Presupuesto\")",
        &p.esquema(),
        &p.juego.resolver(),
    );
    assert_eq!(n("0"), p.motor.evaluar(&c, &p.fila("f1"), &ctx).dato);
}
