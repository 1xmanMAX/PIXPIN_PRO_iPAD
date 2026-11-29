//! **Que significa cada codigo de campo, en un solo sitio** (Android 0.256,
//! `ReglasDeCodigos.kt`; el usuario: las reglas de los codigos de los
//! levantamientos para el diseño de veredas y mejoramiento de calles).
//!
//! Todo lo que el visor hace con un codigo (que es, [`Tipo`]; su papel; su
//! simbolo; su color; si une sus puntos en una polilinea; que comprobaciones
//! lleva, `vereda`) sale de aqui: la leyenda (`leyenda`), el dibujo de la
//! planta, el 3D y las lineas ([`lineas`]). Para una regla nueva basta con
//! una [`Regla`] mas en el [`Juego`] (las nuevas van delante y mandan).
//!
//! **Los codigos** (sin mayusculas; un numero detras agrupa un elemento:
//! `CA1`, `CA2`...):
//!
//! | Codigo | Que es | Como se usa |
//! |---|---|---|
//! | `TN` | terreno natural | terreno (TIN) y corte/relleno |
//! | `EJ` | eje del camino actual | terreno; la referencia de la rasante, la progresiva y los lados |
//! | `BC` | borde del camino actual | terreno; el borde de la calzada |
//! | `VE` | vereda existente | terreno; el diseño empalma con ella |
//! | `CA1`... | fachada (pie del muro) | polilinea por numero; ancho de vereda |
//! | `MU1`... | muro o cerco | como `CA` |
//! | `LP1`... | esquinas de un lote vacio | polilinea del limite |
//! | `PU` | puerta (centro del umbral) | ¿enterrada? |
//! | `COI` / `COF` | inicio y fin del porton de cochera | ancho, ¿enterrada?, rampa ≤ 12 % |
//! | `BZ` | buzon (centro de la tapa) | subir o bajar la tapa |
//! | `CAG`, `CDE`, `CLZ` | caja de agua, de desague, de luz | nivelar la tapa |
//! | `PO`, `AR`, `GR`, `SEN` | poste, arbol, grifo, señal | reubicar; paso libre ≥ 0.90 m |
//! | `BM1`... | puntos de control | `BM-01`..., progresiva, lado y distancia al eje |
//! | `EST` | estacion | el triangulo de siempre |
//!
//! Otro codigo es terreno, va en rojo y se avisa. Un archivo sin ninguno de
//! estos codigos se lee por los nombres de siempre (`ARBOL`, `POSTE`, `BUZ`,
//! `MURO`, `EJE`, `SARD`...; ver [`Tipo::genericos`]).

use std::sync::Arc;

use crate::leyenda;
use crate::papel::{self, Papel};
use crate::puntos::Punto;
use crate::texto;

/// Los simbolos que sabe pintar el plano.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Simbolo {
    Triangulo,
    Rombo,
    CirculoCruz,
    Cuadrado,
    Circulo,
    /// Terreno: un punto pequeño.
    Punto,
    /// Un vertice de una polilinea (fachada, muro, lote, eje, borde).
    Vertice,
    /// Un circulo con copa.
    Arbol,
    /// Un punto dentro de un anillo.
    Poste,
    /// Un cuadradito con su letra ([`Tipo::letra`]).
    Caja,
    /// Un circulo con dos bocas.
    Grifo,
    /// Una T.
    Senal,
    /// Un triangulo dentro de un circulo.
    Bm,
    /// Un vano con su arco en la linea de la fachada.
    Puerta,
    /// Un tramo con la marca de la rampa.
    Cochera,
    /// Un codigo que no se conoce: un aspa roja.
    Desconocido,
}

/// El rojo de lo desconocido.
pub const ROJO: u32 = 0xE53935;

