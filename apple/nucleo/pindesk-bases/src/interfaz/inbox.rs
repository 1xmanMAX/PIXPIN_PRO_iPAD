//! **El Inbox** (Mesa v3, decision 3; `IndiceDelInbox.kt`, `EstadoDelInbox.kt`):
//! todo lo que hay en los chats con archivo o enlace, con sus vistas y sus
//! contadores, el buscador, el filtro por chat, los dias y la seleccion.
//! Puro: el pintado es de la aplicacion.
//!
//! El indice es inmutable: un cambio en los mensajes da otro. Guarda el texto
//! en que se busca ya sin tildes; una consulta recorre los elementos una vez
//! y cuenta las seis vistas a la vez.

use std::collections::{HashMap, HashSet};

use crate::conversion::sin_acentos;
use crate::fecha::Dia;
use crate::formulas::Zona;
use crate::sistema::clasificador::{self, TipoDelInbox};
use crate::sistema::datos::FotoDelSistema;

/// De donde viene un elemento: un chat o, si se subio a una base, esa base.
/// `nombre` vacio: no se sabe.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Origen {
    pub chat: String,
    pub nombre: String,
    pub es_base: bool,
}

/// Un elemento del Inbox.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Elemento {
    /// El uid de su mensaje (o su id si aun no tiene): con el se enlaza.
    pub uid: String,
    /// El id local del mensaje, para «Ver en el chat».
    pub id_mensaje: String,
    pub nombre: String,
    pub tipo: TipoDelInbox,
    /// Indice en [`Indice::origenes`].
    pub origen: usize,
    pub cuando: i64,
    pub bytes: i64,
    pub enlace: Option<String>,
    pub extension: String,
    pub duracion_ms: i64,
}

/// Las vistas del Inbox, con su contador.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Default)]
pub enum VistaDelInbox {
    #[default]
    Todo,
    Fotos,
    Documentos,
    Audios,
    Enlaces,
    SinClasificar,
}

impl VistaDelInbox {
    pub const TODAS: [VistaDelInbox; 6] = [
        VistaDelInbox::Todo,
        VistaDelInbox::Fotos,
        VistaDelInbox::Documentos,
        VistaDelInbox::Audios,
        VistaDelInbox::Enlaces,
        VistaDelInbox::SinClasificar,
    ];

    /// Si un elemento de tipo `t` (enlazado en alguna base o no) sale aqui.
    pub fn admite(self, t: TipoDelInbox, enlazado: bool) -> bool {
        match self {
            VistaDelInbox::Todo => true,
            VistaDelInbox::Fotos => matches!(t, TipoDelInbox::Foto | TipoDelInbox::Video),
            VistaDelInbox::Documentos => t == TipoDelInbox::Documento,
            VistaDelInbox::Audios => t == TipoDelInbox::Audio,
            VistaDelInbox::Enlaces => t == TipoDelInbox::Enlace,
            VistaDelInbox::SinClasificar => !enlazado,
        }
    }

    /// Las que se ven de entrada en cuadricula.
    pub fn es_galeria(self) -> bool {
        self == VistaDelInbox::Fotos
    }
}

/// Que se pide.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Filtro {
    pub vista: VistaDelInbox,
    /// El id de un chat (nada = todos).
    pub chat: Option<String>,
    pub busqueda: String,
    pub recientes_primero: bool,
}

impl Default for Filtro {
    fn default() -> Self {
        Filtro {
            vista: VistaDelInbox::Todo,
            chat: None,
            busqueda: String::new(),
            recientes_primero: true,
        }
    }
}

/// Lo que sale: los elementos en su orden (posiciones del indice) y cuantos
/// tiene cada vista con el mismo chat y la misma busqueda.
#[derive(Clone, Debug, PartialEq, Eq, Default)]
pub struct Resultado {
    pub indices: Vec<usize>,
    contadores: [usize; 6],
}

impl Resultado {
    pub fn contador(&self, v: VistaDelInbox) -> usize {
        self.contadores[v as usize]
    }
}

#[derive(Clone, Debug, Default)]
pub struct Indice {
    pub elementos: Vec<Elemento>,
    /// Los chats y las bases que aportan algo, en el orden en que aparecen.
    pub origenes: Vec<Origen>,
    texto: Vec<String>,
    por_uid: HashMap<String, usize>,
}

