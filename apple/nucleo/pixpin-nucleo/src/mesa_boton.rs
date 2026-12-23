//! **Editar las acciones de un BOTON en la Mesa del Mac** (Windows 045e1991,
//! `ventana_chat/mesa/boton.rs`): el texto, «Pedir confirmación» y las
//! acciones (poner un valor, crear una fila, abrir un enlace), con sus
//! valores. Lo puro es `pindesk_bases::interfaz::editor_de_boton`; aquí, el
//! borrador mientras la hoja está abierta. Se guarda con la propiedad
//! (`guardar_propiedad`), en el mismo paso de deshacer.

use std::collections::BTreeSet;

use pindesk_bases::interfaz::editor_de_boton::{self as ed, ClaseDeAccion, Eleccion, Ruta};
use pindesk_bases::modelo::*;

use super::{MesaMac, catalogo, hoy};

/// El borrador de un boton: de que base y propiedad (nada: la nueva).
#[derive(Debug, Clone)]
pub(super) struct Borrador {
    base: String,
    prop: Option<String>,
    texto: String,
    confirmar: bool,
    acciones: Vec<AccionDeBoton>,
}

impl Borrador {
    /// La config que se guarda si es el de `base`/`prop`.
    pub(super) fn config_para(&self, base: &str, prop: Option<&str>) -> Option<ConfigProp> {
        (self.base == base && self.prop.as_deref() == prop).then(|| ConfigProp::Boton {
            texto: self.texto.clone(),
            acciones: self.acciones.clone(),
            confirmar: self.confirmar,
        })
    }
}

/// Algo que se elige (una propiedad, una base).
#[derive(Debug, Clone, PartialEq, uniffi::Record)]
pub struct ElegibleMac {
    pub id: String,
    pub nombre: String,
}

/// Lo que se ofrece para un valor: `clave` es «hoy», «ahora», «yo»,
/// «esta», «escribir», «marcada», «filas», «vaciar» u «op:<id>».
#[derive(Debug, Clone, PartialEq, uniffi::Record)]
pub struct EleccionDeBotonMac {
    pub clave: String,
    pub texto: String,
    pub puesta: bool,
}

/// Un valor de una accion. `ruta_prop`: nada en «Poner un valor», la
/// propiedad de la fila nueva en «Crear una fila».
#[derive(Debug, Clone, PartialEq, uniffi::Record)]
pub struct ValorDeBotonMac {
    pub ruta_prop: Option<String>,
    pub prop: String,
    pub nombre: String,
    /// Lo puesto, como se lee.
    pub puesto: String,
    pub elecciones: Vec<EleccionDeBotonMac>,
    /// Si se escribe: lo escrito.
    pub escrito: Option<String>,
    /// Si es una relacion: la base de sus filas y las elegidas.
    pub filas_de: Option<String>,
    pub filas: Vec<String>,
    pub varias: bool,
}

/// Una accion: «poner», «crear», «abrir» o «desconocida».
#[derive(Debug, Clone, PartialEq, uniffi::Record)]
pub struct AccionDeBotonMac {
    pub clase: String,
    /// «Crear una fila»: en que base (nada: esta).
    pub base: Option<String>,
    /// «Abrir un enlace»: la propiedad URL.
    pub enlace: Option<String>,
    pub valores: Vec<ValorDeBotonMac>,
    /// Las propiedades que se pueden poner (de esta base o de la de destino).
    pub ponibles: Vec<ElegibleMac>,
}

/// El editor entero, para pintarlo.
#[derive(Debug, Clone, PartialEq, uniffi::Record)]
pub struct EditorDeBotonMac {
    pub texto: String,
    pub confirmar: bool,
    pub acciones: Vec<AccionDeBotonMac>,
    pub urls: Vec<ElegibleMac>,
    pub otras_bases: Vec<ElegibleMac>,
}

