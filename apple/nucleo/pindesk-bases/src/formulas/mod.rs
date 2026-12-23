//! **Evaluador de formulas y resumenes** (PT4, §7; `bases/formulas/*.kt` de
//! Android, commit de139b00). Puro y sin dependencias; se puede usar desde
//! varios hilos.
//!
//! - [`MotorDeFormulas::compilar`]: analiza, resuelve las propiedades (tambien
//!   las formulas y resumenes de los que depende, detectando ciclos) y
//!   comprueba los tipos. Los errores llevan codigo (`E-SINTAXIS`, `E-PROP`…),
//!   posicion en unidades UTF-16 y el mensaje que da [`TextosDeFormulas`]
//!   (codigo + datos: los textos los pone el catalogo de la interfaz).
//! - [`MotorDeFormulas::evaluar`]: calcula sobre una fila. El resultado se
//!   guarda por (formula, fila); vale mientras la fila sea la misma (misma
//!   meta y valores), las instantaneas de las bases relacionadas que leyo
//!   sean las mismas (`Arc::ptr_eq`) y, si usa hoy()/ahora(), el mismo
//!   `ahora` (§7.5). [`MotorDeFormulas::invalidar`] lo suelta al llegar un
//!   [`CambioEnBase`].
//! - **Idioma**: con coma decimal, «1,5» es un numero y los datos se separan
//!   con «;»; con punto, «,» y «;» separan igual. Los numeros y fechas se
//!   muestran con el [`Formateador`] del motor.
//! - Para calcular una columna RESUMEN (o cualquier propiedad) por la
//!   interfaz: [`MotorDeFormulas::compilar_propiedad`].
//!
//! Los numeros se calculan con precision arbitraria (`numeros`) con las
//! mismas reglas que `BigDecimal` en Android (18 cifras, division a 20,
//! `HALF_EVEN`), y las zonas horarias con una tabla propia (`zonas`).

mod analizador;
mod compilador;
mod ex;
mod filtro;
mod formatos;
mod funciones;
mod hondura;
pub(crate) mod lexico;
mod nucleo;
mod numeros;
mod resumenes;
mod textos;
pub mod zonas;

use std::collections::{BTreeSet, HashMap};
use std::panic::{AssertUnwindSafe, catch_unwind};
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex, OnceLock};
use std::time::Instant as Reloj;

pub use crate::consultas::intervalo_relativo;
pub use funciones::nombres as nombres_de_funciones;
pub use textos::{
    Arg, NombreDeDato, TextosDeFormulas, TextosFormulasEs, clave_fluent, claves, dato_fluent,
    formatear, patrones_es,
};
pub use zonas::Zona;

use compilador::{Compilador, Raiz};
use ex::Ex;
use nucleo::{Comun, FormatoDeResultado, Fuente};

use crate::decimal::Redondeo;
use crate::fecha::{Dia, Hora};
use crate::formateador::{Formateador, Regional, TextosEs};
use crate::modelo::*;
use crate::repositorio::InstantaneaFilas;
use crate::servicios::{CambioEnBase, Dato, ErrorDeFormula, ValorCalculado};

/// El tipo del resultado de una formula, si se sabe al compilar.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum TipoDato {
    Numero,
    Texto,
    Logico,
    Fecha,
    Lista,
    Filas,
    Vacio,
}

impl TipoDato {
    /// El nombre en minusculas (`"numero"`), como `name.lowercase()`.
    pub fn nombre(self) -> &'static str {
        match self {
            TipoDato::Numero => "numero",
            TipoDato::Texto => "texto",
            TipoDato::Logico => "logico",
            TipoDato::Fecha => "fecha",
            TipoDato::Lista => "lista",
            TipoDato::Filas => "filas",
            TipoDato::Vacio => "vacio",
        }
    }
}

/// El momento de la evaluacion (`ZonedDateTime`): dia y hora locales y zona.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct Ahora {
    pub fecha: Dia,
    pub hora: Hora,
    pub zona: String,
}

