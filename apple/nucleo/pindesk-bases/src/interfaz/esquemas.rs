//! **Con que nace cada base de datos** (Mesa v3, decision 5): porte de
//! `EsquemasDeBase.kt`. «En blanco»: Nombre, Archivos, Fecha de entrega y
//! Estado (Nuevo, Pendiente, En curso, Entregado), y la vista Tabla. Las
//! plantillas solo cambian las propiedades y la primera vista; ninguna trae
//! filas. `t` da los textos en el idioma de la persona.

use std::collections::BTreeMap;

use crate::modelo::*;
use crate::orden;
use crate::servicios::PlantillaDeBase;

pub const NOMBRE: &str = "nombre";
pub const ARCHIVOS: &str = "archiv";
pub const ENTREGA: &str = "entreg";
pub const ESTADO: &str = "estado";

/// Los iconos que se ofrecen para una base (emoji: se ven igual en el movil).
pub const ICONOS: [&str; 30] = [
    "🗂️", "👥", "📄", "🖼️", "🧾", "📦", "🏗️", "📐", "🏠", "🚗", "✈️", "🎓", "📚", "📝", "💼", "💶",
    "🛒", "🍽️", "🏥", "⚖️", "🎨", "🎵", "🎬", "📷", "🌱", "🐾", "🎁", "⭐", "❤️", "📌",
];

/// Como empieza una base nueva: en blanco o con una de las cuatro plantillas.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub enum ComoEmpezar {
    #[default]
    EnBlanco,
    Documentos,
    Fotos,
    Recibos,
    Entregas,
}

impl ComoEmpezar {
    pub const PLANTILLAS: [ComoEmpezar; 4] = [
        ComoEmpezar::Documentos,
        ComoEmpezar::Fotos,
        ComoEmpezar::Recibos,
        ComoEmpezar::Entregas,
    ];

    pub fn icono(self) -> &'static str {
        match self {
            ComoEmpezar::EnBlanco => "🗂️",
            ComoEmpezar::Documentos => "📄",
            ComoEmpezar::Fotos => "🖼️",
            ComoEmpezar::Recibos => "🧾",
            ComoEmpezar::Entregas => "📦",
        }
    }

    /// Las claves de su nombre y de lo que trae.
    pub fn claves(self) -> (&'static str, &'static str) {
        match self {
            ComoEmpezar::EnBlanco => ("mesa-b-en-blanco", "mesa-b-en-blanco-desc"),
            ComoEmpezar::Documentos => ("mesa-b-pl-documentos", "mesa-b-pl-documentos-desc"),
            ComoEmpezar::Fotos => ("mesa-b-pl-fotos", "mesa-b-pl-fotos-desc"),
            ComoEmpezar::Recibos => ("mesa-b-pl-recibos", "mesa-b-pl-recibos-desc"),
            ComoEmpezar::Entregas => ("mesa-b-pl-entregas", "mesa-b-pl-entregas-desc"),
        }
    }
}

struct Haciendo<'a> {
    t: &'a dyn Fn(&str) -> String,
    props: Vec<Propiedad>,
    vistas: Vec<Vista>,
}

type Una = (&'static str, &'static str, Color, Option<GrupoEstado>);

impl Haciendo<'_> {
    fn prop(&mut self, id: &str, clave: &str, tipo: TipoProp, config: ConfigProp) {
        let orden = orden::renumerar(20)[self.props.len()].clone();
        self.props.push(Propiedad::nueva(
            IdProp::new(id),
            &(self.t)(clave),
            tipo,
            config,
            orden,
        ));
    }

    fn opciones(&self, l: &[Una]) -> ConfigProp {
        let o = orden::renumerar(8);
        ConfigProp::Opciones(Opciones::de(
            l.iter()
                .enumerate()
                .map(|(i, (id, clave, color, g))| {
                    Opcion::nueva(id, &(self.t)(clave), *color, o[i].as_str(), *g)
                })
                .collect(),
        ))
    }

    fn fecha(&mut self, id: &str, clave: &str) {
        self.prop(id, clave, TipoProp::Fecha, ConfigProp::fecha(false, false));
    }

    fn vista(
        &mut self,
        id: &str,
        clave: &str,
        tipo: TipoVista,
        opciones: OpcionesVista,
        agrupar: Option<Agrupacion>,
    ) {
        self.vistas.push(Vista {
            id: IdVista::new(id),
            nombre: (self.t)(clave),
            tipo,
            orden: orden::renumerar(8)[self.vistas.len()].clone(),
            filtro: None,
            ordenes: Vec::new(),
            agrupar,
            subagrupar: None,
            visibles: self
                .props
                .iter()
                .map(|p| ColumnaVisible::de(p.id.clone()))
                .collect(),
            calculos: BTreeMap::new(),
            opciones,
            plantilla_por_defecto: None,
            manual: BTreeMap::new(),
            borrada: None,
            resto: None,
        });
    }

    fn tabla(&mut self) {
        self.vista(
            "vtabla",
            "mesa-b-vista-tabla",
            TipoVista::Tabla,
            OpcionesVista::tabla(),
            None,
        );
    }
}