fn clave(e: &Eleccion) -> String {
    match e {
        Eleccion::Hoy => "hoy".into(),
        Eleccion::Ahora => "ahora".into(),
        Eleccion::Yo => "yo".into(),
        Eleccion::EstaFila => "esta".into(),
        Eleccion::Escribir => "escribir".into(),
        Eleccion::Opcion(id, _) => format!("op:{}", id.0),
        Eleccion::Marcada => "marcada".into(),
        Eleccion::Filas => "filas".into(),
        Eleccion::Vaciar => "vaciar".into(),
    }
}

fn ruta(i: u32, prop: Option<String>) -> Ruta {
    Ruta { accion: i as usize, prop: prop.map(IdProp::new) }
}

impl MesaMac {
    fn borrador(&self) -> Option<Borrador> {
        self.boton.lock().unwrap_or_else(|e| e.into_inner()).clone()
    }

    /// Esta base y la de `id` (nada: esta).
    fn esquemas(&self, esta: &str) -> Option<(Base, Box<dyn Fn(&IdBase) -> Option<Base>>)> {
        let mut d = self.dentro.lock().unwrap_or_else(|e| e.into_inner());
        let e = d.abrir(esta)?;
        let b = e.base()?.clone();
        let repo = e.repo().clone();
        let id = b.id.clone();
        let copia = b.clone();
        Some((
            b,
            Box::new(move |x: &IdBase| if *x == id { Some(copia.clone()) } else { repo.borrow().base(x) }),
        ))
    }

    /// Cambia las acciones del borrador con `f(acciones, esta, otra_base)`.
    fn cambiar(&self, f: impl FnOnce(&mut Vec<AccionDeBoton>, &Base, &dyn Fn(&IdBase) -> Option<Base>)) -> bool {
        let Some(mut b) = self.borrador() else { return false };
        let Some((esta, otra)) = self.esquemas(&b.base) else { return false };
        f(&mut b.acciones, &esta, &*otra);
        *self.boton.lock().unwrap_or_else(|e| e.into_inner()) = Some(b);
        true
    }
}

/// La base de la que son las propiedades de la accion `i`.
fn esquema_de(l: &[AccionDeBoton], i: usize, esta: &Base, otra: &dyn Fn(&IdBase) -> Option<Base>) -> Option<Base> {
    match l.get(i)? {
        AccionDeBoton::CrearFila { base: Some(id), .. } if *id != esta.id => otra(id),
        _ => Some(esta.clone()),
    }
}

#[uniffi::export]
impl MesaMac {
    /// Empieza a editar el boton `prop` de la base `id` (nada: uno nuevo).
    pub fn boton_empezar(&self, id: String, prop: Option<String>) {
        let guardado = {
            let mut d = self.dentro.lock().unwrap_or_else(|e| e.into_inner());
            prop.as_ref()
                .and_then(|p| d.abrir(&id)?.base()?.propiedad(&IdProp::new(p.clone())).map(|p| p.config.clone()))
        };
        let (texto, acciones, confirmar) = match guardado {
            Some(ConfigProp::Boton { texto, acciones, confirmar }) => (texto, acciones, confirmar),
            _ => (String::new(), Vec::new(), false),
        };
        *self.boton.lock().unwrap_or_else(|e| e.into_inner()) =
            Some(Borrador { base: id, prop, texto, confirmar, acciones });
    }

