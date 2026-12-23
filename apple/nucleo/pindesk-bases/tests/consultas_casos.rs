//! **La tabla de verdad compartida** `tests/datos/casos-consultas.json`
//! (copia sin tocar de `docs/casos-consultas.json` de Android, b3de3505;
//! `CasosDeConsultasTest.kt`): 1.336 casos por operador y tipo, con vacios,
//! fechas relativas con `ahora` fijo (cambio de ano y de horario incluidos),
//! rutas a traves de relaciones y valores calculados. Cada caso se ejecuta por
//! la ruta rapida (columnas) y por la generica, y las dos tienen que dar lo
//! esperado.

use std::collections::{BTreeMap, BTreeSet};
use std::sync::{Arc, Mutex};

use pindesk_bases::consultas::*;
use pindesk_bases::decimal::Decimal;
use pindesk_bases::formato::codificacion::{operando_de, valor_de, valor_fecha_de};
use pindesk_bases::formulas::{Ahora, Contexto};
use pindesk_bases::json::{self, Json, Objeto};
use pindesk_bases::modelo::*;
use pindesk_bases::repositorio::InstantaneaFilas;
use pindesk_bases::servicios::{Dato, ErrorDeFormula};

const ARCHIVO: &str = include_str!("datos/casos-consultas.json");

/// Doble del evaluador de formulas (PT4): toda formula (y todo `id_prop` de
/// un resumen) da `dato`. Guarda las fuentes.
struct EvaluadorFijo {
    dato: Dato,
    fuentes: Mutex<Vec<String>>,
}

impl EvaluadorDeFormulas for EvaluadorFijo {
    fn evaluar(&self, fuente: &str, _: &[Propiedad], _: &Fila, _: &Contexto) -> Dato {
        self.fuentes.lock().unwrap().push(fuente.to_string());
        self.dato.clone()
    }
}

fn texto(o: &Objeto, k: &str) -> Option<String> {
    o.get(k).and_then(Json::contenido)
}

fn si(o: &Objeto, k: &str) -> bool {
    matches!(o.get(k), Some(Json::Logico(true)))
}

fn lista<'a>(o: &'a Objeto, k: &str) -> &'a [Json] {
    match o.get(k) {
        Some(Json::Lista(l)) => l,
        _ => &[],
    }
}

fn letra(i: usize) -> String {
    char::from(b'A' + i as u8).to_string()
}

fn propiedad(o: &Objeto, i: usize) -> Propiedad {
    let tipo = TipoProp::de_nombre(&texto(o, "tipo").unwrap()).unwrap();
    let opciones: Vec<Opcion> = lista(o, "opciones")
        .iter()
        .enumerate()
        .map(|(j, e)| {
            let x = e.como_objeto().unwrap();
            Opcion {
                borrada: si(x, "borrada").then_some(1),
                ..Opcion::nueva(
                    &texto(x, "id").unwrap(),
                    &texto(x, "nombre").unwrap(),
                    Color::Gris,
                    &letra(j),
                    texto(x, "grupo").and_then(|g| GrupoEstado::de_nombre(&g)),
                )
            }
        })
        .collect();
    let cfg = match tipo {
        TipoProp::Seleccion | TipoProp::Estado | TipoProp::Multi => {
            ConfigProp::Opciones(Opciones::de(opciones))
        }
        TipoProp::Numero => ConfigProp::numero(FormatoNumero::Decimal),
        TipoProp::Fecha => ConfigProp::fecha(true, true),
        TipoProp::Persona => ConfigProp::Persona { varias: true },
        TipoProp::Relacion => {
            ConfigProp::relacion(IdBase::new(texto(o, "destino").unwrap()), true, true, None)
        }
        TipoProp::Formula => ConfigProp::Formula {
            fuente: "doble".into(),
        },
        TipoProp::Resumen => ConfigProp::Resumen {
            relacion: IdProp::new("rel"),
            propiedad: Some(IdProp::new("dnum")),
            funcion: FuncionResumen::Suma,
            filtro: None,
        },
        TipoProp::Id => ConfigProp::id("P-", 3),
        _ => ConfigProp::Ninguna,
    };
    let id = texto(o, "id").unwrap();
    Propiedad {
        borrada: si(o, "borrada").then_some(1),
        ..Propiedad::nueva(IdProp::new(&id), &id, tipo, cfg, Orden::new(letra(i)))
    }
}

fn base(id: IdBase, propiedades: Vec<Propiedad>) -> Base {
    Base {
        id: id.clone(),
        nombre: "Prueba".into(),
        icono: None,
        chat: format!("chat-{id}"),
        propiedades,
        vistas: Vec::new(),
        plantillas: Vec::new(),
        reglas: Vec::new(),
        dentro_de: None,
        permisos: Permisos::default(),
        fuente: None,
        resto: Vec::new(),
        resto_cabecera: None,
        formato: FORMATO_ACTUAL,
        descripcion: None,
        en_papelera: None,
    }
}

