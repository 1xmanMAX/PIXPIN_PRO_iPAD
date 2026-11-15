//! **Lo de las pruebas**: fotos escritas a mano (las de Android), un
//! navegador de mentira que contesta los guiones como el WebView2 (la foto,
//! en una cadena JSON) y apunta cada acción, y el viaje entero de «un billete
//! de avión para mañana a las 5:40» con un Jev grabado.

use std::cell::RefCell;
use std::collections::HashMap;
use std::sync::Arc;

use serde_json::{Value, json};

use crate::acciones::Fachada;
use crate::instantanea::{Elemento, Instantanea};

/// La tienda de Android (`instantanea_tienda.json`).
pub const TIENDA: &str = r#"{"u":"https://www.pccomponentes.com/tarjetas-graficas","ti":"Tarjetas gráficas | PcComponentes","h":["Tarjetas gráficas","Filtros"],
 "tx":"Tarjetas gráficas. 245 productos. Ordenar por relevancia. Gigabyte RTX 4070 Super 12GB 619,90 €. ASUS RTX 4060 8GB 329,00 €.",
 "e":[
  {"i":0,"r":"campo","n":"Buscar","t":"search","nm":"query","f":0},
  {"i":1,"r":"boton","n":"Buscar","t":"submit","f":0},
  {"i":2,"r":"enlace","n":"Gigabyte RTX 4070 Super 12GB","h":"https://www.pccomponentes.com/gigabyte-rtx-4070-super"},
  {"i":3,"r":"enlace","n":"ASUS RTX 4060 8GB","h":"https://www.pccomponentes.com/asus-rtx-4060"},
  {"i":4,"r":"lista","n":"Ordenar","o":["Relevancia","Precio: menor a mayor","Precio: mayor a menor"],"v":"Relevancia"},
  {"i":5,"r":"casilla","n":"Solo en stock","t":"checkbox","c":true},
  {"i":6,"r":"campo","n":"Contraseña","t":"password","s":true,"v":"secreta123","f":1},
  {"i":7,"r":"campo","n":"Correo","t":"email","v":"ana@ejemplo.com","f":1,"q":true},
  {"i":8,"r":"boton","n":"Iniciar sesión","t":"submit","f":1},
  {"i":9,"r":"enlace","n":"Descargar la app","h":"https://www.pccomponentes.com/app.apk"}
 ],
 "fo":[{"f":0,"n":"buscador","a":"www.pccomponentes.com","m":"get","b":true},{"f":1,"n":"login","a":"www.pccomponentes.com","m":"post","b":false}],
 "cap":false,"mas":false,"y":0.25}"#;

/// Las fichas de Android (`FichasDeLaPaginaTest`).
pub const FICHAS: &str = r#"{"u":"https://www.iberia.com/vuelos","ti":"Vuelos","e":[
  {"i":4,"r":"enlace","n":"Ofertas","h":"https://www.iberia.com/ofertas","g":"menu"},
  {"i":21,"r":"boton","n":"Seleccionar","cx":"IB3166 Madrid 17:40 → Barcelona 18:55 89,90 €"},
  {"i":30,"r":"enlace","n":"Aviso legal","g":"pie","h":"https://www.iberia.com/legal"},
  {"i":31,"r":"boton","n":"Raro","g":"cualquiera"}],
  "it":[{"n":"IB3166","tx":"IB3166 Madrid 17:40 → Barcelona 18:55 89,90 €","i":21},{"n":"","tx":"Desde €59 a las 7:10","i":22}]}"#;

/// La página de resultados de DuckDuckGo (la HTML), como la ve la foto.
pub const BUSCADOR: &str = r#"{"u":"https://html.duckduckgo.com/html/?q=vuelos","ti":"vuelos at DuckDuckGo","e":[
  {"i":0,"r":"campo","n":"Buscar","t":"text","nm":"q","f":0},
  {"i":1,"r":"enlace","n":"Vuelos baratos Madrid Barcelona - Foro","h":"https://duckduckgo.com/l/?uddg=https%3A%2F%2Fwww.forovuelos.com%2Fmad-bcn&rut=x","cx":"opiniones"},
  {"i":2,"r":"enlace","n":"Iberia | Vuelos Madrid Barcelona","h":"https://duckduckgo.com/l/?uddg=https%3A%2F%2Fwww.iberia.com%2F&rut=y","cx":"Reserva tu vuelo"},
  {"i":3,"r":"enlace","n":"Ajustes","h":"https://duckduckgo.com/settings"}],
  "fo":[{"f":0,"n":"","a":"html.duckduckgo.com","m":"post","b":true}]}"#;