    /// El editor como está, para pintarlo.
    pub fn boton_editor(&self, locale: String) -> Option<EditorDeBotonMac> {
        let cat = catalogo(&locale);
        let b = self.borrador()?;
        let (esta, otra) = self.esquemas(&b.base)?;
        let (formateador, otras_bases) = {
            let mut d = self.dentro.lock().unwrap_or_else(|e| e.into_inner());
            let e = d.abrir(&b.base)?;
            let l = e
                .repo()
                .borrow()
                .bases()
                .into_iter()
                .filter(|x| x.id != esta.id && !x.id.es_del_sistema())
                .map(|x| ElegibleMac { id: x.id.0, nombre: if x.nombre.trim().is_empty() { cat.t("col-sin-nombre") } else { x.nombre } })
                .collect::<Vec<_>>();
            (e.formateador.clone(), l)
        };
        let dia = hoy();
        let ponibles = |x: &Base| ed::ponibles(x).into_iter().map(|p| ElegibleMac { id: p.id.0.clone(), nombre: p.nombre.clone() }).collect::<Vec<_>>();
        let valor = |x: &Base, r: &Ruta, en_esta: bool| -> Option<ValorDeBotonMac> {
            let (id, v) = ed::valor(&b.acciones, r)?;
            let p = x.propiedad(id);
            let nombre = p.map_or_else(|| cat.t("col-boton-m-borrada"), |p| p.nombre.clone());
            let Some(p) = p else {
                return Some(ValorDeBotonMac { ruta_prop: r.prop.as_ref().map(|p| p.0.clone()), prop: id.0.clone(), nombre, puesto: String::new(), elecciones: Vec::new(), escrito: None, filas_de: None, filas: Vec::new(), varias: false });
            };
            let puesto = match v {
                None => cat.t("col-vaciar"),
                Some(ValorPlantilla::Hoy) => cat.t("col-pla-rel-hoy"),
                Some(ValorPlantilla::Ahora) => cat.t("col-pla-rel-ahora"),
                Some(ValorPlantilla::Yo) => cat.t("col-pla-rel-yo"),
                Some(ValorPlantilla::EstaPagina) => cat.t("col-boton-esta-fila"),
                Some(ValorPlantilla::Fijo(f)) => {
                    let t = formateador.valor(p, Some(f), &dia, &|_| None);
                    if t.trim().is_empty() || ed::se_escribe(p, v) { cat.t("col-boton-elegir") } else { t }
                }
            };
            let elecciones = ed::elecciones(p, en_esta, &esta.id)
                .iter()
                .map(|e| EleccionDeBotonMac {
                    clave: clave(e),
                    texto: match e {
                        Eleccion::Hoy => cat.t("col-pla-rel-hoy"),
                        Eleccion::Ahora => cat.t("col-pla-rel-ahora"),
                        Eleccion::Yo => cat.t("col-pla-rel-yo"),
                        Eleccion::EstaFila => cat.t("col-boton-esta-fila"),
                        Eleccion::Escribir | Eleccion::Filas => cat.t("col-boton-elegir"),
                        Eleccion::Opcion(_, n) => n.clone(),
                        Eleccion::Marcada => cat.t("col-fmt-si"),
                        Eleccion::Vaciar => cat.t("col-vaciar"),
                    },
                    puesta: ed::puesta(e, v),
                })
                .collect();
            let escrito = match v {
                Some(ValorPlantilla::Fijo(f)) if ed::se_escribe(p, v) => Some(match f {
                    Valor::Texto(t) => t.clone(),
                    otro => {
                        let mut d = self.dentro.lock().unwrap_or_else(|e| e.into_inner());
                        d.abrir(&b.base).map(|e| e.texto_para_editar(p, Some(otro))).unwrap_or_default()
                    }
                }),
                _ => None,
            };
            let (filas_de, varias) = match &p.config {
                ConfigProp::Relacion { destino, varias, .. } => (Some(destino.0.clone()), *varias),
                _ => (None, false),
            };
            let filas = match v {
                Some(ValorPlantilla::Fijo(Valor::Relacion(l))) => l.iter().map(|f| f.0.clone()).collect(),
                _ => Vec::new(),
            };
            Some(ValorDeBotonMac { ruta_prop: r.prop.as_ref().map(|p| p.0.clone()), prop: id.0.clone(), nombre, puesto, elecciones, escrito, filas_de, filas, varias })
        };
        let acciones = b
            .acciones
            .iter()
            .enumerate()
            .map(|(i, a)| match a {
                AccionDeBoton::Poner { .. } => AccionDeBotonMac {
                    clase: "poner".into(),
                    base: None,
                    enlace: None,
                    valores: valor(&esta, &Ruta::de(i), true).into_iter().collect(),
                    ponibles: ponibles(&esta),
                },
                AccionDeBoton::CrearFila { base, valores } => {
                    let destino = esquema_de(&b.acciones, i, &esta, &*otra);
                    AccionDeBotonMac {
                        clase: "crear".into(),
                        base: base.as_ref().filter(|x| **x != esta.id).map(|x| x.0.clone()),
                        enlace: None,
                        valores: destino
                            .as_ref()
                            .map(|d| valores.keys().filter_map(|p| valor(d, &Ruta::en(i, p.clone()), false)).collect())
                            .unwrap_or_default(),
                        ponibles: destino.as_ref().map(ponibles).unwrap_or_default(),
                    }
                }
                AccionDeBoton::Abrir(p) => AccionDeBotonMac { clase: "abrir".into(), base: None, enlace: Some(p.0.clone()), valores: Vec::new(), ponibles: Vec::new() },
                _ => AccionDeBotonMac { clase: "desconocida".into(), base: None, enlace: None, valores: Vec::new(), ponibles: Vec::new() },
            })
            .collect();
        let urls = esta
            .vivas()
            .into_iter()
            .filter(|p| p.tipo == TipoProp::Url)
            .map(|p| ElegibleMac { id: p.id.0.clone(), nombre: p.nombre.clone() })
            .collect();
        Some(EditorDeBotonMac { texto: b.texto, confirmar: b.confirmar, acciones, urls, otras_bases })
    }

