//! Leer las partes de un ZIP con tope y escribir las copias.

use std::io::{Read, Seek, Write};
use std::path::Path;

use crate::Motivo;

/// Lo mas que se lee entero de una parte (`content.xml`, una imagen).
pub const TOPE_PARTE: u64 = 200 * 1024 * 1024;

pub struct Zip {
    z: zip::ZipArchive<Box<dyn LeerBuscar>>,
}

pub trait LeerBuscar: Read + Seek {}
impl<T: Read + Seek> LeerBuscar for T {}

impl Zip {
    pub fn abrir(ruta: &Path) -> Result<Zip, Motivo> {
        let f = std::fs::File::open(ruta).map_err(|_| Motivo::Danado)?;
        Zip::de(Box::new(std::io::BufReader::new(f)))
    }

    pub fn de(lector: Box<dyn LeerBuscar>) -> Result<Zip, Motivo> {
        let z = zip::ZipArchive::new(lector).map_err(|_| Motivo::Danado)?;
        Ok(Zip { z })
    }

    pub fn existe(&self, nombre: &str) -> bool {
        self.z.index_for_name(nombre).is_some()
    }

    /// El tamano sin comprimir de una parte, si esta.
    pub fn tamano(&mut self, nombre: &str) -> Option<u64> {
        self.z.by_name(nombre).ok().map(|e| e.size())
    }

    /// Una parte entera, o `None` si no esta. Mas de [`TOPE_PARTE`] es
    /// demasiado grande; una parte rota, danada.
    pub fn parte(&mut self, nombre: &str) -> Result<Option<Vec<u8>>, Motivo> {
        let mut e = match self.z.by_name(nombre) {
            Ok(e) => e,
            Err(zip::result::ZipError::FileNotFound) => return Ok(None),
            Err(_) => return Err(Motivo::Danado),
        };
        if e.size() > TOPE_PARTE {
            return Err(Motivo::Grande);
        }
        let mut v = Vec::with_capacity(e.size() as usize);
        (&mut e)
            .take(TOPE_PARTE + 1)
            .read_to_end(&mut v)
            .map_err(|_| Motivo::Danado)?;
        if v.len() as u64 > TOPE_PARTE {
            return Err(Motivo::Grande);
        }
        Ok(Some(v))
    }
}

/// Un ZIP que se escribe parte a parte (deflate).
pub struct Escritor<W: Write + Seek> {
    z: zip::ZipWriter<W>,
}

impl<W: Write + Seek> Escritor<W> {
    pub fn nuevo(w: W) -> Self {
        Escritor {
            z: zip::ZipWriter::new(w),
        }
    }

    pub fn empezar(&mut self, nombre: &str) -> std::io::Result<()> {
        let o = zip::write::SimpleFileOptions::default()
            .compression_method(zip::CompressionMethod::Deflated);
        self.z.start_file(nombre, o).map_err(std::io::Error::other)
    }

    pub fn poner(&mut self, nombre: &str, datos: &[u8]) -> std::io::Result<()> {
        self.empezar(nombre)?;
        self.z.write_all(datos)
    }

    pub fn escribir(&mut self, datos: &str) -> std::io::Result<()> {
        self.z.write_all(datos.as_bytes())
    }

    pub fn terminar(self) -> std::io::Result<W> {
        self.z.finish().map_err(std::io::Error::other)
    }
}