pub const PORTADA: &str = "https://www.iberia.com/";
pub const VUELOS: &str = "https://www.iberia.com/vuelos/mad-bcn";

/// Un elemento para una foto («i», «r», «n» y lo demás).
pub fn el(i: i64, r: &str, n: &str, mas: Value) -> Value {
    let mut o = json!({"i": i, "r": r, "n": n});
    if let (Some(o), Value::Object(m)) = (o.as_object_mut(), mas) {
        o.extend(m);
    }
    o
}

pub fn form(f: i64, busqueda: bool, metodo: &str) -> Value {
    json!({"f": f, "n": if busqueda { "buscador" } else { "formulario" }, "a": "", "m": metodo, "b": busqueda})
}

pub fn ficha(n: &str, tx: &str, i: i64) -> Value {
    json!({"n": n, "tx": tx, "i": i})
}

/// El elemento 1 de una foto con solo `e`.
pub fn de_un_elemento(e: Value) -> Elemento {
    let id = e["i"].as_i64().unwrap_or(1);
    Instantanea::de_json(&json!({"u": "https://a.com/", "e": [e]}).to_string())
        .unwrap()
        .elemento(id)
        .unwrap()
        .clone()
}

/// Un campo con ese nombre y lo demás.
pub fn campo(n: &str, mas: Value) -> Elemento {
    de_un_elemento(el(1, "campo", n, mas))
}

/// Una página: su foto (sin «u») y a dónde lleva pulsar cada elemento.
#[derive(Default, Clone)]
pub struct PaginaFalsa {
    pub titulo: String,
    pub elementos: Vec<Value>,
    pub formularios: Vec<Value>,
    pub al_pulsar: HashMap<i64, String>,
    pub captcha: bool,
    pub texto: String,
    pub articulos: Vec<Value>,
    /// Una foto entera en vez de la armada (la del buscador).
    pub foto: Option<&'static str>,
}

#[derive(Default)]
struct EstadoFalso {
    url: Option<String>,
    abiertas: Vec<String>,
    hechas: Vec<String>,
    escrito: HashMap<i64, String>,
    atras: Vec<String>,
}

/// **El navegador de mentira.** Una clave que acaba en `*` vale para todo lo
/// que empiece así.
pub struct Falso {
    paginas: Vec<(String, PaginaFalsa)>,
    e: RefCell<EstadoFalso>,
}

impl Falso {
    pub fn nuevo(paginas: Vec<(&str, PaginaFalsa)>) -> Falso {
        Falso {
            paginas: paginas
                .into_iter()
                .map(|(k, p)| (k.to_string(), p))
                .collect(),
            e: RefCell::new(EstadoFalso::default()),
        }
    }

    pub fn hechas(&self) -> Vec<String> {
        self.e.borrow().hechas.clone()
    }

    pub fn abiertas(&self) -> Vec<String> {
        self.e.borrow().abiertas.clone()
    }

    fn pagina(&self) -> Option<PaginaFalsa> {
        let u = self.e.borrow().url.clone()?;
        self.paginas
            .iter()
            .find(|(k, _)| match k.strip_suffix('*') {
                Some(pre) => u.starts_with(pre),
                None => *k == u,
            })
            .map(|(_, p)| p.clone())
    }

