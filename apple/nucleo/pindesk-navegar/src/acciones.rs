//! **Las acciones del agente en el navegador** (Android
//! `AccionesDelNavegador.kt`): abrir, buscar, leer, pulsar, escribir,
//! elegir, desplazar, volver, enviar, marcar y mirar, **con las reglas de
//! [`crate::seguridad`] puestas aquí y no en el modelo**. Cada una da un
//! texto corto para el modelo o `Err` con el motivo.
//!
//! El navegador de verdad (la ventana con el WebView2, en la app) llega como
//! una [`Fachada`]; en las pruebas, uno de mentira.

use serde_json::Value;

use crate::guion;
use crate::instantanea::{Elemento, Instantanea, MAXIMO_PARA_EL_MODELO, dominio_de};
use crate::seguridad::{self, Riesgo};
use crate::texto::cortar;

/// **El navegador visto desde el agente.** Bloquea: se llama desde el hilo
/// del turno, nunca desde el de la ventana.
pub trait Fachada {
    /// La dirección de ahora (o `None` si aún no hay página).
    fn url(&self) -> Option<String>;
    /// **Abre** `url` y espera a que cargue (como mucho unos segundos).
    fn abrir(&self, url: &str) -> Result<(), String>;
    /// **Corre un guion** y da lo que devolvió (el JSON tal cual), o `None`.
    fn guion(&self, js: &str) -> Option<String>;
    /// Tras una acción: espera a que cargue si empezó a navegar.
    fn esperar_tras_accion(&self);
    /// Vuelve a la página de antes; `false` si no había.
    fn atras(&self) -> bool;
    /// Una captura de lo que se ve (JPEG), o `None`.
    fn captura(&self) -> Option<Vec<u8>>;
}

/// Pregunta al usuario; `true` si dice que sí.
pub type Confirmar<'a> = &'a dyn Fn(&str) -> bool;
/// Comprueba que una dirección se puede abrir (pública, http/https) y la da
/// limpia, o el motivo.
pub type Comprobar<'a> = &'a dyn Fn(&str) -> Result<String, String>;

/// Lo que se le dice al modelo cuando algo es de contraseña o de pago.
pub const NO_ESCRIBO: &str = "ese campo es de contraseña o de pago (o el texto parece un dato de pago): no lo escribo. Que lo escriba el usuario; pásaselo";
/// Lo más que se escribe de una vez.
pub const MAX_ESCRITO: usize = 500;
/// La foto que va tras una acción, acotada.
pub const FOTO_EN_RESULTADO: usize = 3500;

/// **Las acciones**, sobre una [`Fachada`], con quien pregunta y quien
/// comprueba las direcciones.
pub struct Acciones<'a> {
    pub fachada: &'a dyn Fachada,
    pub confirmar: Confirmar<'a>,
    pub comprobar: Comprobar<'a>,
    /// La última foto: los números de los elementos son los de ella.
    pub ultima: Option<Instantanea>,
}

