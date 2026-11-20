//! **Un ZIP del chat como mini carpeta** (Windows ac6e6d85, Android 0.236):
//! el indice del ZIP (con las defensas de `pindesk_docs::zip_carpeta`:
//! zip-slip, bombas, contrasena, nombres en CP437 o UTF-8), su plano
//! principal si es un eTransmit, y sacar lo pedido para abrirlo en su visor
//! (todo el ZIP de una vez en la cache, para que cada archivo encuentre sus
//! referencias, como Windows) o para guardarlo.

use std::path::{Path, PathBuf};

use pindesk_docs::zip_carpeta::{self as zc, ArchivoZip, Fallo, Limites};

use crate::{ErrorNucleo, Nucleo};

/// Una entrada del ZIP.
#[derive(Debug, Clone, PartialEq, uniffi::Record)]
pub struct EntradaZip {
    /// La ruta dentro del ZIP (`planos/planta.dwg`).
    pub ruta: String,
    pub nombre: String,
    /// La carpeta en que esta (`planos`; vacio: la raiz).
    pub padre: String,
    pub carpeta: bool,
    pub tamano: u64,
    pub cifrada: bool,
}

/// **El indice de un ZIP**.
#[derive(Debug, Clone, PartialEq, uniffi::Record)]
pub struct IndiceZip {
    pub entradas: Vec<EntradaZip>,
    /// El plano principal de un eTransmit (su ruta), si lo hay.
    pub principal: Option<String>,
    /// Lo que se queda fuera (se saldria de su carpeta).
    pub omitidas: Vec<String>,
}

fn error(f: Fallo) -> ErrorNucleo {
    ErrorNucleo::Argumento {
        detalle: f.to_string(),
    }
}

fn abrir(ruta: &str) -> Result<ArchivoZip, ErrorNucleo> {
    ArchivoZip::abrir(Path::new(ruta), &Limites::default()).map_err(error)
}

/// Si `nombre` es un ZIP (por su extension).
#[uniffi::export]
pub fn es_zip(nombre: String) -> bool {
    zc::es_zip(&nombre)
}

#[uniffi::export]
impl Nucleo {
    /// **El indice del ZIP** `ruta` (bloquea: lo lee entero).
    pub fn indice_zip(&self, ruta: String) -> Result<IndiceZip, ErrorNucleo> {
        let z = abrir(&ruta)?;
        let informe = zc::informe_de_transmision(&z)
            .and_then(|e| z.sacar(e, &std::env::temp_dir(), &Limites::default()).ok())
            .and_then(|p| std::fs::read(&p).ok())
            .map(|b| zc::texto_de(&b));
        let principal = zc::plano_principal(&z, informe.as_deref()).map(|e| e.ruta.clone());
        Ok(IndiceZip {
            entradas: z
                .entradas
                .iter()
                .map(|e| EntradaZip {
                    ruta: e.ruta.clone(),
                    nombre: e.nombre().to_string(),
                    padre: e.padre().to_string(),
                    carpeta: e.carpeta,
                    tamano: e.tamano,
                    cifrada: e.cifrada,
                })
                .collect(),
            principal,
            omitidas: z.omitidas.clone(),
        })
    }

    /// **Saca `entrada` para abrirla** (y, si cabe, el ZIP entero en la
    /// cache: sus referencias, como las XREF de un plano, se encuentran).
    /// Devuelve donde quedo. Bloquea.
    pub fn sacar_de_zip(&self, ruta: String, entrada: String) -> Result<String, ErrorNucleo> {
        let z = abrir(&ruta)?;
        let e = z
            .entradas
            .iter()
            .find(|e| e.ruta == entrada)
            .ok_or_else(|| ErrorNucleo::NoExiste {
                que: entrada.clone(),
            })?;
        let cache = self.ruta().join("cache").join("zip");
        std::fs::create_dir_all(&cache)?;
        let p = zc::sacar_para_abrir(&cache, &z, e, 1 << 40, &Limites::default(), &mut |_, _| {})
            .map_err(error)?;
        Ok(p.display().to_string())
    }

