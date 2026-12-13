//! **Lo puro de la hoja «Ver», del editor de propiedad y de los pintores**
//! (`HojaVer.kt`, `EditorDePropiedad.kt`, `TextosDeBase.kt` y
//! `PintorDeVista.kt` de PT5): que propiedades sirven para cada cosa, las
//! opciones con que nace cada tipo de vista y la configuracion con que nace
//! cada tipo de propiedad. Sin textos: la interfaz los pone.

use crate::modelo::*;
use crate::orden;

/// Las propiedades por las que se puede agrupar o hacer columnas de tablero.
pub fn agrupables(base: &Base) -> Vec<&Propiedad> {
    use TipoProp as T;
    base.vivas()
        .into_iter()
        .filter(|p| {
            matches!(
                p.tipo,
                T::Seleccion
                    | T::Estado
                    | T::Multi
                    | T::Persona
                    | T::Casilla
                    | T::Fecha
                    | T::Relacion
                    | T::Creado
                    | T::Editado
                    | T::CreadoPor
                    | T::EditadoPor
            )
        })
        .collect()
}

pub fn de_fecha(base: &Base) -> Vec<&Propiedad> {
    base.vivas()
        .into_iter()
        .filter(|p| {
            matches!(
                p.tipo,
                TipoProp::Fecha | TipoProp::Creado | TipoProp::Editado
            )
        })
        .collect()
}

pub fn columnas_de_tablero(base: &Base) -> Vec<&Propiedad> {
    base.vivas()
        .into_iter()
        .filter(|p| {
            matches!(
                p.tipo,
                TipoProp::Seleccion | TipoProp::Estado | TipoProp::Persona
            )
        })
        .collect()
}

/// Lo que pide cada tipo al elegirlo (D2 §4.5): las columnas del tablero, la
/// fecha del calendario, el inicio del cronograma, el eje del grafico. Nada
/// si la coleccion no tiene con que (sin fecha: ni calendario ni
/// cronograma, §12.2).
pub fn opciones_por_defecto(
    tipo: TipoVista,
    base: &Base,
    eleccion: Option<&Propiedad>,
    antes: Option<&OpcionesVista>,
) -> Option<OpcionesVista> {
    let elegida =
        |lista: Vec<&Propiedad>| eleccion.or(lista.first().copied()).map(|p| p.id.clone());
    match tipo {
        TipoVista::Tabla => Some(match antes {
            Some(o @ OpcionesVista::Tabla { .. }) => o.clone(),
            _ => OpcionesVista::tabla(),
        }),
        TipoVista::Lista => Some(match antes {
            Some(o @ OpcionesVista::Lista { .. }) => o.clone(),
            _ => OpcionesVista::Lista { mostrar: 3 },
        }),
        TipoVista::Tablero => elegida(columnas_de_tablero(base)).map(|id| OpcionesVista::Tablero {
            columnas_por: RutaProp::de(id),
            carriles: None,
            portada: None,
            tamano: Tamano::M,
        }),
        TipoVista::Galeria => Some(OpcionesVista::Galeria {
            portada: Portada::PrimeraImagen,
            tamano: Tamano::M,
            ajuste: Ajuste::Recortar,
        }),
        TipoVista::Calendario => elegida(de_fecha(base)).map(|fecha| OpcionesVista::Calendario {
            fecha,
            modo: ModoCal::Mes,
        }),
        TipoVista::Cronograma => elegida(de_fecha(base)).map(|inicio| OpcionesVista::Cronograma {
            inicio,
            fin: None,
            escala: Escala::Mes,
            dependencias: None,
        }),
        TipoVista::Grafico => elegida(agrupables(base)).map(|id| OpcionesVista::Grafico {
            forma: FormaGrafico::Barras,
            eje: RutaProp::de(id),
            valor: FuncionCalculo::Contar,
            de: None,
        }),
    }
}

/// Que propiedad pide el tipo (nada si no pide ninguna) y entre cuales se elige.
pub fn elecciones_de(tipo: TipoVista, base: &Base) -> Option<Vec<&Propiedad>> {
    match tipo {
        TipoVista::Tablero => Some(columnas_de_tablero(base)),
        TipoVista::Calendario | TipoVista::Cronograma => Some(de_fecha(base)),
        TipoVista::Grafico => Some(agrupables(base)),
        _ => None,
    }
}

pub fn propiedad_elegida(o: &OpcionesVista) -> Option<&IdProp> {
    match o {
        OpcionesVista::Tablero { columnas_por, .. } => Some(&columnas_por.prop),
        OpcionesVista::Calendario { fecha, .. } => Some(fecha),
        OpcionesVista::Cronograma { inicio, .. } => Some(inicio),
        OpcionesVista::Grafico { eje, .. } => Some(&eje.prop),
        _ => None,
    }
}

