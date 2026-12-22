//! **Construye las colecciones del sistema** (`ProveedorDeBaseDelSistema.kt`)
//! a partir de una [`FotoDelSistema`]: el esquema fijo de cada una y sus
//! filas con los valores calculados. Puro y determinista: los ids de opcion
//! salen del nombre, asi que la misma foto da siempre las mismas filas y la
//! puesta al dia incremental solo ve lo que de verdad cambio.

use std::collections::{BTreeMap, BTreeSet, HashMap};

use crate::conversion::sin_acentos;
use crate::decimal::Decimal;
use crate::fecha::{Hora, Instante};
use crate::formulas::Zona;
use crate::modelo::*;
use crate::orden;

use super::clasificador::{self, TipoDelInbox};
use super::datos::*;

/// Los ids fijos de las propiedades calculadas. Empiezan siempre por `s_`.
pub struct PropsDelSistema;

impl PropsDelSistema {
    pub const PREFIJO: &'static str = "s_";
    pub const TITULO: &'static str = "s_tit";
    pub const TIPO: &'static str = "s_tipo";
    pub const CHAT: &'static str = "s_chat";
    pub const CREADO: &'static str = "s_creado";
    pub const EDITADO: &'static str = "s_editado";
    pub const AUTOR: &'static str = "s_autor";
    pub const ETIQUETA: &'static str = "s_emoji";
    pub const FIJADO: &'static str = "s_fijado";
    pub const BYTES: &'static str = "s_bytes";
    pub const EXTENSION: &'static str = "s_ext";
    pub const DURACION: &'static str = "s_dur";
    pub const TRANSCRITO: &'static str = "s_trans";
    pub const PAGINA: &'static str = "s_pag";
    pub const TOCADO: &'static str = "s_tocado";
    pub const N_MENSAJES: &'static str = "s_nmsg";
    pub const ARCHIVADO: &'static str = "s_arch";
    pub const COMPARTIDO: &'static str = "s_comp";
    pub const HECHA: &'static str = "s_hecha";
    pub const LISTA: &'static str = "s_lista";
    pub const CREADA: &'static str = "s_creada";
    pub const HORA: &'static str = "s_hora";
    pub const PRIORIDAD: &'static str = "s_prio";
    pub const ETIQUETAS: &'static str = "s_etiq";
    /// Las del Inbox (Mesa v3).
    pub const TIPO_INBOX: &'static str = "s_itipo";
    pub const ADJUNTO: &'static str = "s_adj";
    pub const URL: &'static str = "s_url";

    /// Las que se pueden cambiar porque ya tienen una escritura que viaja: la
    /// etiqueta y el fijado de un mensaje, la casilla de una tarea y el
    /// nombre de un chat.
    pub const ESCRIBIBLES: [&'static str; 4] =
        [Self::ETIQUETA, Self::FIJADO, Self::HECHA, Self::TITULO];

    pub fn es_del_sistema(p: &IdProp) -> bool {
        p.as_str().starts_with(Self::PREFIJO)
    }

    pub fn es_escribible(p: &IdProp) -> bool {
        Self::ESCRIBIBLES.contains(&p.as_str())
    }
}

/// Las clases de mensaje que tienen opcion en «Tipo».
pub const CLASES: [&str; 10] = [
    "nota", "imagen", "archivo", "voz", "dibujo", "pagina", "proyecto", "miniapp", "tabla",
    "croquis",
];

const COLORES: [Color; 8] = [
    Color::Azul,
    Color::Verde,
    Color::Ambar,
    Color::Violeta,
    Color::Cian,
    Color::Rosa,
    Color::Rojo,
    Color::Gris,
];

/// Id estable de una opcion a partir de su nombre (sin tildes ni
/// mayusculas): `o` y 5 caracteres `[a-z0-9]`, igual que en Android.
pub fn id_opcion(nombre: &str) -> IdOpcion {
    let k = sin_acentos(nombre.trim());
    let mut h: i64 = 1_125_899_906_842_597;
    for c in k.encode_utf16() {
        h = h.wrapping_mul(31).wrapping_add(c as i64);
    }
    let mut n = (h & i64::MAX) as u64;
    let mut s = Vec::new();
    loop {
        let d = (n % 36) as u8;
        s.push(if d < 10 { b'0' + d } else { b'a' + d - 10 });
        n /= 36;
        if n == 0 {
            break;
        }
    }
    while s.len() < 6 {
        s.push(b'0');
    }
    s.reverse();
    let s = String::from_utf8(s).unwrap_or_default();
    IdOpcion::new(format!("o{}", &s[s.len() - 5..]))
}

pub struct ProveedorDeBaseDelSistema {
    textos: Box<dyn TextosDelSistema>,
    zona: String,
    ordenes: Vec<Orden>,
}

impl ProveedorDeBaseDelSistema {
    pub fn new(textos: Box<dyn TextosDelSistema>, zona: &str) -> Self {
        ProveedorDeBaseDelSistema {
            textos,
            zona: zona.into(),
            ordenes: orden::renumerar(16),
        }
    }