    /// La aerolínea de Android: el buscador, la portada y los vuelos.
    pub fn aerolinea() -> Falso {
        Falso::nuevo(vec![
            (
                "https://html.duckduckgo.com/*",
                PaginaFalsa {
                    foto: Some(BUSCADOR),
                    ..Default::default()
                },
            ),
            (
                PORTADA,
                PaginaFalsa {
                    titulo: "Iberia: vuelos baratos".into(),
                    elementos: vec![
                        el(0, "campo", "Origen", json!({"f": 0})),
                        el(1, "campo", "Destino", json!({"f": 0})),
                        el(2, "campo", "Ida", json!({"t": "date", "f": 0})),
                        el(3, "boton", "Buscar vuelos", json!({"t": "submit", "f": 0})),
                        el(
                            4,
                            "enlace",
                            "Ofertas",
                            json!({"h": format!("{PORTADA}ofertas"), "g": "menu"}),
                        ),
                        el(
                            5,
                            "campo",
                            "Contraseña",
                            json!({"t": "password", "s": true}),
                        ),
                    ],
                    formularios: vec![form(0, true, "get")],
                    al_pulsar: HashMap::from([(3, VUELOS.to_string())]),
                    ..Default::default()
                },
            ),
            (
                VUELOS,
                PaginaFalsa {
                    titulo: "Vuelos Madrid - Barcelona".into(),
                    elementos: vec![
                        el(20, "boton", "Seleccionar", json!({})),
                        el(21, "boton", "Seleccionar", json!({})),
                        el(22, "boton", "Seleccionar", json!({})),
                    ],
                    texto: "3 vuelos el 15 nov.".into(),
                    articulos: vec![
                        ficha("IB1001", "IB1001 Madrid 07:10 → Barcelona 08:25 59 €", 20),
                        ficha(
                            "IB3166",
                            "IB3166 Madrid 17:40 → Barcelona 18:55 89,90 €",
                            21,
                        ),
                        ficha("IB2010", "IB2010 Madrid 20:15 → Barcelona 21:30 75 €", 22),
                    ],
                    ..Default::default()
                },
            ),
        ])
    }

    fn ok(si: bool, err: Option<&str>) -> String {
        let mut o = json!({"ok": si});
        if let Some(e) = err {
            o["err"] = json!(e);
        }
        Value::String(o.to_string()).to_string()
    }
}

impl Fachada for Falso {
    fn url(&self) -> Option<String> {
        self.e.borrow().url.clone()
    }

    fn abrir(&self, url: &str) -> Result<(), String> {
        let mut e = self.e.borrow_mut();
        if let Some(u) = e.url.take() {
            e.atras.push(u);
        }
        e.url = Some(url.to_string());
        e.abiertas.push(url.to_string());
        e.escrito.clear();
        Ok(())
    }

    fn guion(&self, js: &str) -> Option<String> {
        let p = self.pagina()?;
        if js.contains("window.__pindesk = {") {
            if let Some(f) = p.foto {
                return Some(Value::String(f.to_string()).to_string());
            }
            let e = self.e.borrow();
            let elementos: Vec<Value> = p
                .elementos
                .iter()
                .map(|x| {
                    let mut x = x.clone();
                    if let Some(v) = x["i"].as_i64().and_then(|i| e.escrito.get(&i)) {
                        x["v"] = json!(v);
                    }
                    x
                })
                .collect();
            let o = json!({"u": e.url, "ti": p.titulo, "tx": p.texto, "e": elementos,
                "fo": p.formularios, "it": p.articulos, "cap": p.captcha});
            // Como `ExecuteScript`: la cadena devuelta, en JSON.
            return Some(Value::String(o.to_string()).to_string());
        }
        // Una accion: los argumentos, al final («…})(3, "pulsar", "")»).
        let (_, args) = js.rsplit_once("})(")?;
        let args: Value = serde_json::from_str(&format!("[{}]", args.strip_suffix(')')?)).ok()?;
        let id = args[0].as_i64()?;
        let op = args[1].as_str()?.to_string();
        let arg = args[2].as_str()?.to_string();
        self.e.borrow_mut().hechas.push(if arg.is_empty() {
            format!("{op} {id}")
        } else {
            format!("{op} {id} {arg}")
        });
        if op != "desplazar" && !p.elementos.iter().any(|x| x["i"].as_i64() == Some(id)) {
            return Some(Falso::ok(false, Some("sin-elemento")));
        }
        match op.as_str() {
            "escribir" => {
                self.e.borrow_mut().escrito.insert(id, arg);
            }
            "pulsar" | "enviar" => {
                if let Some(u) = p.al_pulsar.get(&id) {
                    let _ = self.abrir(u);
                }
            }
            _ => {}
        }
        Some(Falso::ok(true, None))
    }

    fn esperar_tras_accion(&self) {}

    fn atras(&self) -> bool {
        let mut e = self.e.borrow_mut();
        match e.atras.pop() {
            Some(u) => {
                e.url = Some(u);
                true
            }
            None => false,
        }
    }

    fn captura(&self) -> Option<Vec<u8>> {
        Some(vec![1, 2, 3])
    }
}

