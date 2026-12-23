//! **Doble en memoria del repositorio de bases** (§13.1;
//! `RepositorioDeBasesFalso.kt`, `InstantaneaFilas.kt`): completo, para que
//! la interfaz de Windows pueda trabajar antes que el almacen de verdad
//! (PT2). Aplica las operaciones con [`crate::aplicador`] (validacion,
//! permisos, inversa, lotes atomicos), guarda la papelera y apunta un
//! [`CambioEnBase`] por escritura.
//!
//! En Android es asincrono (corrutinas y `Flow`); aqui es sincrono y los
//! cambios se recogen con [`RepositorioDeBasesFalso::tomar_cambios`].
//! Determinista con un reloj fijo y una semilla (el azar no es el de Kotlin:
//! los ids nuevos no coinciden con los de Android, y no hace falta).
//!
//! [`Muestras`] trae la coleccion de muestra «Registro de planos» (datos
//! inventados), identica a la de Android byte a byte en disco.

use std::collections::{BTreeMap, BTreeSet, HashMap};

use crate::aplicador::{self, ContextoDeAplicacion, EstadoDeBase, Resultado};
use crate::decimal::Decimal;
use crate::fecha::{Dia, Instante};
use crate::modelo::*;
use crate::orden;
use crate::servicios::*;

/// **Las filas de una base en un momento dado**, inmutables (§2, §11.4):
/// en orden de antiguedad, con una `version` que sube con cada cambio. Es
/// la instantanea columnar e incremental de PT3
/// ([`crate::consultas::InstantaneaColumnar`]): en Android `InstantaneaFilas`
/// es una interfaz con dos implementaciones (la de referencia, una lista, y
/// la columnar); aqui hay una sola.
pub type InstantaneaFilas = crate::consultas::InstantaneaColumnar;

/// Generador sencillo con semilla (xorshift64*), para ids deterministas.
#[derive(Clone, Debug)]
pub struct Azar(u64);

impl Azar {
    pub fn new(semilla: u64) -> Azar {
        Azar(semilla.wrapping_mul(0x9E37_79B9_7F4A_7C15) | 1)
    }

    pub fn siguiente(&mut self, n: usize) -> usize {
        let mut x = self.0;
        x ^= x >> 12;
        x ^= x << 25;
        x ^= x >> 27;
        self.0 = x;
        (x.wrapping_mul(0x2545_F491_4F6C_DD1D) >> 33) as usize % n.max(1)
    }
}

pub const ALFABETO_IDS: &str = "abcdefghijklmnopqrstuvwxyz0123456789";
const ALFABETO_UID: &str = "ABCDEFGHJKLMNPQRSTUVWXYZabcdefghijkmnopqrstuvwxyz23456789";

/// El repositorio en memoria.
pub struct RepositorioDeBasesFalso {
    /// Identidades de quien escribe (`ap:<aparato>`, `cu:<cuenta>`).
    pub yo: BTreeSet<String>,
    aparato: String,
    reloj: Box<dyn FnMut() -> i64>,
    azar: Azar,
    zona: String,
    estados: Vec<(IdBase, EstadoDeBase)>,
    versiones: HashMap<IdBase, i64>,
    cambios: Vec<CambioEnBase>,
    /// Todo lo que se ha aplicado con exito, en orden.
    pub historial: Vec<Operacion>,
}

impl RepositorioDeBasesFalso {
    pub fn new(
        yo: BTreeSet<String>,
        aparato: &str,
        reloj: Box<dyn FnMut() -> i64>,
        semilla: u64,
    ) -> Self {
        RepositorioDeBasesFalso {
            yo,
            aparato: aparato.into(),
            reloj,
            azar: Azar::new(semilla),
            zona: "UTC".into(),
            estados: Vec::new(),
            versiones: HashMap::new(),
            cambios: Vec::new(),
            historial: Vec::new(),
        }
    }

    fn estado(&self, id: &IdBase) -> Option<&EstadoDeBase> {
        self.estados.iter().find(|(b, _)| b == id).map(|(_, e)| e)
    }

    fn poner_estado(&mut self, id: IdBase, e: EstadoDeBase) {
        match self.estados.iter_mut().find(|(b, _)| *b == id) {
            Some(x) => x.1 = e,
            None => self.estados.push((id, e)),
        }
    }

    pub fn bases(&self) -> Vec<ResumenBase> {
        self.todas()
            .into_iter()
            .filter(|b| b.en_papelera.is_none())
            .collect()
    }