impl Indice {
    /// El indice de `foto`. `bases`: el nombre de cada base por el id de su
    /// chat (`col…`).
    pub fn de(foto: &FotoDelSistema, bases: &HashMap<String, String>) -> Indice {
        let chats: HashMap<&str, &str> = foto
            .chats
            .iter()
            .map(|c| (c.id.as_str(), c.nombre.as_str()))
            .collect();
        let de_bases: HashSet<&str> = foto.de_bases.iter().map(|m| m.chat.as_str()).collect();
        let mut r = Indice::default();
        let mut puestos: HashMap<&str, usize> = HashMap::new();
        for (m, tipo) in clasificador::de_la_foto(foto) {
            let origen = *puestos.entry(m.chat.as_str()).or_insert_with(|| {
                let es_base = de_bases.contains(m.chat.as_str());
                let nombre = if es_base {
                    bases.get(&m.chat).cloned()
                } else {
                    chats.get(m.chat.as_str()).map(|s| s.to_string())
                };
                r.origenes.push(Origen {
                    chat: m.chat.clone(),
                    nombre: nombre.unwrap_or_default(),
                    es_base,
                });
                r.origenes.len() - 1
            });
            let e = Elemento {
                uid: m.uid.clone().unwrap_or_else(|| m.id.clone()),
                id_mensaje: m.id.clone(),
                nombre: clasificador::nombre(m, tipo),
                tipo,
                origen,
                cuando: m.cuando,
                bytes: m.bytes,
                enlace: m.enlace.clone(),
                extension: clasificador::extension(&m.nombre),
                duracion_ms: m.duracion_ms,
            };
            r.texto.push(sin_acentos(&format!(
                "{} {} {} {}",
                e.nombre,
                r.origenes[origen].nombre,
                e.extension,
                e.enlace.as_deref().unwrap_or_default()
            )));
            r.por_uid.insert(e.uid.clone(), r.elementos.len());
            r.elementos.push(e);
        }
        r
    }

    pub fn tamano(&self) -> usize {
        self.elementos.len()
    }

    /// Cuantos chats (sin contar bases) aportan algo.
    pub fn chats(&self) -> usize {
        self.origenes.iter().filter(|o| !o.es_base).count()
    }

    pub fn con_uid(&self, uid: &str) -> Option<&Elemento> {
        self.por_uid.get(uid).map(|i| &self.elementos[*i])
    }

    pub fn origen(&self, e: &Elemento) -> &Origen {
        &self.origenes[e.origen]
    }

    /// Cuantos hay de cada tipo (la tarjeta de la portada).
    pub fn de_tipo(&self, t: TipoDelInbox) -> usize {
        self.elementos.iter().filter(|e| e.tipo == t).count()
    }

    /// Los `n` mas recientes.
    pub fn recientes(&self, n: usize) -> Vec<usize> {
        let mut l: Vec<usize> = (0..self.tamano()).collect();
        self.ordenar(&mut l, true);
        l.truncate(n);
        l
    }

    pub fn consultar(&self, f: &Filtro, enlazados: &HashSet<String>) -> Resultado {
        let limpia = sin_acentos(f.busqueda.trim());
        let agujas: Vec<&str> = limpia.split_whitespace().collect();
        let mut r = Resultado::default();
        let pedido = match &f.chat {
            None => None,
            Some(c) => match self.origenes.iter().position(|o| &o.chat == c) {
                Some(i) => Some(i),
                None => return r,
            },
        };
        for (i, e) in self.elementos.iter().enumerate() {
            if pedido.is_some_and(|p| p != e.origen)
                || agujas.iter().any(|a| !self.texto[i].contains(a))
            {
                continue;
            }
            let enlazado = enlazados.contains(&e.uid);
            for v in VistaDelInbox::TODAS {
                if v.admite(e.tipo, enlazado) {
                    r.contadores[v as usize] += 1;
                }
            }
            if f.vista.admite(e.tipo, enlazado) {
                r.indices.push(i);
            }
        }
        self.ordenar(&mut r.indices, f.recientes_primero);
        r
    }

    /// Por fecha y, a igual fecha, por posicion.
    fn ordenar(&self, l: &mut [usize], recientes_primero: bool) {
        l.sort_unstable_by_key(|i| (self.elementos[*i].cuando, *i));
        if recientes_primero {
            l.reverse();
        }
    }
}

/// El dia de un grupo de la lista.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DiaDelInbox {
    Hoy,
    Ayer,
    Fecha(Dia),
}

/// Una pieza de la lista: la cabecera de un dia o una fila de elementos (uno
/// en la lista, hasta `columnas` en la cuadricula).
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Pieza {
    Cabecera(DiaDelInbox, usize),
    Elementos(Vec<usize>),
}

pub fn dia_de(ms: i64, zona: &Zona) -> Dia {
    zona.local(ms.div_euclid(1000)).0
}