    /// El texto del boton (hasta 60 letras).
    pub fn boton_texto(&self, texto: String) {
        if let Some(b) = self.boton.lock().unwrap_or_else(|e| e.into_inner()).as_mut() {
            b.texto = texto.trim().chars().take(ed::TEXTO_MAX).collect();
        }
    }

    /// «Pedir confirmación».
    pub fn boton_confirmar(&self, si: bool) {
        if let Some(b) = self.boton.lock().unwrap_or_else(|e| e.into_inner()).as_mut() {
            b.confirmar = si;
        }
    }

    /// Añade una accion: «poner», «crear» o «abrir». Falso si en la base no
    /// hay con que (sin propiedad URL no se abre nada).
    pub fn boton_anadir(&self, clase: String) -> bool {
        let clase = match clase.as_str() {
            "poner" => ClaseDeAccion::Poner,
            "crear" => ClaseDeAccion::Crear,
            "abrir" => ClaseDeAccion::Abrir,
            _ => return false,
        };
        let mut hecho = false;
        self.cambiar(|l, esta, _| {
            if let Some(a) = ed::nueva(clase, esta) {
                l.push(a);
                hecho = true;
            }
        });
        hecho
    }

    pub fn boton_quitar(&self, accion: u32) {
        self.cambiar(|l, _, _| {
            if (accion as usize) < l.len() {
                l.remove(accion as usize);
            }
        });
    }

    /// Sube (-1) o baja (+1) una accion.
    pub fn boton_mover(&self, accion: u32, delta: i32) {
        self.cambiar(|l, _, _| ed::mover(l, accion as usize, delta));
    }

    /// En que base crea la fila (la de esta base: la abierta).
    pub fn boton_base(&self, accion: u32, base: String) {
        self.cambiar(|l, esta, _| ed::cambiar_base(l, accion as usize, &IdBase::new(base), &esta.id));
    }

    pub fn boton_anadir_valor(&self, accion: u32) {
        self.cambiar(|l, esta, otra| {
            if let Some(d) = esquema_de(l, accion as usize, esta, otra) {
                ed::anadir_valor(l, accion as usize, &d, &esta.id);
            }
        });
    }

    pub fn boton_quitar_valor(&self, accion: u32, prop: String) {
        self.cambiar(|l, _, _| ed::poner(l, &ruta(accion, Some(prop)), None));
    }