    pub fn bases_en_la_papelera(&self) -> Vec<ResumenBase> {
        ResumenBase::en_la_papelera(self.todas())
    }

    fn todas(&self) -> Vec<ResumenBase> {
        self.estados
            .iter()
            .map(|(_, e)| ResumenBase {
                id: e.base.id.clone(),
                nombre: e.base.nombre.clone(),
                icono: e.base.icono.clone(),
                chat: e.base.chat.clone(),
                filas: e.filas.len(),
                dentro_de: e.base.dentro_de.clone(),
                fuente: e.base.fuente.clone(),
                permisos: e.base.permisos.clone(),
                editado: e.filas.values().map(|f| f.meta.editado).max().unwrap_or(0),
                descripcion: e.base.descripcion.clone(),
                en_papelera: e.base.en_papelera,
            })
            .collect()
    }

    pub fn base(&self, id: &IdBase) -> Option<&Base> {
        self.estado(id).map(|e| &e.base)
    }

    pub fn filas(&self, id: &IdBase) -> InstantaneaFilas {
        match self.estado(id) {
            None => InstantaneaFilas::vacia(id.clone()),
            Some(e) => InstantaneaFilas::de(
                id.clone(),
                e.filas.values().cloned().collect(),
                self.versiones.get(id).copied().unwrap_or(0),
            ),
        }
    }

    /// Las filas de la papelera de una base.
    pub fn papelera(&self, id: &IdBase) -> Vec<Fila> {
        self.estado(id)
            .map(|e| e.papelera.values().cloned().collect())
            .unwrap_or_default()
    }

    /// Los cambios apuntados desde la ultima vez.
    pub fn tomar_cambios(&mut self) -> Vec<CambioEnBase> {
        std::mem::take(&mut self.cambios)
    }

    fn nuevo_uid(&mut self) -> String {
        let a: Vec<char> = ALFABETO_UID.chars().collect();
        (0..10).map(|_| a[self.azar.siguiente(a.len())]).collect()
    }

    /// Ids nuevos de `largo` caracteres `[a-z0-9]` (propiedades, opciones, vistas).
    pub fn nuevo_id(&mut self, largo: usize) -> String {
        let a: Vec<char> = ALFABETO_IDS.chars().collect();
        (0..largo)
            .map(|_| a[self.azar.siguiente(a.len())])
            .collect()
    }

    fn aplicar_a(&mut self, e: &EstadoDeBase, op: &Operacion) -> Resultado<aplicador::Aplicacion> {
        let otras: Vec<(IdBase, BTreeSet<IdFila>)> = self
            .estados
            .iter()
            .map(|(b, e)| {
                (
                    b.clone(),
                    e.filas.keys().chain(e.papelera.keys()).cloned().collect(),
                )
            })
            .collect();
        let mut azar = self.azar.clone();
        let reloj = &mut self.reloj;
        let mut nuevo = || {
            let a: Vec<char> = ALFABETO_UID.chars().collect();
            IdFila::new(
                (0..10)
                    .map(|_| a[azar.siguiente(a.len())])
                    .collect::<String>(),
            )
        };
        let mut ctx = ContextoDeAplicacion {
            yo: self.yo.clone(),
            aparato: self.aparato.clone(),
            ahora: reloj.as_mut(),
            nuevo_id_fila: &mut nuevo,
            zona: self.zona.clone(),
            chat_de_mensaje: Box::new(|_| None),
            existe_fila: Box::new(move |b, f| {
                otras
                    .iter()
                    .find(|(x, _)| x == b)
                    .map(|(_, s)| s.contains(f))
            }),
        };
        let r = aplicador::aplicar(e, op, &mut ctx);
        drop(ctx);
        self.azar = azar;
        r
    }

    pub fn aplicar(&mut self, op: &Operacion) -> Resultado<Aplicado> {
        if let Operacion::EnVariasBases { base, partes } = op {
            return aplicar_por_partes(base, partes, &mut |p| self.aplicar(p));
        }
        let Some(e) = self.estado(op.base()).cloned() else {
            return Err(ErrorDeBase::de(CodigoDeError::BaseNoExiste));
        };
        let a = self.aplicar_a(&e, op)?;
        let id = op.base().clone();
        self.poner_estado(id.clone(), a.estado);
        *self.versiones.entry(id.clone()).or_insert(0) += 1;
        self.historial.push(op.clone());
        self.cambios.push(CambioEnBase {
            base: id,
            filas: a.filas,
            esquema: a.esquema,
        });
        Ok(a.aplicado)
    }

