//! **El modo plantilla** (§10.3: «se editan como una fila mas, en modo
//! plantilla»; `RepositorioDePlantilla` de Android). Envuelve el repositorio
//! de verdad para que el documento de fila edite una plantilla como si
//! fuera una fila:
//!
//! - la coleccion [`RepositorioDePlantilla::base`] enseña una sola fila
//!   virtual (`plantilla:<id>`), con los valores **fijos** de la plantilla y
//!   su cuerpo (los relativos —Hoy, Yo, Esta pagina— no son valores de una
//!   fila: la pantalla los enseña aparte);
//! - poner un valor o editar bloques de esa fila se traduce en un
//!   `PonerPlantilla` de la coleccion, con su inversa: el deshacer sigue
//!   funcionando y lo hecho se sincroniza como cualquier cambio de esquema;
//! - lo demas va tal cual al repositorio de verdad.

use crate::aplicador::Resultado;
use crate::interfaz::RepoCompartido;
use crate::interfaz::cuerpo;
use crate::modelo::*;
use crate::repositorio::{InstantaneaFilas, RepositorioDeBases};
use crate::servicios::*;

/// El prefijo del id de la fila virtual.
pub const PREFIJO: &str = "plantilla:";

pub struct RepositorioDePlantilla {
    real: RepoCompartido,
    pub base: IdBase,
    pub plantilla: String,
    pub fila: IdFila,
}

impl RepositorioDePlantilla {
    pub fn new(real: RepoCompartido, base: IdBase, plantilla: &str) -> Self {
        RepositorioDePlantilla {
            real,
            base,
            plantilla: plantilla.into(),
            fila: IdFila::new(format!("{PREFIJO}{plantilla}")),
        }
    }

    fn actual<'a>(&self, b: &'a Base) -> Option<&'a Plantilla> {
        b.plantillas
            .iter()
            .find(|p| p.id == self.plantilla && p.borrada.is_none())
    }

    fn fila_de(&self, b: &Base, p: &Plantilla) -> Fila {
        let valores = p
            .valores
            .iter()
            .filter_map(|(k, v)| match v {
                ValorPlantilla::Fijo(v) => Some((k.clone(), v.clone())),
                _ => None,
            })
            .collect();
        Fila::nueva(
            self.fila.clone(),
            self.base.clone(),
            valores,
            cuerpo::ordenado(p.cuerpo.clone()),
            MetaFila::simple(0, 0, None, None, &b.chat),
        )
    }

    fn toca_la_fila(&self, op: &Operacion) -> bool {
        match op {
            Operacion::PonerValor { fila, .. } | Operacion::EditarBloques { fila, .. } => {
                *fila == self.fila
            }
            Operacion::BorrarFilas { filas, .. } => filas.contains(&self.fila),
            Operacion::Lote { ops, .. } | Operacion::EnVariasBases { partes: ops, .. } => {
                ops.iter().any(|o| self.toca_la_fila(o))
            }
            _ => false,
        }
    }

    /// La plantilla tras `op` (nada si no se puede: borrar la fila virtual
    /// o mezclar otras cosas en un lote).
    fn traducir(&self, p: Plantilla, op: &Operacion) -> Option<Plantilla> {
        match op {
            Operacion::PonerValor { prop, v, .. } => Some(crate::plantillas::fila::con_valor(
                &p,
                prop,
                v.clone().map(ValorPlantilla::Fijo),
            )),
            Operacion::EditarBloques { cambios, .. } => {
                let c = cuerpo::aplicar(&cuerpo::ordenado(p.cuerpo.clone()), cambios);
                Some(Plantilla { cuerpo: c, ..p })
            }
            Operacion::Lote { ops, .. } => ops.iter().try_fold(p, |acc, o| {
                if self.toca_la_fila(o) {
                    self.traducir(acc, o)
                } else {
                    None
                }
            }),
            _ => None,
        }
    }
}

impl RepositorioDeBases for RepositorioDePlantilla {
    fn bases(&self) -> Vec<ResumenBase> {
        self.real.borrow().bases()
    }
    fn bases_en_la_papelera(&self) -> Vec<ResumenBase> {
        self.real.borrow().bases_en_la_papelera()
    }
    fn base(&self, id: &IdBase) -> Option<Base> {
        self.real.borrow().base(id)
    }
    fn filas(&self, id: &IdBase) -> InstantaneaFilas {
        if *id != self.base {
            return self.real.borrow().filas(id);
        }
        let Some(b) = self.real.borrow().base(id) else {
            return InstantaneaFilas::vacia(id.clone());
        };
        let Some(p) = self.actual(&b) else {
            return InstantaneaFilas::vacia(id.clone());
        };
        let f = self.fila_de(&b, p);
        let version = {
            use std::hash::{Hash, Hasher};
            let mut h = std::collections::hash_map::DefaultHasher::new();
            format!("{p:?}").hash(&mut h);
            (h.finish() & 0x7fff_ffff_ffff) as i64
        };
        InstantaneaFilas::de(id.clone(), vec![f], version)
    }
    fn aplicar(&mut self, op: &Operacion) -> Resultado<Aplicado> {
        self.aplicar_como(op, "")
    }
    fn aplicar_como(&mut self, op: &Operacion, origen: &'static str) -> Resultado<Aplicado> {
        let real = |op: &Operacion| {
            let mut r = self.real.borrow_mut();
            if origen.is_empty() {
                r.aplicar(op)
            } else {
                r.aplicar_como(op, origen)
            }
        };
        if *op.base() != self.base || !self.toca_la_fila(op) {
            return real(op);
        }
        let b = self
            .real
            .borrow()
            .base(&self.base)
            .ok_or_else(|| ErrorDeBase::de(CodigoDeError::BaseNoExiste))?;
        let antes = self.actual(&b).cloned().ok_or_else(|| ErrorDeBase {
            fila: Some(self.fila.clone()),
            ..ErrorDeBase::de(CodigoDeError::FilaNoExiste)
        })?;
        let despues = self.traducir(antes, op).ok_or_else(|| ErrorDeBase {
            fila: Some(self.fila.clone()),
            ..ErrorDeBase::de(CodigoDeError::SinPermiso)
        })?;
        real(&Operacion::EditarEsquema {
            base: self.base.clone(),
            cambio: CambioEsquema::PonerPlantilla(Box::new(despues)),
        })
    }
    fn tomar_cambios(&mut self) -> Vec<CambioEnBase> {
        let mut v = self.real.borrow_mut().tomar_cambios();
        for c in &mut v {
            if c.base == self.base {
                c.filas = [self.fila.clone()].into();
            }
        }
        v
    }
    fn crear_base(
        &mut self,
        nombre: &str,
        dentro_de: Option<IdFila>,
        desde: Option<&PlantillaDeBase>,
    ) -> IdBase {
        self.real.borrow_mut().crear_base(nombre, dentro_de, desde)
    }
}
