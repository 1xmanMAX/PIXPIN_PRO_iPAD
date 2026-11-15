//! **Al colgar la llamada con IA** (`AlColgarLaLlamada.kt`, Android
//! `0add7e95`; el usuario: «solo manda al asistente lo que de verdad le
//! pedi»):
//!
//! 1. **Solo se manda lo pedido** ([`decidir`]): si el usuario pidio hacer
//!    algo, **un** pedido al modelo fuerte con la lista de lo que hay que
//!    hacer ([`pedido`]); si solo pregunto, nada. La decision es **prudente**
//!    ([`hay_peticiones`]): palabras de pedido del usuario o que la IA lo
//!    diera por pedido («lo apunto»); el modelo barato solo dice que hay que
//!    hacer ([`ANALISIS`], [`leer_analisis`]), no si se manda.
//! 2. **Lo que aprende de como le gustan las llamadas** ([`Preferencias`]),
//!    en la memoria del asistente que viaja a sus aparatos (`llamadas.md`).

/// Un turno de la conversacion (del usuario o de la IA).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Dicho {
    pub del_usuario: bool,
    pub texto: String,
}

impl Dicho {
    pub fn yo(t: &str) -> Dicho {
        Dicho {
            del_usuario: true,
            texto: t.into(),
        }
    }
    pub fn ia(t: &str) -> Dicho {
        Dicho {
            del_usuario: false,
            texto: t.into(),
        }
    }
}

/// «1:15»
pub fn duracion(segundos: u64) -> String {
    format!("{}:{:02}", segundos / 60, segundos % 60)
}

/// Pedidos sin duda, esten donde esten (ya sin tildes).
const PEDIDOS: &[&str] = &[
    "anademe",
    "anadele",
    "anadelo",
    "anadela",
    "anadelas",
    "anadelos",
    "agregame",
    "agregalo",
    "agregala",
    "apuntame",
    "apuntalo",
    "apuntala",
    "apuntalas",
    "apuntalos",
    "anotame",
    "anotalo",
    "anotala",
    "recuerdame",
    "recuerdale",
    "recuerdamelo",
    "pon",
    "ponme",
    "ponle",
    "ponlo",
    "ponla",
    "ponlas",
    "ponlos",
    "haz",
    "hazme",
    "mandale",
    "mandame",
    "mandalo",
    "mandala",
    "mandaselo",
    "enviale",
    "enviame",
    "envialo",
    "enviala",
    "escribele",
    "escribeme",
    "creame",
    "creale",
    "marcala",
    "marcalo",
    "marcalas",
    "marcalos",
    "tachala",
    "tachalo",
    "borrala",
    "borralo",
    "borralas",
    "borralos",
    "quitala",
    "quitalo",
    "quitalas",
    "quitalos",
    "eliminala",
    "eliminalo",
    "muevela",
    "muevelo",
    "muevelas",
    "muevelos",
    "cambiala",
    "cambialo",
    "cambiale",
    "pasala",
    "pasalo",
    "programame",
    "programala",
    "programalo",
    "llamame",
    "avisame",
    "cancelala",
    "cancelalo",
    "guardame",
    "guardalo",
    "guardala",
    "preparame",
    "renombrala",
    "renombralo",
    "compartelo",
    "compartela",
    "reservame",
    "agendame",
    "agendalo",
    "agendala",
    "pospon",
    "posponla",
    "posponlo",
    "retrasala",
    "retrasalo",
    "adelantala",
    "adelantalo",
];

/// Imperativos que tambien son otra cosa: solo al empezar o tras «y»…
const PEDIDOS_AL_EMPEZAR: &[&str] = &[
    "anade", "agrega", "apunta", "anota", "manda", "envia", "escribe", "crea", "marca", "tacha",
    "borra", "quita", "elimina", "mueve", "cambia", "programa", "cancela", "guarda", "prepara",
    "renombra", "comparte", "reserva", "agenda", "retrasa", "adelanta", "recuerda", "llama",
    "avisa", "sube", "organiza",
];

