//! **Una foto de la pagina** (Android `Instantanea.kt`): lo que devuelve el
//! guion [`crate::guion::instantanea`], leido. Es lo que ve el agente en cada
//! paso, en el texto compacto de [`Instantanea::para_el_modelo`] (como un
//! arbol de accesibilidad: un renglon por elemento, con su numero).
//!
//! El valor de un campo de contraseña o de pago **nunca** se queda, aunque la
//! pagina lo mande.

use serde_json::Value;

use crate::extraer;
use crate::texto::{con_puntos, cortar, largo};

/// Lo mas que se le da al modelo de una pagina.
pub const MAXIMO_PARA_EL_MODELO: usize = 6000;

/// Un elemento con el que se puede hacer algo.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct Elemento {
    pub id: i64,
    /// enlace, boton, campo, texto, lista, casilla u opcion.
    pub rol: String,
    pub nombre: String,
    pub valor: Option<String>,
    /// El `type` de un `<input>`.
    pub tipo: Option<String>,
    pub enlace: Option<String>,
    pub opciones: Vec<String>,
    pub formulario: Option<i64>,
    /// Contraseña o pago segun la pagina: su valor nunca llega.
    pub sensible: bool,
    pub marcado: Option<bool>,
    pub autocompletar: Option<String>,
    /// El `name` (o el `id`) del campo.
    pub campo: Option<String>,
    pub obligatorio: bool,
    pub desactivado: bool,
    pub descarga: bool,
    /// «menu», «pie», «lateral» o `None` (el contenido).
    pub zona: Option<String>,
    /// El texto de la tarjeta en la que esta, si dice mas que el nombre.
    pub contexto: Option<String>,
}

impl Elemento {
    pub fn editable(&self) -> bool {
        self.rol == "campo" || self.rol == "texto"
    }
}

/// **Una ficha de resultado** (`a0`, `a1`…): titulo, texto, el elemento con
/// que se abre y los precios y horas que trae.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct Articulo {
    pub n: usize,
    pub titulo: String,
    pub texto: String,
    pub id: Option<i64>,
    pub precios: Vec<String>,
    pub horas: Vec<String>,
}

impl Articulo {
    /// En un renglon: «a0 «IB3166» 17:40 · 19:05 · 89 € — … → [23]».
    pub fn renglon(&self) -> String {
        let mut s = format!("a{} «", self.n);
        if self.titulo.trim().is_empty() {
            s.push_str(&cortar(&self.texto, 60));
        } else {
            s.push_str(&self.titulo);
        }
        s.push('»');
        if !self.horas.is_empty() {
            s.push(' ');
            s.push_str(
                &self
                    .horas
                    .iter()
                    .take(4)
                    .cloned()
                    .collect::<Vec<_>>()
                    .join(" · "),
            );
        }
        if !self.precios.is_empty() {
            s.push_str(" · ");
            s.push_str(
                &self
                    .precios
                    .iter()
                    .take(2)
                    .cloned()
                    .collect::<Vec<_>>()
                    .join(" / "),
            );
        }
        let resto = self
            .texto
            .strip_prefix(&self.titulo)
            .unwrap_or(&self.texto)
            .trim();
        if !resto.is_empty() {
            s.push_str(" — ");
            s.push_str(&con_puntos(resto, 110));
        }
        if let Some(id) = self.id {
            s.push_str(&format!(" → [{id}]"));
        }
        s
    }
}

/// Un formulario: su numero, su nombre, a que servidor manda, como y si es
/// un buscador.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct Formulario {
    pub id: i64,
    pub nombre: String,
    pub servidor: String,
    pub metodo: String,
    pub busqueda: bool,
}

/// **La foto** de la pagina de ahora.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct Instantanea {
    pub url: String,
    pub titulo: String,
    pub encabezados: Vec<String>,
    pub texto: String,
    pub elementos: Vec<Elemento>,
    pub formularios: Vec<Formulario>,
    /// Un captcha a la vista (reCAPTCHA, hCaptcha, Turnstile…).
    pub captcha: bool,
    /// Habia mas elementos de los que caben.
    pub mas: bool,
    /// Por donde va el desplazamiento (0 arriba, 1 abajo).
    pub posicion: f64,
    /// Las tarjetas repetidas (vuelos, productos, resultados) como fichas.
    pub articulos: Vec<Articulo>,
}

