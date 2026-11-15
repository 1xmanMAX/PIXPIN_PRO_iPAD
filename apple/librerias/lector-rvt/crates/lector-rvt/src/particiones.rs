//! Las particiones (`Partitions/NN`): donde Revit guarda los elementos.
//!
//! En una familia hay una o dos; en un proyecto, una por subproyecto
//! (workset) y otras internas. Cada una es una cabecera corta y muchos
//! miembros gzip seguidos (de 3 a mas de 900), en paginas con suma de
//! comprobacion. Aqui: el listado sin descomprimir nada, el indice (miembros
//! y tamano descomprimido, sin guardar lo descomprimido) y los nombres de
//! `Global/PartitionTable`.

/// Una particion tal como esta en el contenedor (sin descomprimir).
#[derive(Debug, Clone, PartialEq, Eq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize))]
pub struct Particion {
    /// `Partitions/46`.
    pub ruta: String,
    /// El numero (`46`).
    pub numero: u32,
    /// Bytes guardados (comprimidos, con las colas de pagina).
    pub guardado: u64,
}

/// El indice de una particion (hace falta descomprimirla para saberlo).
#[derive(Debug, Clone, PartialEq, Eq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize))]
pub struct IndiceParticion {
    pub ruta: String,
    pub numero: u32,
    pub guardado: u64,
    pub miembros: usize,
    /// Bytes descomprimidos.
    pub inflado: u64,
    /// Donde empieza cada miembro (dentro del flujo sin colas de pagina) y cuanto ocupa descomprimido.
    pub trozos: Vec<(usize, usize)>,
}

/// Las cadenas UTF-16 con largo `u32` delante (en unidades) de un bloque:
/// en `Global/PartitionTable`, los nombres de los subproyectos.
pub fn cadenas_utf16(d: &[u8], minimo: usize) -> Vec<String> {
    let mut out = Vec::new();
    let mut p = 0usize;
    while p + 4 <= d.len() && out.len() < 10_000 {
        let n = u32::from_le_bytes([d[p], d[p + 1], d[p + 2], d[p + 3]]) as usize;
        if (minimo..=512).contains(&n)
            && let Some(b) = d.get(p + 4..p + 4 + 2 * n)
        {
            let u: Vec<u16> = b
                .chunks_exact(2)
                .map(|c| u16::from_le_bytes([c[0], c[1]]))
                .collect();
            if let Ok(s) = String::from_utf16(&u)
                && s.chars().all(|c| !c.is_control())
                && s.chars().filter(|c| c.is_alphanumeric()).count() * 2 >= s.chars().count()
            {
                out.push(s);
                p += 4 + 2 * n;
                continue;
            }
        }
        p += 1;
    }
    out
}
