//! **Lo que el usuario anade a una coleccion del sistema** (`LoPropio.kt`):
//! sus propiedades propias, los cambios de nombre, orden u ocultacion de las
//! calculadas, sus vistas y plantillas (el `esquema`, con el id de la
//! coleccion del sistema) y los valores de sus propiedades propias por fila.
//!
//! Mientras el almacen de verdad no tenga sitio para ello vive en un archivo
//! por coleccion ([`LoPropioEnDisco`]), con el formato de copia JSON de los
//! conectores; otra implementacion de [`AlmacenDeLoPropio`] basta para
//! cambiarlo.

use std::collections::{BTreeMap, HashMap};
use std::path::PathBuf;

use crate::conectores::formato_json;
use crate::modelo::*;

use super::datos::BaseDelSistema;

#[derive(Clone, Debug, PartialEq)]
pub struct LoPropio {
    pub esquema: Base,
    pub valores: BTreeMap<IdFila, BTreeMap<IdProp, Valor>>,
}

pub trait AlmacenDeLoPropio {
    fn leer(&self, b: BaseDelSistema) -> Option<LoPropio>;
    fn guardar(&mut self, b: BaseDelSistema, l: &LoPropio);
}

#[derive(Default)]
pub struct LoPropioEnMemoria {
    datos: HashMap<BaseDelSistema, LoPropio>,
}

impl AlmacenDeLoPropio for LoPropioEnMemoria {
    fn leer(&self, b: BaseDelSistema) -> Option<LoPropio> {
        self.datos.get(&b).cloned()
    }
    fn guardar(&mut self, b: BaseDelSistema, l: &LoPropio) {
        self.datos.insert(b, l.clone());
    }
}

/// Un archivo por coleccion en `carpeta` (`<nombre>.json`), con el formato
/// de copia de las colecciones: el esquema propio y una «fila» por cada fila
/// del sistema que tiene algun valor propio. Se escribe a un temporal y se
/// renombra (o lo de antes entero o lo nuevo entero).
pub struct LoPropioEnDisco {
    carpeta: PathBuf,
}

impl LoPropioEnDisco {
    pub fn new(carpeta: impl Into<PathBuf>) -> Self {
        LoPropioEnDisco {
            carpeta: carpeta.into(),
        }
    }

    fn archivo(&self, b: BaseDelSistema) -> PathBuf {
        self.carpeta.join(format!("{}.json", b.nombre()))
    }
}

impl AlmacenDeLoPropio for LoPropioEnDisco {
    fn leer(&self, b: BaseDelSistema) -> Option<LoPropio> {
        let texto = std::fs::read_to_string(self.archivo(b)).ok()?;
        let c = formato_json::leer(&texto)?;
        Some(LoPropio {
            esquema: c.base,
            valores: c.filas.into_iter().map(|f| (f.id, f.valores)).collect(),
        })
    }

    fn guardar(&mut self, b: BaseDelSistema, l: &LoPropio) {
        let filas: Vec<Fila> = l
            .valores
            .iter()
            .filter(|(_, v)| !v.is_empty())
            .map(|(id, v)| {
                Fila::nueva(
                    id.clone(),
                    l.esquema.id.clone(),
                    v.clone(),
                    Vec::new(),
                    MetaFila {
                        creado: 0,
                        editado: 0,
                        creado_por: None,
                        editado_por: None,
                        chat: "sistema".into(),
                        padre: None,
                        aparato_creador: String::new(),
                    },
                )
            })
            .collect();
        let texto = formato_json::texto(&l.esquema, &filas);
        if std::fs::create_dir_all(&self.carpeta).is_err() {
            return;
        }
        let destino = self.archivo(b);
        let temporal = destino.with_extension("json.tmp");
        let escrito = (|| -> std::io::Result<()> {
            use std::io::Write;
            let mut f = std::fs::File::create(&temporal)?;
            f.write_all(texto.as_bytes())?;
            f.sync_all()?;
            drop(f);
            std::fs::rename(&temporal, &destino)
        })();
        if escrito.is_err() {
            let _ = std::fs::remove_file(&temporal);
        }
    }
}