/// **Que es un punto por su codigo.**
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum Tipo {
    Terreno,
    Eje,
    Borde,
    Vereda,
    Fachada,
    Muro,
    Lote,
    Puerta,
    CocheraInicio,
    CocheraFin,
    Buzon,
    CajaAgua,
    CajaDesague,
    CajaLuz,
    Poste,
    Arbol,
    Grifo,
    Senal,
    Bm,
    /// La estacion: el triangulo, con el color de la paleta.
    Estacion,
    /// Lo del replanteo de siempre: solo deducido de su nombre.
    Atras,
    Replanteo,
    /// Sin codigo: terreno, sin aviso.
    SinCodigo,
    /// Un codigo que no se conoce: terreno, en rojo y con aviso.
    Desconocido,
}

impl Tipo {
    /// En el orden en que se prueban (el de Android).
    pub const TODOS: [Tipo; 24] = [
        Tipo::Terreno,
        Tipo::Eje,
        Tipo::Borde,
        Tipo::Vereda,
        Tipo::Fachada,
        Tipo::Muro,
        Tipo::Lote,
        Tipo::Puerta,
        Tipo::CocheraInicio,
        Tipo::CocheraFin,
        Tipo::Buzon,
        Tipo::CajaAgua,
        Tipo::CajaDesague,
        Tipo::CajaLuz,
        Tipo::Poste,
        Tipo::Arbol,
        Tipo::Grifo,
        Tipo::Senal,
        Tipo::Bm,
        Tipo::Estacion,
        Tipo::Atras,
        Tipo::Replanteo,
        Tipo::SinCodigo,
        Tipo::Desconocido,
    ];