    pub fn zona(&self) -> &str {
        &self.zona
    }

    fn p(&self, id: &str, tipo: TipoProp, cfg: ConfigProp, i: usize) -> Propiedad {
        Propiedad::nueva(
            IdProp::new(id),
            &self.textos.propiedad(id),
            tipo,
            cfg,
            self.ordenes[i].clone(),
        )
    }

    fn opcion(&self, id: IdOpcion, nombre: String, color: Color, i: usize) -> Opcion {
        Opcion {
            id,
            nombre,
            color,
            orden: self.ordenes[i].clone(),
            grupo: None,
            borrada: None,
            resto: None,
        }
    }

    /// El esquema fijo (sin lo propio) de `b`. Las opciones de listas y
    /// etiquetas se rellenan con lo que aparece en `foto`.
    pub fn esquema(&self, b: BaseDelSistema, foto: &FotoDelSistema) -> Base {
        type P = PropsDelSistema;
        let rel = || ConfigProp::relacion(BaseDelSistema::Chats.id(), false, true, None);
        let fecha_hora = || ConfigProp::fecha(true, false);
        let entero = || ConfigProp::numero(FormatoNumero::Entero);
        let linea = || ConfigProp::Texto { multilinea: false };
        let en_kb = || ConfigProp::Numero {
            formato: FormatoNumero::Unidad,
            decimales: 0,
            miles: true,
            unidad: Some("KB".into()),
            moneda: None,
        };
        let props: Vec<Propiedad> = match b {
            BaseDelSistema::Chats => vec![
                self.p(P::TITULO, TipoProp::Titulo, ConfigProp::Ninguna, 0),
                self.p(P::CREADO, TipoProp::Creado, ConfigProp::Ninguna, 1),
                self.p(P::TOCADO, TipoProp::Fecha, fecha_hora(), 2),
                self.p(P::N_MENSAJES, TipoProp::Numero, entero(), 3),
                self.p(P::ARCHIVADO, TipoProp::Casilla, ConfigProp::Ninguna, 4),
                self.p(P::COMPARTIDO, TipoProp::Casilla, ConfigProp::Ninguna, 5),
            ],
            BaseDelSistema::Tareas => {
                let prioridades = ["alta", "media", "baja"]
                    .iter()
                    .zip([Color::Rojo, Color::Ambar, Color::Azul])
                    .enumerate()
                    .map(|(i, (n, c))| {
                        self.opcion(IdOpcion::new(*n), self.textos.prioridad(n), c, i)
                    })
                    .collect();
                let listas: Vec<&str> = foto
                    .tareas
                    .iter()
                    .map(|t| t.nombre_lista.as_str())
                    .collect();
                let etiquetas: Vec<&str> = foto
                    .tareas
                    .iter()
                    .flat_map(|t| t.etiquetas.iter().map(String::as_str))
                    .collect();
                vec![
                    self.p(P::TITULO, TipoProp::Titulo, ConfigProp::Ninguna, 0),
                    self.p(P::HECHA, TipoProp::Casilla, ConfigProp::Ninguna, 1),
                    self.p(P::LISTA, TipoProp::Seleccion, opciones(&listas), 2),
                    self.p(P::CHAT, TipoProp::Relacion, rel(), 3),
                    self.p(
                        P::CREADA,
                        TipoProp::Fecha,
                        ConfigProp::fecha(false, false),
                        4,
                    ),
                    self.p(P::HORA, TipoProp::Fecha, fecha_hora(), 5),
                    self.p(
                        P::PRIORIDAD,
                        TipoProp::Seleccion,
                        ConfigProp::Opciones(Opciones::de(prioridades)),
                        6,
                    ),
                    self.p(P::ETIQUETAS, TipoProp::Multi, opciones(&etiquetas), 7),
                ]
            }
            BaseDelSistema::Inbox => {
                let tipos = TipoDelInbox::TODOS
                    .iter()
                    .enumerate()
                    .map(|(i, t)| {
                        self.opcion(
                            IdOpcion::new(t.id()),
                            self.textos.tipo_del_inbox(*t),
                            COLORES[i % COLORES.len()],
                            i,
                        )
                    })
                    .collect();
                vec![
                    self.p(P::TITULO, TipoProp::Titulo, ConfigProp::Ninguna, 0),
                    self.p(
                        P::ADJUNTO,
                        TipoProp::Archivos,
                        ConfigProp::Archivos {
                            tipos: BTreeSet::new(),
                            varios: false,
                        },
                        1,
                    ),
                    self.p(
                        P::TIPO_INBOX,
                        TipoProp::Seleccion,
                        ConfigProp::Opciones(Opciones::de(tipos)),
                        2,
                    ),
                    self.p(P::CHAT, TipoProp::Relacion, rel(), 3),
                    self.p(P::CREADO, TipoProp::Creado, ConfigProp::Ninguna, 4),
                    self.p(P::BYTES, TipoProp::Numero, en_kb(), 5),
                    self.p(P::EXTENSION, TipoProp::Texto, linea(), 6),
                    self.p(P::URL, TipoProp::Url, ConfigProp::Ninguna, 7),
                ]
            }
            _ => {
                let clases = CLASES
                    .iter()
                    .enumerate()
                    .map(|(i, c)| {
                        self.opcion(
                            IdOpcion::new(*c),
                            self.textos.clase(c),
                            COLORES[i % COLORES.len()],
                            i,
                        )
                    })
                    .collect();
                let mut v = vec![
                    self.p(P::TITULO, TipoProp::Titulo, ConfigProp::Ninguna, 0),
                    self.p(
                        P::TIPO,
                        TipoProp::Seleccion,
                        ConfigProp::Opciones(Opciones::de(clases)),
                        1,
                    ),
                    self.p(P::CHAT, TipoProp::Relacion, rel(), 2),
                    self.p(P::CREADO, TipoProp::Creado, ConfigProp::Ninguna, 3),
                    self.p(P::EDITADO, TipoProp::Editado, ConfigProp::Ninguna, 4),
                    self.p(P::AUTOR, TipoProp::CreadoPor, ConfigProp::Ninguna, 5),
                    self.p(P::ETIQUETA, TipoProp::Texto, linea(), 6),
                    self.p(P::FIJADO, TipoProp::Casilla, ConfigProp::Ninguna, 7),
                    self.p(P::BYTES, TipoProp::Numero, en_kb(), 8),
                ];
                if matches!(b, BaseDelSistema::Archivos | BaseDelSistema::Mensajes) {
                    v.push(self.p(P::EXTENSION, TipoProp::Texto, linea(), 9));
                    v.push(self.p(P::PAGINA, TipoProp::Numero, entero(), 10));
                }
                if matches!(b, BaseDelSistema::Grabaciones | BaseDelSistema::Mensajes) {
                    v.push(self.p(
                        P::DURACION,
                        TipoProp::Numero,
                        ConfigProp::Numero {
                            formato: FormatoNumero::Unidad,
                            decimales: 0,
                            miles: true,
                            unidad: Some("s".into()),
                            moneda: None,
                        },
                        11,
                    ));
                    v.push(self.p(P::TRANSCRITO, TipoProp::Casilla, ConfigProp::Ninguna, 12));
                }
                v
            }
        };
        let ordenes = props
            .iter()
            .find(|p| p.tipo == TipoProp::Creado || p.id.as_str() == P::TOCADO)
            .map(|p| {
                vec![CriterioOrden {
                    ruta: RutaProp::de(p.id.clone()),
                    asc: false,
                }]
            })
            .unwrap_or_default();
        let vista = Vista {
            id: IdVista::new("s_todos"),
            nombre: self.textos.vista_todos(),
            tipo: TipoVista::Tabla,
            orden: orden::primera(),
            filtro: None,
            ordenes,
            agrupar: None,
            subagrupar: None,
            visibles: props
                .iter()
                .map(|p| ColumnaVisible::de(p.id.clone()))
                .collect(),
            calculos: BTreeMap::new(),
            opciones: OpcionesVista::tabla(),
            plantilla_por_defecto: None,
            manual: BTreeMap::new(),
            borrada: None,
            resto: None,
        };
        Base {
            id: b.id(),
            nombre: self.textos.base(b),
            icono: Some(b.icono().into()),
            chat: "sistema".into(),
            propiedades: props,
            vistas: vec![vista],
            plantillas: Vec::new(),
            reglas: Vec::new(),
            dentro_de: None,
            permisos: Permisos {
                solo_lectura: false,
                editores: BTreeSet::new(),
                propietario: None,
            },
            fuente: Some(b.id().as_str().into()),
            resto: Vec::new(),
            resto_cabecera: None,
            formato: FORMATO_ACTUAL,
            descripcion: None,
            en_papelera: None,
        }
    }