const ANTES_DEL_PEDIDO: &[&str] = &[
    "y", "tambien", "porfa", "porfavor", "oye", "vale", "bueno", "entonces", "ahora", "luego",
    "si", "ademas", "venga", "pues", "favor",
];

/// «¿me apuntas…?»
const ME_VERBO: &[&str] = &[
    "apuntas",
    "anades",
    "agregas",
    "pones",
    "mandas",
    "envias",
    "creas",
    "marcas",
    "cambias",
    "mueves",
    "quitas",
    "borras",
    "llamas",
    "avisas",
    "escribes",
    "guardas",
    "anotas",
    "programas",
];

/// «puedes añadir…», «quiero que me llames…»: lo que va detras.
const VERBO_DE_PEDIDO: &[&str] = &[
    "anadir",
    "agregar",
    "apuntar",
    "anotar",
    "poner",
    "ponerme",
    "mandar",
    "mandarle",
    "enviar",
    "enviarle",
    "escribir",
    "escribirle",
    "crear",
    "marcar",
    "tachar",
    "borrar",
    "quitar",
    "eliminar",
    "mover",
    "cambiar",
    "programar",
    "llamar",
    "llamarme",
    "avisar",
    "avisarme",
    "guardar",
    "cancelar",
    "anades",
    "apuntes",
    "pongas",
    "mandes",
    "envies",
    "escribas",
    "crees",
    "marques",
    "borres",
    "quites",
    "muevas",
    "cambies",
    "llames",
    "avises",
    "guardes",
    "canceles",
    "anotes",
];

/// «ya compré…»: hecha.
const YA_HECHO: &[&str] = &[
    "hice", "compre", "termine", "acabe", "pague", "mande", "envie", "llame", "entregue", "recogi",
    "lei",
];

fn esta(lista: &[&str], w: &str) -> bool {
    lista.contains(&w)
}

/// Si una frase del usuario pide hacer algo.
pub fn es_peticion(frase: &str) -> bool {
    let p = super::palabras(frase);
    if p.is_empty() {
        return false;
    }
    if p.iter().any(|w| esta(PEDIDOS, w)) {
        return true;
    }
    for (i, w) in p.iter().enumerate() {
        if esta(PEDIDOS_AL_EMPEZAR, w) && (i == 0 || esta(ANTES_DEL_PEDIDO, &p[i - 1])) {
            return true;
        }
    }
    let par = |i: usize, a: &str, b: &str| {
        p.get(i).is_some_and(|x| x == a) && p.get(i + 1).is_some_and(|x| x == b)
    };
    for i in 0..p.len() {
        // «me apuntas…»
        if p[i] == "me" && p.get(i + 1).is_some_and(|w| esta(ME_VERBO, w)) {
            return true;
        }
        // «puedes / podrias / quiero que / … <verbo>»
        let gatillo = if p[i] == "puedes" || p[i] == "podrias" {
            Some(i + 1)
        } else if ["quiero", "necesito", "quisiera"].contains(&p[i].as_str())
            && p.get(i + 1).is_some_and(|x| x == "que")
        {
            Some(i + 2)
        } else if par(i, "me", "gustaria") && p.get(i + 2).is_some_and(|x| x == "que") {
            Some(i + 3)
        } else {
            None
        };
        if let Some(desde) = gatillo
            && p[desde.min(p.len())..]
                .iter()
                .any(|w| esta(VERBO_DE_PEDIDO, w))
        {
            return true;
        }
        // «recuerda que», «recuerda me»
        if p[i] == "recuerda" && p.get(i + 1).is_some_and(|x| x == "que" || x == "me") {
            return true;
        }
        // «vuelve a llamar», «vuelveme a llamar»
        if (p[i] == "vuelve" || p[i] == "vuelveme") && par(i + 1, "a", "llamar") {
            return true;
        }
        // «ya (lo) compré», «ya he hecho»
        if p[i] == "ya" {
            let mut j = i + 1;
            if p.get(j)
                .is_some_and(|x| ["lo", "la", "los", "las"].contains(&x.as_str()))
            {
                j += 1;
            }
            if p.get(j).is_some_and(|x| esta(YA_HECHO, x)) || par(j, "he", "hecho") {
                return true;
            }
        }
    }
    false
}