    /// Su nombre fijo (el de Android: `POSTE`, `CAJA_AGUA`), para guardarlo.
    pub fn id(self) -> &'static str {
        match self {
            Tipo::Terreno => "TERRENO",
            Tipo::Eje => "EJE",
            Tipo::Borde => "BORDE",
            Tipo::Vereda => "VEREDA",
            Tipo::Fachada => "FACHADA",
            Tipo::Muro => "MURO",
            Tipo::Lote => "LOTE",
            Tipo::Puerta => "PUERTA",
            Tipo::CocheraInicio => "COCHERA_INICIO",
            Tipo::CocheraFin => "COCHERA_FIN",
            Tipo::Buzon => "BUZON",
            Tipo::CajaAgua => "CAJA_AGUA",
            Tipo::CajaDesague => "CAJA_DESAGUE",
            Tipo::CajaLuz => "CAJA_LUZ",
            Tipo::Poste => "POSTE",
            Tipo::Arbol => "ARBOL",
            Tipo::Grifo => "GRIFO",
            Tipo::Senal => "SENAL",
            Tipo::Bm => "BM",
            Tipo::Estacion => "ESTACION",
            Tipo::Atras => "ATRAS",
            Tipo::Replanteo => "REPLANTEO",
            Tipo::SinCodigo => "SIN_CODIGO",
            Tipo::Desconocido => "DESCONOCIDO",
        }
    }

    pub fn de_id(id: &str) -> Option<Tipo> {
        Tipo::TODOS.into_iter().find(|t| t.id() == id)
    }

    /// Los codigos de las reglas del usuario.
    pub fn codigos(self) -> &'static [&'static str] {
        match self {
            Tipo::Terreno => &["TN"],
            Tipo::Eje => &["EJ"],
            Tipo::Borde => &["BC"],
            Tipo::Vereda => &["VE"],
            Tipo::Fachada => &["CA"],
            Tipo::Muro => &["MU"],
            Tipo::Lote => &["LP"],
            Tipo::Puerta => &["PU"],
            Tipo::CocheraInicio => &["COI"],
            Tipo::CocheraFin => &["COF"],
            Tipo::Buzon => &["BZ"],
            Tipo::CajaAgua => &["CAG"],
            Tipo::CajaDesague => &["CDE"],
            Tipo::CajaLuz => &["CLZ"],
            Tipo::Poste => &["PO"],
            Tipo::Arbol => &["AR"],
            Tipo::Grifo => &["GR"],
            Tipo::Senal => &["SEN"],
            Tipo::Bm => &["BM"],
            Tipo::Estacion => &["EST"],
            _ => &[],
        }
    }

    /// Los nombres de siempre: solo si el archivo no lleva ninguno de los
    /// codigos de las reglas.
    pub fn genericos(self) -> &'static [&'static str] {
        match self {
            Tipo::Terreno => &["TERRENO", "NAT", "TOPO", "NT"],
            Tipo::Eje => &["EJE", "AXIS", "CL"],
            Tipo::Borde => &["BOR", "BORDE", "SARD", "SARDINEL", "CURB"],
            Tipo::Vereda => &["VER", "VEREDA", "ACERA"],
            Tipo::Fachada => &["CASA", "FACH", "FACHADA", "PARED"],
            Tipo::Muro => &["MURO", "CERCO", "CERCA", "MUR"],
            Tipo::Lote => &["LOTE", "LIMITE", "LIM"],
            Tipo::Puerta => &["PUERTA", "PTA"],
            Tipo::Buzon => &["BUZ", "BUZON", "MH"],
            Tipo::CajaAgua => &["MEDIDOR", "AGUA"],
            Tipo::CajaDesague => &["DESAGUE", "REGISTRO"],
            Tipo::CajaLuz => &["LUZ", "TELEFONO", "TEL"],
            Tipo::Poste => &["POSTE", "PST", "POS"],
            Tipo::Arbol => &["ARB", "ARBOL", "TREE"],
            Tipo::Grifo => &["GRIFO", "HIDRANTE"],
            Tipo::Senal => &["SENAL", "SIGN"],
            Tipo::Bm => &["BENCH", "CONTROL"],
            Tipo::Estacion => &["E", "ESTACION", "STN", "STA"],
            Tipo::Atras => &["BS", "ATRAS", "REF"],
            Tipo::Replanteo => &["REP", "REPLANTEO", "STAKE"],
            _ => &[],
        }
    }

    pub fn simbolo(self) -> Simbolo {
        match self {
            Tipo::Terreno | Tipo::Vereda => Simbolo::Punto,
            Tipo::Eje | Tipo::Borde | Tipo::Fachada | Tipo::Muro | Tipo::Lote => Simbolo::Vertice,
            Tipo::Puerta => Simbolo::Puerta,
            Tipo::CocheraInicio | Tipo::CocheraFin => Simbolo::Cochera,
            Tipo::Buzon | Tipo::Replanteo => Simbolo::CirculoCruz,
            Tipo::CajaAgua | Tipo::CajaDesague | Tipo::CajaLuz => Simbolo::Caja,
            Tipo::Poste => Simbolo::Poste,
            Tipo::Arbol => Simbolo::Arbol,
            Tipo::Grifo => Simbolo::Grifo,
            Tipo::Senal => Simbolo::Senal,
            Tipo::Bm => Simbolo::Bm,
            Tipo::Estacion => Simbolo::Triangulo,
            Tipo::Atras => Simbolo::Rombo,
            Tipo::SinCodigo => Simbolo::Cuadrado,
            Tipo::Desconocido => Simbolo::Desconocido,
        }
    }

    /// Un color fijo (RGB), o `None` para el de la paleta.
    pub fn color(self) -> Option<u32> {
        Some(match self {
            Tipo::Terreno => 0x8D6E63,
            Tipo::Eje => 0xFF8F00,
            Tipo::Borde => 0x607D8B,
            Tipo::Vereda => 0x9E9D24,
            Tipo::Fachada => 0x6D4C41,
            Tipo::Muro => 0x5D4037,
            Tipo::Lote => 0x8E24AA,
            Tipo::Puerta => 0x1565C0,
            Tipo::CocheraInicio | Tipo::CocheraFin => 0x0277BD,
            Tipo::Buzon => 0x37474F,
            Tipo::CajaAgua => 0x0288D1,
            Tipo::CajaDesague => 0x795548,
            Tipo::CajaLuz => 0xF9A825,
            Tipo::Poste => 0x455A64,
            Tipo::Arbol => 0x2E7D32,
            Tipo::Grifo => 0xD32F2F,
            Tipo::Senal => 0xEF6C00,
            Tipo::Bm => 0x00897B,
            Tipo::Desconocido => ROJO,
            _ => return None,
        })
    }

    /// Si une sus puntos en una polilinea.
    pub fn une(self) -> bool {
        matches!(self, Tipo::Eje | Tipo::Fachada | Tipo::Muro | Tipo::Lote)
    }

    /// Si es terreno (entra en el TIN).
    pub fn terreno(self) -> bool {
        matches!(
            self,
            Tipo::Terreno
                | Tipo::Eje
                | Tipo::Borde
                | Tipo::Vereda
                | Tipo::SinCodigo
                | Tipo::Desconocido
        )
    }

    /// El tamaño tipico (m) de un objeto que no deja poner el prisma en su
    /// centro: su punto es el **borde mas cercano al eje**.
    pub fn tamano(self) -> Option<f64> {
        Some(match self {
            Tipo::Buzon => 0.60,
            Tipo::CajaAgua | Tipo::CajaDesague | Tipo::CajaLuz | Tipo::Arbol => 0.40,
            Tipo::Poste | Tipo::Grifo => 0.30,
            Tipo::Senal => 0.10,
            _ => return None,
        })
    }

    /// **El punto medido es el borde mas cercano al eje**, no el centro (un
    /// poste, un arbol, un grifo, una señal, un buzon o una caja).
    pub fn punto_en_borde_hacia_el_eje(self) -> bool {
        self.tamano().is_some()
    }

    /// La letra de su caja (agua, desague, luz).
    pub fn letra(self) -> Option<char> {
        match self {
            Tipo::CajaAgua => Some('A'),
            Tipo::CajaDesague => Some('D'),
            Tipo::CajaLuz => Some('L'),
            _ => None,
        }
    }
}

