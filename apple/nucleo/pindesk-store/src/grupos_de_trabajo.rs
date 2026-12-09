//! **Los grupos como espacio de trabajo** (6-dic-2026, el dueño: «tengo un
//! PDF, un AutoCAD, un modelo de Revit, todo abierto dentro de PinDesk; lo
//! añado a un grupo, lo cierro, y mañana vuelvo y se vuelve a reabrir todo
//! ese grupo en la posición en la que estaba, en el tamaño que tenía»).
//!
//! Un grupo tiene nombre y **miembros**: un pin (una captura, una foto, una
//! ficha de un archivo) o una ventana de un visor (un PDF, un plano, un
//! modelo, una nota...). De cada miembro se guarda que es, donde estaba (su
//! colocacion de Windows y la escala del monitor en que vivia) y si se ve o
//! esta oculto por un rato. Abrir el grupo abre lo visible donde estaba;
//! cerrarlo cierra sus ventanas y apunta antes donde estaban.
//!
//! Aqui esta lo que no necesita Windows, para probarlo en cualquier sitio:
//! el fichero con su version (y los de antes, que eran una lista de
//! «ventanas»), lo de añadir, quitar, ocultar y renombrar, y como cabe un
//! rectangulo guardado en los monitores de ahora ([`encajar`]). Que es cada
//! miembro (`C`) y su colocacion (`P`) los pone la aplicacion: este crate no
//! ve ni los lectores ni `WINDOWPLACEMENT`.

use serde::de::DeserializeOwned;
use serde::{Deserialize, Serialize};

use crate::almacen::PinGuardado;

/// La version del fichero que se escribe. La 1 era una lista de grupos con
/// `ventanas`; desde la 2 es un objeto con la version, el grupo de Ctrl+G y
/// los grupos con `miembros`.
pub const VERSION: u32 = 2;

/// Cuantos grupos se guardan como mucho. Al guardar uno nuevo con todo lo
/// abierto, pasados estos se va el mas viejo (los de antes eran doce).
pub const MAXIMO: usize = 24;

fn si() -> bool {
    true
}

/// Un miembro del grupo.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(bound(
    serialize = "C: Serialize, P: Serialize",
    deserialize = "C: DeserializeOwned, P: DeserializeOwned + Default"
))]
pub struct Miembro<C, P> {
    /// Que es: con lo justo para volver a abrirlo.
    pub clase: C,
    /// Donde estaba su ventana. En un pin no se usa (va en `pin`).
    #[serde(default)]
    pub colocacion: P,
    /// Donde estaba un pin: lo que guarda el almacen mientras esta abierto,
    /// que se borra al cerrarlo.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub pin: Option<PinGuardado>,
    /// La escala (DPI en por ciento) del monitor donde estaba. 0 en los
    /// grupos de antes: entonces no se reescala.
    #[serde(default)]
    pub escala_por_cien: u32,
    /// Oculto por un rato: no se abre con el grupo, pero sigue en el.
    #[serde(default = "si")]
    pub visible: bool,
}

impl<C, P: Default> Miembro<C, P> {
    pub fn nuevo(clase: C, colocacion: P, escala_por_cien: u32) -> Self {
        Miembro {
            clase,
            colocacion,
            pin: None,
            escala_por_cien,
            visible: true,
        }
    }

    pub fn de_pin(clase: C, pin: Option<PinGuardado>) -> Self {
        Miembro {
            clase,
            colocacion: P::default(),
            escala_por_cien: pin.map_or(0, |p| p.escala_por_cien),
            pin,
            visible: true,
        }
    }
}

/// Un grupo guardado.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(bound(
    serialize = "C: Serialize, P: Serialize",
    deserialize = "C: DeserializeOwned, P: DeserializeOwned + Default"
))]
pub struct Grupo<C, P> {
    pub id: String,
    pub nombre: String,
    /// En los ficheros de la version 1 se llamaban `ventanas`.
    #[serde(alias = "ventanas", default)]
    pub miembros: Vec<Miembro<C, P>>,
    /// Milisegundos desde 1970: cuando se creo o se cambio por ultima vez.
    #[serde(default)]
    pub guardado: i64,
}