// ---------------------------------------------------------------------------
// Jev grabado

/// Una respuesta grabada con estos Nouls y Choices.
pub fn respuesta(nouls: &[(&str, f64)], choices: &[(&str, &[(&str, f64)])]) -> String {
    let mut a = serde_json::Map::new();
    for (n, p) in nouls {
        a.insert(n.to_string(), json!({"type": "noul", "noul": p}));
    }
    for (n, ops) in choices {
        let probs: serde_json::Map<String, Value> =
            ops.iter().map(|(k, p)| (k.to_string(), json!(p))).collect();
        let elegida = ops
            .iter()
            .max_by(|a, b| a.1.total_cmp(&b.1))
            .map(|x| x.0)
            .unwrap_or("");
        a.insert(
            n.to_string(),
            json!({"type": "choice", "choice": elegida, "confidence": 0.6, "probabilities": probs}),
        );
    }
    json!({"model": "jev-1.14.0", "answers": a, "usage": {"input_tokens": 180, "output_tokens": 9}})
        .to_string()
}

/// Un cliente de Jev con estas respuestas, y su grabado para mirar.
pub fn jev(
    respuestas: Vec<String>,
) -> (
    pindesk_typesafe::Cliente,
    Arc<pindesk_typesafe::transporte::Grabado>,
) {
    use pindesk_typesafe::transporte::Grabado;
    let g = Arc::new(Grabado::nuevo(
        respuestas.iter().map(|r| Grabado::ok(r)).collect(),
    ));
    let c = pindesk_typesafe::Cliente::con_transporte("ts-clave-de-prueba", g.clone())
        .con_cache_propio();
    (c, g)
}

mod viaje {
    //! **«Claude ordena, Jev ejecuta»** (Android `ViaRapidaTest`): el
    //! billete de «mañana a las 5:40». La orden (los argumentos de
    //! `navegar_web`) con la fecha de hoy; Jev rellena el formulario, pulsa
    //! «Buscar» y ve que la página ya responde; el código ordena los vuelos
    //! por la hora pedida. Si Jev duda, un paso de Claude y Jev sigue; un
    //! captcha, al usuario.

    use std::cell::Cell;

    use super::*;
    use crate::acciones::Acciones;
    use crate::encargo::Encargo;
    use crate::navegante::{Entorno, Motivo, Sesion, navegar};

    fn ahora() -> pindesk_frase::fechas::Momento {
        pindesk_frase::fechas::Momento {
            dia: pindesk_frase::fechas::dias_de(2026, 11, 14),
            minuto: 10 * 60 + 32,
        }
    }

    const OBJETIVO: &str =
        "búscame un billete de avión de Madrid a Barcelona para mañana a las 5:40";

    fn encargo() -> Encargo {
        let orden = json!({"consulta": "vuelos Madrid Barcelona 15 noviembre", "sitios": ["iberia.com"],
            "datos": [{"clave": "origen", "etiqueta": "Origen", "valor": "Madrid"},
                      {"clave": "destino", "etiqueta": "Destino", "valor": "Barcelona"},
                      {"clave": "fecha", "etiqueta": "Fecha de ida", "valor": "15/11/2026"}],
            "fecha": "2026-11-15", "hora": "17:40", "respuesta": "vuelos con hora de salida y precio",
            "condiciones": ["sale a las 17:40 (o 05:40)"]});
        Encargo::leer(OBJETIVO, &orden, &Encargo::de_reglas(OBJETIVO, ahora()))
    }

    fn portada_rellena() -> String {
        respuesta(
            &[
                ("captcha", 0.01),
                ("muro", 0.03),
                ("logrado", 0.04),
                ("hay_paso", 0.9),
                ("hay_origen", 0.97),
                ("hay_destino", 0.96),
                ("hay_fecha", 0.9),
            ],
            &[
                ("paso", &[("e3", 0.8), ("e4", 0.2)]),
                ("campo_origen", &[("e0", 0.92), ("e1", 0.06), ("e2", 0.02)]),
                ("campo_destino", &[("e0", 0.05), ("e1", 0.93), ("e2", 0.02)]),
                ("campo_fecha", &[("e0", 0.01), ("e1", 0.02), ("e2", 0.97)]),
            ],
        )
    }