    pub fn crear_base(
        &mut self,
        nombre: &str,
        dentro_de: Option<IdFila>,
        desde: Option<&PlantillaDeBase>,
    ) -> IdBase {
        let id = IdBase::new(self.nuevo_uid());
        let chat = format!("chat-{}", id.as_str());
        let propietario = self.yo.iter().next().cloned();
        let mut base = match desde {
            Some(p) => Base {
                id: id.clone(),
                nombre: nombre.into(),
                chat: chat.clone(),
                dentro_de: dentro_de.clone(),
                permisos: Permisos {
                    solo_lectura: false,
                    editores: BTreeSet::new(),
                    propietario,
                },
                ..p.esquema.clone()
            },
            None => self.base_nueva(&id, nombre, &chat, dentro_de),
        };
        // Lo que el esquema dijera de si mismo, de la base nueva.
        if let Some(p) = desde {
            crate::interfaz::copia::trasladar(&mut base, &p.esquema.id, &id);
        }
        let mut e = EstadoDeBase::de(base);
        if let Some(p) = desde {
            for f in &p.filas_de_ejemplo {
                let op = Operacion::crear_fila(id.clone(), f.valores.clone(), f.cuerpo.clone());
                if let Ok(r) = self.aplicar_a(&e, &op) {
                    e = r.estado;
                }
            }
        }
        let filas = e.filas.keys().cloned().collect();
        self.poner_estado(id.clone(), e);
        self.versiones.insert(id.clone(), 0);
        self.cambios.push(CambioEnBase {
            base: id.clone(),
            filas,
            esquema: true,
        });
        id
    }

    /// Mete una base ya hecha (con sus filas), sin pasar por operaciones.
    pub fn sembrar(&mut self, base: Base, filas: Vec<Fila>) {
        let id = base.id.clone();
        let ids: BTreeSet<IdFila> = filas.iter().map(|f| f.id.clone()).collect();
        let e = EstadoDeBase {
            base,
            filas: filas.into_iter().map(|f| (f.id.clone(), f)).collect(),
            papelera: BTreeMap::new(),
        };
        self.poner_estado(id.clone(), e);
        let v = self.versiones.get(&id).copied().unwrap_or(-1) + 1;
        self.versiones.insert(id.clone(), v);
        self.cambios.push(CambioEnBase {
            base: id,
            filas: ids,
            esquema: true,
        });
    }

    fn base_nueva(
        &mut self,
        id: &IdBase,
        nombre: &str,
        chat: &str,
        dentro_de: Option<IdFila>,
    ) -> Base {
        let titulo = Propiedad::nueva(
            IdProp::new(self.nuevo_id(6)),
            "",
            TipoProp::Titulo,
            ConfigProp::Ninguna,
            orden::primera(),
        );
        let vista = Vista {
            id: IdVista::new(self.nuevo_id(6)),
            nombre: String::new(),
            tipo: TipoVista::Tabla,
            orden: orden::primera(),
            filtro: None,
            ordenes: Vec::new(),
            agrupar: None,
            subagrupar: None,
            visibles: vec![ColumnaVisible::de(titulo.id.clone())],
            calculos: BTreeMap::new(),
            opciones: OpcionesVista::tabla(),
            plantilla_por_defecto: None,
            manual: BTreeMap::new(),
            borrada: None,
            resto: None,
        };
        Base {
            id: id.clone(),
            nombre: nombre.into(),
            icono: None,
            chat: chat.into(),
            propiedades: vec![titulo],
            vistas: vec![vista],
            plantillas: Vec::new(),
            reglas: Vec::new(),
            dentro_de,
            permisos: Permisos {
                solo_lectura: false,
                editores: BTreeSet::new(),
                propietario: self.yo.iter().next().cloned(),
            },
            fuente: None,
            resto: Vec::new(),
            resto_cabecera: None,
            formato: FORMATO_ACTUAL,
            descripcion: None,
            en_papelera: None,
        }
    }

