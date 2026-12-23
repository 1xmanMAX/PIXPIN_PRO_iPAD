//! **Los contratos de las colecciones** (§2 de la especificacion, con los
//! cambios de `notas-pt1.md`): `Tipos.kt` y `Vistas.kt` de Android. En
//! pantalla la cosa se llama «Coleccion» (decision 2); en el codigo, `Base`.
//!
//! Todo es inmutable y comparable. Los mapas son `BTreeMap` (en Android,
//! mapas cuyo orden no importa: al escribir se ordenan).

use std::cmp::Ordering;
use std::collections::{BTreeMap, BTreeSet};

use crate::decimal::Decimal;
use crate::fecha::Instante;
use crate::json::{Objeto, comparar_utf16};

/// Un identificador de texto que se ordena como `String.compareTo` de
/// Kotlin (por unidades UTF-16).
macro_rules! id_de_texto {
    ($(#[$m:meta])* $nombre:ident) => {
        $(#[$m])*
        #[derive(Clone, Debug, PartialEq, Eq, Hash)]
        pub struct $nombre(pub String);

        impl $nombre {
            pub fn new(s: impl Into<String>) -> Self {
                Self(s.into())
            }
            pub fn as_str(&self) -> &str {
                &self.0
            }
        }

        impl PartialOrd for $nombre {
            fn partial_cmp(&self, otro: &Self) -> Option<Ordering> {
                Some(self.cmp(otro))
            }
        }

        impl Ord for $nombre {
            fn cmp(&self, otro: &Self) -> Ordering {
                comparar_utf16(&self.0, &otro.0)
            }
        }

        impl std::fmt::Display for $nombre {
            fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
                f.write_str(&self.0)
            }
        }
    };
}

id_de_texto!(
    /// uid del mensaje «basedatos», o `"sistema:<nombre>"` para una base del sistema.
    IdBase
);
id_de_texto!(
    /// uid de la fila (su mensaje), o `"chat:<id>"`, `"msg:<uid>"`… en las bases del sistema.
    IdFila
);
id_de_texto!(IdProp);
id_de_texto!(IdOpcion);
id_de_texto!(IdVista);
id_de_texto!(IdBloque);
id_de_texto!(
    /// Indice fraccionario en base 62 (§4.4). Se compara como cadena: el
    /// orden ASCII de `0-9A-Za-z` es el de sus digitos.
    Orden
);

impl IdBase {
    pub const PREFIJO_SISTEMA: &'static str = "sistema:";
    pub fn es_del_sistema(&self) -> bool {
        self.0.starts_with(Self::PREFIJO_SISTEMA)
    }
}

/// Un enumerado que se escribe en minusculas (`"no_es"`, `"por_hacer"`).
macro_rules! enumerado {
    ($(#[$m:meta])* $nombre:ident { $($v:ident = $t:literal),+ $(,)? }) => {
        $(#[$m])*
        #[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
        pub enum $nombre { $($v),+ }

        impl $nombre {
            pub const TODOS: &'static [$nombre] = &[$($nombre::$v),+];
            /// Su nombre en disco.
            pub fn nombre(self) -> &'static str {
                match self { $($nombre::$v => $t),+ }
            }
            /// Del nombre en disco (sin distinguir mayusculas, como `enumValueOf(t.uppercase())`).
            pub fn de_nombre(t: &str) -> Option<Self> {
                let t = t.to_lowercase();
                match t.as_str() { $($t => Some($nombre::$v),)+ _ => None }
            }
        }

        impl Enumerado for $nombre {
            fn nombre_en_disco(self) -> &'static str {
                self.nombre()
            }
            fn de_nombre_en_disco(t: &str) -> Option<Self> {
                Self::de_nombre(t)
            }
        }
    };
}

/// Un enumerado con nombre en disco (para el codec).
pub trait Enumerado: Sized + Copy {
    fn nombre_en_disco(self) -> &'static str;
    fn de_nombre_en_disco(t: &str) -> Option<Self>;
}

enumerado!(TipoProp {
    Titulo = "titulo",
    Texto = "texto",
    Numero = "numero",
    Seleccion = "seleccion",
    Multi = "multi",
    Estado = "estado",
    Fecha = "fecha",
    Persona = "persona",
    Casilla = "casilla",
    Url = "url",
    Correo = "correo",
    Telefono = "telefono",
    Archivos = "archivos",
    Relacion = "relacion",
    Resumen = "resumen",
    Formula = "formula",
    Creado = "creado",
    Editado = "editado",
    CreadoPor = "creado_por",
    EditadoPor = "editado_por",
    Id = "id",
    Boton = "boton",
    Lugar = "lugar",
});

impl TipoProp {
    pub const CALCULADOS: [TipoProp; 7] = [
        TipoProp::Resumen,
        TipoProp::Formula,
        TipoProp::Creado,
        TipoProp::Editado,
        TipoProp::CreadoPor,
        TipoProp::EditadoPor,
        TipoProp::Boton,
    ];

    /// No guardan valor en la fila: se calculan al leer (§3) o, en BOTON,
    /// solo hacen algo al pulsarlo.
    pub fn es_calculado(self) -> bool {
        Self::CALCULADOS.contains(&self)
    }

    /// Guardan una lista y se fusionan como conjunto (§5.1).
    pub fn es_conjunto(self) -> bool {
        matches!(
            self,
            TipoProp::Multi | TipoProp::Relacion | TipoProp::Persona | TipoProp::Archivos
        )
    }

    /// Usan las opciones de [`ConfigProp::Opciones`].
    pub fn usa_opciones(self) -> bool {
        matches!(
            self,
            TipoProp::Seleccion | TipoProp::Multi | TipoProp::Estado
        )
    }

    /// No se editan a mano (el ID solo cambia con «Renumerar»).
    pub fn es_de_solo_lectura(self) -> bool {
        self.es_calculado() || self == TipoProp::Id
    }

    /// Los de texto (titulo, texto, URL, correo, telefono, lugar).
    pub fn es_de_texto(self) -> bool {
        matches!(
            self,
            TipoProp::Titulo
                | TipoProp::Texto
                | TipoProp::Url
                | TipoProp::Correo
                | TipoProp::Telefono
                | TipoProp::Lugar
        )
    }
}

enumerado!(GrupoEstado {
    PorHacer = "por_hacer",
    EnCurso = "en_curso",
    Hecho = "hecho",
});

enumerado!(
    /// Las ocho familias de color de las opciones.
    Color {
        Gris = "gris",
        Azul = "azul",
        Verde = "verde",
        Ambar = "ambar",
        Rojo = "rojo",
        Violeta = "violeta",
        Cian = "cian",
        Rosa = "rosa",
    }
);

enumerado!(FormatoNumero {
    Entero = "entero",
    Decimal = "decimal",
    Porcentaje = "porcentaje",
    Moneda = "moneda",
    Unidad = "unidad",
});

enumerado!(FormatoFecha {
    Corta = "corta",
    Larga = "larga",
    Relativa = "relativa",
    Iso = "iso",
});

enumerado!(
    /// Funciones de un resumen (rollup, §7.6).
    FuncionResumen {
        Contar = "contar",
        ContarValores = "contar_valores",
        ContarVacias = "contar_vacias",
        Distintos = "distintos",
        Suma = "suma",
        Media = "media",
        Mediana = "mediana",
        Min = "min",
        Max = "max",
        RangoFechas = "rango_fechas",
        Marcadas = "marcadas",
        PctMarcadas = "pct_marcadas",
        PctGrupoHecho = "pct_grupo_hecho",
        Mostrar = "mostrar",
        MasReciente = "mas_reciente",
    }
);

enumerado!(EstiloTexto {
    Parrafo = "parrafo",
    Titulo1 = "titulo1",
    Titulo2 = "titulo2",
    Titulo3 = "titulo3",
    Lista = "lista",
    Numerada = "numerada",
    Casilla = "casilla",
    Cita = "cita",
    Codigo = "codigo",
    Desplegable = "desplegable",
    Separador = "separador",
});

enumerado!(ModoMedio {
    Imagen = "imagen",
    Archivo = "archivo",
    Plano = "plano",
    Audio = "audio",
    Lienzo = "lienzo",
    Tabla = "tabla",
});

enumerado!(Operador {
    Es = "es",
    NoEs = "no_es",
    Contiene = "contiene",
    NoContiene = "no_contiene",
    Empieza = "empieza",
    Termina = "termina",
    Vacio = "vacio",
    NoVacio = "no_vacio",
    Igual = "igual",
    Distinto = "distinto",
    Mayor = "mayor",
    MayorIgual = "mayor_igual",
    Menor = "menor",
    MenorIgual = "menor_igual",
    Entre = "entre",
    AlgunaDe = "alguna_de",
    NingunaDe = "ninguna_de",
    TodasDe = "todas_de",
    GrupoEs = "grupo_es",
    Antes = "antes",
    Despues = "despues",
    EnOAntes = "en_o_antes",
    EnODespues = "en_o_despues",
    Relativa = "relativa",
    Marcada = "marcada",
    NoMarcada = "no_marcada",
    SoyYo = "soy_yo",
});

impl Operador {
    /// Las negativas son verdaderas si el valor esta vacio (§6.1).
    pub fn es_negativo(self) -> bool {
        matches!(
            self,
            Operador::NoEs | Operador::NoContiene | Operador::Distinto | Operador::NingunaDe
        )
    }
}

enumerado!(RelativaFecha {
    Hoy = "hoy",
    Ayer = "ayer",
    Manana = "manana",
    EstaSemana = "esta_semana",
    SemanaPasada = "semana_pasada",
    SemanaQueViene = "semana_que_viene",
    EsteMes = "este_mes",
    MesPasado = "mes_pasado",
    MesQueViene = "mes_que_viene",
    EsteAnio = "este_anio",
    ProximosNDias = "proximos_n_dias",
    UltimosNDias = "ultimos_n_dias",
    ProximasNSemanas = "proximas_n_semanas",
    UltimasNSemanas = "ultimas_n_semanas",
});

enumerado!(PorGrupo {
    Valor = "valor",
    GrupoEstado = "grupo_estado",
    Dia = "dia",
    Semana = "semana",
    Mes = "mes",
    Anio = "anio",
    Rango = "rango",
});

enumerado!(FuncionCalculo {
    Ninguno = "ninguno",
    Contar = "contar",
    ContarValores = "contar_valores",
    ContarVacias = "contar_vacias",
    PctVacias = "pct_vacias",
    PctNoVacias = "pct_no_vacias",
    Distintos = "distintos",
    Suma = "suma",
    Media = "media",
    Mediana = "mediana",
    Min = "min",
    Max = "max",
    Rango = "rango",
    Marcadas = "marcadas",
    PctMarcadas = "pct_marcadas",
    PctGrupoHecho = "pct_grupo_hecho",
    MasTemprana = "mas_temprana",
    MasTardia = "mas_tardia",
    TamanoTotal = "tamano_total",
});

enumerado!(TipoVista {
    Tabla = "tabla",
    Tablero = "tablero",
    Lista = "lista",
    Galeria = "galeria",
    Calendario = "calendario",
    Cronograma = "cronograma",
    Grafico = "grafico",
});

enumerado!(Tamano {
    P = "p",
    M = "m",
    G = "g",
});
enumerado!(Ajuste {
    Recortar = "recortar",
    Encajar = "encajar",
});
enumerado!(ModoCal {
    Mes = "mes",
    Semana = "semana",
});
enumerado!(Escala {
    Semana = "semana",
    Mes = "mes",
    Trimestre = "trimestre",
});
enumerado!(FormaGrafico {
    Barras = "barras",
    Anillo = "anillo",
});

/// Una opcion de SELECCION, MULTI o ESTADO (registro `op` aparte, §4.3).
/// `borrada`: marca de borrado (ms); una fila que aun la use cuenta como vacia.
#[derive(Clone, Debug, PartialEq)]
pub struct Opcion {
    pub id: IdOpcion,
    pub nombre: String,
    pub color: Color,
    pub orden: Orden,
    pub grupo: Option<GrupoEstado>,
    pub borrada: Option<i64>,
    pub resto: Option<Objeto>,
}

impl Opcion {
    pub fn nueva(
        id: &str,
        nombre: &str,
        color: Color,
        orden: &str,
        grupo: Option<GrupoEstado>,
    ) -> Opcion {
        Opcion {
            id: IdOpcion::new(id),
            nombre: nombre.into(),
            color,
            orden: Orden::new(orden),
            grupo,
            borrada: None,
            resto: None,
        }
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct Opciones {
    pub opciones: Vec<Opcion>,
    pub orden_grupos: bool,
}

impl Opciones {
    pub fn de(opciones: Vec<Opcion>) -> Opciones {
        Opciones {
            opciones,
            orden_grupos: false,
        }
    }

    /// Las vivas, en su orden (fraccionario y, si empatan, por id).
    pub fn vivas(&self) -> Vec<&Opcion> {
        let mut v: Vec<&Opcion> = self
            .opciones
            .iter()
            .filter(|o| o.borrada.is_none())
            .collect();
        v.sort_by(|a, b| a.orden.cmp(&b.orden).then_with(|| a.id.cmp(&b.id)));
        v
    }

    pub fn opcion(&self, id: &IdOpcion) -> Option<&Opcion> {
        self.opciones.iter().find(|o| &o.id == id)
    }
}

/// La configuracion de una propiedad segun su tipo.
#[derive(Clone, Debug, PartialEq)]
pub enum ConfigProp {
    Ninguna,
    Texto {
        multilinea: bool,
    },
    Numero {
        formato: FormatoNumero,
        decimales: i32,
        miles: bool,
        unidad: Option<String>,
        moneda: Option<String>,
    },
    Opciones(Opciones),
    Fecha {
        con_hora: bool,
        rango: bool,
        formato: FormatoFecha,
    },
    Persona {
        varias: bool,
    },
    Archivos {
        tipos: BTreeSet<String>,
        varios: bool,
    },
    Relacion {
        destino: IdBase,
        varias: bool,
        duenia: bool,
        inversa: Option<IdProp>,
        limite_misma_base: bool,
    },
    Resumen {
        relacion: IdProp,
        propiedad: Option<IdProp>,
        funcion: FuncionResumen,
        filtro: Option<Filtro>,
    },
    Formula {
        fuente: String,
    },
    Id {
        prefijo: String,
        digitos: i32,
    },
    /// Un boton en cada fila: su `texto` (vacio = el nombre de la
    /// propiedad), lo que hace, en orden, y si antes pregunta.
    Boton {
        texto: String,
        acciones: Vec<AccionDeBoton>,
        confirmar: bool,
    },
}

/// Lo que hace un boton (propiedad BOTON) sobre la fila en la que se pulsa
/// (`crate::botones`). No se ejecuta nada si algo no se puede hacer.
#[derive(Clone, Debug, PartialEq)]
pub enum AccionDeBoton {
    /// Pone `v` en `prop` de la fila; nada = la vacia.
    Poner {
        prop: IdProp,
        v: Option<ValorPlantilla>,
    },
    /// Crea una fila en `base` (nada = esta misma) con `valores`;
    /// `EstaPagina` es la fila del boton.
    CrearFila {
        base: Option<IdBase>,
        valores: BTreeMap<IdProp, ValorPlantilla>,
    },
    /// Abre el enlace de la propiedad URL de la fila.
    Abrir(IdProp),
    /// Una accion de una version mas nueva: se conserva tal cual y el boton
    /// avisa en vez de hacer el resto a medias.
    Desconocida(Objeto),
}

impl ConfigProp {
    /// `ConfigProp.Texto()`.
    pub fn texto() -> ConfigProp {
        ConfigProp::Texto { multilinea: true }
    }

    /// `ConfigProp.Numero(formato)` con lo de por defecto.
    pub fn numero(formato: FormatoNumero) -> ConfigProp {
        ConfigProp::Numero {
            formato,
            decimales: 0,
            miles: true,
            unidad: None,
            moneda: None,
        }
    }

    pub fn fecha(con_hora: bool, rango: bool) -> ConfigProp {
        ConfigProp::Fecha {
            con_hora,
            rango,
            formato: FormatoFecha::Corta,
        }
    }

    /// `ConfigProp.Archivos()`.
    pub fn archivos() -> ConfigProp {
        ConfigProp::Archivos {
            tipos: BTreeSet::new(),
            varios: true,
        }
    }

    pub fn id(prefijo: &str, digitos: i32) -> ConfigProp {
        ConfigProp::Id {
            prefijo: prefijo.into(),
            digitos,
        }
    }

    /// `ConfigProp.Boton()`.
    pub fn boton() -> ConfigProp {
        ConfigProp::Boton {
            texto: String::new(),
            acciones: Vec::new(),
            confirmar: false,
        }
    }

    pub fn relacion(
        destino: IdBase,
        varias: bool,
        duenia: bool,
        inversa: Option<IdProp>,
    ) -> ConfigProp {
        ConfigProp::Relacion {
            destino,
            varias,
            duenia,
            inversa,
            limite_misma_base: false,
        }
    }

    pub fn opciones(&self) -> Option<&Opciones> {
        match self {
            ConfigProp::Opciones(o) => Some(o),
            _ => None,
        }
    }
}

/// Una propiedad (columna) del esquema. `oculta`: no se ofrece en las vistas
/// (las «(antes) Nombre»); `ver_en_ficha`: fijada arriba en la fila.
#[derive(Clone, Debug, PartialEq)]
pub struct Propiedad {
    pub id: IdProp,
    pub nombre: String,
    pub tipo: TipoProp,
    pub config: ConfigProp,
    pub orden: Orden,
    pub descripcion: Option<String>,
    pub borrada: Option<i64>,
    pub oculta: bool,
    pub ver_en_ficha: bool,
    pub resto: Option<Objeto>,
}

impl Propiedad {
    pub fn nueva(
        id: IdProp,
        nombre: &str,
        tipo: TipoProp,
        config: ConfigProp,
        orden: Orden,
    ) -> Propiedad {
        Propiedad {
            id,
            nombre: nombre.into(),
            tipo,
            config,
            orden,
            descripcion: None,
            borrada: None,
            oculta: false,
            ver_en_ficha: false,
            resto: None,
        }
    }

    pub fn opciones(&self) -> Option<&Opciones> {
        self.config.opciones()
    }
}

/// Un archivo de la columna ARCHIVOS: un mensaje de un chat o un enlace.
///
/// El de un mensaje se **enlaza sin copiarlo** (Mesa v3, decision 4): con sus
/// [`DatosDeArchivo`] se vale solo en otro aparato o si el mensaje se borra.
/// Sin datos es lo de la 0.287.0 (la copia al chat de la coleccion), que se
/// sigue resolviendo por el mensaje. `==` compara tambien los datos; para
/// saber si es el mismo archivo, [`RefArchivo::mismo_archivo`].
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub enum RefArchivo {
    Mensaje(String, Option<Box<DatosDeArchivo>>),
    Enlace(String),
}

impl RefArchivo {
    /// La referencia a secas a un mensaje, sin datos.
    pub fn mensaje(uid: impl Into<String>) -> RefArchivo {
        RefArchivo::Mensaje(uid.into(), None)
    }

    pub fn con_datos(uid: impl Into<String>, datos: DatosDeArchivo) -> RefArchivo {
        RefArchivo::Mensaje(uid.into(), Some(Box::new(datos)))
    }

    /// El mensaje que cita, si cita uno.
    pub fn uid(&self) -> Option<&str> {
        match self {
            RefArchivo::Mensaje(uid, _) => Some(uid),
            RefArchivo::Enlace(_) => None,
        }
    }

    pub fn datos(&self) -> Option<&DatosDeArchivo> {
        match self {
            RefArchivo::Mensaje(_, d) => d.as_deref(),
            RefArchivo::Enlace(_) => None,
        }
    }

    /// ¿Citan los dos el mismo archivo? Por el mensaje (con o sin datos) o
    /// por la direccion.
    pub fn mismo_archivo(&self, otro: &RefArchivo) -> bool {
        match (self, otro) {
            (RefArchivo::Mensaje(a, _), RefArchivo::Mensaje(b, _)) => a == b,
            (RefArchivo::Enlace(a), RefArchivo::Enlace(b)) => a == b,
            _ => false,
        }
    }

    /// Cuanto sabe de su archivo: 0 sin datos.
    pub(crate) fn campos(&self) -> usize {
        self.datos().map_or(0, |d| {
            1 + [
                d.tipo.is_some(),
                d.sha.is_some(),
                d.chat.is_some(),
                d.nombre_del_chat.is_some(),
                d.miniatura.is_some(),
                d.ruta.is_some(),
                d.cuando.is_some(),
            ]
            .iter()
            .filter(|x| **x)
            .count()
        })
    }
}

/// **Lo que una referencia sabe de su archivo** (Mesa v3, decision 4),
/// escrito al enlazar y que viaja con la fila.
#[derive(Clone, Debug, Default, PartialEq, Eq, Hash)]
pub struct DatosDeArchivo {
    /// `n`: el nombre real («Presupuesto v2.pdf»).
    pub nombre: String,
    /// `t`: `imagen`, `pdf`, `audio`, `video` o la extension.
    pub tipo: Option<String>,
    /// `b`: tamanio; 0 si no se sabe (no se escribe).
    pub bytes: i64,
    /// `h`: SHA-256 en hexadecimal; nulo si no se pudo leer.
    pub sha: Option<String>,
    /// `c`: el chat de origen.
    pub chat: Option<String>,
    /// `cn`: su nombre, aunque ese chat no este aqui.
    pub nombre_del_chat: Option<String>,
    /// `th`: la borrosa ligera (ThumbHash en base64).
    pub miniatura: Option<String>,
    /// `r`: la ruta del archivo **como viaja** (`guardados/…`), con la que se
    /// encuentra aunque el mensaje de origen ya no este.
    pub ruta: Option<String>,
    /// `w`: ms del mensaje de origen.
    pub cuando: Option<i64>,
}

/// `id` = `"ap:<aparato>"` | `"cu:<cuenta>"` | `"nom:<texto>"`.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct RefPersona {
    pub id: String,
    pub nombre: String,
}

impl RefPersona {
    pub const PREFIJOS: [&'static str; 3] = ["ap:", "cu:", "nom:"];
    pub fn nueva(id: &str, nombre: &str) -> RefPersona {
        RefPersona {
            id: id.into(),
            nombre: nombre.into(),
        }
    }
}

/// Valores guardados. Los calculados no se guardan nunca.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub enum Valor {
    Texto(String),
    Numero(Decimal),
    Opcion(IdOpcion),
    Opciones(BTreeSet<IdOpcion>),
    Fecha {
        inicio: Instante,
        fin: Option<Instante>,
    },
    Personas(Vec<RefPersona>),
    Casilla(bool),
    Archivos(Vec<RefArchivo>),
    Relacion(BTreeSet<IdFila>),
    Ident(i64),
}

impl Valor {
    pub fn texto(s: &str) -> Valor {
        Valor::Texto(s.into())
    }

    pub fn fecha(inicio: Instante) -> Valor {
        Valor::Fecha { inicio, fin: None }
    }

    pub fn rango(inicio: Instante, fin: Instante) -> Valor {
        Valor::Fecha {
            inicio,
            fin: Some(fin),
        }
    }

    pub fn opciones<'a>(ids: impl IntoIterator<Item = &'a str>) -> Valor {
        Valor::Opciones(ids.into_iter().map(IdOpcion::new).collect())
    }

    pub fn relacion<'a>(ids: impl IntoIterator<Item = &'a str>) -> Valor {
        Valor::Relacion(ids.into_iter().map(IdFila::new).collect())
    }
}

