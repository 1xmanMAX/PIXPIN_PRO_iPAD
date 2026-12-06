//! **El aspecto de la tarjeta de un recordatorio** (Android `e1d5905a`,
//! `EstiloDeTarjeta`, el usuario: «que no se funda con el entorno»): un
//! degradado propio segun el tema de la tarea, un fondo de emojis del tema en
//! baja opacidad y la urgencia a la vista (urgente, en rojo con ❗/🚨). Sin
//! ventanas (los colores en `0xAARRGGBB`): lo prueban sus pruebas, tambien
//! que el texto blanco se lea sobre cada color de cada degradado (contraste
//! WCAG ≥ 4,5:1). Quien la pinta es `tarjeta_de_aviso` de PinDesk.

use crate::fechas::normalizar;
use crate::tarea;

/// La urgencia de la tarjeta: la de la tarea y, ademas, la baja («sin prisa»).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Urgencia {
    Baja,
    Normal,
    Urgente,
    MuyUrgente,
}

impl Urgencia {
    pub const TODAS: [Urgencia; 4] = [
        Urgencia::Baja,
        Urgencia::Normal,
        Urgencia::Urgente,
        Urgencia::MuyUrgente,
    ];
}

/// **De que va la tarea**, por sus palabras, su lista o sus etiquetas.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Tema {
    Estudio,
    Obra,
    Pago,
    Medico,
    Reunion,
    Compras,
    Deporte,
    Viaje,
    Casa,
    Trabajo,
    General,
}

impl Tema {
    pub const TODOS: [Tema; 11] = [
        Tema::Estudio,
        Tema::Obra,
        Tema::Pago,
        Tema::Medico,
        Tema::Reunion,
        Tema::Compras,
        Tema::Deporte,
        Tema::Viaje,
        Tema::Casa,
        Tema::Trabajo,
        Tema::General,
    ];

    pub fn emojis(self) -> &'static [&'static str] {
        match self {
            Tema::Estudio => &["📚", "✏️", "🎓", "📖"],
            Tema::Obra => &["🏗️", "🧱", "🔨", "👷"],
            Tema::Pago => &["💸", "💳", "🧾", "💰"],
            Tema::Medico => &["🩺", "💊", "🏥", "🦷"],
            Tema::Reunion => &["👥", "📅", "💬", "🤝"],
            Tema::Compras => &["🛒", "🛍️", "🥦", "🧺"],
            Tema::Deporte => &["🏃", "⚽", "🏋️", "🚴"],
            Tema::Viaje => &["✈️", "🧳", "🗺️", "🚆"],
            Tema::Casa => &["🏠", "🧹", "🧺", "🍳"],
            Tema::Trabajo => &["💼", "📊", "🖥️", "📎"],
            Tema::General => &["⭐", "📝", "🔔", "✨"],
        }
    }

    pub fn palabras(self) -> &'static [&'static str] {
        match self {
            Tema::Estudio => &[
                "estudiar",
                "estudio",
                "examen",
                "examenes",
                "clase",
                "clases",
                "deberes",
                "repasar",
                "leer",
                "lectura",
                "tesis",
                "universidad",
                "curso",
                "practica",
                "exposicion",
                "study",
                "exam",
                "homework",
                "class",
            ],
            Tema::Obra => &[
                "obra",
                "obras",
                "construccion",
                "cemento",
                "hormigon",
                "concreto",
                "ladrillo",
                "planos",
                "plano",
                "replanteo",
                "albanil",
                "encofrado",
                "vaciado",
                "metrado",
                "topografia",
                "site",
                "construction",
            ],
            Tema::Pago => &[
                "pagar",
                "pago",
                "pagos",
                "factura",
                "facturas",
                "banco",
                "recibo",
                "transferencia",
                "alquiler",
                "renta",
                "impuesto",
                "impuestos",
                "deuda",
                "cuota",
                "tarjeta",
                "sunat",
                "pay",
                "bill",
                "rent",
            ],
            Tema::Medico => &[
                "medico",
                "doctor",
                "doctora",
                "dentista",
                "pastilla",
                "pastillas",
                "medicina",
                "medicamento",
                "hospital",
                "clinica",
                "farmacia",
                "vacuna",
                "analisis",
                "consulta",
                "terapia",
                "salud",
                "doctor's",
                "pill",
                "dentist",
            ],
            Tema::Reunion => &[
                "reunion",
                "reuniones",
                "junta",
                "videollamada",
                "entrevista",
                "meet",
                "zoom",
                "teams",
                "cita",
                "llamada",
                "llamar",
                "comite",
                "meeting",
                "call",
            ],
            Tema::Compras => &[
                "comprar",
                "compra",
                "compras",
                "super",
                "supermercado",
                "mercado",
                "tienda",
                "pan",
                "leche",
                "buy",
                "shopping",
                "groceries",
            ],
            Tema::Deporte => &[
                "gimnasio",
                "gym",
                "correr",
                "entrenar",
                "entrenamiento",
                "futbol",
                "yoga",
                "nadar",
                "bici",
                "partido",
                "run",
                "workout",
            ],
            Tema::Viaje => &[
                "vuelo",
                "viaje",
                "viajar",
                "aeropuerto",
                "maleta",
                "tren",
                "hotel",
                "pasaje",
                "bus",
                "reserva",
                "flight",
                "trip",
                "travel",
            ],
            Tema::Casa => &[
                "limpiar", "casa", "lavar", "cocinar", "basura", "ropa", "planchar", "regar",
                "plantas", "hogar", "clean", "cook", "laundry",
            ],
            Tema::Trabajo => &[
                "trabajo",
                "informe",
                "reporte",
                "proyecto",
                "enviar",
                "correo",
                "email",
                "cliente",
                "entregar",
                "presentacion",
                "oficina",
                "propuesta",
                "work",
                "report",
                "send",
            ],
            Tema::General => &[],
        }
    }
}