    /// Un repositorio con la coleccion de muestra «Registro de planos».
    pub fn con_ejemplos(
        reloj: Box<dyn FnMut() -> i64>,
        semilla: u64,
    ) -> (RepositorioDeBasesFalso, IdBase) {
        let mut repo = RepositorioDeBasesFalso::new(
            ["ap:PRUEBA".to_string()].into(),
            "PRUEBA",
            reloj,
            semilla,
        );
        let b = Muestras::registro_de_planos(None);
        let ops = Muestras::filas_de_planos(&b);
        let id = b.id.clone();
        repo.sembrar(b, Vec::new());
        for op in &ops {
            let _ = repo.aplicar(op);
        }
        (repo, id)
    }
}

/// **El repositorio que ve la interfaz** (`RepositorioDeBases` de Android,
/// sin corrutinas): el doble en memoria de hoy y el almacen de PT2 manana.
/// Los cambios se recogen con [`RepositorioDeBases::tomar_cambios`] (en
/// Android, el `Flow` `cambios`); cada uno es de una sola base.
pub trait RepositorioDeBases {
    /// Las vivas: las de la papelera, en [`Self::bases_en_la_papelera`].
    fn bases(&self) -> Vec<ResumenBase>;
    /// Las bases en la papelera (`Base::en_papelera`), la mas reciente
    /// primero.
    fn bases_en_la_papelera(&self) -> Vec<ResumenBase> {
        Vec::new()
    }
    fn base(&self, id: &IdBase) -> Option<Base>;
    fn filas(&self, id: &IdBase) -> InstantaneaFilas;
    fn aplicar(&mut self, op: &Operacion) -> Resultado<Aplicado>;
    fn tomar_cambios(&mut self) -> Vec<CambioEnBase>;
    fn crear_base(
        &mut self,
        nombre: &str,
        dentro_de: Option<IdFila>,
        desde: Option<&PlantillaDeBase>,
    ) -> IdBase;
    /// Como [`Self::aplicar`], apuntando en el historial con otro `origen`
    /// ([`crate::historial::DESHACER`]…). Sin historial, igual que aplicar.
    fn aplicar_como(&mut self, op: &Operacion, origen: &'static str) -> Resultado<Aplicado> {
        let _ = origen;
        self.aplicar(op)
    }
    /// El historial de una fila (§11.2), del mas viejo al mas nuevo; vacio
    /// si el repositorio no lo lleva.
    fn historial_de_fila(
        &self,
        base: &IdBase,
        fila: &IdFila,
    ) -> Vec<crate::historial::EntradaDeHistorial> {
        let _ = (base, fila);
        Vec::new()
    }
}

impl RepositorioDeBases for RepositorioDeBasesFalso {
    fn bases(&self) -> Vec<ResumenBase> {
        RepositorioDeBasesFalso::bases(self)
    }
    fn bases_en_la_papelera(&self) -> Vec<ResumenBase> {
        RepositorioDeBasesFalso::bases_en_la_papelera(self)
    }
    fn base(&self, id: &IdBase) -> Option<Base> {
        RepositorioDeBasesFalso::base(self, id).cloned()
    }
    fn filas(&self, id: &IdBase) -> InstantaneaFilas {
        RepositorioDeBasesFalso::filas(self, id)
    }
    fn aplicar(&mut self, op: &Operacion) -> Resultado<Aplicado> {
        RepositorioDeBasesFalso::aplicar(self, op)
    }
    fn tomar_cambios(&mut self) -> Vec<CambioEnBase> {
        RepositorioDeBasesFalso::tomar_cambios(self)
    }
    fn crear_base(
        &mut self,
        nombre: &str,
        dentro_de: Option<IdFila>,
        desde: Option<&PlantillaDeBase>,
    ) -> IdBase {
        RepositorioDeBasesFalso::crear_base(self, nombre, dentro_de, desde)
    }
}

/// Datos de muestra **inventados** para pruebas y vistas previas.
pub struct Muestras;

impl Muestras {
    pub fn titulo() -> IdProp {
        IdProp::new("tit001")
    }
    pub fn codigo() -> IdProp {
        IdProp::new("cod001")
    }
    pub fn estado() -> IdProp {
        IdProp::new("est001")
    }
    pub fn disciplina() -> IdProp {
        IdProp::new("dis001")
    }
    pub fn etiquetas() -> IdProp {
        IdProp::new("eti001")
    }
    pub fn hojas() -> IdProp {
        IdProp::new("hoj001")
    }
    pub fn entrega() -> IdProp {
        IdProp::new("ent001")
    }
    pub fn revisada() -> IdProp {
        IdProp::new("rev001")
    }
    pub fn responsable() -> IdProp {
        IdProp::new("res001")
    }
    pub fn enlace() -> IdProp {
        IdProp::new("url001")
    }