/// El fichero entero.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(bound(
    serialize = "C: Serialize, P: Serialize",
    deserialize = "C: DeserializeOwned, P: DeserializeOwned + Default"
))]
pub struct Grupos<C, P> {
    #[serde(default)]
    pub version: u32,
    /// El grupo al que va lo que se añade con Ctrl+G (el ultimo usado).
    #[serde(default)]
    pub actual: Option<String>,
    #[serde(default)]
    pub grupos: Vec<Grupo<C, P>>,
}

impl<C, P> Default for Grupos<C, P> {
    fn default() -> Self {
        Grupos {
            version: VERSION,
            actual: None,
            grupos: Vec::new(),
        }
    }
}

/// Lee el fichero: el de ahora (un objeto con su version) o el de la
/// version 1 (una lista de grupos con `ventanas`). Roto o vacio, sin grupos:
/// un fichero que no se entiende no puede tumbar la aplicacion.
pub fn leer_texto<C, P>(texto: &str) -> Grupos<C, P>
where
    C: DeserializeOwned,
    P: DeserializeOwned + Default,
{
    if let Ok(mut g) = serde_json::from_str::<Grupos<C, P>>(texto) {
        g.version = VERSION;
        return g;
    }
    match serde_json::from_str::<Vec<Grupo<C, P>>>(texto) {
        Ok(grupos) => Grupos {
            version: VERSION,
            actual: None,
            grupos,
        },
        Err(_) => Grupos::default(),
    }
}

/// El texto del fichero, siempre con la version de ahora.
pub fn escribir_texto<C: Serialize, P: Serialize>(
    g: &Grupos<C, P>,
) -> Result<String, serde_json::Error> {
    #[derive(Serialize)]
    struct Salida<'a, C, P> {
        version: u32,
        actual: &'a Option<String>,
        grupos: &'a [Grupo<C, P>],
    }
    serde_json::to_string_pretty(&Salida {
        version: VERSION,
        actual: &g.actual,
        grupos: &g.grupos,
    })
}

/// Un id que no tenga ya otro grupo (dos grupos creados en el mismo
/// milisegundo no pueden llamarse igual).
fn id_nuevo<C, P>(grupos: &[Grupo<C, P>], ahora: i64) -> String {
    let mut n = ahora;
    loop {
        let id = format!("g-{n}");
        if !grupos.iter().any(|g| g.id == id) {
            return id;
        }
        n += 1;
    }
}

fn nombre_limpio<C, P>(grupos: &[Grupo<C, P>], nombre: &str, sin_nombre: &str) -> String {
    match nombre.trim() {
        "" => format!("{sin_nombre} {}", grupos.len() + 1),
        n => n.chars().take(80).collect(),
    }
}

fn mismo_nombre(a: &str, b: &str) -> bool {
    a.to_lowercase() == b.to_lowercase()
}

/// La misma cosa dos veces (dos lectores del mismo PDF) va una vez.
fn sin_repetir<C: PartialEq, P>(miembros: Vec<Miembro<C, P>>) -> Vec<Miembro<C, P>> {
    let mut v: Vec<Miembro<C, P>> = Vec::with_capacity(miembros.len());
    for m in miembros {
        if !v.iter().any(|x| x.clase == m.clase) {
            v.push(m);
        }
    }
    v
}

impl<C: Clone + PartialEq, P: Clone> Grupos<C, P> {
    pub fn grupo(&self, id: &str) -> Option<&Grupo<C, P>> {
        self.grupos.iter().find(|g| g.id == id)
    }

    pub fn grupo_mut(&mut self, id: &str) -> Option<&mut Grupo<C, P>> {
        self.grupos.iter_mut().find(|g| g.id == id)
    }

    /// El grupo de Ctrl+G, si sigue existiendo.
    pub fn actual(&self) -> Option<&Grupo<C, P>> {
        self.actual.as_deref().and_then(|id| self.grupo(id))
    }

    /// **Guarda lo abierto como grupo**: uno con el mismo nombre se
    /// sustituye y el nuevo va primero (es `Abiertos.conGrupo` del movil).
    /// Un nombre en blanco se llama «Grupo N». Pasa a ser el de Ctrl+G.
    /// Devuelve su id.
    pub fn con_grupo(
        &mut self,
        nombre: &str,
        miembros: Vec<Miembro<C, P>>,
        ahora: i64,
        sin_nombre: &str,
    ) -> String {
        let limpio = nombre_limpio(&self.grupos, nombre, sin_nombre);
        let id = id_nuevo(&self.grupos, ahora);
        self.grupos.retain(|g| !mismo_nombre(&g.nombre, &limpio));
        self.grupos.insert(
            0,
            Grupo {
                id: id.clone(),
                nombre: limpio,
                miembros: sin_repetir(miembros),
                guardado: ahora,
            },
        );
        self.grupos.truncate(MAXIMO);
        self.actual = Some(id.clone());
        id
    }