/// Un degradado: sus colores (`0xAARRGGBB`), de arriba a la izquierda a
/// abajo a la derecha.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Degradado(pub Vec<u32>);

/// Lo que pinta la tarjeta.
#[derive(Debug, Clone, PartialEq)]
pub struct Estilo {
    pub tema: Tema,
    pub urgencia: Urgencia,
    pub degradado: Degradado,
    /// Los emojis del fondo, en orden (se repiten en rejilla).
    pub emojis: Vec<&'static str>,
    /// La opacidad de los emojis del fondo.
    pub opacidad_de_emojis: f32,
    /// El texto: siempre blanco sobre colores oscuros, con sombra.
    pub tinta: u32,
    /// El borde, para que se separe de lo que haya debajo.
    pub borde: u32,
}

pub const BLANCO: u32 = 0xFFFF_FFFF;

/// Las palabras que bajan la urgencia («sin prisa»). `🔽` es la «baja» de
/// Obsidian Tasks.
const BAJA: [&str; 8] = [
    "sin prisa",
    "cuando pueda",
    "cuando puedas",
    "baja prioridad",
    "prioridad baja",
    "algun dia",
    "no urgente",
    "low priority",
];

/// **Los degradados**, claro y oscuro, por tema; los de la urgencia mandan.
fn claro(t: Tema) -> [u32; 3] {
    match t {
        Tema::Estudio => [0xFF283593, 0xFF4527A0, 0xFF1565C0],
        Tema::Obra => [0xFF8D4A0B, 0xFFA0522D, 0xFF5D4037],
        Tema::Pago => [0xFF1B5E20, 0xFF2E7D32, 0xFF00695C],
        Tema::Medico => [0xFF006978, 0xFF00796B, 0xFF01579B],
        Tema::Reunion => [0xFF6A1B9A, 0xFF8E24AA, 0xFF4527A0],
        Tema::Compras => [0xFFAD1457, 0xFFC2185B, 0xFF6A1B9A],
        Tema::Deporte => [0xFFBF360C, 0xFFB8400F, 0xFF6D4C41],
        Tema::Viaje => [0xFF01579B, 0xFF0267A8, 0xFF006064],
        Tema::Casa => [0xFF4E6B1F, 0xFF467328, 0xFF33691E],
        Tema::Trabajo => [0xFF37474F, 0xFF455A64, 0xFF263238],
        Tema::General => [0xFF3F51B5, 0xFF4F5BB0, 0xFF7B1FA2],
    }
}