    pub fn registro_de_planos(id: Option<IdBase>) -> Base {
        let id = id.unwrap_or_else(|| IdBase::new("MuestraPl1"));
        let ord = orden::renumerar(10);
        let o = Opcion::nueva;
        let opciones = |l: Vec<Opcion>| ConfigProp::Opciones(Opciones::de(l));
        let props = vec![
            Propiedad::nueva(
                Self::titulo(),
                "Código y título",
                TipoProp::Titulo,
                ConfigProp::Ninguna,
                ord[0].clone(),
            ),
            Propiedad::nueva(
                Self::codigo(),
                "ID",
                TipoProp::Id,
                ConfigProp::id("P-", 3),
                ord[1].clone(),
            ),
            Propiedad::nueva(
                Self::estado(),
                "Estado",
                TipoProp::Estado,
                opciones(vec![
                    o(
                        "bor",
                        "Borrador",
                        Color::Gris,
                        "V",
                        Some(GrupoEstado::PorHacer),
                    ),
                    o(
                        "rev",
                        "En revisión",
                        Color::Ambar,
                        "k",
                        Some(GrupoEstado::EnCurso),
                    ),
                    o(
                        "emi",
                        "Emitido",
                        Color::Verde,
                        "s",
                        Some(GrupoEstado::Hecho),
                    ),
                    o("anu", "Anulado", Color::Rojo, "w", Some(GrupoEstado::Hecho)),
                ]),
                ord[2].clone(),
            ),
            Propiedad::nueva(
                Self::disciplina(),
                "Disciplina",
                TipoProp::Seleccion,
                opciones(vec![
                    o("arq", "Arquitectura", Color::Azul, "V", None),
                    o("est", "Estructura", Color::Violeta, "k", None),
                    o("ins", "Instalaciones", Color::Cian, "s", None),
                ]),
                ord[3].clone(),
            ),
            Propiedad::nueva(
                Self::etiquetas(),
                "Etiquetas",
                TipoProp::Multi,
                opciones(vec![
                    o("urg", "Urgente", Color::Rojo, "V", None),
                    o("cli", "Cliente", Color::Rosa, "k", None),
                ]),
                ord[4].clone(),
            ),
            Propiedad::nueva(
                Self::hojas(),
                "Hojas",
                TipoProp::Numero,
                ConfigProp::numero(FormatoNumero::Entero),
                ord[5].clone(),
            ),
            Propiedad::nueva(
                Self::entrega(),
                "Entrega",
                TipoProp::Fecha,
                ConfigProp::fecha(false, false),
                ord[6].clone(),
            ),
            Propiedad::nueva(
                Self::revisada(),
                "Revisada",
                TipoProp::Casilla,
                ConfigProp::Ninguna,
                ord[7].clone(),
            ),
            Propiedad::nueva(
                Self::responsable(),
                "Responsable",
                TipoProp::Persona,
                ConfigProp::Persona { varias: false },
                ord[8].clone(),
            ),
            Propiedad::nueva(
                Self::enlace(),
                "Enlace",
                TipoProp::Url,
                ConfigProp::Ninguna,
                ord[9].clone(),
            ),
        ];
        let vista = |id: &str, nombre: &str, tipo: TipoVista, orden: &str| Vista {
            id: IdVista::new(id),
            nombre: nombre.into(),
            tipo,
            orden: Orden::new(orden),
            filtro: None,
            ordenes: Vec::new(),
            agrupar: None,
            subagrupar: None,
            visibles: Vec::new(),
            calculos: BTreeMap::new(),
            opciones: OpcionesVista::tabla(),
            plantilla_por_defecto: None,
            manual: BTreeMap::new(),
            borrada: None,
            resto: None,
        };
        let todos = Vista {
            ordenes: vec![CriterioOrden {
                ruta: RutaProp::de(Self::titulo()),
                asc: true,
            }],
            agrupar: Some(Agrupacion::de(RutaProp::de(Self::disciplina()))),
            visibles: props
                .iter()
                .filter(|p| p.tipo != TipoProp::Url)
                .map(|p| ColumnaVisible::de(p.id.clone()))
                .collect(),
            calculos: [
                (Self::titulo(), FuncionCalculo::Contar),
                (Self::hojas(), FuncionCalculo::Suma),
                (Self::estado(), FuncionCalculo::PctGrupoHecho),
            ]
            .into(),
            ..vista("vtodos", "Todos", TipoVista::Tabla, "V")
        };
        let tablero = Vista {
            filtro: Some(Filtro::Grupo {
                todas: true,
                hijos: vec![Filtro::Condicion {
                    ruta: RutaProp::de(Self::estado()),
                    op: Operador::NoEs,
                    valor: Some(Operando::Lit(Valor::Opcion(IdOpcion::new("anu")))),
                }],
            }),
            agrupar: Some(Agrupacion::de(RutaProp::de(Self::estado()))),
            visibles: [Self::titulo(), Self::disciplina(), Self::hojas()]
                .into_iter()
                .map(ColumnaVisible::de)
                .collect(),
            opciones: OpcionesVista::Tablero {
                columnas_por: RutaProp::de(Self::estado()),
                carriles: None,
                portada: None,
                tamano: Tamano::M,
            },
            ..vista("vtabla", "Por estado", TipoVista::Tablero, "k")
        };
        Base {
            chat: format!("chat-{}", id.as_str()),
            id,
            nombre: "Registro de planos".into(),
            icono: Some("table".into()),
            propiedades: props,
            vistas: vec![todos, tablero],
            plantillas: Vec::new(),
            reglas: Vec::new(),
            dentro_de: None,
            permisos: Permisos {
                solo_lectura: false,
                editores: BTreeSet::new(),
                propietario: Some("ap:PRUEBA".into()),
            },
            fuente: None,
            resto: Vec::new(),
            resto_cabecera: None,
            formato: FORMATO_ACTUAL,
            descripcion: None,
            en_papelera: None,
        }
    }