impl Ahora {
    /// `ZonedDateTime.parse`: `2026-12-13T10:30:00+01:00[Europe/Madrid]` (la
    /// zona entre corchetes manda; sin corchetes, el desfase).
    pub fn leer(s: &str) -> Option<Ahora> {
        let (fecha, resto) = s.split_once('T')?;
        let fecha = Dia::leer(fecha)?;
        let (sin_zona, zona) = match resto.split_once('[') {
            Some((a, z)) => (a, Some(z.strip_suffix(']')?.to_string())),
            None => (resto, None),
        };
        let corte = sin_zona.find(['+', '-', 'Z']).unwrap_or(sin_zona.len());
        let hora = Hora::leer(&sin_zona[..corte])?;
        let desfase = &sin_zona[corte..];
        let zona = match zona {
            Some(z) => z,
            None if desfase.is_empty() || desfase == "Z" => "Z".into(),
            None => desfase.to_string(),
        };
        Some(Ahora { fecha, hora, zona })
    }

    /// La zona (una desconocida cuenta como UTC).
    pub fn zona(&self) -> Zona {
        Zona::de(&self.zona).unwrap_or_else(Zona::utc)
    }
}

type Otras = Arc<dyn Fn(&IdBase) -> Option<Arc<InstantaneaFilas>> + Send + Sync>;
type Bases = Arc<dyn Fn(&IdBase) -> Option<Arc<Base>> + Send + Sync>;

/// Lo que rodea a una evaluacion (`Contexto` de Android).
#[derive(Clone)]
pub struct Contexto {
    pub ahora: Ahora,
    pub yo: BTreeSet<String>,
    pub esta_fila: Option<IdFila>,
    /// Las filas de otras bases (nada = sin acceso).
    pub otras: Otras,
    /// 1 lunes … 7 domingo.
    pub semana_empieza: u32,
    /// Esquemas de las otras bases (para rutas a traves de relaciones y resumenes).
    pub bases: Bases,
}

impl Contexto {
    pub fn new(ahora: Ahora, otras: Otras, bases: Bases) -> Contexto {
        Contexto {
            ahora,
            yo: BTreeSet::new(),
            esta_fila: None,
            otras,
            semana_empieza: 1,
            bases,
        }
    }

    /// El mismo, apuntando las bases que se le piden.
    pub(crate) fn apuntando(&self) -> (Contexto, Miradas) {
        let miradas = Miradas::default();
        let (m, otras) = (miradas.clone(), self.otras.clone());
        let mut c = self.clone();
        c.otras = Arc::new(move |b| {
            let i = otras(b);
            let mut l = m.lock().unwrap_or_else(|e| e.into_inner());
            if !l.iter().any(|(x, _)| x == b) {
                l.push((b.clone(), i.clone()));
            }
            i
        });
        (c, miradas)
    }
}

/// Bases miradas durante una evaluacion, con lo que se vio de cada una.
pub(crate) type Miradas = Arc<Mutex<Vec<(IdBase, Option<Arc<InstantaneaFilas>>)>>>;

/// Da el esquema de la base a la que apunta una relacion (nada = sin acceso).
pub trait ResolverRelacion {
    fn esquema(&self, destino: &IdBase) -> Option<Arc<Vec<Propiedad>>>;
}

impl<F> ResolverRelacion for F
where
    F: Fn(&IdBase) -> Option<Arc<Vec<Propiedad>>>,
{
    fn esquema(&self, destino: &IdBase) -> Option<Arc<Vec<Propiedad>>> {
        self(destino)
    }
}

/// Filtra las filas relacionadas de un resumen con filtro (§7.6). PT3 podra
/// dar el suyo; el de serie es el del motor de PT3
/// ([`crate::consultas::MotorDeConsultasColumnar`]).
pub trait FiltradorDeFilas: Send + Sync {
    fn filtrar<'f>(
        &self,
        filtro: &Filtro,
        base: &Base,
        filas: Vec<&'f Fila>,
        ctx: &Contexto,
    ) -> Vec<&'f Fila>;
}

/// Una formula compilada: la fuente, el tipo, los errores, las dependencias
/// y el arbol listo para evaluar.
pub struct FormulaCompilada {
    id: u64,
    pub fuente: String,
    /// Tipo del resultado, si se sabe al compilar.
    pub tipo: Option<TipoDato>,
    pub errores: Vec<ErrorDeFormula>,
    /// Propiedades de esta base de las que depende (para la cache y los ciclos).
    pub dependencias: BTreeSet<IdProp>,
    /// Usa hoy() o ahora(): su resultado cambia con el dia aunque la fila no cambie.
    pub usa_ahora: bool,
    /// La propiedad que se compilo, si se sabe (para nombrar un ciclo).
    propia: Option<IdProp>,
    raiz: Option<Arc<Ex>>,
    src: Arc<Fuente>,
}