    /// **Guarda `entrada`** del ZIP en la carpeta `destino` (el «Guardar»
    /// de la mini carpeta). Devuelve el archivo.
    pub fn guardar_de_zip(
        &self,
        ruta: String,
        entrada: String,
        destino: String,
    ) -> Result<String, ErrorNucleo> {
        let z = abrir(&ruta)?;
        let e = z
            .entradas
            .iter()
            .find(|e| e.ruta == entrada)
            .ok_or_else(|| ErrorNucleo::NoExiste {
                que: entrada.clone(),
            })?;
        let p: PathBuf = z
            .sacar(e, Path::new(&destino), &Limites::default())
            .map_err(error)?;
        Ok(p.display().to_string())
    }
}

/// **El logo del tipo de un archivo** (Windows 2c39fc20, `pindesk_ui::logo_de_tipo`):
/// el de su extension, no el de lo que lleva dentro («R» azul de Revit,
/// «A» roja de AutoCAD...).
#[derive(Debug, Clone, PartialEq, uniffi::Record)]
pub struct LogoDeArchivo {
    /// `0xRRGGBB`.
    pub color: u32,
    pub texto_oscuro: bool,
    /// La marca grande del centro; `None`: solo la extension.
    pub marca: Option<String>,
    /// La extension corta, debajo.
    pub rotulo: String,
}

#[uniffi::export]
pub fn logo_de_archivo(nombre: String) -> LogoDeArchivo {
    let l = pindesk_ui::logo_de_tipo::de(&nombre);
    LogoDeArchivo {
        color: l.color,
        texto_oscuro: l.texto_oscuro,
        marca: l.marca.map(str::to_string),
        rotulo: l.rotulo,
    }
}

/// **Algo de un cuaderno citado en el chat** (Windows 6c345dd4, Android
/// `5abdca51`): comentar algo de un cuaderno es responder a su mensaje
/// (`respondeA`), sin formato nuevo; la tarjeta se deduce de los mensajes.
#[derive(Debug, Clone, PartialEq, uniffi::Record)]
pub struct CitaDeCuaderno {
    /// El `id` del mensaje de dentro del cuaderno.
    pub id: String,
    /// Su nombre en el cuaderno (o el del mensaje).
    pub titulo: String,
    /// «📒 Obra › Planos».
    pub camino: String,
    /// El archivo, para el logo de su tipo (vacio: un cuaderno, una nota...).
    pub archivo: String,
    /// Cuantos mensajes lo comentan («💬 N» en el cuaderno).
    pub comentarios: u32,
}

#[uniffi::export]
impl Nucleo {
    /// **Lo que esta dentro de los cuadernos del chat**, para la tarjeta de
    /// la cita y el contador (una vez por chat: Swift lo guarda).
    pub fn citas_de_cuaderno(&self, chat: String) -> Vec<CitaDeCuaderno> {
        use pindesk_proyecto::referencia_de_cuaderno as rc;
        if crate::chats::validar_chat(&chat).is_err() {
            return Vec::new();
        }
        let Ok(c) = pindesk_proyecto::cuaderno::Cuaderno::leer_de(
            &pindesk_proyecto::almacen::carpeta(self.ruta(), &chat),
        ) else {
            return Vec::new();
        };
        let m = &c.mensajes;
        let indice = rc::Indice::nuevo(m);
        let cuentas = rc::comentarios(m);
        let nombre = |i: usize| m.get(i).map(|x| x.nombre.clone()).unwrap_or_default();
        m.iter()
            .filter_map(|x| {
                let e = indice.en_cuaderno(&x.id)?;
                let camino: Vec<String> = e.camino.iter().map(|i| nombre(*i)).collect();
                Some(CitaDeCuaderno {
                    id: x.id.clone(),
                    titulo: if e.titulo.is_empty() {
                        x.nombre.clone()
                    } else {
                        e.titulo
                    },
                    camino: format!("📒 {}", camino.join(" › ")),
                    archivo: rc::archivo_de(x).unwrap_or_default(),
                    comentarios: cuentas.get(&x.id).copied().unwrap_or(0) as u32,
                })
            })
            .collect()
    }
}
