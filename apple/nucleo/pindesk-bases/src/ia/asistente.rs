//! **Crear o rellenar filas con la IA** (`AsistenteDeFilas.kt`). Dos pasos,
//! separados a proposito:
//! 1. [`AsistenteDeFilas::proponer`]: pide al servicio JSON segun el
//!    esquema, lo lee sin fiarse ([`LectorDeRespuesta`]) y valida cada valor
//!    ([`Interprete`]). Devuelve una [`Propuesta`]. **No escribe nada.**
//! 2. [`AsistenteDeFilas::confirmar`]: con la propuesta revisada y solo
//!    cuando la persona confirma, guarda el origen (si hace falta) y escribe
//!    **un solo** [`Operacion::Lote`] (se deshace de una vez).

use std::collections::BTreeMap;

use crate::conversion::ContextoDeConversion;
use crate::fecha::Dia;
use crate::formateador::Formateador;
use crate::json::{Json, Objeto};
use crate::modelo::*;
use crate::orden;
use crate::repositorio::{ALFABETO_IDS, Azar};
use crate::servicios::{CambioBloque, Operacion};
use crate::validacion::{self, ContextoDeValidacion, Validacion};

use super::*;

/// Las filas tal como estan ahora, al confirmar un relleno.
pub type FilasActuales<'f> = &'f dyn Fn(&IdFila) -> Option<Fila>;

pub struct AsistenteDeFilas {
    proveedor: Box<dyn ProveedorDeIa>,
    guarda: Box<dyn GuardaDeOrigen>,
    hoy: Dia,
    zona: String,
    formateador: Formateador,
    azar: Azar,
}

impl AsistenteDeFilas {
    pub const ETIQUETA_CREAR: &'static str = "ia:crear";
    pub const ETIQUETA_RELLENAR: &'static str = "ia:rellenar";
    pub const LARGO_DEL_TEXTO: usize = 60_000;
    pub const LARGO_DE_LA_CITA: usize = 400;
    pub const HOJAS_EN_IMAGEN: usize = 4;

    /// Con la guarda de serie ([`EnlaceSoloDeMensajes`]).
    pub fn new(proveedor: Box<dyn ProveedorDeIa>, hoy: Dia, zona: &str) -> Self {
        AsistenteDeFilas {
            proveedor,
            guarda: Box::new(EnlaceSoloDeMensajes),
            hoy,
            zona: zona.to_string(),
            formateador: Formateador::default(),
            azar: Azar::new(hoy.ordinal() as u64 ^ 0x1A),
        }
    }

    pub fn con_guarda(mut self, guarda: Box<dyn GuardaDeOrigen>) -> Self {
        self.guarda = guarda;
        self
    }

    pub fn con_formateador(mut self, f: Formateador) -> Self {
        self.formateador = f;
        self
    }

    pub fn con_azar(mut self, azar: Azar) -> Self {
        self.azar = azar;
        self
    }

    pub fn disponibilidad(&self) -> Disponibilidad {
        self.proveedor.disponibilidad()
    }

    /// Las propiedades que se piden: al rellenar, solo las que estan vacias
    /// en alguna de las filas.
    pub fn campos(
        &self,
        base: &Base,
        modo: &ModoIa,
        con_relaciones: bool,
        relaciones: &TitulosDeRelacion,
    ) -> Vec<Propiedad> {
        let todos = EsquemaParaIa::campos(base, con_relaciones, &relaciones.destinos());
        match modo {
            ModoIa::Crear => todos,
            ModoIa::Rellenar(filas) => todos
                .into_iter()
                .filter(|p| filas.iter().any(|f| !f.valores.contains_key(&p.id)))
                .collect(),
        }
    }

