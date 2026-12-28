//! **La IA de Apple como un motor mas del asistente** (el usuario,
//! 28-dic-2026: «que sea gratis para nuestros usuarios»). El modelo del
//! aparato (iOS 26) y el de sus servidores (Private Cloud Compute, iOS 27:
//! gratis para la app y para quien la usa, con un tope al dia por persona)
//! los habla Swift con Foundation Models ([`IaDeApple`]); aqui se les da la
//! forma de [`Motor`], y con eso el asistente, la llamada con IA y las
//! tablas usan con ellos **las mismas herramientas** que con Claude.
//!
//! - Contesta si se elige en Ajustes (`motor = "apple"`) o si no hay clave
//!   ni cuenta con que preguntar a la nube.
//! - El turno del asistente (instrucciones, herramientas, hoja) no cabe en el
//!   del aparato: pide al menos [`VENTANA_DEL_ASISTENTE`]. La llamada, si.
//! - Swift contesta en su hilo y el texto cruza por un canal: `al_trozo` es
//!   del hilo del turno.

use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::mpsc::{Sender, channel};
use std::sync::{Arc, Mutex, RwLock};

use pindesk_ia::ErrorIa;
use pindesk_ia::motor::{
    Fin, LlamadaCruda, Medidas, Mensaje, Motor, Parte, Peticion, Respuesta, Seguir, Trozo,
};

use crate::ErrorNucleo;
use crate::asistente::turno::FotoIa;

/// Como se llama en los ajustes (`asistente.motor`).
pub const ID: &str = "apple";

/// Lo que tiene que caber, como poco, para un turno del asistente.
pub(crate) const VENTANA_DEL_ASISTENTE: u32 = 16_000;

/// Quien de Apple contesta ahora mismo.
#[derive(Debug, Clone, PartialEq, Eq, uniffi::Record)]
pub struct ApplePuede {
    /// Lo que le cabe, en fichas.
    pub ventana: u32,
    /// «Apple (nube privada)».
    pub nombre: String,
}

#[derive(Debug, Clone, PartialEq, Eq, uniffi::Record)]
pub struct LlamadaDeApple {
    pub id: String,
    pub nombre: String,
    /// El JSON de los argumentos.
    pub argumentos: String,
}

#[derive(Debug, Clone, PartialEq, Eq, uniffi::Record)]
pub struct MensajeDeApple {
    /// `system`, `user`, `assistant`, `tool`.
    pub rol: String,
    pub texto: String,
    pub foto: Option<FotoIa>,
    /// Las herramientas que pidio (del asistente).
    pub llamadas: Vec<LlamadaDeApple>,
    /// A que llamada responde (de una herramienta).
    pub id_llamada: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, uniffi::Record)]
pub struct HerramientaDeApple {
    pub nombre: String,
    pub descripcion: String,
    /// Su JSON Schema.
    pub parametros: String,
}

#[derive(Debug, Clone, PartialEq, uniffi::Record)]
pub struct PeticionDeApple {
    /// Las peticiones de un mismo turno llevan el mismo: la sesion que espera
    /// el resultado de una herramienta sigue por donde iba.
    pub turno: u64,
    pub mensajes: Vec<MensajeDeApple>,
    pub herramientas: Vec<HerramientaDeApple>,
    pub max_tokens: u32,
    pub pensar: bool,
}

#[derive(Debug, Clone, PartialEq, Eq, uniffi::Record)]
pub struct RespuestaDeApple {
    pub texto: String,
    pub llamadas: Vec<LlamadaDeApple>,
}

/// **Los modelos de Apple**, implementado en Swift (Foundation Models).
#[uniffi::export(foreign)]
pub trait IaDeApple: Send + Sync {
    /// El mejor que puede contestar ahora; `None`: ninguno (sin Apple
    /// Intelligence, apagado o en un idioma que no habla).
    fn puede(&self) -> Option<ApplePuede>;
    /// Una vuelta del turno: espera a que acabe o a que pida herramientas.
    fn completar(
        &self,
        peticion: PeticionDeApple,
        trozos: Arc<TrozosDeApple>,
    ) -> Result<RespuestaDeApple, ErrorNucleo>;
    /// El turno acabo: lo que quedara esperando se suelta.
    fn acabar(&self, turno: u64);
}

/// Por donde llega el texto mientras se escribe.
#[derive(uniffi::Object)]
pub struct TrozosDeApple {
    a: Mutex<Sender<String>>,
    cortado: AtomicBool,
}

#[uniffi::export]
impl TrozosDeApple {
    /// Texto nuevo. `false`: ya nadie lo quiere, se puede parar.
    pub fn texto(&self, nuevo: String) -> bool {
        let _ = self.a.lock().unwrap_or_else(|e| e.into_inner()).send(nuevo);
        self.sigue()
    }