/// **Como se ve y que hace un codigo.** `color`: un RGB fijo, o `None`
/// para el de la paleta. `une`: sus puntos (los del mismo `grupo`) en una
/// polilinea en el orden del archivo; `cierra`, y del ultimo al primero.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Estilo {
    pub papel: Papel,
    pub simbolo: Simbolo,
    pub color: Option<u32>,
    pub une: bool,
    pub cierra: bool,
    pub tipo: Option<Tipo>,
    pub grupo: Option<i32>,
}

impl Estilo {
    /// Lo de siempre para un papel.
    pub fn de_papel(papel: Papel) -> Estilo {
        Estilo {
            papel,
            simbolo: simbolo_de(papel),
            color: None,
            une: false,
            cierra: false,
            tipo: None,
            grupo: None,
        }
    }

    pub fn letra(&self) -> Option<char> {
        self.tipo.and_then(Tipo::letra)
    }

    pub fn punto_en_borde_hacia_el_eje(&self) -> bool {
        self.tipo.is_some_and(Tipo::punto_en_borde_hacia_el_eje)
    }
}

/// El simbolo de cada papel.
pub fn simbolo_de(papel: Papel) -> Simbolo {
    match papel {
        Papel::Estacion => Simbolo::Triangulo,
        Papel::Atras => Simbolo::Rombo,
        Papel::Replanteo => Simbolo::CirculoCruz,
        Papel::Otro => Simbolo::Cuadrado,
    }
}

/// Una regla: para la clave de un codigo (`leyenda::clave`) y un punto que
/// lo lleva, su estilo; `None` si no le toca.
pub type Regla = Arc<dyn Fn(&str, &Punto) -> Option<Estilo> + Send + Sync>;

/// Lo que contesta un juego cuando ninguna regla lo hace.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PorDefecto {
    /// El papel por la descripcion o el nombre.
    Papel,
    /// Los codigos de vereda; con `genericos`, tambien los nombres de
    /// siempre.
    Vereda { genericos: bool },
}

/// **Un juego de reglas**, en orden: manda la primera que conteste.
#[derive(Clone)]
pub struct Juego {
    pub reglas: Vec<Regla>,
    pub por_defecto: PorDefecto,
}

