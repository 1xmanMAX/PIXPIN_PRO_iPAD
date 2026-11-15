//! **ACIS**: el modelo de solidos de 3DSOLID, REGION, BODY y las
//! superficies de AutoCAD, guardado como texto SAT (hasta 2010, cifrado con
//! una sustitucion de caracteres) o binario SAB (2013+, en AcDs:Data).
//! Ver `docs/formato-acis.md`.
//!
//! [`leer`] pasa los bytes a registros ([`Registro`]: el tipo y sus
//! valores) y despues a un grafo de topologia y geometria ([`Modelo`]):
//! cuerpos, lumps, shells, caras, lazos, coaristas, aristas y vertices, con
//! sus superficies y curvas. `crate::tres_d` lo tesela.

mod geometria;
mod registros;

pub use geometria::*;
pub use registros::{registros, Cabecera, Registro, Valor};

use crate::error::Resultado;

/// Con lo que empieza un SAB.
pub const CABECERA_SAB: &[u8] = b"ACIS BinaryFile";
/// Con lo que empieza el SAB de ASM (AutoCAD 2018+): del mismo largo.
pub const CABECERA_SAB_ASM: &[u8] = b"ASM BinaryFile4";

/// Si unos bytes son un SAB (de ACIS o de ASM).
pub fn es_sab(b: &[u8]) -> bool {
    b.starts_with(CABECERA_SAB) || b.starts_with(CABECERA_SAB_ASM)
}

/// Topes para datos ACIS no confiables.
#[derive(Debug, Clone)]
pub struct LimitesAcis {
    /// Registros como mucho.
    pub max_registros: usize,
    /// Valores en un solo registro.
    pub max_valores: usize,
    /// Profundidad de subtipos anidados (`{ ... }`).
    pub max_profundidad: usize,
}

impl Default for LimitesAcis {
    fn default() -> Self {
        LimitesAcis {
            max_registros: 5_000_000,
            max_valores: 5_000_000,
            max_profundidad: 64,
        }
    }
}

/// El cifrado del SAT de los DWG [ODA 20.4.41]: cada caracter imprimible
/// `c` (0x21-0x7E) se guarda como `0x9F - c` (y vuelve igual: la
/// sustitucion es su propia inversa). Los tabuladores pasan a espacios.
pub fn descifrar_sat(b: &[u8]) -> Vec<u8> {
    b.iter()
        .map(|&c| match c {
            0x21..=0x7E => 0x9F - c,
            b'\t' => b' ',
            c => c,
        })
        .collect()
}

/// Si unos datos ACIS terminan ya con su marca de fin (de texto o binaria).
pub fn termina(b: &[u8]) -> bool {
    const MARCAS: [&[u8]; 4] = [
        b"End-of-ACIS-data",
        b"End-of-ASM-data",
        b"\x0E\x02of\x0E\x04ACIS\x0D\x04data",
        b"\x0E\x02of\x0E\x03ASM\x0D\x04data",
    ];
    MARCAS.iter().any(|m| b.ends_with(m))
}

/// Lee un SAT o SAB a su modelo.
pub fn leer(d: &crate::modelo::DatosAcis, lim: &LimitesAcis) -> Resultado<Modelo> {
    let (cab, regs) = registros(&d.bytes, d.binario, lim)?;
    Ok(Modelo::de_registros(cab, regs))
}