/// Lo que dice la IA cuando da algo por pedido.
fn lo_da_por_pedido(texto: &str) -> bool {
    let p = super::palabras(texto);
    let objeto = ["lo", "la", "los", "las"];
    p.iter().enumerate().any(|(i, w)| {
        w == "apuntado"
            || (objeto.contains(&w.as_str()) && p.get(i + 1).is_some_and(|x| x == "apunto"))
            || (w == "queda" && p.get(i + 1).is_some_and(|x| x == "pedido"))
            || (w == "lo"
                && p.get(i + 1).is_some_and(|x| x == "dejo")
                && p.get(i + 2)
                    .is_some_and(|x| x == "pedido" || x == "apuntado"))
    })
}

/// Las frases del usuario que piden algo.
pub fn peticiones_oidas(turnos: &[Dicho]) -> Vec<String> {
    turnos
        .iter()
        .filter(|t| t.del_usuario && es_peticion(&t.texto))
        .map(|t| t.texto.clone())
        .collect()
}

/// **Si en la llamada se pidio hacer algo**: alguna frase del usuario lo
/// pide, o la IA lo dio por pedido contestando a algo que dijo.
pub fn hay_peticiones(turnos: &[Dicho]) -> bool {
    if !peticiones_oidas(turnos).is_empty() {
        return true;
    }
    let mut oyo_algo = false;
    for t in turnos {
        if t.del_usuario {
            oyo_algo = true;
        } else if oyo_algo && lo_da_por_pedido(&t.texto) {
            return true;
        }
    }
    false
}

/// Lo que contesto el modelo barato.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Analisis {
    pub acciones: Vec<String>,
    pub preferencias: Vec<String>,
}

/// **Las instrucciones del modelo barato** (sin herramientas, en JSON).
pub const ANALISIS: &str = "Analizas la transcripcion de una llamada de telefono entre el usuario y PinDesk, su asistente. Contesta SOLO con un objeto JSON, sin nada mas:\n{\"acciones\": [\"...\"], \"preferencias\": [\"...\"]}\n\nacciones: cada cosa que el usuario pidio que se HAGA (anadir, marcar como hecha, cambiar, mover o borrar tareas; mandar o escribir algo; recordar; programar; volver a llamar...), una por elemento, concreta y completa (que, cuando, en que lista o a quien), en espanol, como un encargo. Si dijo que algo ya lo hizo, la accion es marcarlo como hecho. No pongas lo que solo pregunto ni lo que rechazo. Si no pidio nada, [].\npreferencias: hasta 3 cosas DURADERAS sobre como le gusta que le llames o que le importa (por ejemplo: «Quiere oir primero las tareas mas atrasadas», «Prefiere respuestas muy cortas», «Le importa sobre todo lo de la universidad»). Nada puntual de hoy. Si no hay nada nuevo, [].";

/// Las instrucciones con lo que ya se sabe.
pub fn instrucciones_del_analisis(sabidas: &[String]) -> String {
    let mut s = ANALISIS.to_string();
    if !sabidas.is_empty() {
        s.push_str("\n\nLo que ya se sabe (no lo repitas; si algo lo contradice, pon lo nuevo):\n");
        for p in sabidas {
            s.push_str(&format!("- {p}\n"));
        }
    }
    s
}

/// La conversacion para el modelo barato («Usuario: …», «PinDesk: …»).
pub fn conversacion(turnos: &[Dicho]) -> String {
    let t = turnos
        .iter()
        .map(|t| {
            format!(
                "{}{}",
                if t.del_usuario {
                    "Usuario: "
                } else {
                    "PinDesk: "
                },
                t.texto
            )
        })
        .collect::<Vec<_>>()
        .join("\n");
    t.chars().take(12_000).collect()
}