/// El dominio de una direccion («pccomponentes.com»).
pub fn dominio_de(url: &str) -> String {
    let sin = url.split_once("://").map_or(url, |(_, r)| r);
    let d = sin.split(['/', '?', '#']).next().unwrap_or("");
    let d = d.rsplit_once('@').map_or(d, |(_, r)| r);
    let d = d.split(':').next().unwrap_or("").to_lowercase();
    d.strip_prefix("www.").map(str::to_string).unwrap_or(d)
}

const ZONAS: [&str; 3] = ["menu", "pie", "lateral"];

fn s(o: &Value, k: &str) -> Option<String> {
    o.get(k).and_then(Value::as_str).map(str::to_string)
}

fn b(o: &Value, k: &str) -> bool {
    o.get(k).and_then(Value::as_bool) == Some(true)
}

fn n(o: &Value, k: &str) -> Option<i64> {
    o.get(k).and_then(Value::as_i64)
}

fn lista(o: &Value, k: &str, cada: usize, cuantas: usize) -> Vec<String> {
    o.get(k)
        .and_then(Value::as_array)
        .map(|a| {
            a.iter()
                .filter_map(|x| x.as_str().map(|t| cortar(t, cada)))
                .take(cuantas)
                .collect()
        })
        .unwrap_or_default()
}

impl Instantanea {
    pub fn elemento(&self, id: i64) -> Option<&Elemento> {
        self.elementos.iter().find(|e| e.id == id)
    }

    pub fn formulario(&self, id: Option<i64>) -> Option<&Formulario> {
        let id = id?;
        self.formularios.iter().find(|f| f.id == id)
    }

    /// Los campos de un formulario (los que se ven).
    pub fn campos_de(&self, formulario: i64) -> Vec<&Elemento> {
        self.elementos
            .iter()
            .filter(|e| {
                e.formulario == Some(formulario)
                    && (e.editable() || matches!(e.rol.as_str(), "lista" | "casilla" | "opcion"))
            })
            .collect()
    }

    pub fn dominio(&self) -> String {
        dominio_de(&self.url)
    }

    /// **Lee lo que devolvio el guion.** `crudo` es el JSON o, como lo da
    /// `ExecuteScript`, ese JSON dentro de una cadena JSON.
    pub fn de_json(crudo: &str) -> Result<Instantanea, String> {
        const MAL: &str = "la página no devolvió una foto legible";
        let mut v: Value = serde_json::from_str(crudo).map_err(|_| MAL.to_string())?;
        if let Value::String(t) = &v {
            v = serde_json::from_str(t).map_err(|_| MAL.to_string())?;
        }
        if !v.is_object() {
            return Err("la página no devolvió una foto".into());
        }
        let elementos: Vec<Elemento> = v
            .get("e")
            .and_then(Value::as_array)
            .map(|a| {
                a.iter()
                    .filter_map(|el| {
                        let id = n(el, "i")?;
                        let sensible = b(el, "s");
                        Some(Elemento {
                            id,
                            rol: s(el, "r").unwrap_or_else(|| "boton".into()),
                            nombre: cortar(&s(el, "n").unwrap_or_default(), 120),
                            // Aunque la pagina mande el valor de un campo
                            // sensible, no se queda.
                            valor: if sensible {
                                None
                            } else {
                                s(el, "v").map(|x| cortar(&x, 120))
                            },
                            tipo: s(el, "t"),
                            enlace: s(el, "h").map(|x| cortar(&x, 300)),
                            opciones: lista(el, "o", 60, 40),
                            formulario: n(el, "f"),
                            sensible,
                            marcado: el.get("c").and_then(Value::as_bool),
                            autocompletar: s(el, "ac"),
                            campo: s(el, "nm"),
                            obligatorio: b(el, "q"),
                            desactivado: b(el, "x"),
                            descarga: b(el, "d"),
                            zona: s(el, "g").filter(|z| ZONAS.contains(&z.as_str())),
                            contexto: s(el, "cx")
                                .map(|x| cortar(&x, 160))
                                .filter(|x| !x.trim().is_empty()),
                        })
                    })
                    .take(crate::guion::MAX_ELEMENTOS * 2)
                    .collect()
            })
            .unwrap_or_default();
        let formularios = v
            .get("fo")
            .and_then(Value::as_array)
            .map(|a| {
                a.iter()
                    .filter_map(|f| {
                        Some(Formulario {
                            id: n(f, "f")?,
                            nombre: s(f, "n").unwrap_or_default(),
                            servidor: s(f, "a").unwrap_or_default(),
                            metodo: s(f, "m").unwrap_or_else(|| "get".into()),
                            busqueda: b(f, "b"),
                        })
                    })
                    .collect()
            })
            .unwrap_or_default();
        let articulos = v
            .get("it")
            .and_then(Value::as_array)
            .map(|a| {
                a.iter()
                    .filter(|x| x.is_object())
                    .take(crate::guion::MAX_ARTICULOS)
                    .enumerate()
                    .map(|(i, x)| {
                        let texto = cortar(&s(x, "tx").unwrap_or_default(), 400);
                        Articulo {
                            n: i,
                            titulo: cortar(&s(x, "n").unwrap_or_default(), 120),
                            precios: extraer::precios(&texto),
                            horas: extraer::horas(&texto),
                            texto,
                            id: n(x, "i"),
                        }
                    })
                    .collect()
            })
            .unwrap_or_default();
        Ok(Instantanea {
            url: s(&v, "u").unwrap_or_default(),
            titulo: cortar(&s(&v, "ti").unwrap_or_default(), 160),
            encabezados: lista(&v, "h", 120, 12),
            texto: cortar(
                &s(&v, "tx").unwrap_or_default(),
                crate::guion::MAX_TEXTO * 2,
            ),
            elementos,
            formularios,
            captcha: b(&v, "cap"),
            mas: b(&v, "mas"),
            posicion: v
                .get("y")
                .and_then(Value::as_f64)
                .map_or(0.0, |y| y.clamp(0.0, 1.0)),
            articulos,
        })
    }