    /// Otra propiedad en el valor, con su valor inicial.
    pub fn boton_propiedad(&self, accion: u32, ruta_prop: Option<String>, nueva: String) {
        self.cambiar(|l, esta, otra| {
            let r = ruta(accion, ruta_prop);
            if let Some(p) = esquema_de(l, r.accion, esta, otra).and_then(|d| d.propiedad(&IdProp::new(nueva)).cloned()) {
                ed::cambiar_propiedad(l, &r, &p, &esta.id);
            }
        });
    }

    /// Elige lo que se pone (`clave` de [`EleccionDeBotonMac`]).
    pub fn boton_elegir(&self, accion: u32, ruta_prop: Option<String>, clave_elegida: String) {
        self.cambiar(|l, esta, otra| {
            let r = ruta(accion, ruta_prop);
            let Some((id, v)) = ed::valor(l, &r) else { return };
            let Some(p) = esquema_de(l, r.accion, esta, otra).and_then(|d| d.propiedad(id).cloned()) else { return };
            let en_esta = r.prop.is_none();
            let Some(e) = ed::elecciones(&p, en_esta, &esta.id).into_iter().find(|e| clave(e) == clave_elegida) else { return };
            let nuevo = ed::elegido(&p, &e, v);
            ed::poner(l, &r, nuevo);
        });
    }

    /// Lo escrito en un valor, convertido a su tipo; si no vale, se queda
    /// como texto y el boton avisara al pulsarlo.
    pub fn boton_escribir(&self, accion: u32, ruta_prop: Option<String>, texto: String) {
        let Some(b) = self.borrador() else { return };
        let r = ruta(accion, ruta_prop);
        let v = {
            let Some((esta, otra)) = self.esquemas(&b.base) else { return };
            let Some((id, _)) = ed::valor(&b.acciones, &r) else { return };
            let Some(p) = esquema_de(&b.acciones, r.accion, &esta, &*otra).and_then(|d| d.propiedad(id).cloned()) else { return };
            let mut d = self.dentro.lock().unwrap_or_else(|e| e.into_inner());
            let Some(e) = d.abrir(&b.base) else { return };
            match e.valor_de_texto(&p, &texto) {
                Some(Some(v)) => v,
                Some(None) => Valor::Texto(String::new()),
                None => Valor::Texto(texto.trim().to_string()),
            }
        };
        self.cambiar(|l, _, _| ed::poner(l, &r, Some(ValorPlantilla::Fijo(v))));
    }

    /// Pone o quita una fila de la relacion (una sola si no admite varias).
    pub fn boton_fila(&self, accion: u32, ruta_prop: Option<String>, fila: String) {
        self.cambiar(|l, esta, otra| {
            let r = ruta(accion, ruta_prop);
            let Some((id, v)) = ed::valor(l, &r) else { return };
            let varias = matches!(
                esquema_de(l, r.accion, esta, otra).and_then(|d| d.propiedad(id).map(|p| p.config.clone())),
                Some(ConfigProp::Relacion { varias: true, .. })
            );
            let mut filas: BTreeSet<IdFila> = match v {
                Some(ValorPlantilla::Fijo(Valor::Relacion(l))) => l.clone(),
                _ => Default::default(),
            };
            let f = IdFila::new(fila);
            if !filas.remove(&f) {
                if !varias {
                    filas.clear();
                }
                filas.insert(f);
            }
            ed::poner(l, &r, Some(ValorPlantilla::Fijo(Valor::Relacion(filas))));
        });
    }

    /// La propiedad URL que abre la accion.
    pub fn boton_enlace(&self, accion: u32, prop: String) {
        self.cambiar(|l, _, _| {
            if let Some(x @ AccionDeBoton::Abrir(_)) = l.get_mut(accion as usize) {
                *x = AccionDeBoton::Abrir(IdProp::new(prop));
            }
        });
    }
}