/// Un bloque del cuerpo de una fila o pagina. `resto`: claves desconocidas
/// del registro `b`, que se conservan (§4.3).
#[derive(Clone, Debug, PartialEq)]
pub struct Bloque {
    pub id: IdBloque,
    pub orden: Orden,
    pub sangria: i32,
    pub clase: ClaseBloque,
    pub resto: Option<Objeto>,
}

#[derive(Clone, Debug, PartialEq)]
pub enum ClaseBloque {
    Texto {
        estilo: EstiloTexto,
        md: String,
        hecha: Option<bool>,
    },
    Medio {
        msg: String,
        modo: ModoMedio,
        pagina: Option<i32>,
        pie: Option<String>,
    },
    Enlace {
        url: String,
    },
    Subpagina {
        fila: IdFila,
    },
    VistaEnlazada {
        base: IdBase,
        vista: Option<IdVista>,
        propia: Option<Box<Vista>>,
        filtro_extra: Option<Filtro>,
        alto: i32,
    },
    /// Con `t` desconocido: se conserva entero (sin `k`) y se pinta como
    /// «bloque no compatible». Nunca lleva `resto`.
    Desconocido {
        crudo: Objeto,
    },
}

/// El orden del cuerpo: por `o` y, si empatan, por id.
pub fn ordenar_cuerpo(cuerpo: &mut [Bloque]) {
    cuerpo.sort_by(|a, b| a.orden.cmp(&b.orden).then_with(|| a.id.cmp(&b.id)));
}