    /// **La pagina para el modelo**, en texto compacto y acotado a `maximo`
    /// caracteres: titulo y direccion, encabezados, formularios, un renglon
    /// por elemento, las fichas y un trozo del texto.
    pub fn para_el_modelo(&self, maximo: usize) -> String {
        let mut sb = String::new();
        let titulo = if self.titulo.trim().is_empty() {
            self.dominio()
        } else {
            self.titulo.clone()
        };
        sb.push_str(&format!(
            "Página: «{titulo}» — {}\n",
            cortar(&self.url, 200)
        ));
        if self.captcha {
            sb.push_str("⚠ La página muestra un captcha.\n");
        }
        if !self.encabezados.is_empty() {
            sb.push_str(&format!("Encabezados: {}\n", self.encabezados.join(" | ")));
        }
        if !self.formularios.is_empty() {
            let dominio = self.dominio();
            let fs: Vec<String> = self
                .formularios
                .iter()
                .map(|f| {
                    let mut t = format!("f{}", f.id);
                    if f.busqueda {
                        t.push_str(" búsqueda");
                    }
                    if !f.nombre.trim().is_empty() {
                        t.push_str(&format!(" «{}»", f.nombre));
                    }
                    if f.metodo == "post" {
                        t.push_str(" (post)");
                    }
                    if !f.servidor.trim().is_empty()
                        && dominio_de(&format!("https://{}", f.servidor)) != dominio
                    {
                        t.push_str(&format!(" → {}", f.servidor));
                    }
                    t
                })
                .collect();
            sb.push_str(&format!("Formularios: {}\n", fs.join("; ")));
        }
        sb.push_str("Elementos (usa su número):\n");
        let texto_max = (maximo / 3).max(400);
        let limite = maximo.saturating_sub(texto_max);
        let mut cortados = 0;
        let mut len = largo(&sb);
        for e in &self.elementos {
            let l = self.renglon(e);
            let ll = largo(&l);
            if len + ll + 1 > limite {
                cortados += 1;
                continue;
            }
            sb.push_str(&l);
            sb.push('\n');
            len += ll + 1;
        }
        if cortados > 0 || self.mas {
            let t = "(… hay más elementos: desplaza para verlos)\n";
            sb.push_str(t);
            len += largo(t);
        }
        if !self.articulos.is_empty() {
            let t = "Resultados en la página (fichas):\n";
            sb.push_str(t);
            len += largo(t);
            for a in &self.articulos {
                let l = a.renglon();
                let ll = largo(&l);
                if len + ll + 1 > maximo.saturating_sub(200) {
                    sb.push_str("(… más fichas)\n");
                    len += 15;
                    break;
                }
                sb.push_str(&l);
                sb.push('\n');
                len += ll + 1;
            }
        }
        let queda = maximo.saturating_sub(len + 40);
        if !self.texto.trim().is_empty() && queda > 100 {
            let t = if largo(&self.texto) <= queda {
                self.texto.clone()
            } else {
                format!("{}…", cortar(&self.texto, queda).trim_end())
            };
            sb.push_str(&format!("Texto: {t}\n"));
        }
        sb.push_str(&format!(
            "Desplazamiento: {}%",
            (self.posicion * 100.0) as i64
        ));
        sb
    }

