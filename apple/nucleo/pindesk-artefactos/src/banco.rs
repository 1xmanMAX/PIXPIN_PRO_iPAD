//! **El banco de pruebas del agente de verdad** (puerto de
//! `AgenteDeVerdadTest.kt` de Android, commit b0492e8f): pedidos reales al
//! modelo con las herramientas de crear, hechos de verdad (la miniapp
//! abierta, Python corriendo, el PDF impreso), y lo que paso **calificado**.
//!
//! Lo usan la prueba `#[ignore]` de la app (los cuatro [`ESCENARIOS`] de
//! Android, con la clave de una variable de entorno) y «Probar el agente»
//! de Ajustes → Asistente ([`PRUEBA_RAPIDA`], que dice si paso o no). Aqui
//! esta lo que no depende de nada: los pedidos, lo que se espera de cada uno
//! y como se califica y se cuenta.

/// Lo que se espera de un pedido.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Espera {
    /// El turno acabo con una respuesta (sin fallar ni cortarse).
    Termina,
    /// Llamo a esta herramienta y le salio bien al menos una vez.
    Herramienta(&'static str),
    /// Quedo en el chat un archivo con esta extension.
    Archivo(&'static str),
    /// Las miniapps que abrio no dieron errores de JavaScript.
    SinErroresJs,
    /// Al modelo le llego al menos una captura de lo que hizo.
    Captura,
    /// El resultado de esta herramienta dice este texto (lo que imprimio
    /// Python, por ejemplo).
    Dice(&'static str, &'static str),
}

impl Espera {
    /// Un nombre corto y fijo, para el informe y para buscar su texto en la
    /// interfaz (`asistente-probar-agente-c-<id>`).
    pub fn id(self) -> &'static str {
        match self {
            Espera::Termina => "termina",
            Espera::Herramienta(_) => "herramienta",
            Espera::Archivo(_) => "archivo",
            Espera::SinErroresJs => "sin-errores-js",
            Espera::Captura => "captura",
            Espera::Dice(..) => "dice",
        }
    }

    /// Lo que se comprueba, dicho (para el informe en Markdown).
    pub fn dicho(self) -> String {
        match self {
            Espera::Termina => "acaba con una respuesta".into(),
            Espera::Herramienta(h) => format!("usa `{h}`"),
            Espera::Archivo(e) => format!("deja un .{e} en el chat"),
            Espera::SinErroresJs => "la miniapp abre sin errores de JavaScript".into(),
            Espera::Captura => "ve una captura de lo que hizo".into(),
            Espera::Dice(h, t) => format!("`{h}` devuelve «{t}»"),
        }
    }

    /// El dato que lleva (la herramienta, la extension o el texto), para
    /// ponerlo en el texto de la interfaz.
    pub fn dato(self) -> &'static str {
        match self {
            Espera::Herramienta(h) => h,
            Espera::Archivo(e) => e,
            Espera::Dice(_, t) => t,
            _ => "",
        }
    }
}

/// Un pedido del banco.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Escenario {
    pub nombre: &'static str,
    pub pedido: &'static str,
    pub esperas: &'static [Espera],
}

/// **Los cuatro de Android** (`AgenteDeVerdadTest`): una miniapp, un PDF,
/// Python con un grafico y un Excel, y un plano.
pub const ESCENARIOS: [Escenario; 4] = [
    Escenario {
        nombre: "1-miniapp",
        pedido: "Hazme una miniapp para controlar mis gastos del mes: agregar gasto con monto, categoria y fecha, el total, un grafico por categoria y que se guarde. Que se vea muy bien en el celular.",
        esperas: &[
            Espera::Termina,
            Espera::Herramienta(crate::CREAR),
            Espera::Archivo("html"),
            Espera::SinErroresJs,
            Espera::Captura,
        ],
    },
    Escenario {
        nombre: "2-pdf",
        pedido: "Crea un PDF de informe semanal de obra (A4): portada con el nombre «Edificio Las Palmas», avance 42%, una tabla de 6 partidas con metrado y avance, y una seccion de observaciones.",
        esperas: &[Espera::Termina, Espera::Archivo("pdf"), Espera::Captura],
    },
    Escenario {
        nombre: "3-python",
        pedido: "Con Python, haz un grafico de barras del avance programado vs real por semana (8 semanas, inventa datos razonables) y un Excel con esos datos.",
        esperas: &[
            Espera::Termina,
            Espera::Herramienta(crate::PYTHON),
            Espera::Archivo("png"),
            Espera::Archivo("xlsx"),
            Espera::Captura,
        ],
    },
    Escenario {
        nombre: "4-plano",
        pedido: "Dibuja el plano de una casa de 8 x 10 m con 2 dormitorios, sala-comedor, cocina y baño, con muros de 15 cm, puertas y cotas.",
        esperas: &[
            Espera::Termina,
            Espera::Herramienta(crate::PLANO),
            Espera::Archivo("dxf"),
        ],
    },
];

