//! El modelo abierto: los bytes, la cabecera, el indice y las unidades. Los
//! atributos de cada entidad se leen al pedirlos.

use std::borrow::Cow;
use std::sync::OnceLock;

use crate::error::Error;
use crate::esquema::{self, Esquema};
use crate::relaciones::Relaciones;
use crate::step::{self, Cabecera, Indice, Limites, Valor};

/// Un IFC abierto. Es de solo lectura y `Sync`: se puede leer desde varios
/// hilos a la vez.
pub struct Modelo<'a> {
    datos: Cow<'a, [u8]>,
    cabecera: Cabecera,
    esquema: Esquema,
    indice: Indice,
    /// Las banderas del esquema de cada tipo del indice.
    banderas: Vec<u8>,
    unidades: Unidades,
    relaciones: OnceLock<Relaciones>,
}

/// Una entidad del archivo, sin leer todavia.
#[derive(Clone, Copy)]
pub struct Entidad<'m> {
    pub id: u32,
    /// En mayusculas: `IFCWALL`.
    pub tipo: &'m str,
    datos: &'m [u8],
    inicio: usize,
}

impl<'m> Entidad<'m> {
    /// Todos sus atributos. `Err` si la sintaxis esta rota.
    pub fn atributos(&self) -> Result<Vec<Valor<'m>>, step::ErrorValor> {
        step::valor::leer_atributos(self.datos, self.inicio)
    }

    /// Solo el atributo `n` (desde 0), saltando los demas sin construirlos.
    /// El atributo `n` como punto, leido sin armar valores (ver
    /// [`step::valor::leer_punto`]).
    pub(crate) fn punto(&self, n: usize) -> Option<Option<[f64; 3]>> {
        step::valor::leer_punto(self.datos, self.inicio, n)
    }

    /// El atributo `n` como tuplas de indices (ver
    /// [`step::valor::leer_indices3`]).
    pub(crate) fn indices3(&self, n: usize) -> Option<Vec<[i64; 3]>> {
        step::valor::leer_indices3(self.datos, self.inicio, n)
    }

    /// El atributo `n` como lista de enteros (ver
    /// [`step::valor::leer_enteros`]).
    pub(crate) fn enteros(&self, n: usize) -> Option<Vec<i64>> {
        step::valor::leer_enteros(self.datos, self.inicio, n)
    }

    /// El atributo `n` como lista de puntos (ver
    /// [`step::valor::leer_tuplas3`]).
    pub(crate) fn puntos(&self, n: usize) -> Option<Vec<[f64; 3]>> {
        step::valor::leer_tuplas3(self.datos, self.inicio, n)
    }

    pub fn atributo(&self, n: usize) -> Option<Valor<'m>> {
        step::valor::leer_atributo(self.datos, self.inicio, n)
            .ok()
            .flatten()
    }

    /// El texto crudo de la entidad (`#12=IFCWALL(...)`), hasta 4 KB.
    pub fn texto_crudo(&self) -> &'m [u8] {
        let fin = step::indice::fin_de_sentencia(self.datos, self.inicio)
            .unwrap_or(self.datos.len())
            .min(self.inicio + 4096);
        self.datos.get(self.inicio..fin).unwrap_or(&[])
    }
}

/// Las unidades del proyecto, en el SI.
#[derive(Debug, Clone, Copy, PartialEq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize))]
pub struct Unidades {
    /// Metros por unidad de longitud (0.001 si el archivo esta en mm).
    pub longitud: f64,
    /// Radianes por unidad de angulo plano (pi/180 si esta en grados).
    pub angulo: f64,
    pub area: f64,
    pub volumen: f64,
}

impl Default for Unidades {
    fn default() -> Self {
        Unidades {
            longitud: 1.0,
            angulo: 1.0,
            area: 1.0,
            volumen: 1.0,
        }
    }
}

impl<'a> Modelo<'a> {
    /// Abre un IFC en STEP desde memoria, sin copiar los bytes.
    pub fn abrir(datos: &'a [u8]) -> Result<Modelo<'a>, Error> {
        Self::abrir_con(Cow::Borrowed(datos), &Limites::default())
    }

    /// Abre un IFC, o un `.ifczip` si los bytes son un zip (`PK…`).
    pub fn abrir_archivo(datos: &'a [u8]) -> Result<Modelo<'a>, Error> {
        if datos.starts_with(b"PK\x03\x04") {
            #[cfg(feature = "ifczip")]
            {
                let ifc = crate::zip::ifc_de_zip(datos, Limites::default().bytes)?;
                return Self::abrir_con(Cow::Owned(ifc), &Limites::default());
            }
            #[cfg(not(feature = "ifczip"))]
            return Err(Error::Zip("compilado sin la feature `ifczip`".into()));
        }
        Self::abrir(datos)
    }

    pub fn abrir_con(datos: Cow<'a, [u8]>, lim: &Limites) -> Result<Modelo<'a>, Error> {
        if datos.len() > lim.bytes {
            return Err(Error::Limite(format!("{} bytes", datos.len())));
        }
        // Un BOM de UTF-8 delante no molesta.
        let ini = if datos.starts_with(&[0xEF, 0xBB, 0xBF]) {
            3
        } else {
            0
        };
        let (cabecera, desde) = step::indice::cabecera(&datos[ini..])?;
        let indice = step::indice::indexar(&datos[ini..], desde, lim)?;
        let datos = match datos {
            Cow::Borrowed(b) => Cow::Borrowed(&b[ini..]),
            Cow::Owned(mut v) => {
                v.drain(..ini);
                Cow::Owned(v)
            }
        };
        let esquema = Esquema::de_cabecera(&cabecera.esquemas);
        let banderas = indice.tipos.iter().map(|t| esquema::banderas(t)).collect();
        let mut m = Modelo {
            datos,
            cabecera,
            esquema,
            indice,
            banderas,
            unidades: Unidades::default(),
            relaciones: OnceLock::new(),
        };
        m.unidades = crate::unidades::leer(&m);
        Ok(m)
    }
}

impl Modelo<'static> {
    /// Abre un IFC (o `.ifczip`) quedandose con los bytes.
    pub fn abrir_propio(datos: Vec<u8>) -> Result<Modelo<'static>, Error> {
        if datos.starts_with(b"PK\x03\x04") {
            #[cfg(feature = "ifczip")]
            {
                let ifc = crate::zip::ifc_de_zip(&datos, Limites::default().bytes)?;
                return Modelo::abrir_con(Cow::Owned(ifc), &Limites::default());
            }
            #[cfg(not(feature = "ifczip"))]
            return Err(Error::Zip("compilado sin la feature `ifczip`".into()));
        }
        Modelo::abrir_con(Cow::Owned(datos), &Limites::default())
    }
}

impl<'a> Modelo<'a> {
    pub fn cabecera(&self) -> &Cabecera {
        &self.cabecera
    }