impl<'a> Acciones<'a> {
    pub fn nuevas(
        fachada: &'a dyn Fachada,
        confirmar: Confirmar<'a>,
        comprobar: Comprobar<'a>,
    ) -> Acciones<'a> {
        Acciones {
            fachada,
            confirmar,
            comprobar,
            ultima: None,
        }
    }

    /// **Saca la foto de la página** de ahora.
    pub fn mirar(&mut self) -> Result<&Instantanea, String> {
        let crudo = self
            .fachada
            .guion(&guion::foto())
            .ok_or("la página no contesta (¿aún cargando?)")?;
        let i = Instantanea::de_json(&crudo)?;
        self.ultima = Some(i);
        Ok(self.ultima.as_ref().expect("recien puesta"))
    }

    /// La foto de ahora, o la última si la página no contesta.
    pub fn mirar_o_la_ultima(&mut self) -> Option<Instantanea> {
        if self.mirar().is_err() {
            return self.ultima.clone();
        }
        self.ultima.clone()
    }

    /// La foto en texto para el modelo, acotada (para ir tras una acción).
    pub fn con_foto(&self, t: String) -> String {
        match &self.ultima {
            Some(p) => format!("{t}\n{}", p.para_el_modelo(FOTO_EN_RESULTADO)),
            None => t,
        }
    }

    /// **Abre** `url` (solo http/https públicas).
    pub fn abrir_url(&mut self, url: &str) -> Result<String, String> {
        let u = url.trim();
        if u.is_empty() {
            return Err("falta la dirección".into());
        }
        let antes = u.split('/').next().unwrap_or("");
        if !seguridad::es_esquema_permitido(u) && antes.contains(':') {
            return Err("solo abro direcciones http:// o https://".into());
        }
        let buena = (self.comprobar)(u)?;
        if !seguridad::es_esquema_permitido(&buena) {
            return Err("solo abro direcciones http:// o https://".into());
        }
        self.fachada.abrir(&buena)?;
        let p = self.mirar_o_la_ultima();
        let titulo = p
            .as_ref()
            .map(|p| p.titulo.clone())
            .filter(|t| !t.trim().is_empty())
            .unwrap_or_else(|| dominio_de(&buena));
        let dominio = dominio_de(p.as_ref().map_or(buena.as_str(), |p| p.url.as_str()));
        let mut s = format!("Abierta «{titulo}» ({dominio}).");
        if p.as_ref().is_some_and(seguridad::hay_captcha) {
            s.push_str(" La página pide un captcha: pásaselo al usuario.");
        }
        Ok(s)
    }

    fn elemento(&mut self, id: i64) -> Result<Elemento, String> {
        if self.ultima.is_none() {
            self.mirar()?;
        }
        if let Some(e) = self.ultima.as_ref().and_then(|p| p.elemento(id)) {
            return Ok(e.clone());
        }
        self.mirar()?.elemento(id).cloned().ok_or_else(|| {
            format!("no hay ningún elemento [{id}] en la página de ahora: mira la página otra vez")
        })
    }

    /// Corre la acción y lee lo que contestó la página.
    fn hacer(&self, op: &str, id: i64, arg: Option<&str>) -> Result<Value, String> {
        let js = guion::accion(op, id, arg)?;
        let crudo = self.fachada.guion(&js).ok_or("la página no contestó")?;
        let mut v: Value =
            serde_json::from_str(&crudo).map_err(|_| "la página contestó algo raro".to_string())?;
        if let Value::String(t) = &v {
            v = serde_json::from_str(t).map_err(|_| "la página contestó algo raro".to_string())?;
        }
        if v.get("ok").and_then(Value::as_bool) != Some(true) {
            return Err(match v.get("err").and_then(Value::as_str) {
                Some("sin-elemento") => format!(
                    "el elemento [{id}] ya no está (la página cambió): mira la página otra vez"
                ),
                Some("sensible") => NO_ESCRIBO.into(),
                Some("no-es-campo") => format!("[{id}] no es un campo donde escribir"),
                Some("sin-opcion") => format!("esa opción no está en la lista [{id}]"),
                _ => "no se pudo".into(),
            });
        }
        Ok(v)
    }

    /// Pregunta si hace falta; sin «sí», no se hace nada.
    fn permiso(
        &self,
        riesgo: Option<Riesgo>,
        pregunta: impl FnOnce(Riesgo) -> String,
    ) -> Result<(), String> {
        let Some(r) = riesgo else { return Ok(()) };
        if (self.confirmar)(&pregunta(r)) {
            Ok(())
        } else {
            Err(format!(
                "el usuario dijo que no (era {}); no se hizo nada",
                r.en_palabras()
            ))
        }
    }

    fn nombre_o_id(e: &Elemento) -> String {
        if e.nombre.trim().is_empty() {
            format!("[{}]", e.id)
        } else {
            e.nombre.clone()
        }
    }

    fn ahora_en(&self) -> String {
        self.ultima
            .as_ref()
            .map(|p| {
                let t = if p.titulo.trim().is_empty() {
                    p.dominio()
                } else {
                    p.titulo.clone()
                };
                format!(" Ahora: «{t}».")
            })
            .unwrap_or_default()
    }

    /// **Pulsa** el elemento `id`. Lo delicado se pregunta antes.
    pub fn pulsar(&mut self, id: i64) -> Result<String, String> {
        let e = self.elemento(id)?;
        let p = self.ultima.clone();
        let riesgo = seguridad::riesgo_de_pulsar(&e, p.as_ref());
        self.permiso(riesgo, |r| {
            let que = if e.nombre.trim().is_empty() {
                format!("el elemento {id}")
            } else {
                e.nombre.clone()
            };
            let dominio = p
                .as_ref()
                .map_or("la página".to_string(), Instantanea::dominio);
            let datos = p
                .as_ref()
                .filter(|_| e.formulario.is_some())
                .map(|p| seguridad::resumen_del_formulario(e.formulario, p))
                .filter(|d| !d.is_empty())
                .map(|d| format!(" Se manda: {d}."))
                .unwrap_or_default();
            format!(
                "¿Pulso «{que}» en {dominio}? Es para {}.{datos}",
                r.en_palabras()
            )
        })?;
        self.hacer("pulsar", id, None)?;
        self.fachada.esperar_tras_accion();
        self.mirar_o_la_ultima();
        Ok(format!(
            "Pulsado «{}».{}",
            Self::nombre_o_id(&e),
            self.ahora_en()
        ))
    }

    /// **Escribe** `texto` en el campo `id` (sin enviarlo, salvo `enviar`).
    /// Nunca en un campo de contraseña o de pago, ni un número de tarjeta en
    /// ninguno.
    pub fn escribir(&mut self, id: i64, texto: &str, enviar: bool) -> Result<String, String> {
        let e = self.elemento(id)?;
        if seguridad::es_campo_prohibido(&e) || seguridad::es_dato_de_pago(texto) {
            return Err(NO_ESCRIBO.into());
        }
        if !e.editable() {
            return Err(format!(
                "[{id}] no es un campo donde escribir (es {})",
                e.rol
            ));
        }
        let t = cortar(texto, MAX_ESCRITO);
        self.hacer("escribir", id, Some(&t))?;
        if let Some(p) = self.ultima.as_mut()
            && let Some(x) = p.elementos.iter_mut().find(|x| x.id == id)
        {
            x.valor = Some(t.clone());
        }
        if enviar {
            let r = self.enviar_formulario(id)?;
            return Ok(format!("Escrito en «{}». {r}", Self::nombre_o_id(&e)));
        }
        Ok(format!(
            "Escrito «{}» en «{}».",
            cortar(&t, 60),
            Self::nombre_o_id(&e)
        ))
    }

    /// **Elige** `opcion` en la lista `id` (o marca la casilla/opción).
    pub fn elegir(&mut self, id: i64, opcion: &str) -> Result<String, String> {
        let e = self.elemento(id)?;
        if seguridad::es_campo_prohibido(&e) {
            return Err(NO_ESCRIBO.into());
        }
        let o = self.hacer("elegir", id, Some(opcion))?;
        self.fachada.esperar_tras_accion();
        let elegida = o
            .get("v")
            .and_then(Value::as_str)
            .unwrap_or(opcion)
            .to_string();
        self.mirar_o_la_ultima();
        Ok(format!(
            "Elegido «{elegida}» en «{}».",
            Self::nombre_o_id(&e)
        ))
    }

    /// **Envía el formulario** de `id`. Con datos personales, se pregunta
    /// enseñando qué va.
    pub fn enviar_formulario(&mut self, id: i64) -> Result<String, String> {
        let e = self.elemento(id)?;
        let p = match &self.ultima {
            Some(p) => p.clone(),
            None => self.mirar()?.clone(),
        };
        let riesgo = seguridad::riesgo_de_enviar(e.formulario, &p);
        self.permiso(riesgo, |r| {
            let datos = seguridad::resumen_del_formulario(e.formulario, &p);
            let adonde = p
                .formulario(e.formulario)
                .map(|f| f.servidor.clone())
                .filter(|s| !s.trim().is_empty())
                .unwrap_or_else(|| p.dominio());
            let mut s = format!(
                "¿Envío el formulario a {adonde}? Es para {}.",
                r.en_palabras()
            );
            if !datos.is_empty() {
                s.push_str(&format!(" Se manda: {datos}."));
            }
            s
        })?;
        self.hacer("enviar", id, None)?;
        self.fachada.esperar_tras_accion();
        let ahora = self.mirar_o_la_ultima();
        let mut s = format!("Enviado.{}", self.ahora_en());
        if ahora.as_ref().is_some_and(seguridad::hay_captcha) {
            s.push_str(" La página pide un captcha: pásaselo al usuario.");
        }
        Ok(s)
    }

    /// **Desplaza** la página.
    pub fn desplazar(&mut self, abajo: bool, veces: u32) -> Result<String, String> {
        for _ in 0..veces.clamp(1, 5) {
            self.hacer(
                "desplazar",
                -1,
                Some(if abajo { "abajo" } else { "arriba" }),
            )?;
        }
        self.fachada.esperar_tras_accion();
        let p = self.mirar_o_la_ultima();
        let donde = p
            .map(|p| format!(" ({}%)", (p.posicion * 100.0) as i64))
            .unwrap_or_default();
        Ok(format!(
            "Desplazado {}{donde}.",
            if abajo { "hacia abajo" } else { "hacia arriba" }
        ))
    }

    /// **Vuelve** a la página de antes.
    pub fn volver(&mut self) -> Result<String, String> {
        if !self.fachada.atras() {
            return Ok("No hay página de antes.".into());
        }
        let p = self.mirar_o_la_ultima();
        let t = p
            .map(|p| {
                if p.titulo.trim().is_empty() {
                    p.dominio()
                } else {
                    p.titulo
                }
            })
            .unwrap_or_else(|| "?".into());
        Ok(format!("Atrás: «{t}»."))
    }

    /// **Lee la página**: la foto entera para el modelo, o su texto desde
    /// `desde`.
    pub fn leer(&mut self, desde: usize) -> Result<String, String> {
        let p = self.mirar()?;
        if desde == 0 {
            return Ok(p.para_el_modelo(MAXIMO_PARA_EL_MODELO));
        }
        let trozo: String = p
            .texto
            .chars()
            .skip(desde)
            .take(MAXIMO_PARA_EL_MODELO)
            .collect();
        Ok(if trozo.trim().is_empty() {
            "No hay más texto a la vista: desplaza hacia abajo y vuelve a leer.".into()
        } else {
            trozo
        })
    }

    /// **Marca un elemento** para el usuario (un recuadro y una nota). Solo
    /// pinta.
    pub fn marcar(&mut self, id: i64, nota: &str) -> Result<String, String> {
        let e = self.elemento(id)?;
        self.hacer("marcar", id, Some(&cortar(nota, 80)))?;
        let n = if nota.trim().is_empty() {
            String::new()
        } else {
            format!(": {nota}")
        };
        Ok(format!("Marcado «{}»{n}.", Self::nombre_o_id(&e)))
    }

    /// **Una captura** de lo que se ve (JPEG).
    pub fn captura(&self) -> Result<Vec<u8>, String> {
        self.fachada
            .captura()
            .ok_or_else(|| "no se pudo hacer la captura".into())
    }
}