fn fila(
    id: &str,
    b: &IdBase,
    valores: BTreeMap<IdProp, Valor>,
    creado: i64,
    creado_por: Option<&str>,
) -> Fila {
    let mut meta = MetaFila::simple(creado, creado, creado_por, creado_por, &format!("chat-{b}"));
    meta.aparato_creador = "AP01".into();
    Fila::nueva(IdFila::new(id), b.clone(), valores, Vec::new(), meta)
}

fn vista(filtro: Filtro) -> Vista {
    Vista {
        id: IdVista::new("v1"),
        nombre: "Prueba".into(),
        tipo: TipoVista::Tabla,
        orden: Orden::new("V"),
        filtro: Some(filtro),
        ordenes: Vec::new(),
        agrupar: None,
        subagrupar: None,
        visibles: Vec::new(),
        calculos: BTreeMap::new(),
        opciones: OpcionesVista::tabla(),
        plantilla_por_defecto: None,
        manual: BTreeMap::new(),
        borrada: None,
        resto: None,
    }
}

fn dato_de(o: &Objeto) -> Dato {
    let (k, v) = o.iter().next().unwrap();
    match k.as_str() {
        "num" => Dato::Num(Decimal::leer(&v.contenido().unwrap()).unwrap()),
        "texto" => Dato::Txt(v.contenido().unwrap()),
        "si" => Dato::Logico(matches!(v, Json::Logico(true))),
        "fecha" => match valor_fecha_de(v.como_objeto().unwrap()).unwrap() {
            Valor::Fecha { inicio, fin } => Dato::Fecha { inicio, fin },
            _ => unreachable!(),
        },
        "error" => Dato::Error(ErrorDeFormula {
            codigo: v.contenido().unwrap(),
            mensaje: String::new(),
            desde: 0,
            hasta: 0,
        }),
        _ => Dato::Vacio,
    }
}

struct Tabla {
    doc: Objeto,
    propiedades: Vec<Propiedad>,
    esquema: Base,
    destino: Arc<Base>,
    filas_destino: Arc<InstantaneaFilas>,
}

impl Tabla {
    fn cargar() -> Tabla {
        let doc = json::leer(ARCHIVO).unwrap().como_objeto().unwrap().clone();
        let propiedades: Vec<Propiedad> = lista(&doc, "propiedades")
            .iter()
            .enumerate()
            .map(|(i, e)| propiedad(e.como_objeto().unwrap(), i))
            .collect();
        let d = doc.get("destino").and_then(Json::como_objeto).unwrap();
        let destino_id = IdBase::new(texto(d, "id").unwrap());
        let ps: Vec<Propiedad> = lista(d, "propiedades")
            .iter()
            .enumerate()
            .map(|(i, e)| propiedad(e.como_objeto().unwrap(), i))
            .collect();
        let filas: Vec<Fila> = lista(d, "filas")
            .iter()
            .enumerate()
            .map(|(i, e)| {
                let o = e.como_objeto().unwrap();
                let vals = o
                    .get("valores")
                    .and_then(Json::como_objeto)
                    .unwrap()
                    .iter()
                    .map(|(k, v)| {
                        let p = ps.iter().find(|p| p.id.as_str() == k).unwrap();
                        (p.id.clone(), valor_de(p.tipo, v).unwrap())
                    })
                    .collect();
                fila(&texto(o, "id").unwrap(), &destino_id, vals, i as i64, None)
            })
            .collect();
        let filas_destino = Arc::new(InstantaneaFilas::de(destino_id.clone(), filas, 0));
        let destino = Arc::new(base(destino_id, ps));
        let esquema = base(IdBase::new("baseprueba"), propiedades.clone());
        Tabla {
            doc,
            propiedades,
            esquema,
            destino,
            filas_destino,
        }
    }

    fn casos(&self) -> Vec<&Objeto> {
        lista(&self.doc, "casos")
            .iter()
            .map(|c| c.como_objeto().unwrap())
            .collect()
    }

