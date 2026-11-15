//! Campos de tareas, recursos y asignaciones: su tipo de almacenamiento y donde esta cada uno.
//!
//! La ubicacion la declara el propio archivo en su «mapa de campos»; solo cuando falta se usan las
//! ubicaciones por defecto de la tabla (`tabla.rs`, generada del anexo A de la especificacion).

use std::collections::HashMap;
use std::sync::OnceLock;

use crate::bytes::{u16_en, u32_en};
use crate::modelo::Entidad;

use super::tabla;

/// Tipo de almacenamiento (los nombres largos estan en la especificacion, documento 03, § 2).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Alm {
    /// Fecha y hora.
    Fe,
    E4,
    E2,
    E1,
    /// Duracion.
    Du,
    /// Unidad de tiempo.
    Ut,
    /// Porcentaje.
    Pc,
    /// Moneda.
    Mo,
    /// Unidades.
    Un,
    /// Trabajo.
    Tr,
    /// Tasa.
    Ta,
    /// Numero.
    Nu,
    /// Texto.
    Tx,
    /// Notas.
    No,
    /// Booleano.
    Bo,
    /// GUID.
    Gu,
    /// Binario.
    Bi,
    /// Tipos que el lector no interpreta.
    Ot,
}

impl Alm {
    /// Bytes que ocupa en un bloque fijo (0 = no va en bloques fijos o no se sabe).
    pub fn tamano(self) -> usize {
        match self {
            Alm::Fe | Alm::E4 | Alm::Du => 4,
            Alm::E2 | Alm::Ut | Alm::Pc | Alm::Bo => 2,
            Alm::E1 => 1,
            Alm::Mo | Alm::Un | Alm::Tr | Alm::Ta => 8,
            Alm::Gu => 16,
            Alm::Nu | Alm::Tx | Alm::No | Alm::Bi | Alm::Ot => 0,
        }
    }
}

/// Donde esta un campo.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Ubic {
    /// Bloque fijo 0 (FixedData), en ese offset.
    F0(u16),
    /// Bloque fijo 1 (Fixed2Data).
    F1(u16),
    /// Datos variables, con esa clave.
    V(u16),
    /// Sin ubicacion.
    X,
}

/// Familias de campos personalizados.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Familia {
    Texto,
    Numero,
    Fecha,
    Comienzo,
    Fin,
    Costo,
    Duracion,
    Marca,
    Codigo,
    /// El campo acompanante de un codigo de esquema, que es el que de verdad se guarda.
    IndiceCodigo,
}

impl Familia {
    /// El nombre interno de Project, que es el que pide el modelo de salida.
    pub fn nombre(self, n: u8) -> String {
        let base = match self {
            Familia::Texto => "Text",
            Familia::Numero => "Number",
            Familia::Fecha => "Date",
            Familia::Comienzo => "Start",
            Familia::Fin => "Finish",
            Familia::Costo => "Cost",
            Familia::Duracion => "Duration",
            Familia::Marca => "Flag",
            Familia::Codigo | Familia::IndiceCodigo => "OutlineCode",
        };
        format!("{base}{n}")
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Pers {
    N,
    P(Familia, u8),
}

/// (ID, tipo, ID del campo de su unidad, ubicacion por defecto en MPP9 / MPP12 / MPP14, familia).
#[derive(Debug, Clone, Copy)]
pub struct Campo(pub u16, pub Alm, pub u16, pub [Ubic; 3], pub Pers);

pub fn prefijo(e: Entidad) -> u32 {
    match e {
        Entidad::Tarea => 0x0B40,
        Entidad::Recurso => 0x0C40,
        Entidad::Asignacion => 0x0F40,
    }
}

pub fn tabla_de(e: Entidad) -> &'static [Campo] {
    match e {
        Entidad::Tarea => tabla::TAREAS,
        Entidad::Recurso => tabla::RECURSOS,
        Entidad::Asignacion => tabla::ASIGNACIONES,
    }
}

fn indice(e: Entidad) -> &'static HashMap<u16, &'static Campo> {
    static T: OnceLock<HashMap<u16, &'static Campo>> = OnceLock::new();
    static R: OnceLock<HashMap<u16, &'static Campo>> = OnceLock::new();
    static A: OnceLock<HashMap<u16, &'static Campo>> = OnceLock::new();
    let (celda, t) = match e {
        Entidad::Tarea => (&T, tabla::TAREAS),
        Entidad::Recurso => (&R, tabla::RECURSOS),
        Entidad::Asignacion => (&A, tabla::ASIGNACIONES),
    };
    celda.get_or_init(|| {
        let mut m = HashMap::with_capacity(t.len());
        for c in t {
            m.entry(c.0).or_insert(c);
        }
        m
    })
}

pub fn campo(e: Entidad, id: u16) -> Option<&'static Campo> {
    indice(e).get(&id).copied()
}