#[cfg(test)]
mod pruebas {
    use super::*;
    use crate::pruebas::{Falso, PaginaFalsa, el, form};
    use serde_json::json;
    use std::cell::RefCell;

    fn tienda() -> Falso {
        Falso::nuevo(vec![(
            "https://tienda.es/",
            PaginaFalsa {
                titulo: "Tienda".into(),
                elementos: vec![
                    el(0, "campo", "Buscar", json!({"t": "search", "f": 0})),
                    el(1, "boton", "Comprar ahora", json!({})),
                    el(
                        2,
                        "campo",
                        "Contraseña",
                        json!({"t": "password", "s": true}),
                    ),
                    el(3, "campo", "Correo", json!({"t": "email", "f": 1})),
                    el(4, "boton", "Enviar", json!({"t": "submit", "f": 1})),
                ],
                formularios: vec![form(0, true, "get"), form(1, false, "post")],
                ..Default::default()
            },
        )])
    }

    #[test]
    fn nunca_escribe_una_contrasena_ni_una_tarjeta() {
        let nav = tienda();
        nav.abrir("https://tienda.es/").unwrap();
        let si = |_: &str| true;
        let ok = |u: &str| Ok(u.to_string());
        let mut a = Acciones::nuevas(&nav, &si, &ok);
        assert_eq!(a.escribir(2, "secreta", false).unwrap_err(), NO_ESCRIBO);
        assert_eq!(
            a.escribir(0, "4111 1111 1111 1111", false).unwrap_err(),
            NO_ESCRIBO
        );
        assert!(a.escribir(0, "RTX 4070", false).is_ok());
        assert_eq!(nav.hechas(), vec!["escribir 0 RTX 4070"]);
    }

