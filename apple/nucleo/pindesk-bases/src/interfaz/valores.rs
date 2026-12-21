//! **Lo que vale cada celda**, tambien las calculadas (PT6a): porte de
//! `ui/editores/ValoresDeFila.kt`. CREADO/EDITADO salen de la marca de la
//! fila, CREADO_POR y EDITADO_POR de quien la escribio, y FORMULA/RESUMEN se
//! evaluan con el motor de PT4 ([`MotorDeFormulas`]) solo para las celdas
//! que se pintan. Sin motor (o si falla), los calculados salen vacios.

use std::cell::RefCell;
use std::collections::HashMap;
use std::sync::Arc;

use crate::fecha::{Dia, Hora, Instante};
use crate::formateador::Formateador;
use crate::formulas::{Ahora, Contexto, FormulaCompilada, MotorDeFormulas};
use crate::modelo::*;
use crate::repositorio::InstantaneaFilas;
use crate::servicios::Dato;

pub struct ValoresDeFila<'a> {
    pub base: &'a Base,
    pub filas: &'a InstantaneaFilas,
    pub formateador: &'a Formateador,
    pub hoy: Dia,
    /// Lo que va la hora local por delante de UTC (ms), para las marcas.
    pub desfase_ms: i64,
    motor: Option<Arc<MotorDeFormulas>>,
    ahora: Option<Ahora>,
    compiladas: RefCell<HashMap<IdProp, Arc<FormulaCompilada>>>,
    contexto: RefCell<Option<Contexto>>,
}

impl<'a> ValoresDeFila<'a> {
    pub fn new(
        base: &'a Base,
        filas: &'a InstantaneaFilas,
        formateador: &'a Formateador,
        hoy: Dia,
        desfase_ms: i64,
    ) -> Self {
        ValoresDeFila {
            base,
            filas,
            formateador,
            hoy,
            desfase_ms,
            motor: None,
            ahora: None,
            compiladas: RefCell::new(HashMap::new()),
            contexto: RefCell::new(None),
        }
    }

    /// Con el motor de formulas (y el «ahora» de las relativas).
    pub fn con_formulas(mut self, motor: Arc<MotorDeFormulas>, ahora: Ahora) -> Self {
        self.motor = Some(motor);
        self.ahora = Some(ahora);
        self
    }

    /// El valor ya resuelto (nada = vacio).
    pub fn valor(&self, f: &Fila, p: &Propiedad) -> Option<Valor> {
        match p.tipo {
            TipoProp::Creado => Some(self.fecha_de_ms(f.meta.creado)),
            TipoProp::Editado => Some(self.fecha_de_ms(f.meta.editado)),
            TipoProp::CreadoPor => persona(f.meta.creado_por.as_deref()),
            TipoProp::EditadoPor => persona(f.meta.editado_por.as_deref()),
            TipoProp::Formula | TipoProp::Resumen => match self.calculado(f, p) {
                Dato::Num(n) => Some(Valor::Numero(n)),
                Dato::Txt(t) if !t.is_empty() => Some(Valor::Texto(t)),
                Dato::Logico(b) => Some(Valor::Casilla(b)),
                Dato::Fecha { inicio, fin } => Some(Valor::Fecha { inicio, fin }),
                _ => None,
            },
            TipoProp::Relacion
                if matches!(p.config, ConfigProp::Relacion { duenia: false, .. }) =>
            {
                match self.calculado(f, p) {
                    Dato::Filas(l) if !l.is_empty() => {
                        Some(Valor::Relacion(l.into_iter().collect()))
                    }
                    _ => None,
                }
            }
            _ => f.valores.get(&p.id).cloned(),
        }
    }

    /// El dato de una FORMULA o un RESUMEN (o vacio).
    pub fn calculado(&self, f: &Fila, p: &Propiedad) -> Dato {
        let calculable = match &p.config {
            ConfigProp::Formula { .. } | ConfigProp::Resumen { .. } => true,
            ConfigProp::Relacion { duenia, .. } => !duenia,
            _ => false,
        };
        let (Some(motor), Some(ahora)) = (self.motor.as_ref(), self.ahora.as_ref()) else {
            return Dato::Vacio;
        };
        if !calculable {
            return Dato::Vacio;
        }
        let comp = {
            let mut c = self.compiladas.borrow_mut();
            c.entry(p.id.clone())
                .or_insert_with(|| {
                    let propias = Arc::new(self.base.propiedades.clone());
                    let id = self.base.id.clone();
                    let resolver = move |b: &IdBase| (b == &id).then(|| propias.clone());
                    motor.compilar_propiedad(&p.id, &self.base.propiedades, &resolver)
                })
                .clone()
        };
        // Los resumenes de otras colecciones (y de esta misma) necesitan sus
        // filas: aqui no se dan (salen vacios, sin fallo), para no copiar la
        // instantanea en cada fotograma.
        let mut ctx = self.contexto.borrow_mut();
        let ctx = ctx.get_or_insert_with(|| {
            let id = self.base.id.clone();
            let base = Arc::new(self.base.clone());
            Contexto::new(
                ahora.clone(),
                Arc::new(|_| None),
                Arc::new(move |b| (b == &id).then(|| base.clone())),
            )
        });
        motor.evaluar(&comp, f, ctx).dato
    }

    /// El texto de la celda: los calculados con el formato de su dato.
    pub fn texto(&self, f: &Fila, p: &Propiedad) -> String {
        match p.tipo {
            TipoProp::Formula | TipoProp::Resumen => {
                self.formateador
                    .dato(&self.calculado(f, p), None, &self.hoy)
            }
            _ => self
                .formateador
                .valor(p, self.valor(f, p).as_ref(), &self.hoy, &|id| {
                    self.titulo_de(id)
                }),
        }
    }

    /// El titulo de una fila de esta coleccion; nada si no esta.
    pub fn titulo_de(&self, id: &IdFila) -> Option<String> {
        let t = self.base.titulo()?;
        let f = self.filas.fila(id)?;
        Some(match f.valores.get(&t.id) {
            Some(Valor::Texto(s)) if !s.trim().is_empty() => s.clone(),
            v => self.formateador.valor(t, v, &self.hoy, &|_| None),
        })
    }

    /// El titulo de una fila (o «Sin titulo»).
    pub fn titulo(&self, f: &Fila) -> String {
        match self.base.titulo() {
            Some(t) => self
                .formateador
                .valor(t, f.valores.get(&t.id), &self.hoy, &|_| None),
            None => {
                let t = Propiedad::nueva(
                    IdProp::new(""),
                    "",
                    TipoProp::Titulo,
                    ConfigProp::Ninguna,
                    Orden::new("V"),
                );
                self.formateador.valor(&t, None, &self.hoy, &|_| None)
            }
        }
    }

    fn fecha_de_ms(&self, ms: i64) -> Valor {
        let local = ms + self.desfase_ms;
        let dia = Dia::de_ordinal(local.div_euclid(86_400_000));
        let r = local.rem_euclid(86_400_000);
        let hora = Hora::hm((r / 3_600_000) as u32, (r / 60_000 % 60) as u32);
        Valor::fecha(Instante::con_hora(dia, hora, None))
    }
}

fn persona(id: Option<&str>) -> Option<Valor> {
    let id = id?;
    let nombre = id.split_once(':').map_or(id, |(_, n)| n);
    Some(Valor::Personas(vec![RefPersona::nueva(id, nombre)]))
}