/// La lista partida en dias.
pub fn piezas(
    indice: &Indice,
    r: &Resultado,
    zona: &Zona,
    hoy: Dia,
    columnas: usize,
) -> Vec<Pieza> {
    let dias: Vec<Dia> = r
        .indices
        .iter()
        .map(|i| dia_de(indice.elementos[*i].cuando, zona))
        .collect();
    let mut l = Vec::new();
    let mut i = 0;
    while i < dias.len() {
        let j = i + dias[i..].iter().take_while(|d| **d == dias[i]).count();
        let dia = if dias[i] == hoy {
            DiaDelInbox::Hoy
        } else if dias[i] == hoy.mas_dias(-1) {
            DiaDelInbox::Ayer
        } else {
            DiaDelInbox::Fecha(dias[i])
        };
        l.push(Pieza::Cabecera(dia, j - i));
        l.extend(
            r.indices[i..j]
                .chunks(columnas.max(1))
                .map(|c| Pieza::Elementos(c.to_vec())),
        );
        i = j;
    }
    l
}

/// Lo elegido, por uid y **en el orden en que se eligio** (es el orden de las
/// filas nuevas).
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Elegidos(pub Vec<String>);

impl Elegidos {
    pub fn tiene(&self, uid: &str) -> bool {
        self.0.iter().any(|x| x == uid)
    }

    pub fn alternar(&mut self, uid: &str) {
        match self.0.iter().position(|x| x == uid) {
            Some(i) => {
                self.0.remove(i);
            }
            None => self.0.push(uid.to_string()),
        }
    }

    /// Todo lo que se ve; si ya estaba todo, nada de ello.
    pub fn alternar_lo_visible(&mut self, indice: &Indice, r: &Resultado) {
        let visibles: Vec<&str> = r
            .indices
            .iter()
            .map(|i| indice.elementos[*i].uid.as_str())
            .collect();
        let puestos: HashSet<String> = self.0.iter().cloned().collect();
        if visibles.iter().all(|u| puestos.contains(*u)) {
            let quitar: HashSet<&str> = visibles.into_iter().collect();
            self.0.retain(|u| !quitar.contains(u.as_str()));
        } else {
            self.0.extend(
                visibles
                    .into_iter()
                    .filter(|u| !puestos.contains(*u))
                    .map(str::to_string),
            );
        }
    }

    /// Mayus+clic: elige tambien todo lo que hay entre `desde` y `hasta`
    /// tal como se ve (los dos incluidos).
    pub fn hasta(&mut self, indice: &Indice, r: &Resultado, desde: &str, hasta: &str) {
        let en = |u: &str| r.indices.iter().position(|i| indice.elementos[*i].uid == u);
        let (Some(a), Some(b)) = (en(desde), en(hasta)) else {
            if !self.tiene(hasta) {
                self.alternar(hasta);
            }
            return;
        };
        for i in &r.indices[a.min(b)..=a.max(b)] {
            let u = &indice.elementos[*i].uid;
            if !self.tiene(u) {
                self.0.push(u.clone());
            }
        }
    }

    /// Lo que ya no existe deja de estar elegido.
    pub fn quedarse_con(&mut self, indice: &Indice) {
        self.0.retain(|u| indice.por_uid.contains_key(u));
    }
}

#[cfg(test)]
mod pruebas {
    use super::*;
    use crate::sistema::datos::{ChatDelSistema, MensajeDelSistema};

    const DIA: i64 = 86_400_000;

    fn m(id: &str, chat: &str, clase: &str, nombre: &str, cuando: i64) -> MensajeDelSistema {
        MensajeDelSistema {
            nombre: nombre.into(),
            bytes: 10,
            cuando,
            enlace: (clase == "nota").then(|| "https://www.azulejos.es/gris/".into()),
            ..MensajeDelSistema::nuevo(id, Some(id), chat, clase, "")
        }
    }

    fn indice() -> Indice {
        let foto = FotoDelSistema {
            chats: vec![
                ChatDelSistema::nuevo("p1", "Obra Peñón", 0, 0),
                ChatDelSistema::nuevo("p2", "Casa", 0, 0),
            ],
            mensajes: vec![
                m("a", "p1", "imagen", "a.jpg", 10 * DIA),
                m("b", "p1", "archivo", "plano.pdf", 10 * DIA + 5),
                m("c", "p2", "voz", "nota.m4a", 9 * DIA),
                m("d", "p2", "nota", "", 5 * DIA),
                m("e", "p2", "miniapp", "", 5 * DIA),
            ],
            de_bases: vec![m("f", "col1", "archivo", "contrato.pdf", 5 * DIA)],
            ..Default::default()
        };
        Indice::de(
            &foto,
            &[("col1".to_string(), "Clientes".to_string())].into(),
        )
    }