impl std::fmt::Debug for FormulaCompilada {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(
            f,
            "FormulaCompilada({}, {:?}, {:?})",
            self.fuente, self.tipo, self.errores
        )
    }
}

struct EntradaCompilada {
    fuente: String,
    esquema: Arc<Vec<Propiedad>>,
    propia: Option<IdProp>,
    propia_es_raiz: bool,
    consultados: Consultados,
    f: Arc<FormulaCompilada>,
}

/// Los esquemas que se pidieron al resolvedor al compilar.
pub(crate) type Consultados = Vec<(IdBase, Option<Arc<Vec<Propiedad>>>)>;

type Usadas = Vec<(IdBase, Option<Arc<InstantaneaFilas>>)>;

struct Entrada {
    /// Huella de la meta y los valores de la fila (en Android, la fila misma).
    huella: u64,
    usadas: Usadas,
    ahora: Option<Ahora>,
    zona: String,
    v: ValorCalculado,
}

type Cache = HashMap<u64, HashMap<IdBase, HashMap<IdFila, Entrada>>>;

/// Huella de lo que cuenta de una fila para la cache: su meta y sus valores.
fn huella(fila: &Fila) -> u64 {
    use std::hash::{Hash, Hasher};
    let mut h = std::collections::hash_map::DefaultHasher::new();
    fila.meta.hash(&mut h);
    fila.valores.hash(&mut h);
    h.finish()
}

type EsquemaDeBase = (Arc<Base>, Arc<Vec<Propiedad>>);
type Indice = Arc<HashMap<IdFila, Vec<IdFila>>>;

/// El texto de un resultado con error.
pub const AVISO: &str = "⚠";
const MAX_CACHE: usize = 200_000;
const MAX_COMPILADAS: usize = 256;
const MAX_INDICES: usize = 16;
const MAX_ESQUEMAS: usize = 32;

static SIGUIENTE: AtomicU64 = AtomicU64::new(1);

fn reloj_del_sistema() -> i64 {
    static INICIO: OnceLock<Reloj> = OnceLock::new();
    let i = INICIO.get_or_init(Reloj::now);
    i64::try_from(i.elapsed().as_nanos()).unwrap_or(i64::MAX)
}

/// **El evaluador** (`MotorDeFormulas.kt`).
pub struct MotorDeFormulas {
    pub textos: Arc<dyn TextosDeFormulas>,
    pub formateador: Formateador,
    /// Limite por fila (§7.5: 2 ms).
    pub limite_ns: i64,
    reloj: Box<dyn Fn() -> i64 + Send + Sync>,
    filtrador: Option<Arc<dyn FiltradorDeFilas>>,
    pub(crate) coma_decimal: bool,
    compiladas: Mutex<Vec<EntradaCompilada>>,
    /// formula → base → fila → resultado.
    cache: Mutex<Cache>,
    indices: Mutex<Vec<(Arc<InstantaneaFilas>, IdProp, Indice)>>,
    /// El esquema de cada base que se dio por su `Arc`.
    esquemas: Mutex<Vec<EsquemaDeBase>>,
}

impl Default for MotorDeFormulas {
    fn default() -> Self {
        MotorDeFormulas::new(Formateador::default(), Arc::new(TextosFormulasEs))
    }
}

impl MotorDeFormulas {
    pub fn new(formateador: Formateador, textos: Arc<dyn TextosDeFormulas>) -> MotorDeFormulas {
        let coma_decimal = formateador.regional.decimal == ',';
        MotorDeFormulas {
            textos,
            formateador,
            limite_ns: 2_000_000,
            reloj: Box::new(reloj_del_sistema),
            filtrador: None,
            coma_decimal,
            compiladas: Mutex::new(Vec::new()),
            cache: Mutex::new(HashMap::new()),
            indices: Mutex::new(Vec::new()),
            esquemas: Mutex::new(Vec::new()),
        }
    }