    fn vuelos_a_la_vista() -> String {
        respuesta(
            &[
                ("captcha", 0.01),
                ("muro", 0.02),
                ("logrado", 0.94),
                ("hay_paso", 0.6),
            ],
            &[
                ("paso", &[("e20", 0.2), ("e21", 0.6), ("e22", 0.2)]),
                ("mejor", &[("a0", 0.1), ("a1", 0.8), ("a2", 0.1)]),
            ],
        )
    }

    struct Banco {
        nav: Falso,
        reloj: Cell<u64>,
        preguntas: RefCell<Vec<String>>,
        burbujas: RefCell<Vec<String>>,
    }

    impl Banco {
        fn nuevo() -> Banco {
            Banco {
                nav: Falso::aerolinea(),
                reloj: Cell::new(0),
                preguntas: RefCell::default(),
                burbujas: RefCell::default(),
            }
        }
    }

    fn correr(
        b: &Banco,
        ses: &mut Sesion,
        seguir: bool,
        jev: &pindesk_typesafe::Cliente,
    ) -> crate::navegante::Resultado {
        let no = |q: &str| {
            b.preguntas.borrow_mut().push(q.to_string());
            false
        };
        let ok = |u: &str| Ok(u.to_string());
        let mut a = Acciones::nuevas(&b.nav, &no, &ok);
        let ent = Entorno {
            jev: Some(jev),
            al_paso: &|t| b.burbujas.borrow_mut().push(t.to_string()),
            parar: &|| false,
            reloj: &|| {
                b.reloj.set(b.reloj.get() + 300);
                b.reloj.get()
            },
        };
        navegar(ses, seguir, &mut a, &ent)
    }

    #[test]
    fn el_billete_de_manana_a_las_540_en_pocos_pasos() {
        let b = Banco::nuevo();
        let (cliente, grabado) = jev(vec![
            portada_rellena(),
            // Ya rellena: «Buscar vuelos».
            respuesta(
                &[
                    ("captcha", 0.01),
                    ("muro", 0.03),
                    ("logrado", 0.05),
                    ("hay_paso", 0.93),
                ],
                &[("paso", &[("e3", 0.88), ("e4", 0.12)])],
            ),
            vuelos_a_la_vista(),
        ]);
        let mut ses = Sesion {
            encargo: encargo(),
            ..Default::default()
        };
        let r = correr(&b, &mut ses, false, &cliente);
        assert_eq!(r.motivo, Motivo::Listo, "{}", r.texto);
        // Abrió la web del encargo desde los resultados (no el foro, que
        // salía primero), Jev rellenó (la fecha en su forma) y pulsó Buscar.
        let abiertas = b.nav.abiertas();
        assert!(abiertas[0].starts_with("https://html.duckduckgo.com/html/?q=vuelos+Madrid"));
        assert_eq!(&abiertas[1..], &[PORTADA.to_string(), VUELOS.to_string()]);
        assert_eq!(
            b.nav.hechas(),
            vec![
                "escribir 0 Madrid",
                "escribir 1 Barcelona",
                "escribir 2 2026-11-15",
                "pulsar 3"
            ]
        );
        // Una petición por página (tres), con las preguntas juntas.
        assert_eq!(grabado.llamadas(), 3);
        assert_eq!(r.pasos_de_jev, 3);
        let pedidos = grabado.pedidos.lock().unwrap();
        let primera: Value = serde_json::from_slice(&pedidos[0].cuerpo).unwrap();
        let q = primera["questions"].as_object().unwrap();
        let mut nombres: Vec<&str> = q.keys().map(String::as_str).collect();
        nombres.sort_unstable();
        assert_eq!(
            nombres,
            vec![
                "campo_destino",
                "campo_fecha",
                "campo_origen",
                "captcha",
                "hay_destino",
                "hay_fecha",
                "hay_origen",
                "hay_paso",
                "logrado",
                "muro",
                "paso"
            ]
        );
        let opciones: Vec<&str> = q["paso"]["criteria"]
            .as_object()
            .unwrap()
            .keys()
            .map(String::as_str)
            .collect();
        assert_eq!(
            opciones,
            vec!["e3", "e4"],
            "los del contenido primero, el menú al final"
        );
        // Caso negativo: la contraseña no es un campo donde poner datos.
        assert!(
            !q["campo_origen"]["criteria"]
                .as_object()
                .unwrap()
                .contains_key("e5")
        );
        // Para Claude: el vuelo de las 17:40 primero (ordenado en código).
        let fichas = r.texto.split("Las mejores fichas").nth(1).unwrap();
        assert!(
            fichas
                .lines()
                .nth(1)
                .unwrap()
                .starts_with("- a1 «IB3166» 17:40 · 18:55 · 89,90 €"),
            "{fichas}"
        );
        assert!(
            r.tiempos
                .iter()
                .filter(|(q, _)| q.starts_with("Jev"))
                .count()
                == 3,
            "{:?}",
            r.tiempos
        );
        assert!(r.en_corto().ends_with("3 pasos de Jev"), "{}", r.en_corto());
        assert!(
            b.preguntas.borrow().is_empty(),
            "nada delicado que preguntar"
        );
        assert!(
            b.burbujas
                .borrow()
                .iter()
                .any(|t| t.starts_with("Jev · Rellenando 3 campos…")),
            "{:?}",
            b.burbujas.borrow()
        );
    }