/// **La prueba de «Probar el agente»** (Ajustes → Asistente): corta y
/// barata, pero pasa por todo lo nuevo: crear una miniapp, abrirla en vivo
/// (sus errores y su captura) y correr Python.
pub const PRUEBA_RAPIDA: Escenario = Escenario {
    nombre: "probar-el-agente",
    pedido: "Esto es una prueba de tus herramientas; hazla sin preguntarme nada. 1) Crea la miniapp «contador.html»: un numero grande en el centro y un boton «+1» que lo sube. 2) Con ejecutar_python, imprime la suma de los numeros del 1 al 100. Al acabar, dime en una linea si viste la captura de la miniapp.",
    esperas: &[
        Espera::Termina,
        Espera::Herramienta(crate::CREAR),
        Espera::Archivo("html"),
        Espera::SinErroresJs,
        Espera::Captura,
        Espera::Herramienta(crate::PYTHON),
        Espera::Dice(crate::PYTHON, "5050"),
    ],
};

/// Una herramienta que se llamo, con lo que contesto.
#[derive(Debug, Clone, PartialEq)]
pub struct Llamada {
    pub nombre: String,
    pub ok: bool,
    pub texto: String,
}

/// **Lo que paso** en un pedido.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct Registro {
    pub llamadas: Vec<Llamada>,
    /// Los nombres de los archivos que quedaron en el chat.
    pub archivos: Vec<String>,
    /// Cuantas capturas le llegaron al modelo.
    pub capturas: usize,
    /// La respuesta final, o por que fallo el turno.
    pub fin: Option<Result<String, String>>,
    /// Si el turno se corto (tope de vueltas, o se paro).
    pub cortado: bool,
    /// Los reintentos (llamadas mal hechas que el modelo corrigio).
    pub reintentos: usize,
}

/// **Califica** un pedido: cada espera con si se cumplio.
pub fn calificar(e: &Escenario, r: &Registro) -> Vec<(Espera, bool)> {
    e.esperas
        .iter()
        .map(|&espera| {
            let ok = match espera {
                Espera::Termina => {
                    matches!(&r.fin, Some(Ok(t)) if !t.trim().is_empty()) && !r.cortado
                }
                Espera::Herramienta(h) => r.llamadas.iter().any(|l| l.nombre == h && l.ok),
                Espera::Archivo(ext) => r.archivos.iter().any(|a| crate::extension(a) == ext),
                Espera::SinErroresJs => {
                    let pruebas: Vec<&Llamada> = r
                        .llamadas
                        .iter()
                        .filter(|l| l.ok && l.texto.contains("Al abrirla"))
                        .collect();
                    // La ultima version de la miniapp es la que cuenta.
                    pruebas
                        .last()
                        .is_some_and(|l| l.texto.contains("sin errores de JavaScript"))
                }
                Espera::Captura => r.capturas > 0,
                Espera::Dice(h, t) => r
                    .llamadas
                    .iter()
                    .any(|l| l.nombre == h && l.ok && l.texto.contains(t)),
            };
            (espera, ok)
        })
        .collect()
}

/// Si paso todo.
pub fn paso(notas: &[(Espera, bool)]) -> bool {
    !notas.is_empty() && notas.iter().all(|(_, ok)| *ok)
}

/// Lo primero que fallo, si algo fallo.
pub fn primer_fallo(notas: &[(Espera, bool)]) -> Option<Espera> {
    notas.iter().find(|(_, ok)| !ok).map(|(e, _)| *e)
}