    fn renglon(&self, e: &Elemento) -> String {
        let mut s = format!("[{}] ", e.id);
        s.push_str(&match e.rol.as_str() {
            "campo" => match e.tipo.as_deref().filter(|t| *t != "text") {
                Some(t) => format!("campo {t}"),
                None => "campo".into(),
            },
            "texto" => "área de texto".into(),
            "lista" => "desplegable".into(),
            "casilla" => "casilla".into(),
            "opcion" => "opción".into(),
            "boton" => "botón".into(),
            otro => otro.into(),
        });
        if !e.nombre.trim().is_empty() {
            s.push_str(&format!(" «{}»", e.nombre));
        }
        if let Some(c) = &e.contexto {
            s.push_str(&format!(" (en «{}»)", con_puntos(c, 70)));
        }
        if e.sensible {
            s.push_str(" (contraseña o pago: lo escribe el usuario)");
        } else if let Some(v) = e.valor.as_ref().filter(|_| e.rol != "lista") {
            s.push_str(&format!(" = \"{v}\""));
        }
        if e.rol == "lista" && !e.opciones.is_empty() {
            s.push_str(": ");
            s.push_str(
                &e.opciones
                    .iter()
                    .take(12)
                    .cloned()
                    .collect::<Vec<_>>()
                    .join(" | "),
            );
            if e.opciones.len() > 12 {
                s.push_str(" | …");
            }
            if let Some(v) = &e.valor {
                s.push_str(&format!(" (elegida: {v})"));
            }
        }
        match e.marcado {
            Some(true) => s.push_str(" ✓"),
            Some(false) => s.push_str(" ☐"),
            None => {}
        }
        if let Some(h) = &e.enlace {
            s.push_str(&format!(" → {}", self.corto(h)));
        }
        if e.descarga {
            s.push_str(" (descarga)");
        }
        if let Some(f) = e.formulario {
            s.push_str(&format!(" (f{f})"));
        }
        if e.obligatorio {
            s.push_str(" *");
        }
        if e.desactivado {
            s.push_str(" (desactivado)");
        }
        match e.zona.as_deref() {
            Some("menu") => s.push_str(" (menú)"),
            Some("pie") => s.push_str(" (pie)"),
            Some("lateral") => s.push_str(" (lateral)"),
            _ => {}
        }
        s
    }

    /// **Un elemento en corto, para una opcion de Jev**: su papel, nombre,
    /// contexto y destino (sin el numero).
    pub fn descripcion(&self, e: &Elemento) -> String {
        let r = self.renglon(e);
        let sin = r.split_once("] ").map_or(r.as_str(), |(_, x)| x);
        cortar(sin, 220)
    }

    /// Un enlace en corto: sin el dominio si es de la misma pagina.
    fn corto(&self, u: &str) -> String {
        let sin_esquema = u.split_once("://").map_or(u, |(_, r)| r);
        let r = if dominio_de(u) == self.dominio() {
            format!("/{}", sin_esquema.split_once('/').map_or("", |(_, r)| r))
        } else {
            sin_esquema.to_string()
        };
        con_puntos(&r, 90)
    }
}

#[cfg(test)]
mod pruebas {
    use super::*;
    use crate::pruebas::{FICHAS, TIENDA, el};
    use serde_json::json;

