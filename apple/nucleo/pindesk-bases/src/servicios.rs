//! **Operaciones, errores, avisos y datos calculados** (`Servicios.kt`):
//! la unica puerta de escritura es una [`Operacion`] invertible (deshacer,
//! §11.1). Las interfaces de Android que dependen de corrutinas
//! (`RepositorioDeBases`, `MotorDeConsultas`, conectores) no se portan aun:
//! llegan con PT2, PT3 y PT9. El evaluador de formulas (PT4) esta en
//! [`crate::formulas`].

use std::collections::BTreeSet;

use crate::decimal::Decimal;
use crate::fecha::Instante;
use crate::modelo::*;

/// Un error sin texto: la interfaz lo traduce (codigo + datos).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ErrorDeBase {
    pub codigo: CodigoDeError,
    pub prop: Option<IdProp>,
    pub fila: Option<IdFila>,
    pub validacion: Option<CodigoDeValidacion>,
    pub detalle: Option<String>,
}

impl ErrorDeBase {
    pub fn de(codigo: CodigoDeError) -> ErrorDeBase {
        ErrorDeBase {
            codigo,
            prop: None,
            fila: None,
            validacion: None,
            detalle: None,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum CodigoDeError {
    SinPermiso,
    BaseNoExiste,
    FilaNoExiste,
    PropiedadNoExiste,
    VistaNoExiste,
    PropiedadCalculada,
    ValorNoValido,
    UltimaVista,
    BloqueNoExiste,
    OperacionVacia,
    Conflicto,
    FormatoFuturo,
}

/// Por que no vale un valor (§3). Sin textos: los pone la interfaz.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum CodigoDeValidacion {
    TipoNoCoincide,
    PropiedadCalculada,
    NoEditable,
    PropiedadBorrada,
    TituloDemasiadoLargo,
    DemasiadoTexto,
    NumeroNoValido,
    DemasiadasCifras,
    OpcionNoExiste,
    OpcionBorrada,
    DemasiadasOpciones,
    VariasNoPermitidas,
    HoraNoPermitida,
    RangoNoPermitido,
    ZonaNoValida,
    PersonaNoValida,
    UrlNoValida,
    CorreoNoValido,
    TelefonoNoValido,
    DemasiadosArchivos,
    ArchivoNoValido,
    RelacionDestinoNoExiste,
    RelacionASiMisma,
    DemasiadasRelaciones,
    CicloEnPadre,
    IdNoValido,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum CodigoDeAviso {
    FilasEnVariosGrupos,
    FiltroSinPropiedad,
    FiltroDemasiadoProfundo,
    DemasiadasCondiciones,
    GruposRecortados,
    IdDuplicado,
    FechasIntercambiadas,
    ArchivoCopiado,
    Redondeado,
    Rescatado,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Aviso {
    pub codigo: CodigoDeAviso,
    pub prop: Option<IdProp>,
    pub filas: BTreeSet<IdFila>,
    pub n: i32,
}

/// Toda escritura es una operacion invertible (§11.1).
#[derive(Clone, Debug, PartialEq)]
pub enum Operacion {
    /// `v` nulo = vaciar.
    PonerValor {
        base: IdBase,
        fila: IdFila,
        prop: IdProp,
        v: Option<Valor>,
    },
    /// `id` y `marca` los pone el repositorio si faltan; el deshacer de un
    /// borrado los conserva.
    CrearFila {
        base: IdBase,
        valores: std::collections::BTreeMap<IdProp, Valor>,
        cuerpo: Vec<Bloque>,
        plantilla: Option<String>,
        id: Option<IdFila>,
        marca: Option<MarcaDeCreacion>,
        padre: Option<IdFila>,
    },
    BorrarFilas {
        base: IdBase,
        filas: BTreeSet<IdFila>,
    },
    RestaurarFilas {
        base: IdBase,
        filas: BTreeSet<IdFila>,
    },
    EditarBloques {
        base: IdBase,
        fila: IdFila,
        cambios: Vec<CambioBloque>,
    },
    EditarEsquema {
        base: IdBase,
        cambio: CambioEsquema,
    },
    /// `vista` nula = quitarla del todo (solo para deshacer un alta).
    EditarVista {
        base: IdBase,
        id: IdVista,
        vista: Option<Box<Vista>>,
    },
    Lote {
        base: IdBase,
        ops: Vec<Operacion>,
        etiqueta: String,
    },
    /// **Un paso que escribe en mas de una base** (un boton que pone un
    /// valor aqui y crea una fila alli): cada parte es de una sola base y
    /// `base` es la de la pantalla que lo hace. Ver [`aplicar_por_partes`].
    EnVariasBases {
        base: IdBase,
        partes: Vec<Operacion>,
    },
}

/// Aplica cada parte con `aplicar`; si una falla, deshace las anteriores: o
/// todas o ninguna. La inversa es otra [`Operacion::EnVariasBases`] con la
/// de cada parte, en orden contrario.
pub fn aplicar_por_partes(
    base: &IdBase,
    partes: &[Operacion],
    aplicar: &mut dyn FnMut(&Operacion) -> Result<Aplicado, ErrorDeBase>,
) -> Result<Aplicado, ErrorDeBase> {
    let mut hechas: Vec<Aplicado> = Vec::new();
    for p in partes {
        match aplicar(p) {
            Ok(a) => hechas.push(a),
            Err(e) => {
                for h in hechas.iter().rev() {
                    let _ = aplicar(&h.inversa);
                }
                return Err(e);
            }
        }
    }
    Ok(Aplicado {
        inversa: Operacion::EnVariasBases {
            base: base.clone(),
            partes: hechas.iter().rev().map(|h| h.inversa.clone()).collect(),
        },
        creadas: hechas.iter().flat_map(|h| h.creadas.clone()).collect(),
        avisos: hechas.into_iter().flat_map(|h| h.avisos).collect(),
    })
}

impl Operacion {
    pub fn base(&self) -> &IdBase {
        match self {
            Operacion::PonerValor { base, .. }
            | Operacion::CrearFila { base, .. }
            | Operacion::BorrarFilas { base, .. }
            | Operacion::RestaurarFilas { base, .. }
            | Operacion::EditarBloques { base, .. }
            | Operacion::EditarEsquema { base, .. }
            | Operacion::EditarVista { base, .. }
            | Operacion::Lote { base, .. }
            | Operacion::EnVariasBases { base, .. } => base,
        }
    }

    /// `Operacion.CrearFila(base, valores, cuerpo)`.
    pub fn crear_fila(
        base: IdBase,
        valores: std::collections::BTreeMap<IdProp, Valor>,
        cuerpo: Vec<Bloque>,
    ) -> Operacion {
        Operacion::CrearFila {
            base,
            valores,
            cuerpo,
            plantilla: None,
            id: None,
            marca: None,
            padre: None,
        }
    }
}

#[derive(Clone, Debug, PartialEq)]
pub enum CambioBloque {
    /// Alta o cambio de un bloque (por su id).
    Poner(Bloque),
    Quitar(IdBloque),
}

#[derive(Clone, Debug, PartialEq)]
pub enum CambioEsquema {
    /// Nombre, icono, «dentro de» y permisos (estos, solo el propietario).
    Cabecera {
        nombre: String,
        icono: Option<String>,
        dentro_de: Option<IdFila>,
        permisos: Permisos,
    },
    /// Alta o cambio completo; borrar = `borrada`; restaurar = quitarla.
    PonerPropiedad(Box<Propiedad>),
    /// Quitar sin marca: solo para deshacer un alta.
    QuitarPropiedad(IdProp),
    PonerOpcion(IdProp, Opcion),
    QuitarOpcion(IdProp, IdOpcion),
    PonerPlantilla(Box<Plantilla>),
    QuitarPlantilla(String),
    PonerRegla(Box<Regla>),
    QuitarRegla(String),
    /// Orden manual de una fila en una vista (registro `vm`); nulo = quitarlo.
    OrdenManual(IdVista, IdFila, Option<Orden>),
    /// Un campo de cabecera de Mesa v3: [`Base::EXTRA_DESCRIPCION`] o
    /// [`Base::EXTRA_PAPELERA`]. Nulo o en blanco = quitarlo. Su inversa es
    /// el mismo cambio con el valor de antes.
    Extra {
        clave: String,
        valor: Option<String>,
    },
}

impl CambioEsquema {
    /// Mandar la base a la papelera (`Some(ms)`) o sacarla de ella.
    pub fn papelera(cuando: Option<i64>) -> CambioEsquema {
        CambioEsquema::Extra {
            clave: Base::EXTRA_PAPELERA.into(),
            valor: cuando.map(|x| x.to_string()),
        }
    }

    pub fn descripcion(texto: &str) -> CambioEsquema {
        CambioEsquema::Extra {
            clave: Base::EXTRA_DESCRIPCION.into(),
            valor: Some(texto.into()),
        }
    }
}

/// Lo que devuelve aplicar: la inversa y los ids de las filas nuevas.
#[derive(Clone, Debug, PartialEq)]
pub struct Aplicado {
    pub inversa: Operacion,
    pub creadas: Vec<IdFila>,
    pub avisos: Vec<Aviso>,
}

impl Aplicado {
    pub fn de(inversa: Operacion) -> Aplicado {
        Aplicado {
            inversa,
            creadas: Vec::new(),
            avisos: Vec::new(),
        }
    }
}

/// Un cambio en una base (se emite por base, nunca global).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CambioEnBase {
    pub base: IdBase,
    pub filas: BTreeSet<IdFila>,
    pub esquema: bool,
}

/// Lo que se ensena de una base en la lista.
#[derive(Clone, Debug, PartialEq)]
pub struct ResumenBase {
    pub id: IdBase,
    pub nombre: String,
    pub icono: Option<String>,
    pub chat: String,
    pub filas: usize,
    pub dentro_de: Option<IdFila>,
    pub fuente: Option<String>,
    pub permisos: Permisos,
    pub editado: i64,
    pub descripcion: Option<String>,
    /// ms en que se mando a la papelera de bases; nulo si esta viva.
    pub en_papelera: Option<i64>,
}

impl ResumenBase {
    /// De `todas`, las que estan en la papelera, la mas reciente primero.
    pub fn en_la_papelera(todas: Vec<ResumenBase>) -> Vec<ResumenBase> {
        let mut v: Vec<ResumenBase> = todas
            .into_iter()
            .filter(|b| b.en_papelera.is_some())
            .collect();
        v.sort_by_key(|b| std::cmp::Reverse(b.en_papelera));
        v
    }
}

/// Plantilla de base (§10.3): esquema y vistas, con filas de ejemplo o sin.
#[derive(Clone, Debug, PartialEq)]
pub struct PlantillaDeBase {
    pub id: String,
    pub nombre: String,
    pub esquema: Base,
    pub filas_de_ejemplo: Vec<Fila>,
}

/// Un error de formula (§7.4): codigo «E-SINTAXIS»…, mensaje y posicion.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ErrorDeFormula {
    pub codigo: String,
    pub mensaje: String,
    pub desde: i32,
    pub hasta: i32,
}

/// Valor de una formula o un calculo (§7.2).
#[derive(Clone, Debug, PartialEq)]
pub enum Dato {
    Num(Decimal),
    Txt(String),
    Logico(bool),
    Fecha {
        inicio: Instante,
        fin: Option<Instante>,
    },
    Lista(Vec<Dato>),
    Filas(Vec<IdFila>),
    Vacio,
    Error(ErrorDeFormula),
}

/// Resultado de una formula, resumen o calculo: el dato y el texto.
#[derive(Clone, Debug, PartialEq)]
pub struct ValorCalculado {
    pub dato: Dato,
    pub texto: String,
}