/// Una linea de un documento que no se entiende. Se conserva literal y se
/// vuelve a escribir en su sitio (§4.3). `ancla`: la clave `(k, id)` de la
/// linea que tenia delante (ninguna = detras de la cabecera).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct RegistroCrudo {
    pub linea: String,
    pub k: Option<String>,
    pub id: Option<String>,
    pub ancla: Option<(String, String)>,
}

/// **Marca de creacion de una fila** (decision 4): ms desde 1970 (UTC) y el
/// aparato, de desempate.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct MarcaDeCreacion {
    pub ms: i64,
    pub aparato: String,
}

impl PartialOrd for MarcaDeCreacion {
    fn partial_cmp(&self, otro: &Self) -> Option<Ordering> {
        Some(self.cmp(otro))
    }
}

impl Ord for MarcaDeCreacion {
    fn cmp(&self, otro: &Self) -> Ordering {
        self.ms
            .cmp(&otro.ms)
            .then_with(|| comparar_utf16(&self.aparato, &otro.aparato))
    }
}

/// Version del formato por registros que escribe esta app (§4.3).
pub const FORMATO_ACTUAL: i32 = 1;

/// Lo que se sabe de una fila fuera de sus valores.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct MetaFila {
    pub creado: i64,
    pub editado: i64,
    pub creado_por: Option<String>,
    pub editado_por: Option<String>,
    pub chat: String,
    pub padre: Option<IdFila>,
    pub aparato_creador: String,
}