    #[test]
    fn lee_la_foto_de_una_tienda() {
        let p = Instantanea::de_json(TIENDA).unwrap();
        assert_eq!(p.url, "https://www.pccomponentes.com/tarjetas-graficas");
        assert_eq!(p.dominio(), "pccomponentes.com");
        assert_eq!(p.elementos.len(), 10);
        assert_eq!(p.elemento(2).unwrap().rol, "enlace");
        assert_eq!(
            p.elemento(4).unwrap().opciones,
            vec![
                "Relevancia",
                "Precio: menor a mayor",
                "Precio: mayor a menor"
            ]
        );
        assert_eq!(p.elemento(5).unwrap().marcado, Some(true));
        assert!(p.formulario(Some(0)).unwrap().busqueda);
        assert_eq!(p.formulario(Some(1)).unwrap().metodo, "post");
        assert!((p.posicion - 0.25).abs() < 1e-9);
        // El valor de un campo de contraseña nunca se queda.
        assert!(p.elemento(6).unwrap().sensible);
        assert_eq!(p.elemento(6).unwrap().valor, None);
        assert!(
            !p.para_el_modelo(MAXIMO_PARA_EL_MODELO)
                .contains("secreta123")
        );
    }

    #[test]
    fn lee_lo_que_devuelve_execute_script_y_rechaza_lo_que_no_es_una_foto() {
        let doble = serde_json::Value::String(TIENDA.to_string()).to_string();
        assert_eq!(Instantanea::de_json(TIENDA), Instantanea::de_json(&doble));
        for malo in ["null", "\"hola\"", "[1,2]", "{no json"] {
            assert!(Instantanea::de_json(malo).is_err(), "{malo}");
        }
    }

    #[test]
    fn el_texto_para_el_modelo_tiene_un_renglon_por_elemento() {
        let t = Instantanea::de_json(TIENDA)
            .unwrap()
            .para_el_modelo(MAXIMO_PARA_EL_MODELO);
        assert!(
            t.starts_with("Página: «Tarjetas gráficas | PcComponentes»"),
            "{t}"
        );
        for x in [
            "[2] enlace «Gigabyte RTX 4070 Super 12GB» → /gigabyte-rtx-4070-super",
            "[0] campo search «Buscar»",
            "[4] desplegable «Ordenar»: Relevancia | Precio: menor a mayor | Precio: mayor a menor (elegida: Relevancia)",
            "[6] campo password «Contraseña» (contraseña o pago: lo escribe el usuario)",
            "[7] campo email «Correo» = \"ana@ejemplo.com\" (f1) *",
            "f0 búsqueda «buscador»",
            "619,90 €",
        ] {
            assert!(t.contains(x), "falta «{x}» en:\n{t}");
        }
    }

    #[test]
    fn el_texto_para_el_modelo_esta_acotado() {
        let muchos: Vec<_> = (0..400)
            .map(|i| {
                el(
                    i,
                    "enlace",
                    &format!("Producto número {i} con un nombre bastante largo"),
                    json!({"h": format!("https://x.com/p/{i}")}),
                )
            })
            .collect();
        let j = json!({"u": "https://x.com/", "ti": "X", "e": muchos, "tx": "a".repeat(10_000), "mas": true});
        let t = Instantanea::de_json(&j.to_string())
            .unwrap()
            .para_el_modelo(3000);
        assert!(t.chars().count() <= 3000, "{}", t.chars().count());
        assert!(t.contains("hay más elementos"));
    }

    #[test]
    fn las_fichas_con_sus_precios_y_horas_y_la_zona_de_cada_elemento() {
        let p = Instantanea::de_json(FICHAS).unwrap();
        assert_eq!(p.articulos.len(), 2);
        assert_eq!(p.articulos[0].horas, vec!["17:40", "18:55"]);
        assert_eq!(p.articulos[0].precios, vec!["89,90 €"]);
        assert_eq!(p.articulos[1].precios, vec!["€59"]);
        assert_eq!(p.articulos[1].horas, vec!["07:10"]);
        assert_eq!(p.elemento(4).unwrap().zona.as_deref(), Some("menu"));
        assert_eq!(p.elemento(30).unwrap().zona.as_deref(), Some("pie"));
        // Caso negativo: una zona que no es de las tres no cuenta.
        assert_eq!(p.elemento(31).unwrap().zona, None);
        let t = p.para_el_modelo(MAXIMO_PARA_EL_MODELO);
        for x in [
            "[21] botón «Seleccionar» (en «IB3166 Madrid 17:40 → Barcelona 18:55 89,90 €»)",
            "[4] enlace «Ofertas» → /ofertas (menú)",
            "Resultados en la página (fichas):\na0 «IB3166» 17:40 · 18:55 · 89,90 € — Madrid 17:40 → Barcelona 18:55 89,90 € → [21]",
        ] {
            assert!(t.contains(x), "falta «{x}» en:\n{t}");
        }
    }
}