    /// Un motor para la etiqueta de idioma `etiqueta` (`es-ES`, `en-US`…).
    /// Aproximacion: los idiomas con coma decimal usan los separadores de
    /// es-ES; los demas, los de en-US.
    pub fn con_idioma(etiqueta: &str, textos: Arc<dyn TextosDeFormulas>) -> MotorDeFormulas {
        let lengua = etiqueta
            .split(['-', '_'])
            .next()
            .unwrap_or("")
            .to_lowercase();
        let regional = match lengua.as_str() {
            "es" | "fr" | "de" | "it" | "pt" | "ru" | "tr" | "id" | "in" => Regional::es_es(),
            _ => Regional::en_us(),
        };
        MotorDeFormulas::new(Formateador::new(regional, Arc::new(TextosEs)), textos)
    }

    pub fn con_limite(mut self, ns: i64) -> Self {
        self.limite_ns = ns;
        self
    }

    /// Reloj en nanosegundos (para las pruebas de E-TIEMPO).
    pub fn con_reloj(mut self, reloj: impl Fn() -> i64 + Send + Sync + 'static) -> Self {
        self.reloj = Box::new(reloj);
        self
    }

    pub fn con_filtrador(mut self, f: Arc<dyn FiltradorDeFilas>) -> Self {
        self.filtrador = Some(f);
        self
    }

    pub(crate) fn reloj(&self) -> i64 {
        (self.reloj)()
    }

    // ─────────────────────────────── Compilar ───────────────────────────────

    pub fn compilar(
        &self,
        fuente: &str,
        esquema: &[Propiedad],
        resolver: &dyn ResolverRelacion,
    ) -> Arc<FormulaCompilada> {
        self.compilar_con(fuente, esquema, resolver, None, true)
    }

    /// Compila con la propiedad que se esta compilando (la «propia»: los
    /// ciclos se nombran desde ella).
    pub fn compilar_de(
        &self,
        fuente: &str,
        esquema: &[Propiedad],
        resolver: &dyn ResolverRelacion,
        propia: Option<&IdProp>,
    ) -> Arc<FormulaCompilada> {
        self.compilar_con(fuente, esquema, resolver, propia, true)
    }

    /// Compila la propiedad `prop` del esquema: una FORMULA con su fuente; el
    /// resto (RESUMEN incluido) como `id_prop`.
    pub fn compilar_propiedad(
        &self,
        prop: &IdProp,
        esquema: &[Propiedad],
        resolver: &dyn ResolverRelacion,
    ) -> Arc<FormulaCompilada> {
        let p = esquema.iter().find(|p| &p.id == prop);
        let fuente = p.and_then(|p| match (&p.config, p.tipo) {
            (ConfigProp::Formula { fuente }, TipoProp::Formula) => Some(fuente.clone()),
            _ => None,
        });
        match fuente {
            Some(f) => self.compilar_con(&f, esquema, resolver, Some(prop), true),
            None => {
                let id = prop.as_str().replace('\\', "\\\\").replace('"', "\\\"");
                self.compilar_con(
                    &format!("id_prop(\"{id}\")"),
                    esquema,
                    resolver,
                    Some(prop),
                    false,
                )
            }
        }
    }

    /// [`Self::compilar_propiedad`] con las bases de `ctx`.
    pub fn compilar_propiedad_en(
        &self,
        prop: &IdProp,
        esquema: &[Propiedad],
        ctx: &Contexto,
    ) -> Arc<FormulaCompilada> {
        self.compilar_propiedad(prop, esquema, &crate::consultas::PorBases(self, ctx))
    }

    pub(crate) fn esquema_de(&self, b: &Arc<Base>) -> Arc<Vec<Propiedad>> {
        let mut l = self.esquemas.lock().unwrap_or_else(|e| e.into_inner());
        if let Some((_, e)) = l.iter().find(|(x, _)| Arc::ptr_eq(x, b)) {
            return e.clone();
        }
        // El de una version anterior de la base ya no hace falta.
        l.retain(|(x, _)| x.id != b.id);
        if l.len() >= MAX_ESQUEMAS {
            l.remove(0);
        }
        let e = Arc::new(b.propiedades.clone());
        l.push((b.clone(), e.clone()));
        e
    }