fn oscuro(t: Tema) -> [u32; 3] {
    match t {
        Tema::Estudio => [0xFF1A237E, 0xFF311B92, 0xFF0D47A1],
        Tema::Obra => [0xFF5D2E06, 0xFF6D3A1E, 0xFF3E2723],
        Tema::Pago => [0xFF0B3D12, 0xFF1B5E20, 0xFF004D40],
        Tema::Medico => [0xFF004D57, 0xFF00544A, 0xFF013A6B],
        Tema::Reunion => [0xFF4A148C, 0xFF5E1675, 0xFF311B92],
        Tema::Compras => [0xFF7B0E3E, 0xFF880E4F, 0xFF4A148C],
        Tema::Deporte => [0xFF8A2708, 0xFF9A2F0A, 0xFF4E342E],
        Tema::Viaje => [0xFF013A6B, 0xFF01579B, 0xFF00444A],
        Tema::Casa => [0xFF33480F, 0xFF3B5E1F, 0xFF1F4012],
        Tema::Trabajo => [0xFF263238, 0xFF2E3B42, 0xFF1A2327],
        Tema::General => [0xFF283593, 0xFF303F9F, 0xFF4A148C],
    }
}

const URGENTE_CLARO: [u32; 3] = [0xFFB71C1C, 0xFFC62828, 0xFFD32F2F];
const URGENTE_OSCURO: [u32; 3] = [0xFF7F0000, 0xFF8E1414, 0xFFB71C1C];
const MUY_URGENTE_CLARO: [u32; 3] = [0xFF8B0000, 0xFFB71C1C, 0xFFC62828];
const MUY_URGENTE_OSCURO: [u32; 3] = [0xFF5C0000, 0xFF7F0000, 0xFF9A1010];
const BAJA_CLARO: [u32; 3] = [0xFF455A64, 0xFF546E7A, 0xFF4E6E6A];
const BAJA_OSCURO: [u32; 3] = [0xFF2E3D44, 0xFF37474F, 0xFF34514D];

/// Todos los degradados que puede llevar una tarjeta (para probarlos).
pub fn todos() -> Vec<Degradado> {
    let mut v: Vec<[u32; 3]> = Tema::TODOS.iter().map(|t| claro(*t)).collect();
    v.extend(Tema::TODOS.iter().map(|t| oscuro(*t)));
    v.extend([
        URGENTE_CLARO,
        URGENTE_OSCURO,
        MUY_URGENTE_CLARO,
        MUY_URGENTE_OSCURO,
        BAJA_CLARO,
        BAJA_OSCURO,
    ]);
    v.into_iter().map(|c| Degradado(c.to_vec())).collect()
}

// ---- De que va y cuanta prisa corre ----------------------------------------

/// Sin tildes ni mayusculas.
pub fn llano(s: &str) -> String {
    normalizar(s)
        .chars()
        .map(|c| match c {
            'â' | 'ä' | 'ã' => 'a',
            'ê' | 'ë' => 'e',
            'î' | 'ï' | 'ì' => 'i',
            'ô' | 'ö' | 'õ' | 'ò' => 'o',
            'û' | 'ù' => 'u',
            'ç' => 'c',
            otro => otro,
        })
        .collect()
}

/// Las palabras de un texto, llanas.
fn palabras(s: &str) -> Vec<String> {
    llano(s)
        .split(|c: char| !(c.is_alphanumeric() || c == '\''))
        .filter(|p| !p.is_empty())
        .map(str::to_string)
        .collect()
}

/// **El tema** de `texto` (y de su `lista` y sus `etiquetas`, que pesan
/// igual): el que mas palabras suyas tenga; a igualdad, el primero.
/// Ninguna: general.
pub fn tema(texto: &str, lista: &str, etiquetas: &[String]) -> Tema {
    let p = palabras(&format!("{texto} {lista} {}", etiquetas.join(" ")));
    if p.is_empty() {
        return Tema::General;
    }
    let mut mejor = (Tema::General, 0usize);
    for t in Tema::TODOS {
        if t == Tema::General {
            continue;
        }
        let n = t
            .palabras()
            .iter()
            .filter(|w| p.iter().any(|x| x == *w))
            .count();
        if n > mejor.1 {
            mejor = (t, n);
        }
    }
    mejor.0
}

