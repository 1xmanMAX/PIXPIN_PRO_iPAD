//! **El arbol de la pantalla** (Android `a1642fd5`, `ArbolDeLaPantalla`):
//! lo que hay abierto de PinDesk, dicho al agente sin capturas.
//!
//! En Android sale de la semantica de Compose. En el PC la interfaz es
//! Direct2D propio (no hay controles de Windows que leer con UI
//! Automation), asi que la app lo arma **de su propio estado**: las
//! ventanas apuntadas (`grupos_ventanas`), el chat de delante (`al_frente`),
//! lo que dice cada una (la seccion de Ajustes, el documento del lector) y
//! lo guardado (los chats, los ultimos mensajes). Aqui solo la forma del
//! arbol, su texto para el modelo y como se encuentra un nodo.
//!
//! Cada nodo tiene un **id estable** (sale de lo que es: `chat:<id>`,
//! `doc:<ruta>`…, acortado a `n1`, `n2`… en el orden en que se ven) y lo que
//! se puede hacer con el ([`Accion`]): `pulsar_elemento` lo hace.

/// Lo que se hace al «pulsar» un nodo: una de las cosas que sabe hacer la
/// app (la traduce a su pedido quien llama).
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Accion {
    /// Traer delante una ventana (su HWND).
    Traer(isize),
    /// Abrir un chat por su id (vacio: «Mensajes guardados»).
    AbrirChat { id: String, nombre: String },
    /// Abrir un mensaje de un chat.
    AbrirMensaje { proyecto: String, codigo: String },
    /// Abrir un documento por su ruta.
    AbrirDocumento(String),
    /// Una seccion de Ajustes.
    Ajustes(String),
    /// Una ventana de PinDesk por su nombre (`tareas`, `galeria`…).
    Ventana(String),
}

/// Un nodo del arbol.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Nodo {
    /// El id corto que se le da al modelo (`n3`); lo pone [`Arbol::numerar`].
    pub id: String,
    /// Lo que es de verdad (`chat:pr-1`): de aqui sale el corto.
    pub clave: String,
    /// ventana, lista, chat, mensaje, documento, seccion, opcion, texto…
    pub rol: String,
    pub texto: String,
    /// Lo que se sabe de su estado («abierto», «delante», «pág. 3»…).
    pub estado: Vec<String>,
    pub accion: Option<Accion>,
    pub hijos: Vec<Nodo>,
}

impl Nodo {
    pub fn nuevo(clave: impl Into<String>, rol: &str, texto: impl Into<String>) -> Nodo {
        Nodo {
            id: String::new(),
            clave: clave.into(),
            rol: rol.into(),
            texto: texto.into(),
            estado: Vec::new(),
            accion: None,
            hijos: Vec::new(),
        }
    }

    pub fn con_estado(mut self, e: impl Into<String>) -> Nodo {
        self.estado.push(e.into());
        self
    }

    pub fn con_accion(mut self, a: Accion) -> Nodo {
        self.accion = Some(a);
        self
    }

    pub fn con_hijos(mut self, h: Vec<Nodo>) -> Nodo {
        self.hijos = h;
        self
    }
}

/// **El arbol**: las ventanas de PinDesk de delante a atras.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Arbol {
    pub ventanas: Vec<Nodo>,
}

/// Lo mas que se dice de un arbol (como en Android: 150 nodos, 6000 letras).
pub const MAX_NODOS: usize = 150;
pub const MAX_LETRAS: usize = 6_000;

impl Arbol {
    /// Pone los ids cortos, en el orden en que se leen.
    pub fn numerar(&mut self) {
        fn uno(n: &mut Nodo, k: &mut usize) {
            *k += 1;
            n.id = format!("n{k}");
            for h in &mut n.hijos {
                uno(h, k);
            }
        }
        let mut k = 0;
        for v in &mut self.ventanas {
            uno(v, &mut k);
        }
    }