    fn compilar_con(
        &self,
        fuente: &str,
        esquema: &[Propiedad],
        resolver: &dyn ResolverRelacion,
        propia: Option<&IdProp>,
        propia_es_raiz: bool,
    ) -> Arc<FormulaCompilada> {
        let candidatas: Vec<(Consultados, Arc<FormulaCompilada>)> = {
            let l = self.compiladas.lock().unwrap_or_else(|e| e.into_inner());
            l.iter()
                .filter(|e| {
                    e.fuente == fuente
                        && e.propia.as_ref() == propia
                        && e.propia_es_raiz == propia_es_raiz
                        && e.esquema.as_slice() == esquema
                })
                .map(|e| (e.consultados.clone(), e.f.clone()))
                .collect()
        };
        for (consultados, f) in candidatas {
            let vale = consultados.iter().all(|(b, e)| {
                let ahora = resolver.esquema(b);
                match (&ahora, e) {
                    (None, None) => true,
                    (Some(x), Some(y)) => Arc::ptr_eq(x, y) || x == y,
                    _ => false,
                }
            });
            if vale {
                let mut l = self.compiladas.lock().unwrap_or_else(|e| e.into_inner());
                // Orden de acceso (LRU).
                if let Some(i) = l.iter().position(|e| Arc::ptr_eq(&e.f, &f)) {
                    let e = l.remove(i);
                    l.push(e);
                }
                return f;
            }
        }
        let esquema = Arc::new(esquema.to_vec());
        let (f, consultados) =
            self.compilar_sin_cache(fuente, &esquema, resolver, propia, propia_es_raiz);
        let f = Arc::new(f);
        let mut l = self.compiladas.lock().unwrap_or_else(|e| e.into_inner());
        l.push(EntradaCompilada {
            fuente: fuente.to_string(),
            esquema,
            propia: propia.cloned(),
            propia_es_raiz,
            consultados,
            f: f.clone(),
        });
        if l.len() > MAX_COMPILADAS {
            l.remove(0);
        }
        f
    }

    fn compilar_sin_cache(
        &self,
        fuente: &str,
        esquema: &Arc<Vec<Propiedad>>,
        resolver: &dyn ResolverRelacion,
        propia: Option<&IdProp>,
        propia_es_raiz: bool,
    ) -> (FormulaCompilada, Consultados) {
        let raiz = Raiz::new(self, resolver);
        let s = raiz.sesion(esquema.clone(), 0);
        *s.propia.borrow_mut() = propia.cloned();
        s.propia_es_raiz.set(propia_es_raiz);
        *s.fuente_raiz.borrow_mut() = Some(fuente.to_string());
        let c = Compilador::new(&raiz, s, fuente).compilar();
        let tipo = if !c.errores.is_empty() {
            None
        } else {
            match &c.raiz {
                None => Some(TipoDato::Vacio),
                Some(r) => r.tipo.dato(),
            }
        };
        let f = FormulaCompilada {
            id: SIGUIENTE.fetch_add(1, Ordering::Relaxed),
            fuente: fuente.to_string(),
            tipo,
            errores: c.errores,
            dependencias: c.deps.into_iter().collect(),
            usa_ahora: c.usa_ahora,
            propia: propia.cloned(),
            raiz: c.raiz.map(Arc::new),
            src: c.fuente,
        };
        (f, raiz.consultados.into_inner())
    }

    // ─────────────────────────────── Evaluar ───────────────────────────────