    /// **Un grupo nuevo y vacio** (el «Nuevo grupo…» de Ctrl+Shift+G). Si ya
    /// hay uno con ese nombre se usa ese: no se borra nada. Pasa a ser el de
    /// Ctrl+G. Devuelve su id.
    pub fn nuevo_grupo(&mut self, nombre: &str, ahora: i64, sin_nombre: &str) -> String {
        let limpio = nombre_limpio(&self.grupos, nombre, sin_nombre);
        let id = match self
            .grupos
            .iter()
            .find(|g| mismo_nombre(&g.nombre, &limpio))
        {
            Some(g) => g.id.clone(),
            None => {
                let id = id_nuevo(&self.grupos, ahora);
                self.grupos.insert(
                    0,
                    Grupo {
                        id: id.clone(),
                        nombre: limpio,
                        miembros: Vec::new(),
                        guardado: ahora,
                    },
                );
                id
            }
        };
        self.actual = Some(id.clone());
        id
    }

    /// **Añade un miembro** al grupo `id` (Ctrl+G). Si ya estaba, se queda
    /// donde esta ahora y vuelve a verse. El grupo pasa a ser el de Ctrl+G.
    /// `Some(true)` si es nuevo, `Some(false)` si ya estaba, `None` si el
    /// grupo no existe.
    pub fn con_miembro(&mut self, id: &str, m: Miembro<C, P>, ahora: i64) -> Option<bool> {
        let g = self.grupo_mut(id)?;
        g.guardado = ahora;
        let nuevo = match g.miembros.iter_mut().find(|x| x.clase == m.clase) {
            Some(x) => {
                *x = m;
                false
            }
            None => {
                g.miembros.push(m);
                true
            }
        };
        self.actual = Some(id.to_string());
        Some(nuevo)
    }

    /// **El grupo que nombra otro programa** (pedido `grupo`, 7-dic-2026):
    /// por su `id` exacto o, si no, por su nombre sin mirar mayusculas ni
    /// los espacios de los lados.
    pub fn buscar(&self, id_o_nombre: &str) -> Option<&Grupo<C, P>> {
        let n = id_o_nombre.trim();
        if n.is_empty() {
            return None;
        }
        self.grupo(n)
            .or_else(|| self.grupos.iter().find(|g| mismo_nombre(&g.nombre, n)))
    }

    /// **A que grupo va lo que añade otro programa** (pedido `grupo` con
    /// `anadir`), como Ctrl+G: con `nombre`, ese grupo (por id o nombre, ver
    /// [`Self::buscar`]) o uno nuevo que se llame asi; sin el, el de Ctrl+G
    /// y, si no hay, uno nuevo «Grupo N». Pasa a ser el de Ctrl+G. Devuelve
    /// su id.
    pub fn para_anadir(&mut self, nombre: Option<&str>, ahora: i64, sin_nombre: &str) -> String {
        let nombre = nombre.map(str::trim).filter(|n| !n.is_empty());
        let ya = match nombre {
            Some(n) => self.buscar(n),
            None => self.actual(),
        }
        .map(|g| g.id.clone());
        match ya {
            Some(id) => {
                self.actual = Some(id.clone());
                id
            }
            None => self.nuevo_grupo(nombre.unwrap_or(""), ahora, sin_nombre),
        }
    }

    /// Como [`Self::con_miembro`], pero lo que **ya estaba se queda donde
    /// estaba** (otro programa no sabe donde esta su ventana): solo vuelve a
    /// verse. `Some(true)` si es nuevo.
    pub fn con_miembro_sin_mover(
        &mut self,
        id: &str,
        m: Miembro<C, P>,
        ahora: i64,
    ) -> Option<bool> {
        let g = self.grupo_mut(id)?;
        if let Some(x) = g.miembros.iter_mut().find(|x| x.clase == m.clase) {
            x.visible = true;
            g.guardado = ahora;
            self.actual = Some(id.to_string());
            return Some(false);
        }
        self.con_miembro(id, m, ahora)
    }