/// Los calculos que se ofrecen al pie de una columna de cada tipo.
pub fn calculos_de(t: TipoProp) -> Vec<FuncionCalculo> {
    use FuncionCalculo as F;
    use TipoProp as T;
    let conteo = [
        F::Contar,
        F::ContarValores,
        F::ContarVacias,
        F::PctVacias,
        F::PctNoVacias,
    ];
    let mut v = vec![F::Ninguno];
    let mas: &[F] = match t {
        T::Numero | T::Resumen | T::Formula => {
            &[F::Suma, F::Media, F::Mediana, F::Min, F::Max, F::Rango]
        }
        T::Id => &[F::Max],
        T::Estado => &[F::Distintos, F::PctGrupoHecho],
        T::Casilla => {
            v.extend([F::Contar, F::Marcadas, F::PctMarcadas]);
            return v;
        }
        T::Fecha | T::Creado | T::Editado => &[F::MasTemprana, F::MasTardia, F::Rango],
        T::Archivos => &[F::TamanoTotal],
        T::Titulo
        | T::Texto
        | T::Seleccion
        | T::Multi
        | T::Persona
        | T::Relacion
        | T::CreadoPor
        | T::EditadoPor => &[F::Distintos],
        T::Url | T::Correo | T::Telefono => &[],
    };
    v.extend(conteo);
    v.extend_from_slice(mas);
    v
}

/// Los doce tipos de la rejilla del editor de propiedad (maqueta 04).
pub const TIPOS_PRINCIPALES: [TipoProp; 12] = [
    TipoProp::Texto,
    TipoProp::Numero,
    TipoProp::Seleccion,
    TipoProp::Multi,
    TipoProp::Estado,
    TipoProp::Fecha,
    TipoProp::Persona,
    TipoProp::Casilla,
    TipoProp::Archivos,
    TipoProp::Relacion,
    TipoProp::Resumen,
    TipoProp::Formula,
];

/// Los demas, tras «N tipos mas».
pub const TIPOS_MAS: [TipoProp; 8] = [
    TipoProp::Url,
    TipoProp::Correo,
    TipoProp::Telefono,
    TipoProp::Id,
    TipoProp::Creado,
    TipoProp::Editado,
    TipoProp::CreadoPor,
    TipoProp::EditadoPor,
];

/// La configuracion con que nace una propiedad de `tipo` en el editor.
/// `convertir`: viene de otra (un ESTADO nuevo trae sus tres grupos; uno
/// convertido, las opciones que salgan). Nada si no se puede (un RESUMEN sin
/// relacion en la coleccion).
pub fn config_por_defecto(
    tipo: TipoProp,
    base: &Base,
    convertir: bool,
    nombres_de_grupo: &dyn Fn(GrupoEstado) -> String,
    nuevo_id: &mut dyn FnMut() -> String,
) -> Option<ConfigProp> {
    use TipoProp as T;
    Some(match tipo {
        T::Texto => ConfigProp::texto(),
        T::Numero => ConfigProp::numero(FormatoNumero::Decimal),
        T::Seleccion | T::Multi => ConfigProp::Opciones(Opciones::de(Vec::new())),
        T::Estado if convertir => ConfigProp::Opciones(Opciones::de(Vec::new())),
        T::Estado => {
            let ordenes = orden::renumerar(3);
            let colores = [Color::Gris, Color::Ambar, Color::Verde];
            let opciones = GrupoEstado::TODOS
                .iter()
                .enumerate()
                .map(|(i, g)| Opcion {
                    id: IdOpcion::new(nuevo_id()),
                    nombre: nombres_de_grupo(*g),
                    color: colores[i],
                    orden: ordenes[i].clone(),
                    grupo: Some(*g),
                    borrada: None,
                    resto: None,
                })
                .collect();
            ConfigProp::Opciones(Opciones::de(opciones))
        }
        T::Fecha => ConfigProp::fecha(false, false),
        T::Persona => ConfigProp::Persona { varias: false },
        T::Archivos => ConfigProp::archivos(),
        T::Relacion => ConfigProp::relacion(base.id.clone(), true, true, None),
        T::Resumen => {
            let r = base.vivas().into_iter().find(|p| p.tipo == T::Relacion)?;
            ConfigProp::Resumen {
                relacion: r.id.clone(),
                propiedad: None,
                funcion: FuncionResumen::Contar,
                filtro: None,
            }
        }
        T::Formula => ConfigProp::Formula {
            fuente: String::new(),
        },
        T::Id => ConfigProp::id("", 3),
        _ => ConfigProp::Ninguna,
    })
}

/// El enlace interno de una vista (§9.8): abre la coleccion con esa vista.
pub fn enlace_de_vista(base: &Base, vista: &IdVista) -> String {
    format!(
        "pindesk://base/{}?vista={}",
        base.id.as_str(),
        vista.as_str()
    )
}