    fn uids(i: &Indice, r: &Resultado) -> Vec<String> {
        r.indices
            .iter()
            .map(|k| i.elementos[*k].uid.clone())
            .collect()
    }

    #[test]
    fn las_vistas_se_cuentan_a_la_vez_con_el_mismo_filtro() {
        let i = indice();
        let enlazados: HashSet<String> = ["b".to_string()].into();
        let r = i.consultar(&Filtro::default(), &enlazados);
        assert_eq!(uids(&i, &r), ["b", "a", "c", "f", "d"]);
        let n: Vec<_> = VistaDelInbox::TODAS
            .iter()
            .map(|v| r.contador(*v))
            .collect();
        assert_eq!(n, [5, 1, 2, 1, 1, 4]);
        let f = Filtro {
            vista: VistaDelInbox::Documentos,
            chat: Some("p1".into()),
            ..Default::default()
        };
        let r = i.consultar(&f, &enlazados);
        assert_eq!(uids(&i, &r), ["b"]);
        assert_eq!(r.contador(VistaDelInbox::Todo), 2);
        assert_eq!(i.chats(), 2);
    }

    #[test]
    fn mayus_y_clic_elige_el_tramo_que_se_ve() {
        let i = indice();
        let r = i.consultar(&Filtro::default(), &HashSet::new());
        let mut l = Elegidos(vec!["c".into()]);
        l.hasta(&i, &r, "c", "b");
        assert_eq!(l.0, ["c", "b", "a"]);
        l.hasta(&i, &r, "ya no esta", "d");
        assert_eq!(l.0, ["c", "b", "a", "d"]);
    }

    #[test]
    fn se_busca_en_el_nombre_el_origen_y_el_enlace_sin_tildes() {
        let i = indice();
        let con = |s: &str| {
            let f = Filtro {
                busqueda: s.into(),
                ..Default::default()
            };
            uids(&i, &i.consultar(&f, &HashSet::new()))
        };
        assert_eq!(con("PENON pdf"), ["b"]);
        assert_eq!(con("clientes"), ["f"]);
        assert_eq!(con("gris"), ["d"]);
        assert!(con("zzz").is_empty());
        let f = Filtro {
            chat: Some("no-esta".into()),
            ..Default::default()
        };
        assert_eq!(i.consultar(&f, &HashSet::new()), Resultado::default());
    }

    #[test]
    fn los_dias_con_su_cabecera_y_la_cuadricula_por_columnas() {
        let i = indice();
        let r = i.consultar(&Filtro::default(), &HashSet::new());
        let hoy = dia_de(10 * DIA, &Zona::utc());
        let p = piezas(&i, &r, &Zona::utc(), hoy, 1);
        assert_eq!(p[0], Pieza::Cabecera(DiaDelInbox::Hoy, 2));
        assert_eq!(p[3], Pieza::Cabecera(DiaDelInbox::Ayer, 1));
        assert_eq!(
            p[5],
            Pieza::Cabecera(DiaDelInbox::Fecha(hoy.mas_dias(-5)), 2)
        );
        assert_eq!(p.len(), 8);
        let p = piezas(&i, &r, &Zona::utc(), hoy, 4);
        assert_eq!(p.len(), 6);
        assert_eq!(p[1], Pieza::Elementos(vec![1, 0]));
    }

    #[test]
    fn se_elige_en_orden_y_elegir_todo_dos_veces_lo_quita() {
        let i = indice();
        let r = i.consultar(&Filtro::default(), &HashSet::new());
        let mut e = Elegidos::default();
        e.alternar("c");
        e.alternar("a");
        e.alternar("no-existe");
        e.quedarse_con(&i);
        assert_eq!(e.0, ["c", "a"]);
        e.alternar_lo_visible(&i, &r);
        assert_eq!(e.0, ["c", "a", "b", "f", "d"]);
        e.alternar_lo_visible(&i, &r);
        assert!(e.0.is_empty());
    }

    #[test]
    fn veinte_mil_elementos_se_consultan_deprisa() {
        let foto = FotoDelSistema {
            chats: vec![ChatDelSistema::nuevo("p1", "Obra", 0, 0)],
            mensajes: (0..20_000)
                .map(|k| {
                    m(
                        &format!("m{k}"),
                        "p1",
                        "imagen",
                        &format!("foto {k}.jpg"),
                        k,
                    )
                })
                .collect(),
            ..Default::default()
        };
        let i = Indice::de(&foto, &HashMap::new());
        let t = std::time::Instant::now();
        let f = Filtro {
            busqueda: "foto 199".into(),
            ..Default::default()
        };
        assert_eq!(i.consultar(&f, &HashSet::new()).indices.len(), 140);
        assert!(t.elapsed().as_millis() < 1500);
    }
}