impl Juego {
    pub fn estilo(&self, clave: &str, p: &Punto) -> Estilo {
        self.reglas
            .iter()
            .find_map(|r| r(clave, p))
            .unwrap_or_else(|| match self.por_defecto {
                PorDefecto::Papel => Estilo::de_papel(papel::de(p)),
                PorDefecto::Vereda { genericos } => {
                    let c = codigo(&p.descripcion);
                    let t = tipo_de(c.as_ref(), genericos);
                    // Sin codigo, lo que diga su nombre (`EST-1`).
                    if t == Tipo::SinCodigo {
                        Estilo {
                            tipo: Some(Tipo::SinCodigo),
                            ..Estilo::de_papel(papel::de(p))
                        }
                    } else {
                        estilo_de(t, c.and_then(|c| c.numero))
                    }
                }
            })
    }

    /// Este juego con `regla` delante (manda sobre las que ya habia).
    pub fn con(&self, regla: Regla) -> Juego {
        let mut reglas = vec![regla];
        reglas.extend(self.reglas.iter().cloned());
        Juego {
            reglas,
            por_defecto: self.por_defecto,
        }
    }

    /// El tipo de `p` (`None` si este juego no habla de tipos).
    pub fn tipo(&self, p: &Punto) -> Option<Tipo> {
        self.estilo(&leyenda::clave(&p.descripcion), p).tipo
    }
}

/// Sin las reglas de vereda: el papel por la descripcion o el nombre, el
/// color de la paleta y ninguna linea.
pub fn predeterminadas() -> Juego {
    Juego {
        reglas: Vec::new(),
        por_defecto: PorDefecto::Papel,
    }
}

/// Una regla por codigos: los de `claves` llevan `estilo`.
pub fn por_clave(claves: &[&str], estilo: Estilo) -> Regla {
    let k: Vec<String> = claves.iter().map(|c| leyenda::clave(c)).collect();
    Arc::new(move |clave, _| k.iter().any(|x| x == clave).then_some(estilo))
}

// ------------------------------------------------------------ los codigos de vereda

/// Un codigo leido: sus letras (sin acentos, en mayusculas) y su numero
/// (`CA2` → `CA`, 2).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Codigo {
    pub letras: String,
    pub numero: Option<i32>,
}

/// El codigo de una descripcion: su primera palabra, sin acentos; `None` si
/// no tiene letras.
pub fn codigo(descripcion: &str) -> Option<Codigo> {
    let primera = leyenda::primera_palabra(descripcion)?;
    let limpia = texto::limpio(primera, |c| {
        c.is_ascii_lowercase() || c.is_ascii_digit() || "-_.".contains(c)
    })
    .to_uppercase();
    // `^([A-Z]+)[-_.]?([0-9]+)?$`
    let letras: String = limpia
        .chars()
        .take_while(|c| c.is_ascii_uppercase())
        .collect();
    let resto = &limpia[letras.len()..];
    let resto = resto.strip_prefix(['-', '_', '.']).unwrap_or(resto);
    if !letras.is_empty() && resto.chars().all(|c| c.is_ascii_digit()) {
        return Some(Codigo {
            letras,
            numero: if resto.is_empty() {
                None
            } else {
                resto.parse().ok()
            },
        });
    }
    let solo: String = limpia.chars().filter(|c| c.is_ascii_uppercase()).collect();
    (!solo.is_empty()).then_some(Codigo {
        letras: solo,
        numero: None,
    })
}

/// El tipo de `c` por los codigos de las reglas o, con `genericos`, por los
/// nombres de siempre.
pub fn tipo_de(c: Option<&Codigo>, genericos: bool) -> Tipo {
    let Some(c) = c else {
        return Tipo::SinCodigo;
    };
    let l = c.letras.as_str();
    if let Some(t) = Tipo::TODOS.into_iter().find(|t| t.codigos().contains(&l)) {
        return t;
    }
    if genericos && let Some(t) = Tipo::TODOS.into_iter().find(|t| t.genericos().contains(&l)) {
        return t;
    }
    Tipo::Desconocido
}

/// Si `puntos` usan alguno de los codigos de las reglas (sin contar `EST`).
pub fn usa_codigos_de_vereda(puntos: &[Punto]) -> bool {
    puntos.iter().any(|p| {
        codigo(&p.descripcion).is_some_and(|c| {
            Tipo::TODOS
                .into_iter()
                .any(|t| t != Tipo::Estacion && t.codigos().contains(&c.letras.as_str()))
        })
    })
}