    /// Todos los nodos, en orden.
    pub fn nodos(&self) -> Vec<&Nodo> {
        fn uno<'a>(n: &'a Nodo, v: &mut Vec<&'a Nodo>) {
            v.push(n);
            for h in &n.hijos {
                uno(h, v);
            }
        }
        let mut v = Vec::new();
        for w in &self.ventanas {
            uno(w, &mut v);
        }
        v
    }

    /// **El nodo que se pide**: por su id corto, su clave o, si no, el
    /// primero que se llame asi (sin mirar tildes ni mayusculas; primero el
    /// nombre entero, luego un trozo).
    pub fn buscar(&self, que: &str) -> Option<&Nodo> {
        let q = que.trim();
        if q.is_empty() {
            return None;
        }
        let todos = self.nodos();
        if let Some(n) = todos
            .iter()
            .find(|n| n.id.eq_ignore_ascii_case(q) || n.clave == q)
        {
            return Some(n);
        }
        let nq = crate::fechas::normalizar(q);
        let nq = nq.trim_matches(|c: char| c == '«' || c == '»' || c == '"');
        todos
            .iter()
            .find(|n| crate::fechas::normalizar(&n.texto) == nq)
            .or_else(|| {
                todos
                    .iter()
                    .filter(|n| n.accion.is_some())
                    .find(|n| crate::fechas::normalizar(&n.texto).contains(nq))
            })
            .copied()
    }

    /// **El arbol en texto** para el modelo, sangrado: `[n3] chat «Obra»
    /// (abierto) →` (la flecha: se puede pulsar). Con tope de nodos y letras.
    pub fn para_el_modelo(&self, max_letras: usize) -> String {
        fn uno(n: &Nodo, nivel: usize, s: &mut String, k: &mut usize, max: usize) -> bool {
            if *k >= MAX_NODOS || s.len() >= max {
                return false;
            }
            *k += 1;
            let mut linea = format!("{}[{}] {}", "  ".repeat(nivel), n.id, n.rol);
            if !n.texto.is_empty() {
                let t: String = n.texto.chars().take(120).collect();
                linea.push_str(&format!(" «{}»", t.replace('\n', " ")));
            }
            if !n.estado.is_empty() {
                linea.push_str(&format!(" ({})", n.estado.join(", ")));
            }
            if n.accion.is_some() {
                linea.push_str(" →");
            }
            s.push_str(&linea);
            s.push('\n');
            for h in &n.hijos {
                if !uno(h, nivel + 1, s, k, max) {
                    return false;
                }
            }
            true
        }
        let mut s = String::new();
        if self.ventanas.is_empty() {
            return "No hay ninguna ventana de PinDesk abierta.".into();
        }
        s.push_str("Ventanas de PinDesk (la primera es la de delante; → se puede pulsar con pulsar_elemento):\n");
        let mut k = 0;
        let mut entero = true;
        for v in &self.ventanas {
            if !uno(v, 0, &mut s, &mut k, max_letras) {
                entero = false;
                break;
            }
        }
        if !entero {
            s.push_str("… (hay mas: pide un trozo con mapa_de_la_app)\n");
        }
        s.trim_end().to_string()
    }
}

#[cfg(test)]
mod pruebas {
    use super::*;

    fn arbol() -> Arbol {
        let mut a = Arbol {
            ventanas: vec![
                Nodo::nuevo("ventana:7", "ventana", "Chat · Obra")
                    .con_estado("delante")
                    .con_accion(Accion::Traer(7))
                    .con_hijos(vec![
                        Nodo::nuevo("chat:pr-1", "chat", "Obra").con_estado("abierto"),
                        Nodo::nuevo("mensaje:m9", "mensaje", "Planos.pdf").con_accion(
                            Accion::AbrirMensaje {
                                proyecto: "pr-1".into(),
                                codigo: "m9".into(),
                            },
                        ),
                    ]),
                Nodo::nuevo("ventana:9", "ventana", "Ajustes").con_hijos(vec![
                    Nodo::nuevo("seccion:voz", "seccion", "Voz")
                        .con_accion(Accion::Ajustes("voz".into())),
                ]),
            ],
        };
        a.numerar();
        a
    }

    #[test]
    fn se_lee_y_se_encuentra_por_id_o_por_nombre() {
        let a = arbol();
        let t = a.para_el_modelo(MAX_LETRAS);
        assert!(t.contains("[n1] ventana «Chat · Obra» (delante) →"), "{t}");
        assert!(t.contains("  [n3] mensaje «Planos.pdf» →"), "{t}");
        assert_eq!(a.buscar("n5").unwrap().texto, "Voz");
        assert_eq!(a.buscar("chat:pr-1").unwrap().rol, "chat");
        assert_eq!(a.buscar("«planos»").unwrap().clave, "mensaje:m9");
        assert_eq!(
            a.buscar("VOZ").unwrap().accion,
            Some(Accion::Ajustes("voz".into()))
        );
        // Caso negativo: lo que no esta no se inventa.
        assert!(a.buscar("n99").is_none());
        assert!(a.buscar("").is_none());
    }

    #[test]
    fn con_tope_dice_que_hay_mas() {
        let a = arbol();
        let t = a.para_el_modelo(60);
        assert!(
            t.ends_with("(hay mas: pide un trozo con mapa_de_la_app)"),
            "{t}"
        );
        assert_eq!(
            Arbol::default().para_el_modelo(100),
            "No hay ninguna ventana de PinDesk abierta."
        );
    }
}