    /// Las filas (sin los valores propios) de `b`.
    pub fn filas(&self, b: BaseDelSistema, foto: &FotoDelSistema) -> Vec<Fila> {
        type P = PropsDelSistema;
        let k = IdProp::new;
        match b {
            BaseDelSistema::Chats => {
                let mut por_chat: HashMap<&str, i64> = HashMap::new();
                let mut ultimo: HashMap<&str, i64> = HashMap::new();
                for m in &foto.mensajes {
                    *por_chat.entry(&m.chat).or_insert(0) += 1;
                    let u = ultimo.entry(&m.chat).or_insert(i64::MIN);
                    if m.cuando > *u {
                        *u = m.cuando;
                    }
                }
                foto.chats
                    .iter()
                    .map(|c| {
                        let mut v = BTreeMap::new();
                        v.insert(k(P::TITULO), Valor::Texto(c.nombre.clone()));
                        let tocado = ultimo
                            .get(c.id.as_str())
                            .copied()
                            .or((c.tocado > 0).then_some(c.tocado));
                        if let Some(t) = tocado {
                            v.insert(k(P::TOCADO), self.fecha(t));
                        }
                        let n = por_chat.get(c.id.as_str()).copied().unwrap_or(0);
                        v.insert(k(P::N_MENSAJES), Valor::Numero(Decimal::de_entero(n)));
                        if c.archivado {
                            v.insert(k(P::ARCHIVADO), Valor::Casilla(true));
                        }
                        if c.compartido {
                            v.insert(k(P::COMPARTIDO), Valor::Casilla(true));
                        }
                        fila(
                            IdFila::new(format!("chat:{}", c.id)),
                            b,
                            v,
                            c.creado,
                            c.tocado.max(c.creado),
                            c.aparato.as_deref(),
                            &c.id,
                        )
                    })
                    .collect()
            }
            BaseDelSistema::Tareas => foto
                .tareas
                .iter()
                .map(|t| {
                    let mut v = BTreeMap::new();
                    if !t.texto.trim().is_empty() {
                        v.insert(k(P::TITULO), Valor::Texto(limpio(&t.texto)));
                    }
                    if t.hecha {
                        v.insert(k(P::HECHA), Valor::Casilla(true));
                    }
                    if !t.nombre_lista.trim().is_empty() {
                        v.insert(k(P::LISTA), Valor::Opcion(id_opcion(&t.nombre_lista)));
                    }
                    v.insert(k(P::CHAT), relacion(&t.chat));
                    if let Some(d) = t.creada {
                        v.insert(k(P::CREADA), Valor::fecha(Instante::dia(d)));
                    }
                    if let Some(h) = &t.hora {
                        v.insert(k(P::HORA), Valor::fecha(h.clone()));
                    }
                    if let Some(p) = &t.prioridad {
                        v.insert(k(P::PRIORIDAD), Valor::Opcion(IdOpcion::new(p.as_str())));
                    }
                    if !t.etiquetas.is_empty() {
                        v.insert(
                            k(P::ETIQUETAS),
                            Valor::Opciones(t.etiquetas.iter().map(|e| id_opcion(e)).collect()),
                        );
                    }
                    fila(
                        IdFila::new(t.fila()),
                        b,
                        v,
                        t.cuando,
                        t.cuando,
                        None,
                        &t.chat,
                    )
                })
                .collect(),
            BaseDelSistema::Inbox => clasificador::de_la_foto(foto)
                .into_iter()
                .map(|(m, t)| {
                    let mut v = BTreeMap::new();
                    let nombre = clasificador::nombre(m, t);
                    if !nombre.trim().is_empty() {
                        v.insert(k(P::TITULO), Valor::Texto(nombre));
                    }
                    if t != TipoDelInbox::Enlace {
                        v.insert(
                            k(P::ADJUNTO),
                            Valor::Archivos(vec![RefArchivo::mensaje(
                                m.uid.clone().unwrap_or_else(|| m.id.clone()),
                            )]),
                        );
                        if let Some(ext) = extension(&m.nombre) {
                            v.insert(k(P::EXTENSION), Valor::Texto(ext));
                        }
                    }
                    v.insert(k(P::TIPO_INBOX), Valor::Opcion(IdOpcion::new(t.id())));
                    v.insert(k(P::CHAT), relacion(&m.chat));
                    if m.bytes > 0 {
                        v.insert(k(P::BYTES), Valor::Numero(kilobytes(m.bytes)));
                    }
                    if let Some(u) = &m.enlace {
                        v.insert(k(P::URL), Valor::Texto(u.clone()));
                    }
                    fila(
                        IdFila::new(m.fila()),
                        b,
                        v,
                        m.cuando,
                        m.editado.unwrap_or(m.cuando),
                        m.aparato.as_deref(),
                        &m.chat,
                    )
                })
                .collect(),
            _ => foto
                .mensajes
                .iter()
                .filter(|m| b == BaseDelSistema::Mensajes || m.en.contains(&b))
                .map(|m| {
                    let mut v = BTreeMap::new();
                    let t = titulo(m);
                    if !t.trim().is_empty() {
                        v.insert(k(P::TITULO), Valor::Texto(t));
                    }
                    if CLASES.contains(&m.clase.as_str()) {
                        v.insert(k(P::TIPO), Valor::Opcion(IdOpcion::new(m.clase.as_str())));
                    }
                    v.insert(k(P::CHAT), relacion(&m.chat));
                    if let Some(e) = m.emoji.as_deref().filter(|e| !e.trim().is_empty()) {
                        v.insert(k(P::ETIQUETA), Valor::Texto(e.into()));
                    }
                    if m.fijado {
                        v.insert(k(P::FIJADO), Valor::Casilla(true));
                    }
                    if m.bytes > 0 {
                        v.insert(k(P::BYTES), Valor::Numero(kilobytes(m.bytes)));
                    }
                    if matches!(b, BaseDelSistema::Archivos | BaseDelSistema::Mensajes) {
                        if let Some(ext) = extension(&m.nombre) {
                            v.insert(k(P::EXTENSION), Valor::Texto(ext));
                        }
                        if let Some(p) = m.pagina {
                            v.insert(k(P::PAGINA), Valor::Numero(Decimal::de_entero(p)));
                        }
                    }
                    if matches!(b, BaseDelSistema::Grabaciones | BaseDelSistema::Mensajes) {
                        if m.duracion_ms > 0 {
                            v.insert(
                                k(P::DURACION),
                                Valor::Numero(Decimal::de_entero(m.duracion_ms / 1000)),
                            );
                        }
                        if m.transcrito {
                            v.insert(k(P::TRANSCRITO), Valor::Casilla(true));
                        }
                    }
                    fila(
                        IdFila::new(m.fila()),
                        b,
                        v,
                        m.cuando,
                        m.editado.unwrap_or(m.cuando),
                        m.aparato.as_deref(),
                        &m.chat,
                    )
                })
                .collect(),
        }
    }

