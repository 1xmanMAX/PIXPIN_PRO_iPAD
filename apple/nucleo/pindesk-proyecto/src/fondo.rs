//! **El fondo de cada chat** guardado (como los de Telegram: un degradado de
//! hasta cuatro colores con un dibujo repetido encima). Lo que se pinta y
//! como sale de `pindesk_ui::fondo_del_chat`; aqui solo lo que se guarda.
//!
//! Vive como la foto del chat (`avatar`): en la ficha del proyecto
//! (`resto["fondo"]` del indice) y sale en el `Proyecto` que va por la red
//! como un campo mas, `fondo`, que el movil conserva aunque no lo entienda
//! (regla 1 de sincronizar). Asi el fondo de un chat es el mismo en los dos
//! PC, y el movil lo devuelve intacto.
//!
//! El formato:
//!
//! ```json
//! "fondo": {"tipo": "propio", "colores": ["#86BFB2", "#8AB8D2", "#A6CFC4", "#7AA9C9"],
//!           "dibujo": "estudio", "intensidad": 50, "papel": "mar", "cuando": 1761400000000}
//! "fondo": {"tipo": "general", "cuando": 1761400000000}
//! ```
//!
//! - `colores`: de uno a cuatro `#RRGGBB`. Los que no se entienden se saltan.
//! - `dibujo`: el nombre del dibujo (`estudio`, `arquitectura`, `cuaderno`,
//!   `geometria`, `ciencia`, `cielo`) o `ninguno`. Uno que no se conozca se
//!   pinta sin dibujo y **se conserva**.
//! - `intensidad`: lo que se nota el dibujo, de 0 a 100.
//! - `papel`: si sale de una muestra que es un papel del movil (`mar`,
//!   `arena`, `brezo`, `bosque`, `ocaso`, `pizarra`, los de
//!   `FondosDelChat.kt`), su nombre: el dia que el movil pinte fondos por
//!   chat, ese ya lo sabe pintar.
//! - **Volver al de todos se escribe**, no se borra: `{"tipo":"general"}`.
//!   Como con la foto, la fusion ve un cambio y no una ausencia.
//! - Lo que no se conozca (campos o un `tipo` nuevo) se conserva tal cual:
//!   se guarda el JSON crudo, y un `tipo` raro se pinta como el de todos.
//!
//! **El de todos los chats** es el mismo objeto en `fondo-del-chat.json`,
//! junto al indice, y no viaja: es de este equipo, como el papel de antes
//! (`fondo-del-chat.txt`).

use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};

use crate::almacen::{Ficha, Indice};
use crate::avatar::{color_de_texto, texto_de_color};

/// La clave en la ficha y en el `Proyecto` que viaja.
pub const CLAVE: &str = "fondo";
/// El fichero del fondo de todos los chats, en la raiz del almacen.
pub const FICHERO_GENERAL: &str = "fondo-del-chat.json";

pub const PROPIO: &str = "propio";
pub const GENERAL: &str = "general";

/// La intensidad de fabrica del dibujo, de 0 a 100.
pub const INTENSIDAD: u8 = 50;

/// Un fondo leido. Lo que no se conoce va en `resto` y vuelve a salir.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct FondoGuardado {
    pub tipo: String,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub colores: Vec<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub dibujo: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub intensidad: Option<u8>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub papel: Option<String>,
    #[serde(skip_serializing_if = "es_cero")]
    pub cuando: i64,
    #[serde(flatten)]
    pub resto: serde_json::Map<String, serde_json::Value>,
}

fn es_cero(v: &i64) -> bool {
    *v == 0
}

impl FondoGuardado {
    /// Un fondo propio: sus colores (`0xRRGGBB`), su dibujo y lo que se
    /// nota (0-100).
    pub fn propio(
        colores: &[u32],
        dibujo: &str,
        intensidad: u8,
        papel: Option<&str>,
        cuando: i64,
    ) -> FondoGuardado {
        FondoGuardado {
            tipo: PROPIO.into(),
            colores: colores.iter().take(4).map(|c| texto_de_color(*c)).collect(),
            dibujo: Some(dibujo.into()),
            intensidad: Some(intensidad.min(100)),
            papel: papel.map(str::to_string),
            cuando,
            resto: Default::default(),
        }
    }

    /// «Como todos los chats».
    pub fn general(cuando: i64) -> FondoGuardado {
        FondoGuardado {
            tipo: GENERAL.into(),
            cuando,
            ..Default::default()
        }
    }

    /// Si es un fondo propio con algun color que se entienda. Lo demas
    /// (el de todos, un tipo que no se conoce, colores rotos) es «ninguno
    /// propio».
    pub fn es_propio(&self) -> bool {
        self.tipo == PROPIO && !self.los_colores().is_empty()
    }

    /// Los colores que se entienden, `0xRRGGBB`, hasta cuatro.
    pub fn los_colores(&self) -> Vec<u32> {
        self.colores
            .iter()
            .filter_map(|c| color_de_texto(c))
            .take(4)
            .collect()
    }