    /// Si aun lo esperan.
    pub fn sigue(&self) -> bool {
        !self.cortado.load(Ordering::Relaxed)
    }
}

static APP: RwLock<Option<Arc<dyn IaDeApple>>> = RwLock::new(None);

/// Lo pone la app al arrancar.
#[uniffi::export]
pub fn instalar_ia_de_apple(ia: Arc<dyn IaDeApple>) {
    *APP.write().unwrap_or_else(|e| e.into_inner()) = Some(ia);
}

fn instalada() -> Option<Arc<dyn IaDeApple>> {
    APP.read().unwrap_or_else(|e| e.into_inner()).clone()
}

/// **El motor de Apple**, si puede ahora y le caben `ventana` fichas.
pub(crate) fn motor(ventana: u32) -> Option<Arc<MotorDeApple>> {
    let app = instalada()?;
    let puede = app.puede().filter(|p| p.ventana >= ventana)?;
    Some(Arc::new(MotorDeApple::nuevo(app, puede)))
}

/// Si el asistente entero puede contestar con Apple (el de sus servidores).
#[uniffi::export]
pub fn ia_apple_con_herramientas() -> bool {
    motor(VENTANA_DEL_ASISTENTE).is_some()
}

/// **Si el pedido es rapido y sencillo** (el usuario, 28-dic-2026: «la version
/// en el celular, para funciones rapidas y sencillas»): charlar, resumir,
/// traducir o corregir un texto que va en el mensaje y las preguntas cortas.
/// Eso lo hace el modelo del aparato, al momento y sin gastar el tope del dia
/// de la nube. No: lo que use herramientas, haya que pensar o sea un dato (el
/// modelo pequeno se los inventa).
#[uniffi::export]
pub fn ia_apple_sencillo(pedido: String) -> bool {
    let q = pindesk_ia::acciones::normalizar(&pedido);
    let palabras: Vec<&str> = q
        .split(|c: char| !c.is_alphanumeric())
        .filter(|p| !p.is_empty())
        .collect();
    if palabras.is_empty() || pindesk_ia::complejidad::clasificar(&pedido).is_some() {
        return false;
    }
    const DE_TEXTO: &[&str] = &["resum", "traduc", "corrig", "acort", "reescrib", "simplific"];
    const DE_LA_APP: &[&str] = &[
        "pdf", "documento", "archivo", "lienzo", "figura", "nota", "notas", "foto", "imagen", "chat", "audio",
        "grabacion", "clase", "proyecto", "tabla",
    ];
    let largo = pedido.chars().count();
    if palabras.iter().take(4).any(|p| DE_TEXTO.iter().any(|t| p.starts_with(t))) {
        // Con su texto delante; sin el («resume el pdf»), es de algo suyo.
        return (60..=4_000).contains(&largo) && !palabras.iter().take(7).any(|p| DE_LA_APP.contains(p));
    }
    // Las que da por si acaso, cuando no encaja ninguna, no cuentan.
    use pindesk_ia::herramientas::{AYUDA, DIBUJAR, GRAFICA};
    let suyas = pindesk_ia::seleccion::para_el_pedido(&pedido, false);
    let ninguna = suyas.is_empty() || suyas.iter().map(|h| h.nombre.as_str()).eq([DIBUJAR, GRAFICA, AYUDA]);
    if !ninguna {
        return false;
    }
    const DATOS: &[&str] = &[
        "quien", "quienes", "cuando", "donde", "cuanto", "cuanta", "cuantos", "cuantas", "ano", "fecha", "precio",
        "hoy", "ayer", "manana", "ultimo", "ultima", "ultimos", "ultimas", "noticias", "clima", "actual", "busca",
        "internet", "capital", "presidente", "norma", "ley", "articulo",
    ];
    largo <= 90 && !palabras.iter().any(|p| DATOS.contains(p) || p.chars().any(|c| c.is_ascii_digit()))
}

pub(crate) struct MotorDeApple {
    app: Arc<dyn IaDeApple>,
    puede: ApplePuede,
    turno: u64,
}

impl MotorDeApple {
    fn nuevo(app: Arc<dyn IaDeApple>, puede: ApplePuede) -> MotorDeApple {
        static SIGUIENTE: AtomicU64 = AtomicU64::new(1);
        MotorDeApple {
            app,
            puede,
            turno: SIGUIENTE.fetch_add(1, Ordering::Relaxed),
        }
    }

    pub fn nombre(&self) -> &str {
        &self.puede.nombre
    }
}

impl Drop for MotorDeApple {
    fn drop(&mut self) {
        self.app.acabar(self.turno);
    }
}