/// La urgencia de la tarjeta: la de la tarea, o baja si lo dice («sin
/// prisa», `🔽`).
pub fn urgencia(crudo: &str, de_la_tarea: tarea::Urgencia) -> Urgencia {
    match de_la_tarea {
        tarea::Urgencia::MuyUrgente => Urgencia::MuyUrgente,
        tarea::Urgencia::Urgente => Urgencia::Urgente,
        tarea::Urgencia::Normal => {
            let l = llano(crudo);
            if crudo.contains('🔽') || BAJA.iter().any(|b| l.contains(b)) {
                Urgencia::Baja
            } else {
                Urgencia::Normal
            }
        }
    }
}

/// **El estilo** de una tarjeta. `oscuro`: Windows en modo oscuro.
pub fn estilo(tema: Tema, urgencia: Urgencia, oscuro_: bool) -> Estilo {
    let colores = match urgencia {
        Urgencia::MuyUrgente if oscuro_ => MUY_URGENTE_OSCURO,
        Urgencia::MuyUrgente => MUY_URGENTE_CLARO,
        Urgencia::Urgente if oscuro_ => URGENTE_OSCURO,
        Urgencia::Urgente => URGENTE_CLARO,
        Urgencia::Baja if oscuro_ => BAJA_OSCURO,
        Urgencia::Baja => BAJA_CLARO,
        Urgencia::Normal if oscuro_ => oscuro(tema),
        Urgencia::Normal => claro(tema),
    };
    let de_tema = tema.emojis();
    let emojis: Vec<&'static str> = match urgencia {
        Urgencia::MuyUrgente => ["🚨", "❗"]
            .into_iter()
            .chain(de_tema.iter().take(2).copied())
            .chain(["🚨", "‼️"])
            .collect(),
        Urgencia::Urgente => ["❗"]
            .into_iter()
            .chain(de_tema.iter().take(3).copied())
            .chain(["⏰"])
            .collect(),
        Urgencia::Baja => de_tema.iter().copied().chain(["🌿"]).collect(),
        Urgencia::Normal => de_tema.to_vec(),
    };
    let borde = match urgencia {
        Urgencia::MuyUrgente | Urgencia::Urgente => 0xFFFF_8A80,
        _ => 0x66FF_FFFF,
    };
    Estilo {
        tema,
        urgencia,
        degradado: Degradado(colores.to_vec()),
        emojis,
        opacidad_de_emojis: if urgencia == Urgencia::MuyUrgente {
            0.20
        } else {
            0.16
        },
        tinta: BLANCO,
        borde,
    }
}

// ---- El contraste (WCAG 2.1) ---------------------------------------------

/// La luminancia relativa de un color `0xAARRGGBB`.
pub fn luminancia(argb: u32) -> f64 {
    let canal = |c: u32| {
        let v = f64::from(c & 0xFF) / 255.0;
        if v <= 0.03928 {
            v / 12.92
        } else {
            ((v + 0.055) / 1.055).powf(2.4)
        }
    };
    0.2126 * canal(argb >> 16) + 0.7152 * canal(argb >> 8) + 0.0722 * canal(argb)
}

/// El contraste entre dos colores opacos (de 1 a 21).
pub fn contraste(a: u32, b: u32) -> f64 {
    let (la, lb) = (luminancia(a), luminancia(b));
    (la.max(lb) + 0.05) / (la.min(lb) + 0.05)
}

/// El peor contraste del texto sobre los colores de un degradado.
pub fn peor_contraste(tinta: u32, d: &Degradado) -> f64 {
    d.0.iter()
        .map(|c| contraste(tinta, *c))
        .fold(f64::INFINITY, f64::min)
}

// ---- El tamano de la letra --------------------------------------------------