/// El nombre de modelo («Text1»...) de un campo personalizado a partir de su identificador completo.
pub fn nombre_personalizado(id_completo: u32) -> Option<(Entidad, String)> {
    personalizado(id_completo).map(|(e, f, n)| (e, f.nombre(n)))
}

/// Entidad, familia y numero de un campo personalizado a partir de su identificador completo.
pub fn personalizado(id_completo: u32) -> Option<(Entidad, Familia, u8)> {
    let e = match id_completo >> 16 {
        0x0B40 => Entidad::Tarea,
        0x0C40 => Entidad::Recurso,
        0x0F40 => Entidad::Asignacion,
        _ => return None,
    };
    let id = (id_completo & 0xFFFF) as u16;
    // Las asignaciones tienen una segunda numeracion para sus campos personalizados (bit 0x4000).
    if e == Entidad::Asignacion && id & 0x4000 != 0 && id & 0x8000 == 0 {
        let k = id & 0x0FFF;
        return tabla::ASIGNACION_ALTERNA
            .iter()
            .find(|x| x.0 == k)
            .map(|x| (e, x.1, x.2));
    }
    match campo(e, id)?.4 {
        Pers::P(Familia::IndiceCodigo, _) | Pers::N => None,
        Pers::P(f, n) => Some((e, f, n)),
    }
}

/// Donde esta cada campo de una entidad en un archivo concreto.
#[derive(Debug)]
pub struct Mapa {
    ubic: HashMap<u16, Ubic>,
    /// Tamano que debe tener cada bloque fijo para contener todos sus campos.
    pub necesario: [usize; 2],
    /// Los campos que no figuran se buscan en las ubicaciones por defecto de esta columna.
    defecto: Option<usize>,
    entidad: Entidad,
}

impl Mapa {
    /// Las ubicaciones por defecto de una version (0 = MPP9, 1 = MPP12, 2 = MPP14).
    pub fn por_defecto(e: Entidad, columna: usize) -> Mapa {
        let mut necesario = [0usize; 2];
        for c in tabla_de(e) {
            match c.3[columna] {
                Ubic::F0(o) => necesario[0] = necesario[0].max(o as usize + c.1.tamano()),
                Ubic::F1(o) => necesario[1] = necesario[1].max(o as usize + c.1.tamano()),
                _ => {}
            }
        }
        Mapa {
            ubic: HashMap::new(),
            necesario,
            defecto: Some(columna),
            entidad: e,
        }
    }