/// Lo que contesto el modelo barato; `None` si no trae un JSON que se
/// entienda.
pub fn leer_analisis(texto: &str) -> Option<Analisis> {
    let a = texto.find('{')?;
    let b = texto.rfind('}')?;
    if b <= a {
        return None;
    }
    let v: serde_json::Value = serde_json::from_str(&texto[a..=b]).ok()?;
    let v = v.as_object()?;
    let lista = |k: &str| -> Vec<String> {
        v.get(k)
            .and_then(|x| x.as_array())
            .map(|a| {
                a.iter()
                    .filter_map(|x| x.as_str())
                    .map(|x| x.trim().to_string())
                    .filter(|x| !x.is_empty())
                    .collect()
            })
            .unwrap_or_default()
    };
    let mut acciones = lista("acciones");
    acciones.truncate(20);
    let mut preferencias = lista("preferencias");
    preferencias.truncate(5);
    Some(Analisis {
        acciones,
        preferencias,
    })
}

/// **Que se manda**: `None` si nada (solo preguntas); si no, lo que hay que
/// hacer.
pub fn decidir(turnos: &[Dicho], analisis: Option<&Analisis>) -> Option<Vec<String>> {
    if !hay_peticiones(turnos) {
        return None;
    }
    if let Some(a) = analisis
        && !a.acciones.is_empty()
    {
        return Some(a.acciones.clone());
    }
    let oidas = peticiones_oidas(turnos);
    if !oidas.is_empty() {
        return Some(oidas);
    }
    Some(
        turnos
            .iter()
            .filter(|t| t.del_usuario)
            .map(|t| t.texto.clone())
            .collect(),
    )
}

/// **El pedido para el modelo fuerte**, en el chat «Asistente»: lo que hay
/// que hacer y lo que dijo el usuario tal cual (lo de la IA no va).
pub fn pedido(nombre: &str, segundos: u64, acciones: &[String], turnos: &[Dicho]) -> String {
    let mut s = format!(
        "📞 Llamada «{nombre}» ({}): esto es lo que te pedí por teléfono.\n\n",
        duracion(segundos)
    );
    for (i, a) in acciones.iter().enumerate() {
        s.push_str(&format!("{}. {a}\n", i + 1));
    }
    let dicho = turnos
        .iter()
        .filter(|t| t.del_usuario)
        .map(|t| t.texto.as_str())
        .collect::<Vec<_>>()
        .join(" / ");
    let dicho: String = dicho.chars().take(1_500).collect();
    s.push_str(&format!(
        "\nLo que dije, tal cual (del reconocedor de voz, puede tener errores): «{dicho}»\n\n"
    ));
    s.push_str(
        "Hazlo ahora con tus herramientas. Si algo no quedó claro, no lo adivines: hazlo solo si es seguro y dime qué falta. \
         Al acabar, resume en pocas líneas qué hiciste.",
    );
    s
}

/// **Lo que la llamada aprende de como le gusta al usuario que le llame**:
/// unas pocas lineas en `llamadas.md` de la memoria del asistente (viaja a
/// sus aparatos; se ve y se puede editar desde el chat «Asistente»).
pub struct Preferencias;

impl Preferencias {
    pub const FICHERO: &'static str = "llamadas.md";
    pub const MAXIMO: usize = 8;
    pub const LARGO: usize = 160;
    const CABECERA: &'static str = "# Cómo le gustan las llamadas";

    /// Las lineas guardadas («- …»), en orden.
    pub fn leer(texto: Option<&str>) -> Vec<String> {
        texto
            .unwrap_or_default()
            .lines()
            .map(str::trim)
            .filter_map(|l| l.strip_prefix("- "))
            .map(|l| l.trim().to_string())
            .filter(|l| !l.is_empty())
            .collect()
    }