fn mensaje(m: &Mensaje) -> MensajeDeApple {
    MensajeDeApple {
        rol: m.rol.nombre().to_string(),
        texto: m.texto_entero(),
        foto: m.partes.iter().find_map(|p| match p {
            Parte::Imagen { bytes, mime } => Some(FotoIa {
                bytes: bytes.clone(),
                mime: mime.clone(),
            }),
            _ => None,
        }),
        llamadas: m
            .llamadas
            .iter()
            .map(|l| LlamadaDeApple {
                id: l.id.clone(),
                nombre: l.nombre.clone(),
                argumentos: l.argumentos.clone(),
            })
            .collect(),
        id_llamada: m.id_llamada.clone(),
    }
}

impl Motor for MotorDeApple {
    fn completar(
        &self,
        p: &Peticion,
        al_trozo: &mut dyn FnMut(&Trozo) -> Seguir,
    ) -> Result<Respuesta, ErrorIa> {
        let peticion = PeticionDeApple {
            turno: self.turno,
            mensajes: p.mensajes.iter().map(mensaje).collect(),
            herramientas: p
                .herramientas
                .iter()
                .map(|h| HerramientaDeApple {
                    nombre: h.nombre.to_string(),
                    descripcion: h.descripcion.to_string(),
                    parametros: h.parametros.to_string(),
                })
                .collect(),
            max_tokens: p.max_tokens,
            pensar: p.pensar,
        };
        let (a, de) = channel();
        let trozos = Arc::new(TrozosDeApple {
            a: Mutex::new(a),
            cortado: AtomicBool::new(false),
        });
        let (app, suyos) = (Arc::clone(&self.app), Arc::clone(&trozos));
        let hilo = std::thread::Builder::new()
            .name("ia-de-apple".into())
            .spawn(move || app.completar(peticion, suyos))?;
        let mut cortado = false;
        let mut dicho = String::new();
        // Hasta que el hilo acaba: el canal no se cierra solo (`trozos` tiene
        // aqui su otra copia).
        loop {
            match de.recv_timeout(std::time::Duration::from_millis(40)) {
                Ok(t) => {
                    if cortado || t.is_empty() {
                        continue;
                    }
                    dicho.push_str(&t);
                    if al_trozo(&Trozo::Texto(t)) == Seguir::Parar {
                        cortado = true;
                        trozos.cortado.store(true, Ordering::Relaxed);
                    }
                }
                Err(_) if hilo.is_finished() => break,
                Err(_) => {}
            }
        }
        let r = hilo
            .join()
            .map_err(|_| ErrorIa::Conexion("la IA de Apple se cayo".into()))?;
        let al_cortar = |texto: String| Respuesta {
            fin: Fin::Cortado,
            ..Respuesta::de_texto(texto)
        };
        if cortado {
            return Ok(al_cortar(dicho));
        }
        let r = r.map_err(|e| {
            ErrorIa::Nube(match e {
                ErrorNucleo::Asistente { detalle } => detalle,
                otro => otro.to_string(),
            })
        })?;
        for l in &r.llamadas {
            if al_trozo(&Trozo::Llamando {
                nombre: l.nombre.clone(),
            }) == Seguir::Parar
            {
                return Ok(al_cortar(r.texto));
            }
        }
        Ok(Respuesta {
            texto: r.texto,
            pensamiento: String::new(),
            fin: if r.llamadas.is_empty() {
                Fin::Natural
            } else {
                Fin::Herramientas
            },
            llamadas: r
                .llamadas
                .into_iter()
                .map(|l| LlamadaCruda {
                    id: l.id,
                    nombre: l.nombre,
                    argumentos: l.argumentos,
                })
                .collect(),
            medidas: Medidas::default(),
        })
    }

    fn ventana_propia(&self) -> Option<u32> {
        Some(self.puede.ventana)
    }
}

#[cfg(test)]
mod pruebas {
    use super::*;

    /// Una IA de Apple guionada: pide una herramienta y, con su resultado,
    /// contesta en dos trozos.
    #[derive(Default)]
    struct DePrueba {
        vistas: Mutex<Vec<PeticionDeApple>>,
        acabados: Mutex<Vec<u64>>,
    }

    impl IaDeApple for DePrueba {
        fn puede(&self) -> Option<ApplePuede> {
            Some(ApplePuede {
                ventana: 32_000,
                nombre: "Apple (nube privada)".into(),
            })
        }