/// El estilo de un punto de tipo `t` (del grupo `grupo`).
pub fn estilo_de(t: Tipo, grupo: Option<i32>) -> Estilo {
    let papel = match t {
        Tipo::Estacion => Papel::Estacion,
        Tipo::Atras => Papel::Atras,
        Tipo::Replanteo => Papel::Replanteo,
        _ => Papel::Otro,
    };
    Estilo {
        papel,
        simbolo: t.simbolo(),
        color: t.color(),
        une: t.une(),
        cierra: false,
        tipo: Some(t),
        grupo: if t.une() || t == Tipo::Bm {
            grupo
        } else {
            None
        },
    }
}

/// **Las reglas de vereda**: cada punto por su codigo; con `genericos`,
/// tambien por los nombres de siempre.
pub fn de_vereda(genericos: bool) -> Juego {
    Juego {
        reglas: Vec::new(),
        por_defecto: PorDefecto::Vereda { genericos },
    }
}

/// **Las reglas para un archivo**: las de vereda y, si no usa ninguno de
/// sus codigos, tambien los nombres de siempre.
pub fn para_archivo(puntos: &[Punto]) -> Juego {
    de_vereda(!usa_codigos_de_vereda(puntos))
}

/// Una linea que piden las reglas: la clave de su codigo (con su numero),
/// sus puntos en orden (indices de los dados) y si se cierra.
#[derive(Debug, Clone, PartialEq)]
pub struct Linea {
    pub clave: String,
    pub indices: Vec<usize>,
    pub cerrada: bool,
    pub tipo: Option<Tipo>,
}

/// **Las lineas que piden las reglas**: por cada codigo que une, los puntos
/// de un mismo grupo (`CA1`, `CA2`...; sin numero, el codigo entero) en el
/// orden del archivo. Un grupo de un solo punto no es una linea.
pub fn lineas(puntos: &[Punto], juego: &Juego) -> Vec<Linea> {
    let mut grupos: Vec<(String, Estilo, Vec<usize>)> = Vec::new();
    for (i, p) in puntos.iter().enumerate() {
        let clave = leyenda::clave(&p.descripcion);
        let e = juego.estilo(&clave, p);
        if !e.une || clave.is_empty() {
            continue;
        }
        let k = format!(
            "{}{}",
            e.tipo.map(|t| t.id().to_string()).unwrap_or(clave),
            e.grupo.map(|g| format!("-{g}")).unwrap_or_default()
        );
        match grupos.iter_mut().find(|(x, _, _)| *x == k) {
            Some(g) => g.2.push(i),
            None => grupos.push((k, e, vec![i])),
        }
    }
    grupos
        .into_iter()
        .filter(|(_, _, v)| v.len() >= 2)
        .map(|(clave, e, indices)| Linea {
            cerrada: e.cierra && indices.len() >= 3,
            clave,
            indices,
            tipo: e.tipo,
        })
        .collect()
}

#[cfg(test)]
pub(crate) mod pruebas {
    //! `ReglasDeVeredaTest.kt` y `VisorDePuntosCuentasTest.kt` (las reglas).
    use super::*;

    pub(crate) fn p(n: &str, e: f64, no: f64, z: Option<f64>, d: &str) -> Punto {
        Punto {
            nombre: n.into(),
            norte: no,
            este: e,
            cota: z,
            descripcion: d.into(),
            texto_norte: no.to_string(),
            texto_este: e.to_string(),
            texto_cota: z.map(|z| z.to_string()),
            linea: 1,
            tomado: false,
        }
    }