    pub fn evaluar(&self, f: &FormulaCompilada, fila: &Fila, ctx: &Contexto) -> ValorCalculado {
        if let Some(e) = f.errores.first() {
            return ValorCalculado {
                dato: Dato::Error(e.clone()),
                texto: AVISO.into(),
            };
        }
        let Some(raiz) = &f.raiz else {
            return ValorCalculado {
                dato: Dato::Vacio,
                texto: String::new(),
            };
        };
        let h = huella(fila);
        {
            let cache = self.cache.lock().unwrap_or_else(|e| e.into_inner());
            if let Some(e) = cache
                .get(&f.id)
                .and_then(|b| b.get(&fila.base))
                .and_then(|x| x.get(&fila.id))
                && e.huella == h
                && self.vale(e, f, ctx)
            {
                return e.v.clone();
            }
        }
        let con_error = |e| ValorCalculado {
            dato: Dato::Error(e),
            texto: AVISO.into(),
        };
        if let Some(e) = hondura::roto() {
            return con_error(e);
        }
        let clave = (f.id, fila.base.clone(), fila.id.clone());
        let Some(_vuelta) = hondura::Vuelta::entrar(clave) else {
            return con_error(hondura::romper(self.ciclo_al_evaluar(f, fila, ctx)));
        };
        let mut c = Comun::new(ctx, self);
        let d = self.calcular(raiz, &mut c, fila, &f.src);
        let texto = self.texto(&d, raiz.formato.as_ref(), &c.hoy);
        let v = ValorCalculado { dato: d, texto };
        // Abandonada a medias: lo de esta celda no se sabe aun.
        if hondura::roto().is_some() && !hondura::la_primera() {
            return v;
        }
        let entrada = Entrada {
            huella: h,
            usadas: std::mem::take(&mut c.usadas),
            ahora: f.usa_ahora.then(|| ctx.ahora.clone()),
            zona: ctx.ahora.zona.clone(),
            v: v.clone(),
        };
        let mut cache = self.cache.lock().unwrap_or_else(|e| e.into_inner());
        if self.contar(&cache) >= MAX_CACHE {
            cache.clear();
        }
        cache
            .entry(f.id)
            .or_default()
            .entry(fila.base.clone())
            .or_default()
            .insert(fila.id.clone(), entrada);
        v
    }

    /// Un rollup cuyo filtro mira una columna que depende de el: al compilar
    /// no se ve, solo con las filas.
    fn ciclo_al_evaluar(
        &self,
        f: &FormulaCompilada,
        fila: &Fila,
        ctx: &Contexto,
    ) -> ErrorDeFormula {
        let base = (ctx.bases)(&fila.base);
        let nombre = f
            .propia
            .as_ref()
            .and_then(|p| Some(base.as_ref()?.propiedad(p)?.nombre.clone()))
            .unwrap_or_else(|| f.fuente.clone());
        ErrorDeFormula {
            codigo: "E-CICLO".into(),
            mensaje: self
                .textos
                .texto(claves::CICLO, &[format!("\"{nombre}\"").into()]),
            desde: -1,
            hasta: -1,
        }
    }

    /// Evalua sin cache y sin dejar escapar nada: lo que no es un error de la
    /// formula sale como E-INTERNO.
    fn calcular(&self, raiz: &Ex, c: &mut Comun, fila: &Fila, src: &Fuente) -> Dato {
        match catch_unwind(AssertUnwindSafe(|| raiz.ev(c, fila, src))) {
            Ok(Ok(d)) => d,
            Ok(Err(e)) => Dato::Error(e),
            Err(_) => Dato::Error(ErrorDeFormula {
                codigo: "E-INTERNO".into(),
                mensaje: self.textos.texto(claves::INTERNO, &[]),
                desde: raiz.desde,
                hasta: raiz.hasta,
            }),
        }
    }

    fn contar(&self, cache: &Cache) -> usize {
        cache
            .values()
            .flat_map(|b| b.values())
            .map(HashMap::len)
            .sum()
    }

    fn vale(&self, e: &Entrada, f: &FormulaCompilada, ctx: &Contexto) -> bool {
        if e.zona != ctx.ahora.zona {
            return false;
        }
        if f.usa_ahora && e.ahora.as_ref() != Some(&ctx.ahora) {
            return false;
        }
        e.usadas.iter().all(|(b, i)| match ((ctx.otras)(b), i) {
            (None, None) => true,
            (Some(x), Some(y)) => Arc::ptr_eq(&x, y),
            _ => false,
        })
    }