/// **La letra segun lo largo** (en puntos de 96 ppp): un recado corto,
/// grande; uno larguisimo, mas pequena, y lo que no quepa se desplaza dentro
/// de la tarjeta. Nunca se corta.
pub fn tamano_de_letra(largo: usize) -> f32 {
    match largo {
        0..=60 => 22.0,
        61..=140 => 19.0,
        141..=280 => 17.0,
        _ => 15.0,
    }
}

#[cfg(test)]
mod pruebas {
    //! `EstiloDeTarjetaTest` del movil.
    use super::*;

    #[test]
    fn el_texto_blanco_se_lee_sobre_cada_color_de_cada_degradado() {
        let t = todos();
        assert!(t.len() >= 20);
        for d in &t {
            let c = peor_contraste(BLANCO, d);
            assert!(c >= 4.5, "contraste {c:.2} < 4,5 en {:x?}", d.0);
        }
        for tema in Tema::TODOS {
            for u in Urgencia::TODAS {
                for o in [false, true] {
                    let e = estilo(tema, u, o);
                    assert!(
                        peor_contraste(e.tinta, &e.degradado) >= 4.5,
                        "{tema:?} {u:?} {o}"
                    );
                    assert!(!e.emojis.is_empty());
                    assert!((0.05..=0.3).contains(&e.opacidad_de_emojis));
                }
            }
        }
    }

    #[test]
    fn el_contraste_es_el_de_la_wcag() {
        assert!((contraste(0xFFFFFFFF, 0xFF000000) - 21.0).abs() < 0.01);
        assert!((contraste(0xFF777777, 0xFF777777) - 1.0).abs() < 0.001);
        assert!((contraste(0xFFFFFFFF, 0xFF777777) - 4.48).abs() < 0.02);
    }

    #[test]
    fn el_tema_sale_de_las_palabras_de_la_lista_y_de_las_etiquetas() {
        assert_eq!(
            tema("Repasar para el examen de física", "", &[]),
            Tema::Estudio
        );
        assert_eq!(
            tema("Revisar el vaciado de la losa", "Obra Cayma", &[]),
            Tema::Obra
        );
        assert_eq!(tema("Pagar la factura de la luz", "", &[]), Tema::Pago);
        assert_eq!(tema("Cita con el DENTISTA", "", &[]), Tema::Medico);
        assert_eq!(tema("Reunión con el comité", "", &[]), Tema::Reunion);
        assert_eq!(tema("algo", "", &["supermercado".into()]), Tema::Compras);
        assert_eq!(tema("Mirar lo de mañana", "", &[]), Tema::General);
        assert_eq!(tema("", "", &[]), Tema::General);
    }

    #[test]
    fn la_urgencia_roja_y_la_baja() {
        assert_eq!(
            urgencia("x 🔼", tarea::Urgencia::Urgente),
            Urgencia::Urgente
        );
        assert_eq!(
            urgencia("x", tarea::Urgencia::MuyUrgente),
            Urgencia::MuyUrgente
        );
        assert_eq!(
            urgencia("regar las plantas sin prisa", tarea::Urgencia::Normal),
            Urgencia::Baja
        );
        assert_eq!(
            urgencia("regar las plantas", tarea::Urgencia::Normal),
            Urgencia::Normal
        );
        let u = estilo(Tema::Estudio, Urgencia::Urgente, false);
        let n = estilo(Tema::Estudio, Urgencia::Normal, false);
        assert_ne!(u.degradado, n.degradado);
        // Rojo: el rojo manda en cada color del degradado urgente.
        for c in &u.degradado.0 {
            assert!(((c >> 16) & 0xFF) > ((c >> 8) & 0xFF) * 3);
        }
        assert!(u.emojis.contains(&"❗"));
        assert!(
            estilo(Tema::Pago, Urgencia::MuyUrgente, true)
                .emojis
                .contains(&"🚨")
        );
        assert!(n.emojis.contains(&"📚"));
    }

    #[test]
    fn la_letra_baja_con_lo_largo() {
        assert!(tamano_de_letra(20) > tamano_de_letra(200));
        assert!(tamano_de_letra(2000) >= 14.0);
    }
}