/// **El informe en Markdown** de un pedido (como el de Android: lo que hizo
/// paso a paso, la respuesta final, los archivos y la nota).
pub fn informe(e: &Escenario, r: &Registro, segundos: u64) -> String {
    let notas = calificar(e, r);
    let mut s = format!(
        "## {} ({segundos} s) {}\n> {}\n\n",
        e.nombre,
        if paso(&notas) { "✅" } else { "❌" },
        e.pedido
    );
    for l in &r.llamadas {
        let corto: String = l
            .texto
            .lines()
            .take(4)
            .collect::<Vec<_>>()
            .join(" ⏎ ")
            .chars()
            .take(400)
            .collect();
        s.push_str(&format!(
            "- 🛠️ `{}`\n  - {} {corto}\n",
            l.nombre,
            if l.ok { "✅" } else { "❌" }
        ));
    }
    s.push('\n');
    match &r.fin {
        Some(Ok(t)) => s.push_str(&format!(
            "**Respuesta final** ({} herramientas, {} reintentos, {} capturas{}):\n\n{t}\n\n",
            r.llamadas.iter().filter(|l| l.ok).count(),
            r.reintentos,
            r.capturas,
            if r.cortado { ", CORTADO" } else { "" }
        )),
        Some(Err(m)) => s.push_str(&format!("**FALLÓ**: {m}\n\n")),
        None => s.push_str("**Sin terminar**\n\n"),
    }
    s.push_str(&format!(
        "**Archivos**: {}\n\n",
        if r.archivos.is_empty() {
            "ninguno".to_string()
        } else {
            r.archivos.join(", ")
        }
    ));
    for (espera, ok) in &notas {
        s.push_str(&format!(
            "- {} {}\n",
            if *ok { "✅" } else { "❌" },
            espera.dicho()
        ));
    }
    s.push('\n');
    s
}

#[cfg(test)]
mod pruebas {
    use super::*;

    fn bien() -> Registro {
        Registro {
            llamadas: vec![
                Llamada {
                    nombre: crate::CREAR.into(),
                    ok: true,
                    texto: "Creado «contador.html»… Revision: bien.\nAl abrirla hubo errores de JavaScript (arreglalos):\n- línea 3: x".into(),
                },
                Llamada {
                    nombre: crate::EDITAR.into(),
                    ok: true,
                    texto: "Cambiado… \nAl abrirla: sin errores de JavaScript. Va adjunta una captura".into(),
                },
                Llamada {
                    nombre: crate::PYTHON.into(),
                    ok: true,
                    texto: "Lo que imprimio:\n5050\nNo guardo ningun archivo".into(),
                },
            ],
            archivos: vec!["contador.html".into()],
            capturas: 2,
            fin: Some(Ok("Hecho: vi la captura.".into())),
            cortado: false,
            reintentos: 0,
        }
    }

    #[test]
    fn la_prueba_rapida_pasa_cuando_todo_sale() {
        let notas = calificar(&PRUEBA_RAPIDA, &bien());
        assert!(paso(&notas), "{notas:?}");
        assert_eq!(primer_fallo(&notas), None);
        let md = informe(&PRUEBA_RAPIDA, &bien(), 12);
        assert!(md.starts_with("## probar-el-agente (12 s) ✅"), "{md}");
        assert!(
            md.contains("- ✅ `ejecutar_python` devuelve «5050»"),
            "{md}"
        );
    }

    #[test]
    fn y_dice_lo_primero_que_fallo() {
        let mut r = bien();
        r.llamadas.retain(|l| l.nombre != crate::EDITAR);
        let notas = calificar(&PRUEBA_RAPIDA, &r);
        assert_eq!(primer_fallo(&notas), Some(Espera::SinErroresJs));
        let mut r = bien();
        r.fin = Some(Err("sin clave".into()));
        assert_eq!(
            primer_fallo(&calificar(&PRUEBA_RAPIDA, &r)),
            Some(Espera::Termina)
        );
        assert!(informe(&PRUEBA_RAPIDA, &r, 1).contains("**FALLÓ**: sin clave"));
        let mut r = bien();
        r.llamadas[2].texto = "Lo que imprimio:\n5049".into();
        assert_eq!(
            primer_fallo(&calificar(&PRUEBA_RAPIDA, &r)),
            Some(Espera::Dice(crate::PYTHON, "5050"))
        );
    }

    #[test]
    fn los_escenarios_de_android_piden_lo_suyo() {
        assert_eq!(ESCENARIOS.len(), 4);
        for e in ESCENARIOS.iter().chain([&PRUEBA_RAPIDA]) {
            assert!(e.esperas.contains(&Espera::Termina), "{}", e.nombre);
            for espera in e.esperas {
                if let Espera::Herramienta(h) | Espera::Dice(h, _) = espera {
                    assert!(crate::es_artefacto(h), "{h}");
                }
            }
        }
        assert!(!paso(&[]));
    }
}
