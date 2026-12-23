//! **Colecciones (bases de datos propias): el nucleo** (PT1, PT3 y PT4).
//! Porte puro, sin dependencias, de `bases/modelo`, `bases/formato`,
//! `bases/consultas` y `bases/formulas` de la app de Android
//! (`pixpin_pro_android`; PT1 del **commit 8c8e9fea**, PT3 del **commit
//! b3de3505**, PT4 del **commit de139b00**). Nombres en espanol, como alli.
//!
//! ## Que esta portado
//!
//! | Modulo | De Android | Que es |
//! |---|---|---|
//! | [`modelo`] | `Modelo.kt`, `Vistas.kt` | tipos §2: base, propiedad, opciones, valores, fila, pagina, vistas, plantillas, reglas |
//! | [`servicios`] | `Servicios.kt` | operaciones invertibles, errores, avisos, datos calculados |
//! | [`json`] | `JsonCanonico.kt` | JSON canonico (claves por UTF-16, numeros literales, `resto`) |
//! | [`decimal`], [`fecha`] | `BigDecimal`, `java.time` | lo justo de cada uno para el formato y la validacion |
//! | [`formato`] | `formato/*.kt` | documento de registros §4.3 y codecs `basedatos`, `fila`, `pagina`, `ValoresEnDisco` |
//! | [`orden`] | `OrdenFraccionario.kt` | orden fraccionario §4.4 |
//! | [`ids`] | `IdsAutomaticos.kt` | ID automatico y renumerar por antiguedad (decision 4) |
//! | [`validacion`] | `Validador.kt` | validacion al escribir §3 |
//! | [`conversion`] | `Conversion.kt` | `convertir()` entre tipos §3.1, columna entera, cambio de tipo como lote, `LectorDeTexto` |
//! | [`formateador`] | `Formateador.kt` | formato al mostrar (es-ES y en-US de serie) |
//! | [`aplicador`] | `AplicadorDeOperaciones.kt` | aplicar una operacion en memoria con su inversa |
//! | [`repositorio`] | `RepositorioDeBasesFalso.kt`, `InstantaneaFilas.kt` | doble en memoria (sincrono) y `Muestras`; [`repositorio::InstantaneaFilas`] es la instantanea columnar de PT3 |
//! | [`lugar`], [`botones`] | `LugarDeMapa.kt`, `EjecutorDeBoton.kt` (0.288.1) | los tipos Lugar y Boton: en disco son `texto` con su `clase`, para que un aparato de antes los vea y no los pierda |
//! | [`formulas`] | `formulas/*.kt` (de139b00) | PT4: formulas y resumenes §7 (lexico, analizador, tipos, funciones, ciclos, cache, E-TIEMPO) y el filtro de los resumenes |
//! | [`consultas`] | `consultas/*.kt` (b3de3505) | PT3: [`consultas::MotorDeConsultasColumnar`] (filtros §6.1–6.3 con ruta rapida por columnas, busqueda sin tildes con una errata, orden, grupos, calculos, cancelable y en segundo plano), la [`consultas::InstantaneaColumnar`] incremental, ventanas, y el `MotorDeConsultasSencillo` de referencia (PT1) |
//! | [`conectores`] | `conectores/*.kt`, `excel/LibroDeColeccion.kt` (231537ab3b, PT9) | importar/exportar CSV, XLSX, Markdown y JSON, pegar, mensaje → fila, tareas y tablas ↔ coleccion; `tests/conectores_casos.rs` pasa los 42 casos de `docs/casos-importacion.json` |
//! | [`sistema`] | `sistema/*.kt` (231537ab3b, PT9) | colecciones del sistema (chats, mensajes, tareas, archivos, fotos, lienzos, grabaciones) con propiedades calculadas y propias; repositorio combinado |
//! | [`ia`] | `ia/*.kt` (231537ab3b, PT10) | crear o rellenar filas con IA desde foto, PDF o mensajes, con vista previa y un solo lote al confirmar; el servicio es un trait |
//! | [`interfaz`] | `ui/base/EstadoDeBase.kt`, `ArbolDeFiltro.kt`, `HojaVer.kt` (PT5) | estado de la pantalla de coleccion con deshacer, arbol del constructor de filtros, lo puro de la hoja «Ver» |
//!
//! **El formato en disco es byte a byte el de Android**: `tests/oro_android.rs`
//! lee y reescribe ~340 documentos que escribio el propio codigo Kotlin
//! (muestras, generados y con lineas y claves desconocidas), y
//! `tests/codec.rs` comprueba que `Muestras` escribe lo mismo que alli.
//! Las pruebas de `CodecTest`, `OrdenFraccionarioTest`, `IdsAutomaticosTest`,
//! `ValidacionTest`, `ConversionTest`, `FormateadorTest` y
//! `RepositorioDeBasesFalsoTest` estan portadas con los mismos casos.
//!
//! **Consultas (PT3):** `tests/consultas_casos.rs` ejecuta los 1.336 casos
//! de `docs/casos-consultas.json` de Android (copia sin tocar en
//! `tests/datos/`) por la ruta rapida y por la generica, y todos dan lo
//! mismo. Tambien estan portadas las pruebas dirigidas del motor y de la
//! instantanea, la integracion con las formulas de PT4, la de equivalencia
//! con el motor sencillo (400 consultas aleatorias, semilla fija) y la de
//! rendimiento (`#[ignore]`; 10.000 filas × 30 propiedades, 3 condiciones y
//! 2 ordenes en ~0,6 ms en release con las columnas hechas; cambiar una
//! fila, ~0,7 ms). La interfaz de la Mesa ([`interfaz::estado`]) y el filtro
//! de los resumenes de PT4 usan este motor.
//!
//! **Formulas (PT4):** `tests/formulas_casos.rs` ejecuta los 377 casos de
//! `docs/casos-formulas.json` de Android (copia sin tocar en
//! `tests/datos/`) y todos dan el mismo dato, texto, tipo y error (codigo,
//! mensaje y posicion). Tambien estan portadas `FormulasTest`, el fuzz
//! (10.000 formulas, semilla fija) y la prueba de rendimiento (`#[ignore]`;
//! 10.000 filas × 3 formulas en ~50 ms en release). Los mensajes salen como
//! clave + datos ([`formulas::TextosDeFormulas`]); los textos de los catorce
//! idiomas estan en los catalogos Fluent de `pindesk-store` (`col-formula-*`).
//!
//! ## Aproximaciones
//!
//! - Zonas horarias: se valida el nombre (desplazamientos, `UTC`/`GMT`, y
//!   `Area/Lugar` con las areas IANA), sin la base de datos de zonas.
//! - [`decimal::Decimal`]: hasta 38 cifras significativas; un numero mas
//!   largo se trata como ilegible y su linea se conserva cruda (no se pierde).
//! - [`formateador::Regional`]: es-ES y en-US escritos a mano (separadores,
//!   simbolos, patrones de fecha); los demas idiomas llegaran con la interfaz.
//! - El repositorio falso es sincrono y su azar no es el de Kotlin (los ids
//!   nuevos no coinciden con los del movil; no hace falta).
//! - Formulas: las zonas horarias son una tabla propia (desfases fijos y
//!   las reglas de verano de la UE y de EE. UU.); una zona desconocida cuenta
//!   como la del aparato. `numeros` hace a mano lo que hace `BigDecimal`
//!   (18 cifras, division a 20 `HALF_EVEN`, `pow` y `sqrt` de Java); las
//!   potencias no enteras pasan por `f64` como en Android.
//! - Formulas: un literal de mas de 36 cifras da E-VALOR al compilar (en
//!   Android, una excepcion). `mayusculas()`/`minusculas()` no dependen del
//!   idioma (en turco, la i). Los separadores de cada idioma se aproximan:
//!   los de coma decimal usan los de es-ES y los demas los de en-US.
//! - Formulas: la cache de resultados compara una huella (hash) de la meta
//!   y los valores de la fila en vez de la fila misma, y la de compiladas
//!   vuelve a pedir al resolvedor los esquemas que uso (en Android, por
//!   identidad del resolvedor). Un desbordamiento de pila en Rust no se
//!   puede recoger como E-PROFUNDA (Android lo hace); el analizador ya corta
//!   a 12 niveles y 200 nodos.
//!
//! - Consultas: en el PC solo hay una instantanea (la columnar hace de
//!   `InstantaneaFilas`; `filas()` da un iterador en orden de antiguedad).
//!   `consultas::normal::coincidencias` da rangos de bytes del texto (en
//!   Android, indices UTF-16 inclusivos). Las bases sinteticas de las
//!   pruebas usan un azar propio: misma forma, otros datos.
//!
//! ## Que falta (siguientes rondas)
//!
//! - PT2 esta portado fuera de este crate: el repositorio persistente es
//!   `pindesk_almacen::colecciones::RepositorioDeBasesAlmacen`, y
//!   `registrosJunta` y las reglas de `bases1`, `pindesk_sincro::registros`
//!   y `pindesk_sincro::bases1`. Falta anunciar `bases1` y el historial de
//!   filas.
//! - PT6–PT10: los pintores de cada vista (tabla, tablero…), la ficha,
//!   importar… PT5 (armazon: [`interfaz`]) esta portado; la pantalla vive en
//!   `apps/pindesk`. PT11: lo propio de Windows.

// El modelo copia las clases de Android tal cual (variantes grandes y
// pequenias en el mismo enum); meterlas en cajas complicaria el porte.
#![allow(clippy::large_enum_variant)]

pub mod aplicador;
pub mod botones;
pub mod conectores;
pub mod consultas;
pub mod conversion;
pub mod decimal;
pub mod fecha;
pub mod formateador;
pub mod formato;
pub mod formulas;
pub mod historial;
pub mod ia;
pub mod ids;
pub mod interfaz;
pub mod json;
pub mod lugar;
pub mod modelo;
pub mod orden;
pub mod plantillas;
pub mod repositorio;
pub mod servicios;
pub mod sistema;
pub mod validacion;