    /// El interprete de serie: la conversion con el formateador y el dia del
    /// asistente.
    pub fn interprete_de(&self, base: &Base, relaciones: TitulosDeRelacion) -> Interprete<'static> {
        let mut c = ContextoDeConversion::nuevo(base.id.clone(), self.hoy, &self.zona);
        c.formateador = self.formateador.clone();
        Interprete::new(base.clone(), c, relaciones)
    }

    /// La peticion que se manda (nunca lleva claves).
    pub fn peticion(
        &self,
        base: &Base,
        modo: &ModoIa,
        origen: Option<&Origen>,
        campos: &[Propiedad],
        relaciones: &TitulosDeRelacion,
    ) -> Result<PeticionDeIa, FalloDeIa> {
        let ilegible = |d: &str| FalloDeIa::con(CodigoDeFalloIa::OrigenIlegible, d);
        let mut texto: Option<String> = None;
        let mut imagenes = Vec::new();
        let mut pdf = None;
        match origen {
            None => {
                if matches!(modo, ModoIa::Crear) {
                    return Err(FalloDeIa::de(CodigoDeFalloIa::OrigenIlegible));
                }
            }
            Some(Origen::Texto { texto: t, .. }) => {
                let t: String = t.chars().take(Self::LARGO_DEL_TEXTO).collect();
                if t.trim().is_empty() {
                    return Err(FalloDeIa::de(CodigoDeFalloIa::OrigenIlegible));
                }
                texto = Some(t);
            }
            Some(Origen::Foto { bytes, mime, .. }) => {
                if !self.proveedor.ve_imagenes() {
                    return Err(ilegible("no ve imagenes"));
                }
                imagenes = vec![(bytes.clone(), mime.clone())];
            }
            Some(Origen::Pdf {
                bytes,
                texto: t,
                hojas,
                ..
            }) => {
                if self.proveedor.lee_pdf() {
                    pdf = Some(bytes.clone());
                } else if let Some(t) = t.as_ref().filter(|t| !t.trim().is_empty()) {
                    texto = Some(t.chars().take(Self::LARGO_DEL_TEXTO).collect());
                } else if !hojas.is_empty() && self.proveedor.ve_imagenes() {
                    imagenes = hojas.iter().take(Self::HOJAS_EN_IMAGEN).cloned().collect();
                } else {
                    return Err(ilegible("pdf sin texto"));
                }
            }
        }
        Ok(PeticionDeIa {
            sistema: Indicaciones::sistema(base, campos, modo, self.hoy, relaciones),
            usuario: Indicaciones::usuario(
                base,
                campos,
                modo,
                texto.as_deref(),
                &self.formateador,
                self.hoy,
            ),
            imagenes,
            pdf,
            max_tokens: PeticionDeIa::MAX_TOKENS,
        })
    }

    /// **Pide la propuesta.** Falla sin conexion o sin clave (antes de mandar
    /// nada), si la coleccion es de solo lectura, si la respuesta no se lee o
    /// si no trae ninguna fila con algo valido. No escribe nada.
    pub fn proponer(
        &self,
        base: &Base,
        modo: &ModoIa,
        origen: Option<&Origen>,
        solo_lectura: bool,
        relaciones: &TitulosDeRelacion,
        interprete: &Interprete,
    ) -> Result<Propuesta, FalloDeIa> {
        if solo_lectura {
            return Err(FalloDeIa::de(CodigoDeFalloIa::SoloLectura));
        }
        let d = self.proveedor.disponibilidad();
        match d {
            Disponibilidad::SinConexion => return Err(FalloDeIa::de(CodigoDeFalloIa::SinConexion)),
            Disponibilidad::SinClave(_) => return Err(FalloDeIa::de(CodigoDeFalloIa::SinClave)),
            Disponibilidad::Lista(_) => {}
        }
        let campos = self.campos(base, modo, false, relaciones);
        if campos.is_empty() || matches!(modo, ModoIa::Rellenar(f) if f.is_empty()) {
            return Err(FalloDeIa::de(CodigoDeFalloIa::NadaQueRellenar));
        }
        let respuesta = self
            .proveedor
            .pedir(&self.peticion(base, modo, origen, &campos, relaciones)?)?;
        let leido = LectorDeRespuesta::leer(&respuesta)
            .ok_or_else(|| FalloDeIa::de(CodigoDeFalloIa::RespuestaIlegible))?;
        let nombre = match &d {
            Disponibilidad::Lista(n) => n.as_str(),
            _ => "",
        };
        let p = interprete.propuesta(&leido, &campos, modo, origen.map(Origen::resumen), nombre);
        if p.filas.is_empty() {
            return Err(FalloDeIa::de(CodigoDeFalloIa::SinFilas));
        }
        Ok(p)
    }

    /// **Escribe lo confirmado.** Solo las filas incluidas y sus valores
    /// validos; el origen se guarda (si hace falta) aqui, despues de la
    /// confirmacion. `escribir` es la puerta de escritura de la pantalla
    /// (para que entre en deshacer). Da cuantas filas toco.
    pub fn confirmar(
        &mut self,
        propuesta: &Propuesta,
        base: &Base,
        origen: Option<&Origen>,
        pie: Option<&str>,
        filas_actuales: Option<FilasActuales>,
        escribir: &mut dyn FnMut(&Operacion) -> bool,
    ) -> usize {
        let n = propuesta.incluidas().len();
        if n == 0 {
            return 0;
        }
        let enlace = origen.map(|o| self.guarda.enlazar(o, base));
        let Some(op) = self.plan(
            propuesta,
            base,
            origen,
            enlace.as_ref(),
            pie,
            filas_actuales,
        ) else {
            return 0;
        };
        if escribir(&op) { n } else { 0 }
    }

    /// **El lote que se escribiria.** `filas_actuales`: al rellenar, las filas
    /// tal como estan ahora (para no pisar un valor que alguien puso mientras
    /// se revisaba y para poner el bloque al final del cuerpo).
    pub fn plan(
        &mut self,
        propuesta: &Propuesta,
        base: &Base,
        origen: Option<&Origen>,
        enlace: Option<&EnlaceDeOrigen>,
        pie: Option<&str>,
        filas_actuales: Option<FilasActuales>,
    ) -> Option<Operacion> {
        let prop_origen = EsquemaParaIa::propiedad_de_origen(base);
        let mut ops = Vec::new();
        for f in propuesta.incluidas() {
            let mut valores: BTreeMap<IdProp, Valor> = f.validos().into_iter().collect();
            if !propuesta.rellenar {
                if let (Some(p), Some(v)) = (
                    prop_origen.as_ref(),
                    archivos(base, prop_origen.as_ref(), &[], enlace),
                ) {
                    valores.insert(p.id.clone(), v);
                }
                let bloque = self.bloque_de_origen(
                    origen,
                    enlace,
                    pie,
                    &propuesta.proveedor,
                    orden::primera(),
                );
                ops.push(Operacion::CrearFila {
                    base: base.id.clone(),
                    valores,
                    cuerpo: bloque.into_iter().collect(),
                    plantilla: None,
                    id: None,
                    marca: None,
                    padre: None,
                });
            } else {
                let Some(id) = f.fila.clone() else {
                    continue;
                };
                let actual = filas_actuales.and_then(|g| g(&id));
                for (prop, v) in valores {
                    if actual
                        .as_ref()
                        .is_some_and(|a| a.valores.contains_key(&prop))
                    {
                        continue;
                    }
                    ops.push(Operacion::PonerValor {
                        base: base.id.clone(),
                        fila: id.clone(),
                        prop,
                        v: Some(v),
                    });
                }
                if let (Some(_), Some(enl)) = (origen, enlace) {
                    let antes: Vec<RefArchivo> = match (actual.as_ref(), prop_origen.as_ref()) {
                        (Some(a), Some(p)) => match a.valores.get(&p.id) {
                            Some(Valor::Archivos(v)) => v.clone(),
                            _ => Vec::new(),
                        },
                        _ => Vec::new(),
                    };
                    if let (Some(p), Some(v)) = (
                        prop_origen.as_ref(),
                        archivos(base, prop_origen.as_ref(), &antes, Some(enl)),
                    ) {
                        ops.push(Operacion::PonerValor {
                            base: base.id.clone(),
                            fila: id.clone(),
                            prop: p.id.clone(),
                            v: Some(v),
                        });
                    }
                    let ultimo = actual
                        .as_ref()
                        .and_then(|a| a.cuerpo.iter().map(|b| &b.orden).max());
                    let ord = orden::despues(ultimo);
                    if let Some(b) =
                        self.bloque_de_origen(origen, enlace, pie, &propuesta.proveedor, ord)
                    {
                        ops.push(Operacion::EditarBloques {
                            base: base.id.clone(),
                            fila: id.clone(),
                            cambios: vec![CambioBloque::Poner(b)],
                        });
                    }
                }
            }
        }
        if ops.is_empty() {
            return None;
        }
        Some(Operacion::Lote {
            base: base.id.clone(),
            ops,
            etiqueta: if propuesta.rellenar {
                Self::ETIQUETA_RELLENAR
            } else {
                Self::ETIQUETA_CREAR
            }
            .into(),
        })
    }

    /// El bloque que enlaza el origen en el cuerpo: la foto o el PDF (con su
    /// pie) o, si fue texto, una cita con el principio. Lleva en `resto` la
    /// marca `{"ia":{"origen":…,"servicio":…}}`.
    fn bloque_de_origen(
        &mut self,
        origen: Option<&Origen>,
        enlace: Option<&EnlaceDeOrigen>,
        pie: Option<&str>,
        servicio: &str,
        orden: Orden,
    ) -> Option<Bloque> {
        let origen = origen?;
        let mut ia = Objeto::new();
        let tipo = match origen {
            Origen::Foto { .. } => "foto",
            Origen::Pdf { .. } => "pdf",
            Origen::Texto { .. } => "texto",
        };
        ia.insert("origen".into(), Json::texto(tipo));
        if !servicio.trim().is_empty() {
            ia.insert("servicio".into(), Json::texto(servicio));
        }
        if let Origen::Texto { mensajes, .. } = origen {
            if !mensajes.is_empty() {
                ia.insert(
                    "mensajes".into(),
                    Json::Lista(mensajes.iter().map(Json::texto).collect()),
                );
            }
        }
        let mut marca = Objeto::new();
        marca.insert("ia".into(), Json::Objeto(ia));
        let letras: Vec<char> = ALFABETO_IDS.chars().collect();
        let id: String = (0..8)
            .map(|_| letras[self.azar.siguiente(letras.len())])
            .collect();
        let pie = pie.filter(|p| !p.trim().is_empty());
        let clase = match (enlace.and_then(|e| e.mensaje.clone()), origen) {
            (Some(msg), Origen::Foto { .. } | Origen::Pdf { .. }) => ClaseBloque::Medio {
                msg,
                modo: enlace.and_then(|e| e.modo).unwrap_or(ModoMedio::Archivo),
                pagina: None,
                pie: pie.map(str::to_string),
            },
            (_, Origen::Texto { texto, .. }) => ClaseBloque::Texto {
                estilo: EstiloTexto::Cita,
                md: cita(texto),
                hecha: None,
            },
            (_, o) => ClaseBloque::Texto {
                estilo: EstiloTexto::Cita,
                md: pie
                    .into_iter()
                    .map(str::to_string)
                    .chain(std::iter::once(o.resumen().nombre))
                    .collect::<Vec<_>>()
                    .join(" · "),
                hecha: None,
            },
        };
        Some(Bloque {
            id: IdBloque::new(id),
            orden,
            sangria: 0,
            clase,
            resto: Some(marca),
        })
    }

    /// La marca de IA de un bloque, o nada.
    pub fn marca_de(b: &Bloque) -> Option<&Objeto> {
        match b.resto.as_ref()?.get("ia")? {
            Json::Objeto(o) => Some(o),
            _ => None,
        }
    }

    /// Si se puede usar la accion: el servicio esta listo y la coleccion se
    /// puede escribir.
    pub fn puede_usarse(d: &Disponibilidad, solo_lectura: bool) -> bool {
        d.lista() && !solo_lectura
    }
}

