//! **La IA de Colecciones con los motores del asistente** (PT10,
//! `ProveedorConMotor` de Android 231537ab3b). `pindesk-bases::ia` pide y
//! valida las filas sin saber de redes; aqui se le da un
//! [`ProveedorDeIa`] que habla con un [`Motor`] (Claude o DeepSeek por
//! `nube`, o el guionado de las pruebas).
//!
//! - El sistema va tal cual y con temperatura baja: es una extraccion.
//! - El PDF va como documento (solo lo lee Claude); las imagenes, antes del
//!   texto. Sin herramientas.
//! - Un fallo del servicio es un [`FalloDeIa`] sin la clave (el motor ya la
//!   enmascara en sus mensajes); sin motor, falta de clave.
//! - `cancelado`: cerrar la vista corta la respuesta en el siguiente trozo.

use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};

use pindesk_bases::ia::{CodigoDeFalloIa, Disponibilidad, FalloDeIa, PeticionDeIa, ProveedorDeIa};

use crate::ErrorIa;
use crate::motor::{Mensaje, Motor, Parte, Peticion, Rol, Seguir};

type DameMotor = Box<dyn Fn() -> Option<Arc<dyn Motor>> + Send + Sync>;
type DameEstado = Box<dyn Fn() -> Disponibilidad + Send + Sync>;

pub struct ProveedorConMotor {
    motor: DameMotor,
    estado: DameEstado,
    lee_pdf: bool,
    cancelado: Arc<AtomicBool>,
}

impl ProveedorConMotor {
    /// `motor`: el elegido en Ajustes › Asistente (nada sin clave);
    /// `estado`: si hay conexion y clave; `lee_pdf`: si lee un PDF entero
    /// (Claude).
    pub fn new(
        motor: impl Fn() -> Option<Arc<dyn Motor>> + Send + Sync + 'static,
        estado: impl Fn() -> Disponibilidad + Send + Sync + 'static,
        lee_pdf: bool,
    ) -> Self {
        ProveedorConMotor {
            motor: Box::new(motor),
            estado: Box::new(estado),
            lee_pdf,
            cancelado: Arc::default(),
        }
    }

    /// La bandera para cancelar desde la interfaz.
    pub fn cancelador(&self) -> Arc<AtomicBool> {
        self.cancelado.clone()
    }

    /// La peticion al motor (se mira en las pruebas).
    pub fn peticion_de(p: &PeticionDeIa) -> Peticion {
        let mut partes = Vec::new();
        if let Some(pdf) = &p.pdf {
            partes.push(Parte::Documento {
                bytes: pdf.clone(),
                mime: "application/pdf".into(),
            });
        }
        for (bytes, mime) in &p.imagenes {
            partes.push(Parte::Imagen {
                bytes: bytes.clone(),
                mime: mime.clone(),
            });
        }
        partes.push(Parte::Texto(p.usuario.clone()));
        let mut r = Peticion::nueva(vec![
            Mensaje::sistema(p.sistema.clone()),
            Mensaje {
                rol: Rol::Usuario,
                partes,
                llamadas: Vec::new(),
                id_llamada: None,
            },
        ]);
        r.max_tokens = p.max_tokens;
        r.temperatura = 0.1;
        r
    }
}

impl ProveedorDeIa for ProveedorConMotor {
    fn disponibilidad(&self) -> Disponibilidad {
        (self.estado)()
    }

    fn lee_pdf(&self) -> bool {
        self.lee_pdf
    }

    fn ve_imagenes(&self) -> bool {
        (self.motor)().is_some_and(|m| m.ve_imagenes())
    }

    fn pedir(&self, p: &PeticionDeIa) -> Result<String, FalloDeIa> {
        let m = (self.motor)().ok_or_else(|| FalloDeIa::de(CodigoDeFalloIa::SinClave))?;
        self.cancelado.store(false, Ordering::SeqCst);
        let cancelado = self.cancelado.clone();
        let r = m.completar(&Self::peticion_de(p), &mut |_| {
            if cancelado.load(Ordering::SeqCst) {
                Seguir::Parar
            } else {
                Seguir::Si
            }
        });
        if self.cancelado.load(Ordering::SeqCst) {
            return Err(FalloDeIa::de(CodigoDeFalloIa::Cancelado));
        }
        match r {
            Ok(r) => Ok(r.texto),
            Err(ErrorIa::Cancelado) => Err(FalloDeIa::de(CodigoDeFalloIa::Cancelado)),
            Err(ErrorIa::Io(e)) => Err(FalloDeIa::con(
                CodigoDeFalloIa::SinConexion,
                &format!("{:?}", e.kind()),
            )),
            Err(e) => {
                let detalle: String = e.to_string().chars().take(300).collect();
                Err(FalloDeIa::con(CodigoDeFalloIa::Servicio, &detalle))
            }
        }
    }
}