    /// Las seis filas de muestra, como operaciones de crear.
    pub fn filas_de_planos(b: &Base) -> Vec<Operacion> {
        type Datos = (
            &'static str,
            &'static str,
            &'static str,
            &'static [&'static str],
            Option<i64>,
            Option<u32>,
            bool,
            Option<&'static str>,
        );
        let datos: [Datos; 6] = [
            (
                "E-101 Cimentación",
                "emi",
                "est",
                &["cli"],
                Some(3),
                Some(2),
                true,
                Some("Lucía R."),
            ),
            (
                "E-102 Forjado de planta primera",
                "rev",
                "est",
                &["urg"],
                Some(2),
                Some(8),
                false,
                Some("Lucía R."),
            ),
            (
                "A-201 Planta baja",
                "emi",
                "arq",
                &[],
                Some(1),
                Some(1),
                true,
                Some("Marcos T."),
            ),
            (
                "A-202 Alzados",
                "bor",
                "arq",
                &["cli", "urg"],
                None,
                Some(15),
                false,
                None,
            ),
            (
                "I-301 Saneamiento",
                "rev",
                "ins",
                &[],
                Some(4),
                None,
                false,
                Some("Irene P."),
            ),
            (
                "I-302 Electricidad",
                "anu",
                "ins",
                &[],
                Some(2),
                Some(20),
                false,
                Some("Irene P."),
            ),
        ];
        datos
            .iter()
            .map(|(t, est, dis, eti, hojas, dia, rev, quien)| {
                let mut v = BTreeMap::new();
                v.insert(Self::titulo(), Valor::texto(t));
                v.insert(Self::estado(), Valor::Opcion(IdOpcion::new(*est)));
                v.insert(Self::disciplina(), Valor::Opcion(IdOpcion::new(*dis)));
                if !eti.is_empty() {
                    v.insert(Self::etiquetas(), Valor::opciones(eti.iter().copied()));
                }
                if let Some(h) = hojas {
                    v.insert(Self::hojas(), Valor::Numero(Decimal::de_entero(*h)));
                }
                if let Some(d) = dia.and_then(|d| Dia::nuevo(2026, 12, d)) {
                    v.insert(Self::entrega(), Valor::fecha(Instante::dia(d)));
                }
                if *rev {
                    v.insert(Self::revisada(), Valor::Casilla(true));
                }
                if let Some(q) = quien {
                    v.insert(
                        Self::responsable(),
                        Valor::Personas(vec![RefPersona::nueva(&format!("nom:{q}"), q)]),
                    );
                }
                Operacion::crear_fila(b.id.clone(), v, Vec::new())
            })
            .collect()
    }
}