/// La plantilla con que se crea la base.
pub fn de(
    como: ComoEmpezar,
    nombre: &str,
    icono: Option<&str>,
    t: &dyn Fn(&str) -> String,
) -> PlantillaDeBase {
    let mut h = Haciendo {
        t,
        props: Vec::new(),
        vistas: Vec::new(),
    };
    h.prop(
        NOMBRE,
        "col-prop-nombre",
        TipoProp::Titulo,
        ConfigProp::Ninguna,
    );
    h.prop(
        ARCHIVOS,
        "mesa-b-prop-archivos",
        TipoProp::Archivos,
        ConfigProp::archivos(),
    );
    match como {
        ComoEmpezar::EnBlanco | ComoEmpezar::Entregas => {
            h.fecha(ENTREGA, "mesa-b-prop-entrega");
            let por_hacer = Some(GrupoEstado::PorHacer);
            let cfg = h.opciones(&[
                ("e-nuev", "mesa-b-est-nuevo", Color::Gris, por_hacer),
                ("e-pend", "mesa-b-est-pendiente", Color::Ambar, por_hacer),
                (
                    "e-curs",
                    "mesa-b-est-en-curso",
                    Color::Azul,
                    Some(GrupoEstado::EnCurso),
                ),
                (
                    "e-entr",
                    "mesa-b-est-entregado",
                    Color::Verde,
                    Some(GrupoEstado::Hecho),
                ),
            ]);
            h.prop(ESTADO, "mesa-b-prop-estado", TipoProp::Estado, cfg);
        }
        ComoEmpezar::Documentos => {
            let cfg = h.opciones(&[
                ("t-cont", "mesa-b-tipo-contrato", Color::Violeta, None),
                ("t-pres", "mesa-b-tipo-presupuesto", Color::Azul, None),
                ("t-fact", "mesa-b-tipo-factura", Color::Verde, None),
                ("t-info", "mesa-b-tipo-informe", Color::Cian, None),
            ]);
            h.prop("tipodo", "mesa-b-prop-tipo", TipoProp::Seleccion, cfg);
        }
        ComoEmpezar::Recibos => {
            h.prop(
                "import",
                "mesa-b-prop-importe",
                TipoProp::Numero,
                ConfigProp::Numero {
                    formato: FormatoNumero::Decimal,
                    decimales: 2,
                    miles: true,
                    unidad: None,
                    moneda: None,
                },
            );
            h.fecha("fechad", "mesa-b-prop-fecha");
            h.prop(
                "pagado",
                "mesa-b-prop-pagado",
                TipoProp::Casilla,
                ConfigProp::Ninguna,
            );
        }
        ComoEmpezar::Fotos => {}
    }
    if matches!(como, ComoEmpezar::Documentos | ComoEmpezar::Fotos) {
        h.prop(
            "etique",
            "mesa-b-prop-etiquetas",
            TipoProp::Multi,
            ConfigProp::Opciones(Opciones::de(Vec::new())),
        );
        h.fecha("fechad", "mesa-b-prop-fecha");
    }
    match como {
        ComoEmpezar::Fotos => h.vista(
            "vgaler",
            "mesa-b-vista-galeria",
            TipoVista::Galeria,
            OpcionesVista::Galeria {
                portada: Portada::Prop(IdProp::new(ARCHIVOS)),
                tamano: Tamano::M,
                ajuste: Ajuste::Recortar,
            },
            None,
        ),
        ComoEmpezar::Entregas => {
            let r = RutaProp::de(IdProp::new(ESTADO));
            h.vista(
                "vtable",
                "mesa-b-vista-tablero",
                TipoVista::Tablero,
                OpcionesVista::Tablero {
                    columnas_por: r.clone(),
                    carriles: None,
                    portada: None,
                    tamano: Tamano::M,
                },
                Some(Agrupacion::de(r)),
            );
        }
        _ => {}
    }
    h.tabla();
    let id = format!("plantilla:{como:?}").to_lowercase();
    PlantillaDeBase {
        id: id.clone(),
        nombre: nombre.into(),
        esquema: Base {
            id: IdBase::new(id),
            nombre: nombre.into(),
            icono: icono.map(str::to_string),
            chat: String::new(),
            propiedades: h.props,
            vistas: h.vistas,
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
        },
        filas_de_ejemplo: Vec::new(),
    }
}

#[cfg(test)]
mod pruebas {
    use super::*;
    use crate::repositorio::RepositorioDeBasesFalso;

    #[test]
    fn cada_forma_de_empezar_crea_una_base_que_se_abre_en_su_vista() {
        let t = |c: &str| c.to_string();
        let mut r = RepositorioDeBasesFalso::new(Default::default(), "ap", Box::new(|| 1), 7);
        for (como, props, vistas) in [
            (ComoEmpezar::EnBlanco, 4, vec![TipoVista::Tabla]),
            (ComoEmpezar::Documentos, 5, vec![TipoVista::Tabla]),
            (
                ComoEmpezar::Fotos,
                4,
                vec![TipoVista::Galeria, TipoVista::Tabla],
            ),
            (ComoEmpezar::Recibos, 5, vec![TipoVista::Tabla]),
            (
                ComoEmpezar::Entregas,
                4,
                vec![TipoVista::Tablero, TipoVista::Tabla],
            ),
        ] {
            let p = de(como, "Clientes", Some(como.icono()), &t);
            let id = r.crear_base("Clientes", None, Some(&p));
            let b = r.base(&id).expect("base");
            assert_eq!(b.vivas().len(), props, "{como:?}");
            assert_eq!(
                b.vistas_vivas().iter().map(|v| v.tipo).collect::<Vec<_>>(),
                vistas
            );
            assert_eq!(b.icono.as_deref(), Some(como.icono()));
            assert_eq!(r.filas(&id).filas().count(), 0);
        }
    }
}