    fn secreta(t: &str) -> bool {
        const SECRETOS: [&str; 10] = [
            "contrasena",
            "password",
            "passwd",
            "clave",
            "claves",
            "token",
            "pin",
            "secreto",
            "cvv",
            "iban",
        ];
        super::palabras(t)
            .iter()
            .any(|w| SECRETOS.contains(&w.as_str()))
    }

    fn repetida(a: &str, b: &str) -> bool {
        let (pa, pb) = (super::palabras(a), super::palabras(b));
        if pa == pb {
            return true;
        }
        let comunes = pa.iter().filter(|w| pb.contains(w)).count();
        let mayor = pa.len().max(pb.len()).max(1);
        comunes * 100 / mayor >= 85
    }

    /// **Junta** lo nuevo con lo de antes: lo nuevo primero, sin secretos,
    /// sin repetidas, cortas y como mucho [`MAXIMO`](Self::MAXIMO).
    pub fn fusionar(antes: &[String], nuevas: &[String]) -> Vec<String> {
        let mut salida: Vec<String> = Vec::new();
        for p0 in nuevas.iter().chain(antes) {
            let limpio = p0.split_whitespace().collect::<Vec<_>>().join(" ");
            let mut p: String = limpio.chars().take(Self::LARGO).collect();
            if let Some(c) = p.chars().next() {
                p = c.to_uppercase().collect::<String>() + &p[c.len_utf8()..];
            }
            if p.is_empty() || Self::secreta(&p) || salida.iter().any(|s| Self::repetida(s, &p)) {
                continue;
            }
            salida.push(p);
            if salida.len() >= Self::MAXIMO {
                break;
            }
        }
        salida
    }

    pub fn texto(lista: &[String]) -> String {
        let mut s = format!(
            "{}\n\nLo apunta la llamada con IA al colgar, para la próxima. Se puede cambiar o borrar.\n\n",
            Self::CABECERA
        );
        for p in lista {
            s.push_str(&format!("- {p}\n"));
        }
        s
    }
}

#[cfg(test)]
mod pruebas {
    //! Las de `AlColgarLaLlamadaTest.kt` que no necesitan el modelo.
    use super::*;

    #[test]
    fn solo_preguntas_no_se_manda_nada() {
        let turnos = [
            Dicho::ia("Toca comprar el cargador y tienes vencido llamar al banco. ¿Hacemos algo?"),
            Dicho::yo("qué me falta de la lista de la compra"),
            Dicho::ia("Déjame mirar. Te faltan leche y pan."),
            Dicho::yo("y qué tengo mañana"),
            Dicho::ia("Mañana tienes Geometría a las ocho."),
            Dicho::yo("cuándo cambia la hora"),
            Dicho::ia("El último domingo de octubre."),
            Dicho::yo("vale gracias adiós"),
            Dicho::ia("Hasta luego."),
        ];
        assert!(!hay_peticiones(&turnos));
        let a = Analisis {
            acciones: vec!["Inventado por el modelo".into()],
            preferencias: vec![],
        };
        assert_eq!(decidir(&turnos, Some(&a)), None);
    }

    #[test]
    fn los_pedidos_se_mandan() {
        for f in [
            "recuérdame llamar a mamá a las seis",
            "añade comprar pan a la lista de la compra",
            "mándale a Laura el informe",
            "¿me apuntas pagar la luz para mañana?",
            "ya compré el cargador",
            "pon la cita del dentista el jueves",
            "y marca lo del banco como hecho",
            "puedes mover la reunión al viernes",
            "quiero que me vuelvas a llamar en una hora",
            "vuelve a llamar a las cinco",
        ] {
            assert!(es_peticion(f), "{f}");
        }
        for f in [
            "qué me falta de la compra",
            "qué marca es el cargador",
            "cuándo cambia la hora",
            "qué hice ayer",
            "cuántas tareas tengo",
            "qué añadí ayer",
            "no nada más gracias",
            "qué me dijo Laura",
        ] {
            assert!(!es_peticion(f), "{f}");
        }
    }