    fn fecha(&self, ms: i64) -> Valor {
        let zona = Zona::de(&self.zona).unwrap_or_else(Zona::utc);
        let (dia, hora) = zona.local(ms.div_euclid(1000));
        let h = Hora::hm(hora.hora, hora.minuto);
        Valor::fecha(Instante::con_hora(dia, h, Some(&self.zona)))
    }
}

fn relacion(chat: &str) -> Valor {
    Valor::Relacion([IdFila::new(format!("chat:{chat}"))].into())
}

fn fila(
    id: IdFila,
    b: BaseDelSistema,
    valores: BTreeMap<IdProp, Valor>,
    creado: i64,
    editado: i64,
    aparato: Option<&str>,
    chat: &str,
) -> Fila {
    let por = aparato.map(|a| format!("ap:{a}"));
    Fila::nueva(
        id,
        b.id(),
        valores,
        Vec::new(),
        MetaFila {
            creado,
            editado,
            creado_por: por.clone(),
            editado_por: por,
            chat: chat.into(),
            padre: None,
            aparato_creador: aparato.unwrap_or_default().into(),
        },
    )
}

/// Bytes en KB con un decimal (redondeo hacia arriba en la mitad), sin ceros.
fn kilobytes(bytes: i64) -> Decimal {
    let decimas = (bytes * 10 + 512).div_euclid(1024);
    Decimal::nuevo(decimas as i128, 1).sin_ceros()
}

pub(super) fn extension(nombre: &str) -> Option<String> {
    let (_, ext) = nombre.rsplit_once('.')?;
    let ext = ext.to_lowercase();
    (!ext.is_empty() && ext.encode_utf16().count() <= 8).then_some(ext)
}

/// La primera linea, sin espacios alrededor.
fn limpio(s: &str) -> String {
    s.trim().split('\n').next().unwrap_or("").trim().into()
}

/// Titulo de un mensaje: la primera linea de la nota (hasta 80) o el nombre
/// del archivo.
pub fn titulo(m: &MensajeDelSistema) -> String {
    let t = limpio(&m.texto);
    let s = if m.clase == "nota" || m.nombre.trim().is_empty() {
        if t.trim().is_empty() {
            m.nombre.clone()
        } else {
            t
        }
    } else {
        m.nombre.clone()
    };
    let u: Vec<u16> = s.encode_utf16().collect();
    if u.len() > 80 {
        let corto = String::from_utf16_lossy(&u[..79]);
        format!("{}…", corto.trim_end())
    } else {
        s
    }
}

fn opciones(nombres: &[&str]) -> ConfigProp {
    let mut vistos: Vec<(IdOpcion, String)> = Vec::new();
    for n in nombres {
        if n.trim().is_empty() {
            continue;
        }
        let id = id_opcion(n);
        if !vistos.iter().any(|(i, _)| *i == id) {
            vistos.push((id, n.trim().to_string()));
        }
    }
    vistos.sort_by_key(|(_, n)| n.to_lowercase());
    let ords = orden::renumerar(vistos.len().max(1));
    ConfigProp::Opciones(Opciones::de(
        vistos
            .into_iter()
            .enumerate()
            .map(|(i, (id, nombre))| Opcion {
                id,
                nombre,
                color: COLORES[i % COLORES.len()],
                orden: ords[i].clone(),
                grupo: None,
                borrada: None,
                resto: None,
            })
            .collect(),
    ))
}

#[cfg(test)]
mod pruebas {
    use super::*;

    #[test]
    fn id_de_opcion_estable_sin_tildes_ni_mayusculas() {
        assert_eq!(id_opcion("Obra"), id_opcion(" obra "));
        assert_eq!(id_opcion("Camión"), id_opcion("camion"));
        let id = id_opcion("compras");
        assert_eq!(id.as_str().len(), 6);
        assert!(id.as_str().starts_with('o'));
    }

    #[test]
    fn kilobytes_con_un_decimal() {
        assert_eq!(kilobytes(204_800), Decimal::de_entero(200));
        assert_eq!(kilobytes(1536).texto_plano(), "1.5");
    }
}