    pub fn esquema(&self) -> Esquema {
        self.esquema
    }

    pub fn unidades(&self) -> Unidades {
        self.unidades
    }

    /// Los bytes del archivo (el IFC ya descomprimido si era un `.ifczip`).
    pub fn datos(&self) -> &[u8] {
        &self.datos
    }

    pub fn num_entidades(&self) -> usize {
        self.indice.registros.len()
    }

    /// Entidades que no se entendieron al indexar (se saltaron).
    pub fn entidades_rotas(&self) -> (usize, Option<&(usize, String)>) {
        (
            self.indice.entidades_rotas,
            self.indice.primera_rota.as_ref(),
        )
    }

    pub fn entidad(&self, id: u32) -> Option<Entidad<'_>> {
        let r = self.indice.buscar(id)?;
        Some(Entidad {
            id,
            tipo: self.indice.nombre_de_tipo(r.tipo),
            datos: &self.datos,
            inicio: r.inicio as usize,
        })
    }

    /// El tipo de `#id` (en mayusculas).
    pub fn tipo_de(&self, id: u32) -> Option<&str> {
        self.indice
            .buscar(id)
            .map(|r| self.indice.nombre_de_tipo(r.tipo))
    }

    pub(crate) fn banderas_de(&self, id: u32) -> u8 {
        self.indice
            .buscar(id)
            .and_then(|r| self.banderas.get(r.tipo as usize).copied())
            .unwrap_or(0)
    }

    /// Los atributos de `#id` con su tipo, o `None` si no existe o esta roto.
    pub fn atributos(&self, id: u32) -> Option<(&str, Vec<Valor<'_>>)> {
        let e = self.entidad(id)?;
        Some((e.tipo, e.atributos().ok()?))
    }

    /// Los ids de un tipo (exacto, en mayusculas), en el orden del archivo.
    pub fn ids_de_tipo<'s>(&'s self, tipo: &str) -> impl Iterator<Item = u32> + 's {
        let k = self.indice.tipo_de_nombre(tipo);
        let lista: &[u32] = k
            .and_then(|k| self.indice.por_tipo.get(k as usize))
            .map(|v| v.as_slice())
            .unwrap_or(&[]);
        lista
            .iter()
            .filter_map(move |&r| self.indice.registros.get(r as usize).map(|r| r.id))
    }

    /// Los ids de todos los tipos que cumplen `f(nombre)`.
    pub fn ids_donde(&self, f: impl Fn(&str) -> bool) -> Vec<u32> {
        let mut out = Vec::new();
        for (k, nombre) in self.indice.tipos.iter().enumerate() {
            if f(nombre) {
                out.extend(
                    self.indice.por_tipo[k]
                        .iter()
                        .filter_map(|&r| self.indice.registros.get(r as usize).map(|r| r.id)),
                );
            }
        }
        out
    }

    /// Cuantas entidades hay de cada tipo, de mas a menos.
    pub fn conteo_por_tipo(&self) -> Vec<(&str, usize)> {
        let mut v: Vec<(&str, usize)> = self
            .indice
            .tipos
            .iter()
            .zip(&self.indice.por_tipo)
            .map(|(t, l)| (t.as_ref(), l.len()))
            .filter(|(_, n)| *n > 0)
            .collect();
        v.sort_by(|a, b| b.1.cmp(&a.1).then(a.0.cmp(b.0)));
        v
    }

    /// Las relaciones (contenido, agregados, propiedades, materiales,
    /// estilos…), que se leen la primera vez que hacen falta.
    pub(crate) fn relaciones(&self) -> &Relaciones {
        self.relaciones.get_or_init(|| Relaciones::leer(self))
    }

    // ── atajos para leer atributos ──

    /// El texto del atributo `n` de `#id`.
    pub fn texto(&self, id: u32, n: usize) -> Option<String> {
        self.entidad(id)?.atributo(n)?.como_texto()
    }

    /// El `GlobalId` (atributo 0 de toda entidad con raiz).
    pub fn global_id(&self, id: u32) -> Option<String> {
        self.texto(id, 0)
    }

    /// El `Name` de una entidad con raiz (atributo 2).
    pub fn nombre(&self, id: u32) -> Option<String> {
        self.texto(id, 2)
    }
}