    #[test]
    fn si_la_ia_lo_dio_por_pedido_tambien_se_manda() {
        let turnos = [
            Dicho::ia("¿Hacemos algo?"),
            Dicho::yo("lo del cargador para mañana a las diez"),
            Dicho::ia("Vale, lo apunto para mañana a las diez. ¿Correcto?"),
            Dicho::yo("sí"),
        ];
        assert!(hay_peticiones(&turnos));
        assert_eq!(
            decidir(&turnos, None).unwrap(),
            ["lo del cargador para mañana a las diez", "sí"]
        );
        assert!(!hay_peticiones(&[
            Dicho::ia("Tienes apuntado llamar al banco."),
            Dicho::yo("qué más")
        ]));
    }

    #[test]
    fn con_el_modelo_va_su_lista_de_acciones() {
        let turnos = [Dicho::yo(
            "apúntame pagar la luz mañana y ya compré el cargador",
        )];
        let a = leer_analisis(
            "Aquí va:\n```json\n{\"acciones\": [\"Añadir «pagar la luz» para mañana en Inbox\", \"Marcar «comprar el cargador» como hecha\"], \"preferencias\": [\"Quiere oír primero lo más atrasado\"]}\n```",
        )
        .unwrap();
        assert_eq!(a.acciones.len(), 2);
        assert_eq!(a.preferencias, ["Quiere oír primero lo más atrasado"]);
        assert_eq!(decidir(&turnos, Some(&a)).unwrap(), a.acciones);
        assert_eq!(
            decidir(&turnos, Some(&Analisis::default())).unwrap(),
            [turnos[0].texto.clone()]
        );
        assert_eq!(leer_analisis("no sé"), None);
    }

    #[test]
    fn el_analisis_lleva_lo_que_ya_sabe() {
        let s = instrucciones_del_analisis(&["Prefiere respuestas muy cortas".into()]);
        assert!(s.contains("Prefiere respuestas muy cortas"));
        let c = conversacion(&[Dicho::ia("¿Qué hacemos?"), Dicho::yo("dime lo más antiguo")]);
        assert!(c.contains("Usuario: dime lo más antiguo"));
    }

    #[test]
    fn el_pedido_es_corto() {
        let p = pedido(
            "Comprar el cargador",
            75,
            &["Añadir pan a la compra".into()],
            &[Dicho::ia("¿Algo?"), Dicho::yo("añade pan")],
        );
        assert!(p.starts_with("📞 Llamada «Comprar el cargador» (1:15)"));
        assert!(p.contains("1. Añadir pan a la compra"));
        assert!(p.contains("«añade pan»"));
        assert!(!p.contains("¿Algo?"));
    }

    #[test]
    fn las_preferencias_se_juntan_sin_repetir_y_con_tope() {
        let antes = vec![
            "Prefiere respuestas muy cortas".to_string(),
            "Le importa sobre todo la universidad".to_string(),
        ];
        let juntas = Preferencias::fusionar(
            &antes,
            &[
                "Quiere oír primero las tareas más atrasadas".into(),
                "prefiere respuestas muy cortas.".into(),
            ],
        );
        assert_eq!(
            juntas,
            [
                "Quiere oír primero las tareas más atrasadas",
                "Prefiere respuestas muy cortas.",
                "Le importa sobre todo la universidad"
            ]
        );
        let muchas: Vec<String> = (1..=20)
            .map(|i| format!("Preferencia distinta número {i} sobre {}", "x".repeat(i)))
            .collect();
        assert_eq!(
            Preferencias::fusionar(&[], &muchas).len(),
            Preferencias::MAXIMO
        );
        assert!(Preferencias::fusionar(&[], &["Su contraseña es hunter2".into()]).is_empty());
        assert_eq!(
            Preferencias::leer(Some(&Preferencias::texto(&juntas))),
            juntas
        );
    }
}