    #[test]
    fn los_codigos_se_leen_sin_mayusculas_y_con_su_numero_de_grupo() {
        let cod = |l: &str, n| {
            Some(Codigo {
                letras: l.into(),
                numero: n,
            })
        };
        assert_eq!(codigo("ca2"), cod("CA", Some(2)));
        assert_eq!(codigo("BM-12 placa"), cod("BM", Some(12)));
        assert_eq!(codigo("señal"), cod("SENAL", None));
        assert_eq!(tipo_de(codigo("coi").as_ref(), false), Tipo::CocheraInicio);
        assert_eq!(tipo_de(codigo("ARBOL").as_ref(), false), Tipo::Desconocido);
        assert_eq!(tipo_de(codigo("ARBOL").as_ref(), true), Tipo::Arbol);
        assert!(Tipo::Poste.punto_en_borde_hacia_el_eje());
        assert_eq!(Tipo::Buzon.tamano(), Some(0.60));
        assert_eq!(Tipo::Senal.tamano(), Some(0.10));
        for t in [
            Tipo::Puerta,
            Tipo::CocheraInicio,
            Tipo::CocheraFin,
            Tipo::Bm,
            Tipo::Fachada,
            Tipo::Eje,
        ] {
            assert!(!t.punto_en_borde_hacia_el_eje(), "{t:?}");
        }
        let ps = [
            p("1", 0.0, 4.0, Some(100.0), "CA1"),
            p("2", 5.0, 4.0, Some(100.0), "CA2"),
            p("3", 10.0, 4.0, Some(100.0), "CA1"),
            p("4", 15.0, 4.0, Some(100.0), "CA2"),
            p("5", 20.0, 4.0, Some(100.0), "CA2"),
        ];
        let l = lineas(&ps, &para_archivo(&ps));
        assert_eq!(
            l.iter().map(|l| l.indices.clone()).collect::<Vec<_>>(),
            [vec![0, 2], vec![1, 3, 4]]
        );
        for t in Tipo::TODOS {
            assert_eq!(Tipo::de_id(t.id()), Some(t));
        }
    }

    #[test]
    fn sin_los_codigos_de_vereda_se_deducen_las_figuras_de_los_nombres_de_siempre() {
        let ps: Vec<Punto> = [
            "EST", "ARBOL", "POSTE", "BUZ", "MURO1", "MURO1", "EJE", "SARD", "M6",
        ]
        .iter()
        .enumerate()
        .map(|(i, d)| p(&(i + 1).to_string(), i as f64, 0.0, Some(10.0), d))
        .collect();
        assert!(!usa_codigos_de_vereda(&ps));
        let j = para_archivo(&ps);
        assert_eq!(
            ps.iter().map(|x| j.tipo(x)).collect::<Vec<_>>(),
            [
                Tipo::Estacion,
                Tipo::Arbol,
                Tipo::Poste,
                Tipo::Buzon,
                Tipo::Muro,
                Tipo::Muro,
                Tipo::Eje,
                Tipo::Borde,
                Tipo::Desconocido
            ]
            .map(Some)
        );
        let mut con_tn = ps.clone();
        con_tn.push(p("10", 9.0, 0.0, Some(10.0), "TN"));
        assert_eq!(para_archivo(&con_tn).tipo(&ps[1]), Some(Tipo::Desconocido));
    }

    #[test]
    fn una_regla_nueva_manda_sobre_lo_de_siempre_y_une_sus_puntos() {
        let ps = [
            p("1", 0.0, 0.0, Some(0.0), "EST"),
            p("2", 1.0, 0.0, Some(0.0), "BORDE1"),
            p("3", 2.0, 0.0, Some(0.0), "BORDE2"),
            p("4", 3.0, 0.0, Some(0.0), "M6"),
            p("5", 4.0, 0.0, Some(0.0), "BORDE"),
        ];
        assert!(lineas(&ps, &predeterminadas()).is_empty());
        let estilo = Estilo {
            simbolo: Simbolo::Circulo,
            color: Some(0xFF0000),
            une: true,
            ..Estilo::de_papel(Papel::Otro)
        };
        let juego = predeterminadas().con(por_clave(&["borde"], estilo));
        assert_eq!(juego.estilo("EST", &ps[0]).simbolo, Simbolo::Triangulo);
        assert_eq!(juego.estilo("BORDE", &ps[1]).color, Some(0xFF0000));
        let l = lineas(&ps, &juego);
        assert_eq!(l.len(), 1);
        assert_eq!(l[0].indices, [1, 2, 4]);
    }
}