impl MetaFila {
    pub fn marca(&self) -> MarcaDeCreacion {
        MarcaDeCreacion {
            ms: self.creado,
            aparato: self.aparato_creador.clone(),
        }
    }

    /// `MetaFila(creado, editado, creadoPor, editadoPor, chat)`.
    pub fn simple(
        creado: i64,
        editado: i64,
        creado_por: Option<&str>,
        editado_por: Option<&str>,
        chat: &str,
    ) -> MetaFila {
        MetaFila {
            creado,
            editado,
            creado_por: creado_por.map(str::to_string),
            editado_por: editado_por.map(str::to_string),
            chat: chat.into(),
            padre: None,
            aparato_creador: String::new(),
        }
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct Fila {
    pub id: IdFila,
    pub base: IdBase,
    pub valores: BTreeMap<IdProp, Valor>,
    pub cuerpo: Vec<Bloque>,
    pub meta: MetaFila,
    pub resto: Vec<RegistroCrudo>,
    /// Claves desconocidas de la cabecera `cab`.
    pub resto_cabecera: Option<Objeto>,
    pub formato: i32,
}

impl Fila {
    pub fn nueva(
        id: IdFila,
        base: IdBase,
        valores: BTreeMap<IdProp, Valor>,
        cuerpo: Vec<Bloque>,
        meta: MetaFila,
    ) -> Fila {
        Fila {
            id,
            base,
            valores,
            cuerpo,
            meta,
            resto: Vec::new(),
            resto_cabecera: None,
            formato: FORMATO_ACTUAL,
        }
    }

    /// Orden total por antiguedad: marca de creacion y, si coincide, el id.
    pub fn por_antiguedad(a: &Fila, b: &Fila) -> Ordering {
        a.meta
            .marca()
            .cmp(&b.meta.marca())
            .then_with(|| a.id.cmp(&b.id))
    }
}

/// El documento `pagina` (§4.3): el cuerpo de la pagina de un chat.
#[derive(Clone, Debug, PartialEq)]
pub struct Pagina {
    pub modo: String,
    pub portada: Option<String>,
    pub cuerpo: Vec<Bloque>,
    pub resto: Vec<RegistroCrudo>,
    pub resto_cabecera: Option<Objeto>,
    pub formato: i32,
}

impl Default for Pagina {
    fn default() -> Self {
        Pagina {
            modo: "manual".into(),
            portada: None,
            cuerpo: Vec::new(),
            resto: Vec::new(),
            resto_cabecera: None,
            formato: FORMATO_ACTUAL,
        }
    }
}

/// **Permisos al compartir** (decision 9), de cortesia y sin servidor.
#[derive(Clone, Debug, PartialEq, Eq, Default)]
pub struct Permisos {
    pub solo_lectura: bool,
    pub editores: BTreeSet<String>,
    pub propietario: Option<String>,
}

enumerado!(NivelDeAcceso {
    Lectura = "lectura",
    Edicion = "edicion",
});

impl Permisos {
    pub fn puede_editar(&self, yo: &BTreeSet<String>) -> bool {
        !self.solo_lectura
            || self.propietario.as_ref().is_some_and(|p| yo.contains(p))
            || yo.iter().any(|y| self.editores.contains(y))
    }

    pub fn puede_cambiar_permisos(&self, yo: &BTreeSet<String>) -> bool {
        self.propietario.as_ref().is_none_or(|p| yo.contains(p))
    }

    pub fn nivel(&self) -> NivelDeAcceso {
        if self.solo_lectura {
            NivelDeAcceso::Lectura
        } else {
            NivelDeAcceso::Edicion
        }
    }
}

/// Una base (coleccion).
#[derive(Clone, Debug, PartialEq)]
pub struct Base {
    pub id: IdBase,
    pub nombre: String,
    pub icono: Option<String>,
    pub chat: String,
    pub propiedades: Vec<Propiedad>,
    pub vistas: Vec<Vista>,
    pub plantillas: Vec<Plantilla>,
    pub reglas: Vec<Regla>,
    pub dentro_de: Option<IdFila>,
    pub permisos: Permisos,
    pub fuente: Option<String>,
    pub resto: Vec<RegistroCrudo>,
    pub resto_cabecera: Option<Objeto>,
    pub formato: i32,
    /// `desc` del `cab` (Mesa v3). Un aparato de antes lo conserva en su
    /// [`Self::resto_cabecera`] sin entenderlo. Sin valor no se escribe.
    pub descripcion: Option<String>,
    /// `papelera` del `cab`: ms en que se mando a la papelera de bases de
    /// datos; nulo si esta viva.
    pub en_papelera: Option<i64>,
}

impl Base {
    pub const EXTRA_DESCRIPCION: &'static str = "desc";
    pub const EXTRA_PAPELERA: &'static str = "papelera";

    /// El campo de cabecera `clave` de Mesa v3 como texto (lo cambia
    /// `CambioEsquema::Extra`). Nada si no lo hay.
    pub fn extra(&self, clave: &str) -> Option<String> {
        match clave {
            Self::EXTRA_DESCRIPCION => self.descripcion.clone(),
            Self::EXTRA_PAPELERA => self.en_papelera.map(|x| x.to_string()),
            _ => None,
        }
    }

    /// Escrita por una version mas nueva: se lee, pero no se edita (§13.3).
    pub fn formato_futuro(&self) -> bool {
        self.formato > FORMATO_ACTUAL
    }

    pub fn solo_lectura(&self) -> bool {
        self.permisos.solo_lectura
    }

    /// Las propiedades vivas, en su orden.
    pub fn vivas(&self) -> Vec<&Propiedad> {
        let mut v: Vec<&Propiedad> = self
            .propiedades
            .iter()
            .filter(|p| p.borrada.is_none())
            .collect();
        v.sort_by(|a, b| a.orden.cmp(&b.orden).then_with(|| a.id.cmp(&b.id)));
        v
    }

    pub fn vistas_vivas(&self) -> Vec<&Vista> {
        let mut v: Vec<&Vista> = self.vistas.iter().filter(|x| x.borrada.is_none()).collect();
        v.sort_by(|a, b| a.orden.cmp(&b.orden).then_with(|| a.id.cmp(&b.id)));
        v
    }

    pub fn propiedad(&self, id: &IdProp) -> Option<&Propiedad> {
        self.propiedades.iter().find(|p| &p.id == id)
    }

    pub fn titulo(&self) -> Option<&Propiedad> {
        self.vivas()
            .into_iter()
            .find(|p| p.tipo == TipoProp::Titulo)
    }

    pub fn puede_editar(&self, yo: &BTreeSet<String>) -> bool {
        self.permisos.puede_editar(yo)
    }
}

// ───────────── Vistas (Vistas.kt) ─────────────

/// Arbol de filtro. Profundidad maxima 3 (§6.2); uno mas hondo se evalua igual.
#[derive(Clone, Debug, PartialEq)]
pub enum Filtro {
    Grupo {
        todas: bool,
        hijos: Vec<Filtro>,
    },
    Condicion {
        ruta: RutaProp,
        op: Operador,
        valor: Option<Operando>,
    },
}

impl Filtro {
    pub const PROFUNDIDAD_MAXIMA: usize = 3;
    pub const CONDICIONES_MAXIMAS: usize = 50;

    /// Una condicion suelta es 0; la raiz con condiciones, 1.
    pub fn profundidad(f: Option<&Filtro>) -> usize {
        match f {
            None | Some(Filtro::Condicion { .. }) => 0,
            Some(Filtro::Grupo { hijos, .. }) => {
                1 + hijos
                    .iter()
                    .map(|h| Filtro::profundidad(Some(h)))
                    .max()
                    .unwrap_or(0)
            }
        }
    }

    pub fn condiciones(f: Option<&Filtro>) -> usize {
        match f {
            None => 0,
            Some(Filtro::Condicion { .. }) => 1,
            Some(Filtro::Grupo { hijos, .. }) => {
                hijos.iter().map(|h| Filtro::condiciones(Some(h))).sum()
            }
        }
    }
}

/// Una propiedad, o una propiedad a traves de una relacion («Obra.Estado»).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct RutaProp {
    pub prop: IdProp,
    pub atraves: Option<IdProp>,
}

impl RutaProp {
    pub fn de(prop: IdProp) -> RutaProp {
        RutaProp {
            prop,
            atraves: None,
        }
    }
}

#[derive(Clone, Debug, PartialEq)]
pub enum Operando {
    Lit(Valor),
    Lista(Vec<Valor>),
    Rango(Valor, Valor),
    FechaRel(RelativaFecha, i32),
    /// En vistas enlazadas y plantillas: la fila o pagina que contiene el bloque.
    EstaFila,
    Grupo(GrupoEstado),
    /// Texto libre (CONTIENE en texto, tipo de archivo).
    Texto(String),
}

#[derive(Clone, Debug, PartialEq)]
pub struct CriterioOrden {
    pub ruta: RutaProp,
    pub asc: bool,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Agrupacion {
    pub ruta: RutaProp,
    pub por: PorGrupo,
    pub paso: Option<Decimal>,
    pub orden_manual: Vec<String>,
    pub plegados: BTreeSet<String>,
    pub ocultar_vacios: bool,
}

impl Agrupacion {
    pub fn de(ruta: RutaProp) -> Agrupacion {
        Agrupacion {
            ruta,
            por: PorGrupo::Valor,
            paso: None,
            orden_manual: Vec::new(),
            plegados: BTreeSet::new(),
            ocultar_vacios: false,
        }
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct ColumnaVisible {
    pub prop: IdProp,
    pub ancho: Option<i32>,
    pub ajustar: bool,
}

impl ColumnaVisible {
    pub fn de(prop: IdProp) -> ColumnaVisible {
        ColumnaVisible {
            prop,
            ancho: None,
            ajustar: false,
        }
    }
}

#[derive(Clone, Debug, PartialEq)]
pub enum Portada {
    Ninguna,
    PrimeraImagen,
    Prop(IdProp),
}

#[derive(Clone, Debug, PartialEq)]
pub enum OpcionesVista {
    Tabla {
        fijas: i32,
        ajustar_texto: bool,
        altura_fila: i32,
    },
    Tablero {
        columnas_por: RutaProp,
        carriles: Option<RutaProp>,
        portada: Option<RutaProp>,
        tamano: Tamano,
    },
    Lista {
        mostrar: i32,
    },
    Galeria {
        portada: Portada,
        tamano: Tamano,
        ajuste: Ajuste,
    },
    Calendario {
        fecha: IdProp,
        modo: ModoCal,
    },
    Cronograma {
        inicio: IdProp,
        fin: Option<IdProp>,
        escala: Escala,
        dependencias: Option<IdProp>,
    },
    Grafico {
        forma: FormaGrafico,
        eje: RutaProp,
        valor: FuncionCalculo,
        de: Option<IdProp>,
    },
}

impl OpcionesVista {
    /// `OpcionesVista.Tabla()`.
    pub fn tabla() -> OpcionesVista {
        OpcionesVista::Tabla {
            fijas: 1,
            ajustar_texto: false,
            altura_fila: 52,
        }
    }
}

/// Una vista guardada (se comparte, decision 3). `manual`: orden manual de
/// las filas (registros `vm`); `borrada`: marca de borrado (ms).
#[derive(Clone, Debug, PartialEq)]
pub struct Vista {
    pub id: IdVista,
    pub nombre: String,
    pub tipo: TipoVista,
    pub orden: Orden,
    /// Siempre un [`Filtro::Grupo`] (o nada).
    pub filtro: Option<Filtro>,
    pub ordenes: Vec<CriterioOrden>,
    pub agrupar: Option<Agrupacion>,
    pub subagrupar: Option<Agrupacion>,
    pub visibles: Vec<ColumnaVisible>,
    pub calculos: BTreeMap<IdProp, FuncionCalculo>,
    pub opciones: OpcionesVista,
    pub plantilla_por_defecto: Option<String>,
    pub manual: BTreeMap<IdFila, Orden>,
    pub borrada: Option<i64>,
    pub resto: Option<Objeto>,
}

/// El valor de una propiedad en una plantilla.
#[derive(Clone, Debug, PartialEq)]
pub enum ValorPlantilla {
    Fijo(Valor),
    Hoy,
    Ahora,
    Yo,
    EstaPagina,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Plantilla {
    pub id: String,
    pub nombre: String,
    pub valores: BTreeMap<IdProp, ValorPlantilla>,
    pub cuerpo: Vec<Bloque>,
    pub orden: Orden,
    pub borrada: Option<i64>,
    pub resto: Option<Objeto>,
}

#[derive(Clone, Debug, PartialEq)]
pub enum Disparador {
    Cambia { prop: IdProp, a: Option<Operando> },
    Crear,
}

#[derive(Clone, Debug, PartialEq)]
pub enum Accion {
    Poner { prop: IdProp, v: ValorPlantilla },
    Vaciar { prop: IdProp },
}

/// Automatizacion sencilla [F2]: se guarda y se conserva; no se ejecuta aun.
#[derive(Clone, Debug, PartialEq)]
pub struct Regla {
    pub id: String,
    pub activa: bool,
    pub cuando: Disparador,
    pub hacer: Vec<Accion>,
    pub borrada: Option<i64>,
    pub resto: Option<Objeto>,
}