    /// Quita el miembro `i` del grupo (no cierra nada).
    pub fn sin_miembro(&mut self, id: &str, i: usize) -> Option<Miembro<C, P>> {
        let g = self.grupo_mut(id)?;
        (i < g.miembros.len()).then(|| g.miembros.remove(i))
    }

    /// Lo ensena o lo oculta por un rato, sin quitarlo del grupo.
    pub fn poner_visible(&mut self, id: &str, i: usize, visible: bool) -> bool {
        match self.grupo_mut(id).and_then(|g| g.miembros.get_mut(i)) {
            Some(m) => {
                m.visible = visible;
                true
            }
            None => false,
        }
    }

    /// Le cambia el nombre. Un nombre en blanco no vale; uno que ya tenga
    /// otro grupo, tampoco (se distinguirian solo por mayusculas).
    pub fn renombrar(&mut self, id: &str, nombre: &str) -> bool {
        let limpio: String = nombre.trim().chars().take(80).collect();
        if limpio.is_empty()
            || self
                .grupos
                .iter()
                .any(|g| g.id != id && mismo_nombre(&g.nombre, &limpio))
        {
            return false;
        }
        match self.grupo_mut(id) {
            Some(g) => {
                g.nombre = limpio;
                true
            }
            None => false,
        }
    }

    /// Borra el grupo (lo abierto se queda abierto).
    pub fn sin_grupo(&mut self, id: &str) {
        self.grupos.retain(|g| g.id != id);
        if self.actual.as_deref() == Some(id) {
            self.actual = None;
        }
    }

    /// Apunta donde esta ahora lo que es `clase` en todos los grupos que lo
    /// tienen (se cerro su ventana, se cerro el grupo, se salio de la app).
    /// Devuelve si cambio algo.
    pub fn recolocar(&mut self, clase: &C, colocacion: &P, escala_por_cien: u32) -> bool
    where
        P: PartialEq,
    {
        let mut cambio = false;
        for m in self
            .grupos
            .iter_mut()
            .flat_map(|g| g.miembros.iter_mut())
            .filter(|m| m.clase == *clase)
        {
            if m.colocacion != *colocacion || m.escala_por_cien != escala_por_cien {
                m.colocacion = colocacion.clone();
                m.escala_por_cien = escala_por_cien;
                cambio = true;
            }
        }
        cambio
    }

    /// Como [`Self::recolocar`], para un pin.
    pub fn recolocar_pin(&mut self, clase: &C, pin: PinGuardado) -> bool {
        let mut cambio = false;
        for m in self
            .grupos
            .iter_mut()
            .flat_map(|g| g.miembros.iter_mut())
            .filter(|m| m.clase == *clase)
        {
            if m.pin != Some(pin) {
                m.pin = Some(pin);
                m.escala_por_cien = pin.escala_por_cien;
                cambio = true;
            }
        }
        cambio
    }

    /// Si algun grupo tiene esto.
    pub fn lo_tiene_alguno(&self, clase: &C) -> bool {
        self.grupos
            .iter()
            .any(|g| g.miembros.iter().any(|m| m.clase == *clase))
    }
}

// ---------------------------------------------------------------------------
// Donde cabe una ventana en los monitores de ahora

/// Un rectangulo en pixeles de pantalla.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct Caja {
    pub x: i32,
    pub y: i32,
    pub ancho: i32,
    pub alto: i32,
}

impl Caja {
    pub fn de_lados(izquierda: i32, arriba: i32, derecha: i32, abajo: i32) -> Caja {
        Caja {
            x: izquierda,
            y: arriba,
            ancho: derecha - izquierda,
            alto: abajo - arriba,
        }
    }

    pub fn derecha(&self) -> i32 {
        self.x + self.ancho
    }

    pub fn abajo(&self) -> i32 {
        self.y + self.alto
    }

    /// Lo que comparte con `otra`, en pixeles cuadrados (0 si nada).
    fn comun(&self, otra: &Caja) -> i64 {
        let ancho = (self.derecha().min(otra.derecha()) - self.x.max(otra.x)).max(0);
        let alto = (self.abajo().min(otra.abajo()) - self.y.max(otra.y)).max(0);
        i64::from(ancho) * i64::from(alto)
    }