    /// El dibujo, o `ninguno`.
    pub fn el_dibujo(&self) -> &str {
        self.dibujo.as_deref().unwrap_or("ninguno")
    }

    /// Lo que se nota el dibujo, 0-100.
    pub fn la_intensidad(&self) -> u8 {
        self.intensidad.unwrap_or(INTENSIDAD).min(100)
    }

    /// En JSON, para la ficha o el fichero.
    pub fn a_valor(&self) -> serde_json::Value {
        serde_json::to_value(self).unwrap_or(serde_json::Value::Null)
    }

    /// De un JSON. Lo que no es un objeto no es un fondo.
    pub fn de_valor(v: &serde_json::Value) -> Option<FondoGuardado> {
        v.is_object()
            .then(|| serde_json::from_value(v.clone()).ok())
            .flatten()
    }

    /// Cambia lo que se elige en la hoja y conserva lo demas (lo que haya
    /// puesto una version mas nueva).
    pub fn con(&self, nuevo: &FondoGuardado) -> FondoGuardado {
        FondoGuardado {
            resto: self.resto.clone(),
            ..nuevo.clone()
        }
    }
}

/// El JSON crudo del fondo de una ficha, si tiene.
pub fn valor_de(f: &Ficha) -> Option<&serde_json::Value> {
    f.resto.get(CLAVE).filter(|v| v.is_object())
}

/// El fondo de una ficha, leido. Un JSON que no se entiende es «ninguno».
pub fn de_ficha(f: &Ficha) -> Option<FondoGuardado> {
    FondoGuardado::de_valor(valor_de(f)?)
}

/// **Pone el fondo de un chat** en su ficha del indice.
pub fn poner(raiz: &Path, id: &str, fondo: &FondoGuardado) -> std::io::Result<()> {
    let mut indice = Indice::leer_si_esta(raiz)?;
    let Some(f) = indice.proyectos.iter_mut().find(|f| f.id == id) else {
        return Err(std::io::Error::new(
            std::io::ErrorKind::NotFound,
            "no hay ese proyecto",
        ));
    };
    let antes = de_ficha(f).unwrap_or_default();
    f.resto.insert(CLAVE.into(), antes.con(fondo).a_valor());
    indice.guardar(raiz)
}

/// **Lo que llego de otro aparato**: el fondo de `p` pasa a la ficha, o se
/// quita de ella si no trae. Devuelve si cambio.
pub fn al_llegar(f: &mut Ficha, p: Option<&serde_json::Value>) -> bool {
    let nuevo = p.filter(|v| v.is_object()).cloned();
    if f.resto.get(CLAVE) == nuevo.as_ref() {
        return false;
    }
    match nuevo {
        Some(v) => f.resto.insert(CLAVE.into(), v),
        None => f.resto.remove(CLAVE),
    };
    true
}

fn ruta_general(raiz: &Path) -> PathBuf {
    raiz.join(FICHERO_GENERAL)
}

/// El fondo de todos los chats de este equipo, si se eligio uno propio.
pub fn general(raiz: &Path) -> Option<FondoGuardado> {
    let t = std::fs::read_to_string(ruta_general(raiz)).ok()?;
    let v: serde_json::Value = serde_json::from_str(&t).ok()?;
    FondoGuardado::de_valor(&v).filter(FondoGuardado::es_propio)
}

/// Pone (o quita, con `None`) el fondo de todos los chats.
pub fn poner_general(raiz: &Path, fondo: Option<&FondoGuardado>) -> std::io::Result<()> {
    let ruta = ruta_general(raiz);
    match fondo {
        Some(f) => {
            let texto = serde_json::to_vec_pretty(&f.a_valor())
                .map_err(|e| std::io::Error::new(std::io::ErrorKind::InvalidData, e))?;
            pindesk_sincro::disco::escribir_atomico(&ruta, &texto)
        }
        None => match std::fs::remove_file(&ruta) {
            Err(e) if e.kind() != std::io::ErrorKind::NotFound => Err(e),
            _ => Ok(()),
        },
    }
}

/// **El fondo que se pinta** en un chat: el suyo si tiene uno propio; si no
/// (o dice «como todos»), el de todos; si tampoco, ninguno (el papel de
/// siempre).
pub fn el_que_se_pinta(f: &Ficha, general: Option<&FondoGuardado>) -> Option<FondoGuardado> {
    de_ficha(f)
        .filter(FondoGuardado::es_propio)
        .or_else(|| general.filter(|g| g.es_propio()).cloned())
}

#[cfg(test)]
mod pruebas {
    use super::*;