    /// Suelta lo guardado de las filas que cambian (y de todo lo que leia la
    /// base, si cambia su esquema o sus filas).
    pub fn invalidar(&self, c: &CambioEnBase) {
        {
            let mut cache = self.cache.lock().unwrap_or_else(|e| e.into_inner());
            for porbase in cache.values_mut() {
                for (base, filas) in porbase.iter_mut() {
                    filas.retain(|id, e| {
                        let leia = e.usadas.iter().any(|(b, _)| *b == c.base);
                        !(leia || (*base == c.base && (c.esquema || c.filas.contains(id))))
                    });
                }
                porbase.retain(|_, filas| !filas.is_empty());
            }
            cache.retain(|_, b| !b.is_empty());
        }
        if c.esquema {
            self.compiladas
                .lock()
                .unwrap_or_else(|e| e.into_inner())
                .clear();
        }
        self.indices
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .retain(|(i, _, _)| i.base != c.base);
    }

    pub fn vaciar_cache(&self) {
        self.cache.lock().unwrap_or_else(|e| e.into_inner()).clear();
        self.compiladas
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .clear();
        self.indices
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .clear();
    }

    /// Resultados guardados (para las pruebas).
    pub fn tamano_cache(&self) -> usize {
        let cache = self.cache.lock().unwrap_or_else(|e| e.into_inner());
        self.contar(&cache)
    }

    // ─────────────────────────────── Texto del resultado ───────────────────────────────

    fn texto(&self, d: &Dato, formato: Option<&FormatoDeResultado>, hoy: &Dia) -> String {
        match (d, formato) {
            (Dato::Error(_), _) => AVISO.into(),
            (Dato::Num(n), Some(FormatoDeResultado::Numero(cfg))) => {
                self.formateador.numero(n, Some(cfg))
            }
            (Dato::Num(n), Some(FormatoDeResultado::Porcentaje)) => {
                self.formateador.porcentaje(n, 1, true)
            }
            (Dato::Num(n), None) => {
                let v = if n.escala() > 10 {
                    n.con_escala(10, Redondeo::MitadArriba)
                        .map_or(*n, |x| x.sin_ceros())
                } else {
                    *n
                };
                self.formateador.cifras(&v, None, true)
            }
            _ => self.formateador.dato(d, None, hoy),
        }
    }

    // ─────────────────────────────── Relaciones inversas y filtros ───────────────────────────────

    /// Lado inverso de una relacion: para cada fila de la otra base, las filas
    /// de `inst` cuya `prop_duenia` la contiene.
    pub(crate) fn inversas(&self, inst: &Arc<InstantaneaFilas>, prop_duenia: &IdProp) -> Indice {
        {
            let mut l = self.indices.lock().unwrap_or_else(|e| e.into_inner());
            if let Some(i) = l
                .iter()
                .position(|(x, p, _)| Arc::ptr_eq(x, inst) && p == prop_duenia)
            {
                let e = l.remove(i);
                let r = e.2.clone();
                l.push(e);
                return r;
            }
        }
        let mut m: HashMap<IdFila, Vec<IdFila>> = HashMap::new();
        for f in inst.filas() {
            if let Some(Valor::Relacion(r)) = f.valores.get(prop_duenia) {
                for a in r {
                    m.entry(a.clone()).or_default().push(f.id.clone());
                }
            }
        }
        let m = Arc::new(m);
        let mut l = self.indices.lock().unwrap_or_else(|e| e.into_inner());
        l.push((inst.clone(), prop_duenia.clone(), m.clone()));
        if l.len() > MAX_INDICES {
            l.remove(0);
        }
        m
    }

    pub(crate) fn filtrar<'f>(
        &self,
        filtro: &Filtro,
        destino: &IdBase,
        esquema: &[Propiedad],
        filas: Vec<&'f Fila>,
        ctx: &Contexto,
    ) -> Vec<&'f Fila> {
        let base = (ctx.bases)(destino).unwrap_or_else(|| {
            Arc::new(Base {
                id: destino.clone(),
                nombre: String::new(),
                icono: None,
                chat: String::new(),
                propiedades: esquema.to_vec(),
                vistas: Vec::new(),
                plantillas: Vec::new(),
                reglas: Vec::new(),
                dentro_de: None,
                permisos: Permisos::default(),
                fuente: None,
                resto: Vec::new(),
                resto_cabecera: None,
                formato: FORMATO_ACTUAL,
                descripcion: None,
                en_papelera: None,
            })
        });
        match &self.filtrador {
            Some(f) => f.filtrar(filtro, &base, filas, ctx),
            None => filtro::filtrar(self, filtro, &base, filas, ctx),
        }
    }
}