#[cfg(test)]
mod pruebas {
    use super::*;
    use crate::motor::{MotorGuionado, Respuesta, Trozo};
    use pindesk_bases::fecha::Dia;
    use pindesk_bases::ia::{AsistenteDeFilas, ModoIa, Origen, TitulosDeRelacion};
    use pindesk_bases::repositorio::Muestras;

    fn peticion() -> PeticionDeIa {
        PeticionDeIa {
            sistema: "SISTEMA".into(),
            usuario: "USUARIO".into(),
            imagenes: vec![(vec![1], "image/jpeg".into())],
            pdf: Some(vec![2]),
            max_tokens: PeticionDeIa::MAX_TOKENS,
        }
    }

    #[test]
    fn manda_el_sistema_tal_cual_el_pdf_como_documento_y_las_imagenes_antes() {
        let m = Arc::new(
            MotorGuionado::nuevo(vec![Respuesta::de_texto(r#"{"filas":[]}"#)]).con_vision(),
        );
        let m2 = m.clone();
        let p = ProveedorConMotor::new(
            move || Some(m2.clone() as Arc<dyn Motor>),
            || Disponibilidad::Lista("Claude".into()),
            true,
        );
        assert!(p.ve_imagenes());
        assert_eq!(p.pedir(&peticion()).unwrap(), r#"{"filas":[]}"#);
        let recibido = m.recibido.lock().unwrap();
        let pet = &recibido[0];
        assert_eq!(pet.mensajes[0].rol, Rol::Sistema);
        assert_eq!(pet.mensajes[0].texto_entero(), "SISTEMA");
        let partes = &pet.mensajes[1].partes;
        assert!(matches!(partes[0], Parte::Documento { .. }));
        assert!(matches!(partes[1], Parte::Imagen { .. }));
        assert_eq!(partes[2], Parte::Texto("USUARIO".into()));
        assert!(pet.herramientas.is_empty());
        assert_eq!(pet.max_tokens, PeticionDeIa::MAX_TOKENS);
    }

    struct Roto;
    impl Motor for Roto {
        fn completar(
            &self,
            _: &Peticion,
            _: &mut dyn FnMut(&Trozo) -> Seguir,
        ) -> Result<Respuesta, ErrorIa> {
            Err(ErrorIa::Nube("HTTP 500".into()))
        }
    }

    #[test]
    fn un_fallo_del_servicio_es_un_fallo_de_ia_y_sin_motor_falta_la_clave() {
        let p = ProveedorConMotor::new(
            || Some(Arc::new(Roto) as Arc<dyn Motor>),
            || Disponibilidad::Lista("DeepSeek".into()),
            false,
        );
        assert_eq!(
            p.pedir(&peticion()).unwrap_err().codigo,
            CodigoDeFalloIa::Servicio
        );
        let sin = ProveedorConMotor::new(
            || None,
            || Disponibilidad::SinClave("DeepSeek".into()),
            false,
        );
        assert_eq!(
            sin.pedir(&peticion()).unwrap_err().codigo,
            CodigoDeFalloIa::SinClave
        );
        assert!(!sin.ve_imagenes());
    }

    #[test]
    fn de_punta_a_punta_con_el_motor_guionado() {
        let m: Arc<dyn Motor> = Arc::new(MotorGuionado::nuevo(vec![Respuesta::de_texto(
            "```json\n{\"filas\":[{\"tit001\":\"A-301 Cubiertas\",\"hoj001\":\"3 hojas\",\"est001\":\"emitido\"}]}\n```",
        )]));
        let prov = ProveedorConMotor::new(
            move || Some(m.clone()),
            || Disponibilidad::Lista("DeepSeek".into()),
            false,
        );
        let a = AsistenteDeFilas::new(Box::new(prov), Dia::nuevo(2026, 12, 13).unwrap(), "UTC");
        let base = Muestras::registro_de_planos(None);
        let origen = Origen::Texto {
            texto: "A-301 Cubiertas, 3 hojas, emitido".into(),
            nombre: "pegado".into(),
            mensajes: Vec::new(),
        };
        let r = TitulosDeRelacion::ninguna();
        let i = a.interprete_de(&base, r.clone());
        let p = a
            .proponer(&base, &ModoIa::Crear, Some(&origen), false, &r, &i)
            .unwrap();
        let f = &p.filas[0];
        assert_eq!(f.validos().len(), 3);
        assert_eq!(f.convertidos(), 2);
    }
}