    /// El mapa que trae el archivo: entradas de 28 bytes. `mpp9`: la clave de los datos variables
    /// es el byte 6 de la entrada (en MPP12/14 es el propio ID). `completar`: columna de
    /// ubicaciones por defecto para los campos que el mapa no cita (mapa reducido de MPP9).
    pub fn leer(e: Entidad, b: &[u8], mpp9: bool, completar: Option<usize>) -> Mapa {
        let mut ubic = HashMap::new();
        let mut necesario = [0usize; 2];
        let mut bloque = 0usize;
        let mut ultimo = 0u16;
        for ent in b.chunks_exact(28) {
            let categoria = u16_en(ent, 20).unwrap_or(0);
            if categoria == 0x0B || categoria == 0x64 {
                continue; // bits del meta: se leen por posiciones conocidas
            }
            let off = u16_en(ent, 4).unwrap_or(0xFFFF);
            let id_completo = u32_en(ent, 12).unwrap_or(0);
            let id = (id_completo & 0xFFFF) as u16;
            let conocido = (id_completo >> 16 == prefijo(e) && id & 0x8000 == 0)
                .then(|| campo(e, id))
                .flatten();
            let u = if off != 0xFFFF {
                if off < ultimo {
                    bloque += 1;
                }
                ultimo = off;
                match (bloque, conocido) {
                    (0, Some(c)) => {
                        necesario[0] = necesario[0].max(off as usize + c.1.tamano());
                        Ubic::F0(off)
                    }
                    (1, Some(c)) => {
                        necesario[1] = necesario[1].max(off as usize + c.1.tamano());
                        Ubic::F1(off)
                    }
                    _ => Ubic::X,
                }
            } else {
                let clave = if mpp9 { ent[6] as u16 } else { id };
                if clave != 0 {
                    Ubic::V(clave)
                } else {
                    Ubic::X
                }
            };
            if conocido.is_some() && u != Ubic::X {
                ubic.entry(id).or_insert(u);
            }
        }
        Mapa {
            ubic,
            necesario,
            defecto: completar,
            entidad: e,
        }
    }

    pub fn de(&self, id: u16) -> Ubic {
        if let Some(u) = self.ubic.get(&id) {
            return *u;
        }
        match self.defecto {
            Some(col) => campo(self.entidad, id).map(|c| c.3[col]).unwrap_or(Ubic::X),
            None => Ubic::X,
        }
    }

    pub fn vacio(&self) -> bool {
        self.ubic.is_empty()
    }
}

#[cfg(test)]
mod pruebas {
    use super::*;

    #[test]
    fn tabla_coherente() {
        // Nombre de tarea: V11 en MPP9, V14 despues.
        let c = campo(Entidad::Tarea, 14).unwrap();
        assert_eq!(c.3, [Ubic::V(11), Ubic::V(14), Ubic::V(14)]);
        assert_eq!(nombre_personalizado(0x0B40_0033).unwrap().1, "Text1");
        assert_eq!(nombre_personalizado(0x0B40_0147).unwrap().1, "Text21");
        assert_eq!(nombre_personalizado(0x0C40_00F4).unwrap().1, "Text30");
        assert_eq!(nombre_personalizado(0x0F40_4064).unwrap().1, "Text1");
        assert!(nombre_personalizado(0x0B40_000E).is_none());
    }

    #[test]
    fn cambio_de_bloque() {
        let entrada = |off: u16, id: u32| {
            let mut e = vec![0u8; 28];
            e[4..6].copy_from_slice(&off.to_le_bytes());
            e[12..16].copy_from_slice(&id.to_le_bytes());
            e
        };
        let mut b = entrada(0, 0x0B40_0056); // Unique ID
        b.extend(entrada(4, 0x0B40_0017)); // ID
        b.extend(entrada(0xFFFF, 0x0B40_000E)); // nombre, variable
        b.extend(entrada(2, 0x0B40_0023)); // offset menor: bloque 1
        let m = Mapa::leer(Entidad::Tarea, &b, false, None);
        assert_eq!(m.de(86), Ubic::F0(0));
        assert_eq!(m.de(23), Ubic::F0(4));
        assert_eq!(m.de(14), Ubic::V(14));
        assert_eq!(m.de(35), Ubic::F1(2));
        assert_eq!(m.necesario, [8, 6]);
        assert_eq!(m.de(29), Ubic::X);
    }
}