    #[test]
    fn pregunta_antes_de_comprar_y_de_mandar_datos() {
        let nav = tienda();
        nav.abrir("https://tienda.es/").unwrap();
        let preguntas = RefCell::new(Vec::<String>::new());
        let no = |q: &str| {
            preguntas.borrow_mut().push(q.to_string());
            false
        };
        let ok = |u: &str| Ok(u.to_string());
        let mut a = Acciones::nuevas(&nav, &no, &ok);
        let e = a.pulsar(1).unwrap_err();
        assert!(e.contains("dijo que no"), "{e}");
        a.escribir(3, "ana@ejemplo.com", false).unwrap();
        assert!(a.enviar_formulario(4).is_err());
        let p = preguntas.borrow();
        assert!(
            p[0].starts_with("¿Pulso «Comprar ahora» en tienda.es? Es para comprar o pagar."),
            "{p:?}"
        );
        assert!(
            p[1].contains("Se manda:") && p[1].contains("ana@ejemplo.com"),
            "{p:?}"
        );
        // Sin el «sí», no se pulso ni se envio nada.
        assert_eq!(nav.hechas(), vec!["escribir 3 ana@ejemplo.com"]);
    }

    #[test]
    fn solo_abre_http_y_lo_que_deja_comprobar() {
        let nav = tienda();
        let si = |_: &str| true;
        let lan = |u: &str| {
            if u.contains("192.168.") {
                Err("esa dirección es de la red de casa".to_string())
            } else {
                Ok(u.to_string())
            }
        };
        let mut a = Acciones::nuevas(&nav, &si, &lan);
        assert!(a.abrir_url("file:///C:/Windows/win.ini").is_err());
        assert!(a.abrir_url("javascript:alert(1)").is_err());
        assert!(a.abrir_url("http://192.168.1.1/").is_err());
        assert!(
            a.abrir_url("https://tienda.es/")
                .unwrap()
                .starts_with("Abierta «Tienda»")
        );
    }
}