    fn ejecutar(
        &self,
        motor: &MotorDeConsultasColumnar,
        c: &Objeto,
        fuentes: &mut Vec<String>,
    ) -> bool {
        let mut ctx_j = self
            .doc
            .get("contexto")
            .and_then(Json::como_objeto)
            .unwrap()
            .clone();
        if let Some(Json::Objeto(o)) = c.get("ctx") {
            ctx_j.extend(o.clone());
        }
        let p = IdProp::new(texto(c, "p").unwrap());
        let a = texto(c, "a").map(IdProp::new);
        let mut valores = BTreeMap::new();
        if let Some(v) = c.get("v") {
            let donde = a.clone().unwrap_or_else(|| p.clone());
            let prop = self.propiedades.iter().find(|x| x.id == donde).unwrap();
            valores.insert(donde, valor_de(prop.tipo, v).unwrap());
        }
        let creado = texto(c, "creado").map_or(0, |t| t.parse().unwrap());
        let creado_por = texto(c, "creadoPor");
        let f = fila(
            "f0001",
            &self.esquema.id,
            valores,
            creado,
            creado_por.as_deref(),
        );
        let datos = InstantaneaFilas::de(self.esquema.id.clone(), vec![f], 0);
        let dato = c
            .get("dato")
            .and_then(Json::como_objeto)
            .map_or(Dato::Vacio, dato_de);
        let op = Operador::de_nombre(&texto(c, "op").unwrap()).unwrap();
        let cond = Filtro::Condicion {
            ruta: RutaProp {
                prop: p,
                atraves: a,
            },
            op,
            valor: c.get("o").map(|o| operando_de(o).unwrap()),
        };
        let filtro = Filtro::Grupo {
            todas: true,
            hijos: vec![cond],
        };
        let ahora = Ahora::leer(&format!(
            "{}[{}]",
            texto(&ctx_j, "ahora").unwrap(),
            texto(&ctx_j, "zona").unwrap()
        ))
        .unwrap();
        let (did, filas) = (self.destino.id.clone(), self.filas_destino.clone());
        let (did2, destino) = (did.clone(), self.destino.clone());
        let mut ctx = Contexto::new(
            ahora,
            Arc::new(move |b| (b == &did).then(|| filas.clone())),
            Arc::new(move |b| (b == &did2).then(|| destino.clone())),
        );
        ctx.yo = lista(&ctx_j, "yo")
            .iter()
            .filter_map(Json::contenido)
            .collect::<BTreeSet<_>>();
        ctx.esta_fila = texto(&ctx_j, "estaFila").map(IdFila::new);
        ctx.semana_empieza = 1;
        let ev = Arc::new(EvaluadorFijo {
            dato,
            fuentes: Mutex::new(Vec::new()),
        });
        let m = MotorDeConsultasColumnar {
            formateador: motor.formateador.clone(),
            formulas: ev.clone(),
            tipo_de_archivo: motor.tipo_de_archivo.clone(),
            bytes_de: motor.bytes_de.clone(),
            rapido: motor.rapido,
        };
        let consulta = Consulta {
            base: self.esquema.clone(),
            vista: vista(filtro),
            filtro_extra: None,
            busqueda: None,
        };
        let r = m.ejecutar(&consulta, &datos, &ctx);
        fuentes.extend(ev.fuentes.lock().unwrap().drain(..));
        r.coinciden == 1
    }

    fn comprobar(&self, motor: MotorDeConsultasColumnar) {
        let mut fallos = Vec::new();
        let casos = self.casos();
        let mut fuentes = Vec::new();
        for c in &casos {
            let esperado = si(c, "r");
            let obtenido = self.ejecutar(&motor, c, &mut fuentes);
            if obtenido != esperado {
                fallos.push(format!(
                    "n={} esperado={esperado} obtenido={obtenido} · {}",
                    texto(c, "n").unwrap(),
                    json::escribir_objeto(c)
                ));
            }
        }
        assert!(
            fallos.is_empty(),
            "fallos ({} de {}):\n{}",
            fallos.len(),
            casos.len(),
            fallos
                .iter()
                .take(40)
                .cloned()
                .collect::<Vec<_>>()
                .join("\n")
        );
        // Las formulas se piden con su fuente y los resumenes con `id_prop`.
        assert!(fuentes.iter().any(|f| f == "doble"));
        assert!(fuentes.iter().any(|f| f == "id_prop(\"res\")"));
    }
}

#[test]
fn hay_1347_casos_y_cubren_todos_los_operadores_y_tipos() {
    let t = Tabla::cargar();
    let casos = t.casos();
    assert_eq!(1347, casos.len());
    let ops: BTreeSet<Operador> = casos
        .iter()
        .map(|c| Operador::de_nombre(&texto(c, "op").unwrap()).unwrap())
        .collect();
    let faltan: Vec<_> = Operador::TODOS
        .iter()
        .filter(|o| !ops.contains(o))
        .collect();
    assert!(faltan.is_empty(), "operadores sin casos: {faltan:?}");
    let tipos: BTreeSet<TipoProp> = casos
        .iter()
        .filter_map(|c| {
            let p = texto(c, "p").unwrap();
            t.propiedades
                .iter()
                .find(|x| x.id.as_str() == p)
                .map(|x| x.tipo)
        })
        .collect();
    let sin: Vec<_> = TipoProp::TODOS
        .iter()
        .filter(|x| !tipos.contains(x) && **x != TipoProp::EditadoPor)
        .collect();
    assert!(sin.is_empty(), "tipos sin casos: {sin:?}");
}

#[test]
fn la_tabla_de_verdad_se_cumple_por_la_ruta_rapida() {
    Tabla::cargar().comprobar(MotorDeConsultasColumnar::default());
}

#[test]
fn la_tabla_de_verdad_se_cumple_por_la_ruta_generica() {
    Tabla::cargar().comprobar(MotorDeConsultasColumnar::default().sin_ruta_rapida());
}