        fn completar(
            &self,
            p: PeticionDeApple,
            trozos: Arc<TrozosDeApple>,
        ) -> Result<RespuestaDeApple, ErrorNucleo> {
            let ultimo = p.mensajes.last().unwrap().clone();
            self.vistas.lock().unwrap().push(p);
            if ultimo.rol == "tool" {
                trozos.texto("Tienes ".into());
                trozos.texto(ultimo.texto.clone());
                return Ok(RespuestaDeApple {
                    texto: format!("Tienes {}", ultimo.texto),
                    llamadas: vec![],
                });
            }
            if ultimo.texto == "falla" {
                return Err(ErrorNucleo::Asistente {
                    detalle: "hoy se acabó lo gratis".into(),
                });
            }
            Ok(RespuestaDeApple {
                texto: String::new(),
                llamadas: vec![LlamadaDeApple {
                    id: "a1".into(),
                    nombre: "consultar_tareas".into(),
                    argumentos: "{}".into(),
                }],
            })
        }

        fn acabar(&self, turno: u64) {
            self.acabados.lock().unwrap().push(turno);
        }
    }

    #[test]
    fn el_motor_de_apple_pide_herramientas_y_sigue_con_su_resultado() {
        let app = Arc::new(DePrueba::default());
        let puede = app.puede().unwrap();
        let motor = MotorDeApple::nuevo(app.clone(), puede);
        assert_eq!(motor.ventana_propia(), Some(32_000));
        let mut p = Peticion::nueva(vec![
            Mensaje::sistema("eres PinDesk"),
            Mensaje::usuario("¿qué tengo?"),
        ]);
        p.herramientas = pindesk_ia::llamada::herramientas_de_mirar();
        let mut llamando = vec![];
        let r = motor
            .completar(&p, &mut |t| {
                if let Trozo::Llamando { nombre } = t {
                    llamando.push(nombre.clone());
                }
                Seguir::Si
            })
            .unwrap();
        assert_eq!(r.fin, Fin::Herramientas);
        assert_eq!(llamando, ["consultar_tareas"]);
        p.mensajes.push(Mensaje {
            llamadas: r.llamadas.clone(),
            ..Mensaje::texto(pindesk_ia::motor::Rol::Asistente, "")
        });
        p.mensajes.push(Mensaje::resultado("a1", "dos tareas"));
        let mut dicho = String::new();
        let r = motor
            .completar(&p, &mut |t| {
                if let Trozo::Texto(t) = t {
                    dicho.push_str(t);
                }
                Seguir::Si
            })
            .unwrap();
        assert_eq!((dicho.as_str(), r.texto.as_str()), ("Tienes dos tareas", "Tienes dos tareas"));
        let vistas = app.vistas.lock().unwrap().clone();
        assert_eq!(vistas[0].turno, vistas[1].turno, "el mismo turno");
        assert_eq!(vistas[1].mensajes[3].id_llamada.as_deref(), Some("a1"));
        assert!(vistas[0].herramientas[0].parametros.contains("\"type\""));
        let turno = vistas[0].turno;
        drop(motor);
        assert_eq!(*app.acabados.lock().unwrap(), [turno]);
    }

    #[test]
    fn lo_sencillo_es_para_el_aparato_y_lo_demas_no() {
        for t in [
            "hola",
            "¿qué significa resiliencia?",
            "dame ideas para un regalo",
            "Resume esto: la reunión empezó tarde, se habló del presupuesto y se acordó volver a verse con los números cerrados.",
            "Traduce al inglés: buenos días, le escribo para confirmar la visita a la obra y pedirle los planos firmados.",
        ] {
            assert!(ia_apple_sencillo(t.into()), "{t}");
        }
        for t in [
            "",
            "apunta comprar pan mañana a las 10",
            "¿quién ganó el mundial de 2022?",
            "resume el pdf",
            "resume las notas de la reunión del lunes y dime qué quedó pendiente de cada uno de nosotros",
            "resuelve 3x + 5 = 20",
            "dibuja un cuadrado rojo en el lienzo",
            "hazme un plan paso a paso para estudiar tres cursos en dos semanas",
        ] {
            assert!(!ia_apple_sencillo(t.into()), "{t}");
        }
    }

    #[test]
    fn parar_corta_y_un_fallo_se_dice_con_sus_palabras() {
        let app = Arc::new(DePrueba::default());
        let motor = MotorDeApple::nuevo(app.clone(), app.puede().unwrap());
        let mut p = Peticion::nueva(vec![Mensaje::resultado("a1", "algo")]);
        let r = motor.completar(&p, &mut |_| Seguir::Parar);
        let r = r.unwrap();
        assert_eq!((r.fin, r.texto.as_str()), (Fin::Cortado, "Tienes "));
        p.mensajes = vec![Mensaje::usuario("falla")];
        let e = motor.completar(&p, &mut |_| Seguir::Si).unwrap_err();
        assert_eq!(e.to_string(), "hoy se acabó lo gratis");
    }
}