    #[test]
    fn si_jev_duda_un_paso_de_claude_y_jev_sigue() {
        let b = Banco::nuevo();
        let (cliente, grabado) = jev(vec![
            // Dos opciones casi empatadas.
            respuesta(
                &[
                    ("captcha", 0.01),
                    ("muro", 0.03),
                    ("logrado", 0.04),
                    ("hay_paso", 0.55),
                ],
                &[("paso", &[("e3", 0.45), ("e4", 0.55)])],
            ),
            vuelos_a_la_vista(),
        ]);
        let mut ses = Sesion {
            encargo: Encargo {
                datos: Vec::new(),
                ..encargo()
            },
            ..Default::default()
        };
        let r = correr(&b, &mut ses, false, &cliente);
        assert_eq!(r.motivo, Motivo::Duda);
        assert!(
            r.texto.contains("Jev duda del siguiente paso") && r.texto.contains("seguir=true"),
            "{}",
            r.texto
        );
        assert!(r.texto.contains("[3] botón «Buscar vuelos»"), "{}", r.texto);
        // Claude pulsa con su herramienta; Jev sigue.
        {
            let si = |_: &str| true;
            let ok = |u: &str| Ok(u.to_string());
            let mut a = Acciones::nuevas(&b.nav, &si, &ok);
            a.pulsar(3).unwrap();
        }
        let r = correr(&b, &mut ses, true, &cliente);
        assert_eq!(r.motivo, Motivo::Listo, "{}", r.texto);
        assert_eq!(grabado.llamadas(), 2);
        assert_eq!(b.nav.hechas(), vec!["pulsar 3"]);
    }

    #[test]
    fn un_captcha_que_ve_jev_se_le_pasa_al_usuario() {
        let b = Banco::nuevo();
        let (cliente, _) = jev(vec![respuesta(
            &[
                ("captcha", 0.93),
                ("muro", 0.1),
                ("logrado", 0.0),
                ("hay_paso", 0.2),
                ("hay_origen", 0.1),
                ("hay_destino", 0.1),
                ("hay_fecha", 0.1),
            ],
            &[
                ("paso", &[("e3", 0.5), ("e4", 0.5)]),
                ("campo_origen", &[("e0", 0.4), ("e1", 0.3), ("e2", 0.3)]),
                ("campo_destino", &[("e0", 0.4), ("e1", 0.3), ("e2", 0.3)]),
                ("campo_fecha", &[("e0", 0.4), ("e1", 0.3), ("e2", 0.3)]),
            ],
        )]);
        let mut ses = Sesion {
            encargo: encargo(),
            ..Default::default()
        };
        let r = correr(&b, &mut ses, false, &cliente);
        assert_eq!(r.motivo, Motivo::Entregado);
        assert!(r.texto.contains("captcha"));
        assert!(b.nav.hechas().is_empty());
    }

    #[test]
    fn si_jev_no_contesta_conduce_claude() {
        let b = Banco::nuevo();
        let (cliente, _) = jev(vec![]);
        let mut ses = Sesion {
            encargo: encargo(),
            ..Default::default()
        };
        let r = correr(&b, &mut ses, false, &cliente);
        assert_eq!(r.motivo, Motivo::Duda);
        assert!(r.texto.contains("Jev no contestó"), "{}", r.texto);
    }
}