/// El valor de ARCHIVOS con el origen anadido (validado); nada si no hay
/// propiedad o nada que anadir.
fn archivos(
    base: &Base,
    prop: Option<&Propiedad>,
    antes: &[RefArchivo],
    enlace: Option<&EnlaceDeOrigen>,
) -> Option<Valor> {
    let prop = prop?;
    let enlace = enlace?;
    if enlace.refs.is_empty() {
        return None;
    }
    let mut todos: Vec<RefArchivo> = antes.to_vec();
    for r in &enlace.refs {
        if !todos.iter().any(|x| x.mismo_archivo(r)) {
            todos.push(r.clone());
        }
    }
    if todos.len() == antes.len() {
        return None;
    }
    let mut ctx = ContextoDeValidacion::nuevo(base.id.clone());
    ctx.chat_de_la_base = Some(base.chat.clone());
    match validacion::validar(prop, Some(&Valor::Archivos(todos)), &ctx) {
        Validacion::Ok { valor, .. } => valor,
        Validacion::Rechazo(_) => None,
    }
}

fn cita(t: &str) -> String {
    let limpio = t
        .trim()
        .lines()
        .filter(|l| !l.trim().is_empty())
        .collect::<Vec<_>>()
        .join("\n");
    if limpio.chars().count() <= AsistenteDeFilas::LARGO_DE_LA_CITA {
        limpio
    } else {
        let corto: String = limpio
            .chars()
            .take(AsistenteDeFilas::LARGO_DE_LA_CITA)
            .collect();
        format!("{}…", corto.trim_end())
    }
}