    fn raiz(etiqueta: &str) -> PathBuf {
        let r =
            std::env::temp_dir().join(format!("pixpin-fondo-{etiqueta}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&r);
        r
    }

    #[test]
    fn el_formato_es_el_del_manual_y_sin_campos_vacios() {
        let f = FondoGuardado::propio(&[0x86bfb2, 0x8ab8d2], "estudio", 45, Some("mar"), 7);
        assert_eq!(
            f.a_valor(),
            serde_json::json!({"tipo":"propio","colores":["#86BFB2","#8AB8D2"],
                "dibujo":"estudio","intensidad":45,"papel":"mar","cuando":7})
        );
        assert!(f.es_propio());
        assert_eq!(f.los_colores(), vec![0x86bfb2, 0x8ab8d2]);
        let g = FondoGuardado::general(8);
        assert_eq!(
            g.a_valor(),
            serde_json::json!({"tipo":"general","cuando":8})
        );
        assert!(!g.es_propio());
        // Mas de cuatro colores no caben, y la intensidad no pasa de 100.
        let h = FondoGuardado::propio(&[1, 2, 3, 4, 5], "cielo", 200, None, 1);
        assert_eq!(h.colores.len(), 4);
        assert_eq!(h.la_intensidad(), 100);
    }

    #[test]
    fn lo_que_no_se_conoce_se_conserva_y_un_tipo_raro_no_es_propio() {
        let v = serde_json::json!({"tipo":"propio","colores":["#112233","rojo"],
            "dibujo":"espiral","movimiento":true,"desenfoque":3});
        let f = FondoGuardado::de_valor(&v).unwrap();
        assert_eq!(f.los_colores(), vec![0x112233], "el color roto se salta");
        assert_eq!(f.el_dibujo(), "espiral");
        assert_eq!(f.la_intensidad(), INTENSIDAD);
        // Lo que no se conoce sale tal cual.
        assert_eq!(f.a_valor()["movimiento"], serde_json::json!(true));
        // Y elegir otro en la hoja no lo pierde.
        let otro = FondoGuardado::propio(&[0x445566], "cielo", 30, None, 9);
        let junto = f.con(&otro);
        assert_eq!(junto.a_valor()["desenfoque"], serde_json::json!(3));
        assert_eq!(junto.los_colores(), vec![0x445566]);
        // Caso negativo: un tipo nuevo, o sin colores, no es propio.
        let raro = FondoGuardado::de_valor(&serde_json::json!({"tipo":"foto","ruta":"x"})).unwrap();
        assert!(!raro.es_propio());
        let sin = FondoGuardado::de_valor(&serde_json::json!({"tipo":"propio"})).unwrap();
        assert!(!sin.es_propio());
        assert!(FondoGuardado::de_valor(&serde_json::json!("hola")).is_none());
    }

    #[test]
    fn el_propio_gana_al_general_y_como_todos_vuelve_al_general() {
        let r = raiz("pinta");
        let f = Ficha::nueva("Casa", 1, "PC01");
        Indice {
            proyectos: vec![f.clone()],
            ..Default::default()
        }
        .guardar(&r)
        .unwrap();
        // Sin nada, ninguno.
        assert!(general(&r).is_none());
        assert!(el_que_se_pinta(&f, None).is_none());
        // El de todos.
        let todos = FondoGuardado::propio(&[0x111111], "cielo", 50, None, 1);
        poner_general(&r, Some(&todos)).unwrap();
        let g = general(&r).unwrap();
        assert_eq!(g, todos);
        assert_eq!(el_que_se_pinta(&f, Some(&g)), Some(todos.clone()));
        // El propio gana.
        let suyo = FondoGuardado::propio(&[0x222222, 0x333333], "estudio", 20, None, 2);
        poner(&r, &f.id, &suyo).unwrap();
        let ficha = Indice::leer(&r).buscar(&f.id).cloned().unwrap();
        assert_eq!(el_que_se_pinta(&ficha, Some(&g)), Some(suyo));
        // «Como todos» se escribe y vuelve al de todos.
        poner(&r, &f.id, &FondoGuardado::general(3)).unwrap();
        let ficha = Indice::leer(&r).buscar(&f.id).cloned().unwrap();
        assert_eq!(de_ficha(&ficha).unwrap().tipo, GENERAL);
        assert_eq!(el_que_se_pinta(&ficha, Some(&g)), Some(todos));
        // Quitar el de todos: ninguno. Quitarlo dos veces no falla.
        poner_general(&r, None).unwrap();
        poner_general(&r, None).unwrap();
        assert!(general(&r).is_none());
        // Caso negativo: un proyecto que no esta no se inventa.
        assert!(poner(&r, "no-esta", &FondoGuardado::general(1)).is_err());
        let _ = std::fs::remove_dir_all(&r);
    }

    #[test]
    fn lo_que_llega_pasa_a_la_ficha_y_lo_mismo_no_es_un_cambio() {
        let mut f = Ficha::nueva("Casa", 1, "PC01");
        let v = FondoGuardado::propio(&[0x123456], "ciencia", 60, None, 5).a_valor();
        assert!(al_llegar(&mut f, Some(&v)));
        assert!(!al_llegar(&mut f, Some(&v)), "lo mismo no cambia");
        assert_eq!(valor_de(&f), Some(&v));
        // Algo que no es un objeto se toma como que no trae.
        assert!(al_llegar(&mut f, Some(&serde_json::json!(3))));
        assert!(valor_de(&f).is_none());
        assert!(!al_llegar(&mut f, None));
    }
}