    fn dentro_de(&self, otra: &Caja) -> bool {
        self.x >= otra.x
            && self.y >= otra.y
            && self.derecha() <= otra.derecha()
            && self.abajo() <= otra.abajo()
    }
}

/// Un monitor de ahora.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Pantalla {
    /// El monitor entero.
    pub area: Caja,
    /// Sin la barra de tareas.
    pub trabajo: Caja,
    pub escala_por_cien: u32,
    pub principal: bool,
}

/// **Donde va una ventana guardada en `caja`** con los monitores de ahora.
///
/// - Si cae entera en un monitor de la misma escala, se queda tal cual: es lo
///   de siempre, con la misma pantalla.
/// - Si no, va al monitor con el que mas comparte (o, si no toca ninguno
///   porque se desenchufo el suyo, al principal, centrada).
/// - Si ese monitor tiene otra escala que la guardada (`escala_guardada`,
///   0 si no se sabe), el tamaño se lleva a la nueva: una ventana de 800 px
///   al 100 % mide 1200 al 150 %.
/// - Y se mete en su area de trabajo: nunca mas grande que ella ni con un
///   trozo fuera, que una ventana perdida fuera de la vista es peor que una
///   movida.
pub fn encajar(caja: Caja, escala_guardada: u32, pantallas: &[Pantalla]) -> Caja {
    let mejor = pantallas
        .iter()
        .map(|p| (p.area.comun(&caja), p))
        .filter(|(c, _)| *c > 0)
        .max_by_key(|(c, _)| *c)
        .map(|(_, p)| p);
    let (destino, perdida) = match mejor {
        Some(p) => (p, false),
        None => match pantallas.iter().find(|p| p.principal).or(pantallas.first()) {
            Some(p) => (p, true),
            None => return caja,
        },
    };
    let misma_escala = escala_guardada == 0 || escala_guardada == destino.escala_por_cien;
    if !perdida && misma_escala && caja.dentro_de(&destino.area) {
        return caja;
    }
    let mut c = caja;
    if !misma_escala {
        let f = |v: i32| {
            (i64::from(v) * i64::from(destino.escala_por_cien) / i64::from(escala_guardada.max(1)))
                as i32
        };
        let (ancho, alto) = (f(c.ancho), f(c.alto));
        // Desde su centro: crece o mengua sin irse de donde estaba.
        c.x += (c.ancho - ancho) / 2;
        c.y += (c.alto - alto) / 2;
        c.ancho = ancho;
        c.alto = alto;
    }
    let t = destino.trabajo;
    c.ancho = c.ancho.clamp(1, t.ancho.max(1));
    c.alto = c.alto.clamp(1, t.alto.max(1));
    if perdida {
        c.x = t.x + (t.ancho - c.ancho) / 2;
        c.y = t.y + (t.alto - c.alto) / 2;
    } else {
        c.x = c.x.clamp(t.x, t.derecha() - c.ancho);
        c.y = c.y.clamp(t.y, t.abajo() - c.alto);
    }
    c
}

#[cfg(test)]
mod pruebas {
    use super::*;

    /// Lo que es cada miembro en las pruebas (en la app es su `Clase`).
    #[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
    #[serde(tag = "clase", rename_all = "lowercase")]
    enum Clase {
        Lector { ruta: String },
        Pin { entrada: u64 },
    }

    /// La colocacion (en la app, la de Windows).
    #[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
    struct Col {
        izquierda: i32,
        derecha: i32,
    }

    type G = Grupos<Clase, Col>;

    fn lector(r: &str, x: i32) -> Miembro<Clase, Col> {
        Miembro::nuevo(
            Clase::Lector { ruta: r.into() },
            Col {
                izquierda: x,
                derecha: x + 800,
            },
            100,
        )
    }

    fn pin_guardado(x: i32) -> PinGuardado {
        PinGuardado {
            x,
            y: 10,
            ancho: 300,
            alto: 200,
            escala_por_cien: 150,
            zoom_por_cien: 100,
            giro: 0,
            volteo_h: false,
            volteo_v: false,
            pasante: false,
            gris: false,
            invertido: false,
            brillo: 0,
            opacidad: 100,
        }
    }

    #[test]
    fn el_fichero_de_la_version_1_se_lee_con_sus_ventanas_visibles() {
        let v1 = r#"[{"id":"g-5","nombre":"Obra","guardado":5,
            "ventanas":[{"clase":{"clase":"lector","ruta":"C:\\a.pdf"},
                         "colocacion":{"izquierda":10,"derecha":810}}]}]"#;
        let g: G = leer_texto(v1);
        assert_eq!(g.version, VERSION);
        assert_eq!(g.actual, None);
        assert_eq!(g.grupos.len(), 1);
        let m = &g.grupos[0].miembros[0];
        assert_eq!(
            m.clase,
            Clase::Lector {
                ruta: "C:\\a.pdf".into()
            }
        );
        assert!(m.visible, "lo de antes se ve");
        assert_eq!(m.escala_por_cien, 0, "sin escala: no se reescala");
        assert_eq!(m.colocacion.izquierda, 10);
    }

    #[test]
    fn se_escribe_y_se_lee_igual_con_pines_y_ocultos() {
        let mut g = G::default();
        let id = g.con_grupo("Obra", vec![lector("a.pdf", 0)], 1, "Grupo");
        g.con_miembro(
            &id,
            Miembro::de_pin(Clase::Pin { entrada: 7 }, Some(pin_guardado(40))),
            2,
        );
        g.poner_visible(&id, 0, false);
        let texto = escribir_texto(&g).unwrap();
        assert!(texto.contains("\"version\": 2"));
        let leido: G = leer_texto(&texto);
        assert_eq!(leido, g);
        assert!(!leido.grupos[0].miembros[0].visible);
        assert_eq!(leido.grupos[0].miembros[1].pin, Some(pin_guardado(40)));
        assert_eq!(leido.grupos[0].miembros[1].escala_por_cien, 150);
        assert_eq!(leido.actual.as_deref(), Some(id.as_str()));
    }

    #[test]
    fn roto_o_vacio_no_hay_grupos() {
        for t in ["", "{no es json", "42", "[1,2]"] {
            let g: G = leer_texto(t);
            assert!(g.grupos.is_empty(), "{t}");
        }
    }

    #[test]
    fn guardar_lo_abierto_sustituye_al_del_mismo_nombre_y_no_repite() {
        let mut g = G::default();
        g.con_grupo("Obra", vec![lector("a.pdf", 0)], 1, "Grupo");
        g.con_grupo("Casa", vec![lector("b.pdf", 0)], 2, "Grupo");
        let id = g.con_grupo(
            "obra",
            vec![lector("c.pdf", 0), lector("c.pdf", 5), lector("d.pdf", 0)],
            3,
            "Grupo",
        );
        assert_eq!(g.grupos.len(), 2);
        assert_eq!(g.grupos[0].nombre, "obra");
        assert_eq!(g.grupos[0].miembros.len(), 2);
        assert_eq!(g.actual().map(|x| x.id.clone()), Some(id));
        // En blanco: «Grupo N».
        g.con_grupo("  ", vec![], 4, "Grupo");
        assert_eq!(g.grupos[0].nombre, "Grupo 3");
    }

    #[test]
    fn no_se_guardan_mas_del_maximo() {
        let mut g = G::default();
        for i in 0..(MAXIMO as i64 + 3) {
            g.con_grupo(&format!("g{i}"), vec![], i, "Grupo");
        }
        assert_eq!(g.grupos.len(), MAXIMO);
        assert!(!g.grupos.iter().any(|x| x.nombre == "g0"));
    }

    #[test]
    fn ctrl_g_anade_una_vez_y_lo_repetido_se_recoloca_y_vuelve_a_verse() {
        let mut g = G::default();
        let id = g.nuevo_grupo("Obra", 1, "Grupo");
        assert_eq!(g.con_miembro(&id, lector("a.pdf", 0), 2), Some(true));
        g.poner_visible(&id, 0, false);
        assert_eq!(g.con_miembro(&id, lector("a.pdf", 300), 3), Some(false));
        let m = &g.grupo(&id).unwrap().miembros;
        assert_eq!(m.len(), 1);
        assert!(m[0].visible);
        assert_eq!(m[0].colocacion.izquierda, 300);
        // Caso negativo: un grupo que no existe.
        assert_eq!(g.con_miembro("no", lector("b.pdf", 0), 4), None);
    }

    #[test]
    fn un_grupo_nuevo_con_un_nombre_que_ya_existe_es_ese() {
        let mut g = G::default();
        let a = g.nuevo_grupo("Obra", 1, "Grupo");
        g.con_miembro(&a, lector("a.pdf", 0), 2);
        let b = g.nuevo_grupo(" OBRA ", 3, "Grupo");
        assert_eq!(a, b);
        assert_eq!(g.grupos.len(), 1);
        assert_eq!(g.grupos[0].miembros.len(), 1, "no se borra nada");
        // Dos en el mismo milisegundo no comparten id.
        let c = g.nuevo_grupo("Casa", 3, "Grupo");
        let d = g.nuevo_grupo("Taller", 3, "Grupo");
        assert_ne!(c, d);
    }

    #[test]
    fn quitar_renombrar_y_borrar() {
        let mut g = G::default();
        let id = g.con_grupo("Obra", vec![lector("a.pdf", 0), lector("b.pdf", 0)], 1, "G");
        let otro = g.nuevo_grupo("Casa", 2, "G");
        assert!(g.sin_miembro(&id, 0).is_some());
        assert!(g.sin_miembro(&id, 5).is_none());
        assert_eq!(g.grupo(&id).unwrap().miembros.len(), 1);
        assert!(g.renombrar(&id, "  Obra nueva "));
        assert_eq!(g.grupo(&id).unwrap().nombre, "Obra nueva");
        assert!(!g.renombrar(&id, "   "), "en blanco no");
        assert!(!g.renombrar(&id, "casa"), "el de otro no");
        assert_eq!(g.actual.as_deref(), Some(otro.as_str()));
        g.sin_grupo(&otro);
        assert_eq!(g.actual, None, "el de Ctrl+G se va con su grupo");
        assert_eq!(g.grupos.len(), 1);
    }

    #[test]
    fn recolocar_cambia_todos_los_grupos_que_lo_tienen() {
        let mut g = G::default();
        g.con_grupo("A", vec![lector("a.pdf", 0)], 1, "G");
        g.con_grupo("B", vec![lector("a.pdf", 0), lector("b.pdf", 0)], 2, "G");
        let nueva = Col {
            izquierda: 50,
            derecha: 900,
        };
        let clase = Clase::Lector {
            ruta: "a.pdf".into(),
        };
        assert!(g.recolocar(&clase, &nueva, 125));
        assert!(!g.recolocar(&clase, &nueva, 125), "igual: nada que cambiar");
        let todas: Vec<_> = g
            .grupos
            .iter()
            .flat_map(|x| x.miembros.iter())
            .filter(|m| m.clase == clase)
            .collect();
        assert_eq!(todas.len(), 2);
        assert!(
            todas
                .iter()
                .all(|m| m.colocacion == nueva && m.escala_por_cien == 125)
        );
        let pin = Clase::Pin { entrada: 3 };
        assert!(!g.lo_tiene_alguno(&pin));
        assert!(!g.recolocar_pin(&pin, pin_guardado(1)));
    }

    fn pantalla(x: i32, ancho: i32, escala: u32, principal: bool) -> Pantalla {
        Pantalla {
            area: Caja {
                x,
                y: 0,
                ancho,
                alto: 1080,
            },
            trabajo: Caja {
                x,
                y: 0,
                ancho,
                alto: 1040,
            },
            escala_por_cien: escala,
            principal,
        }
    }

    fn caja(x: i32, y: i32, ancho: i32, alto: i32) -> Caja {
        Caja { x, y, ancho, alto }
    }

    #[test]
    fn con_los_mismos_monitores_la_ventana_vuelve_tal_cual() {
        let p = [
            pantalla(0, 1920, 100, true),
            pantalla(1920, 1920, 100, false),
        ];
        let c = caja(2000, 100, 900, 700);
        assert_eq!(encajar(c, 100, &p), c);
        // Sin escala guardada (grupos de antes), tambien.
        assert_eq!(encajar(c, 0, &p), c);
    }

    #[test]
    fn si_se_desenchufo_su_monitor_va_al_principal_centrada() {
        let p = [pantalla(0, 1920, 100, true)];
        let c = encajar(caja(2500, 100, 800, 600), 100, &p);
        assert_eq!(c, caja(560, 220, 800, 600));
    }

    #[test]
    fn lo_que_asoma_fuera_se_mete_en_el_area_de_trabajo() {
        let p = [pantalla(0, 1920, 100, true)];
        // Medio fuera por la derecha y por debajo de la barra de tareas.
        let c = encajar(caja(1500, 800, 800, 400), 100, &p);
        assert_eq!(c, caja(1120, 640, 800, 400));
        // Mas grande que la pantalla: se recorta a ella.
        let c = encajar(caja(-50, -50, 3000, 2000), 100, &p);
        assert_eq!(c, caja(0, 0, 1920, 1040));
    }

    #[test]
    fn en_un_monitor_de_otra_escala_se_reescala_desde_su_centro() {
        // Guardada al 100 % en un monitor que ahora esta al 150 %.
        let p = [pantalla(0, 3840, 150, true)];
        let c = encajar(caja(1000, 200, 800, 600), 100, &p);
        assert_eq!(c, caja(800, 50, 1200, 900));
        // Y al reves, menguando.
        let p = [pantalla(0, 1920, 100, true)];
        let c = encajar(caja(400, 200, 1200, 900), 150, &p);
        assert_eq!(c, caja(600, 350, 800, 600));
    }

    #[test]
    fn sin_monitores_no_se_toca() {
        let c = caja(10, 10, 100, 100);
        assert_eq!(encajar(c, 100, &[]), c);
    }

    /// El pedido `grupo` (7-dic-2026): a que grupo va lo que añade otro
    /// programa, y que lo que ya estaba no se mueve.
    #[test]
    fn otro_programa_anade_al_grupo_nombrado_al_de_ctrl_g_o_a_uno_nuevo() {
        let mut g = G::default();
        // Sin grupos ni nombre: uno nuevo «Grupo 1», como Ctrl+G.
        let a = g.para_anadir(None, 10, "Grupo");
        assert_eq!(g.grupo(&a).unwrap().nombre, "Grupo 1");
        assert_eq!(g.actual.as_deref(), Some(a.as_str()));
        // Con un nombre que no esta: se crea con ese nombre.
        let obra = g.para_anadir(Some("  Obra Norte "), 11, "Grupo");
        assert_eq!(g.grupo(&obra).unwrap().nombre, "Obra Norte");
        assert_eq!(g.grupos.len(), 2);
        // Sin nombre: el de Ctrl+G (el ultimo usado), sin crear otro.
        assert_eq!(g.para_anadir(None, 12, "Grupo"), obra);
        // Por nombre sin mirar mayusculas, o por su id: el mismo.
        assert_eq!(g.para_anadir(Some("obra norte"), 13, "Grupo"), obra);
        assert_eq!(g.para_anadir(Some(&a), 14, "Grupo"), a);
        assert_eq!(
            g.actual.as_deref(),
            Some(a.as_str()),
            "pasa a ser el de Ctrl+G"
        );
        assert_eq!(g.grupos.len(), 2);
        assert_eq!(
            g.buscar("OBRA NORTE").map(|x| x.id.clone()),
            Some(obra.clone())
        );
        // Casos negativos: un nombre en blanco no busca nada; uno que no
        // esta no se confunde con otro.
        assert!(g.buscar("  ").is_none());
        assert!(g.buscar("Obra").is_none());
        // Lo que ya estaba se queda donde estaba y vuelve a verse.
        g.con_miembro(&obra, lector("a.pdf", 300), 15);
        g.poner_visible(&obra, 0, false);
        let sin_sitio = Miembro::nuevo(
            Clase::Lector {
                ruta: "a.pdf".into(),
            },
            Col::default(),
            0,
        );
        assert_eq!(
            g.con_miembro_sin_mover(&obra, sin_sitio.clone(), 16),
            Some(false)
        );
        let m = &g.grupo(&obra).unwrap().miembros[0];
        assert!(m.visible);
        assert_eq!(m.colocacion.izquierda, 300, "no se pisa donde estaba");
        // Uno nuevo entra; en un grupo que no existe, nada.
        assert_eq!(
            g.con_miembro_sin_mover(&obra, lector("b.pdf", 0), 17),
            Some(true)
        );
        assert_eq!(g.grupo(&obra).unwrap().miembros.len(), 2);
        assert_eq!(g.con_miembro_sin_mover("g-no", sin_sitio, 18), None);
    }
}
