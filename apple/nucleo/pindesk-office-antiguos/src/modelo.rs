//! **Lo que se saca de un formato antiguo o alternativo** (Android
//! `Modelo.kt`): un documento (Word 97-2003, OpenDocument texto, RTF) o una
//! presentacion (PowerPoint 97-2003, OpenDocument presentacion), en una forma
//! pequena y comun que luego se escribe como `.docx` (`escritor_docx`) o
//! `.pptx` (`escritor_pptx`) para que lo ensenen los visores de siempre.

#[derive(Debug, Clone, Default, PartialEq)]
pub struct Documento {
    pub bloques: Vec<Bloque>,
}

#[derive(Debug, Clone, PartialEq)]
pub enum Bloque {
    Parrafo(Parrafo),
    Tabla(Tabla),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Alineacion {
    #[default]
    Izquierda,
    Centro,
    Derecha,
    Justificada,
}

/// Un parrafo. `titulo`: 0 si es cuerpo, 1..6 si es un encabezado.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Parrafo {
    pub tramos: Vec<Tramo>,
    pub titulo: u8,
    pub alineacion: Alineacion,
    pub lista: Option<EnLista>,
    pub salto_de_pagina_antes: bool,
}

impl Parrafo {
    pub fn de(tramos: Vec<Tramo>) -> Parrafo {
        Parrafo {
            tramos,
            ..Default::default()
        }
    }

    /// El texto llano (para buscar y para las pruebas).
    pub fn texto(&self) -> String {
        let mut s = String::new();
        for t in &self.tramos {
            match t {
                Tramo::Texto(t) => s.push_str(&t.texto),
                Tramo::SaltoDeLinea => s.push('\n'),
                Tramo::Tabulador => s.push('\t'),
                Tramo::Imagen(_) => {}
            }
        }
        s
    }
}

/// Un parrafo de lista: con vineta o numerado, y a que nivel (desde 0).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct EnLista {
    pub numerada: bool,
    pub nivel: u8,
}

#[derive(Debug, Clone, Default, PartialEq)]
pub struct Tabla {
    pub filas: Vec<Fila>,
    /// En twips (veinteavos de punto); vacio si no se saben.
    pub anchos: Vec<i32>,
}

#[derive(Debug, Clone, Default, PartialEq)]
pub struct Fila {
    pub celdas: Vec<Celda>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Union {
    #[default]
    No,
    Empieza,
    Sigue,
}

/// Una celda: lo que lleva, cuantas columnas ocupa y si se une con las de
/// abajo.
#[derive(Debug, Clone, PartialEq)]
pub struct Celda {
    pub bloques: Vec<Bloque>,
    pub columnas: i32,
    pub vertical: Union,
}

#[derive(Debug, Clone, Default, PartialEq)]
pub struct Estilo {
    pub negrita: bool,
    pub cursiva: bool,
    pub subrayado: bool,
    pub tachado: bool,
    /// En puntos; `None`, el del estilo.
    pub tamano: Option<f32>,
    /// RGB (sin alfa); `None`, automatico.
    pub color: Option<u32>,
    pub fuente: Option<String>,
    /// 1 superindice, -1 subindice.
    pub vertical: i8,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Texto {
    pub texto: String,
    pub estilo: Estilo,
}

/// Una imagen en linea. `ancho` y `alto` en puntos (0 si no se saben: se
/// toman de la propia imagen).
#[derive(Debug, Clone, PartialEq)]
pub struct Imagen {
    pub bytes: Vec<u8>,
    pub extension: String,
    pub ancho: f32,
    pub alto: f32,
}

#[derive(Debug, Clone, PartialEq)]
pub enum Tramo {
    Texto(Texto),
    Imagen(Imagen),
    SaltoDeLinea,
    Tabulador,
}

impl Tramo {
    pub fn texto(t: impl Into<String>, estilo: Estilo) -> Tramo {
        Tramo::Texto(Texto {
            texto: t.into(),
            estilo,
        })
    }
}

// ------------------------------------------------------------ presentaciones

#[derive(Debug, Clone, Default, PartialEq)]
pub struct Presentacion {
    /// En EMU (12 700 por punto).
    pub ancho: i64,
    pub alto: i64,
    pub diapositivas: Vec<Diapositiva>,
}

#[derive(Debug, Clone, Default, PartialEq)]
pub struct Diapositiva {
    pub piezas: Vec<Pieza>,
    pub fondo: Option<u32>,
    pub notas: String,
}

/// Un rectangulo en EMU (12 700 por punto).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct Caja {
    pub x: i64,
    pub y: i64,
    pub ancho: i64,
    pub alto: i64,
}

#[derive(Debug, Clone, PartialEq)]
pub struct CajaDeTexto {
    pub caja: Caja,
    pub parrafos: Vec<Parrafo>,
    pub relleno: Option<u32>,
    pub borde: Option<u32>,
    /// Si es el titulo de la diapositiva (orden de lectura e indice).
    pub es_titulo: bool,
}

#[derive(Debug, Clone, PartialEq)]
pub enum Pieza {
    Texto(CajaDeTexto),
    Foto { caja: Caja, imagen: Imagen },
    Tabla { caja: Caja, tabla: Tabla },
}

impl Pieza {
    pub fn caja(&self) -> Caja {
        match self {
            Pieza::Texto(c) => c.caja,
            Pieza::Foto { caja, .. } | Pieza::Tabla { caja, .. } => *caja,
        }
    }
}

impl Documento {
    /// El texto llano, bloque a bloque (un renglon por parrafo; las celdas,
    /// con tabuladores).
    pub fn texto_llano(&self) -> String {
        let mut s = String::new();
        escribir_bloques(&self.bloques, &mut s);
        s
    }
}

fn escribir_bloques(bloques: &[Bloque], sb: &mut String) {
    for b in bloques {
        match b {
            Bloque::Parrafo(p) => {
                sb.push_str(&p.texto());
                sb.push('\n');
            }
            Bloque::Tabla(t) => {
                for f in &t.filas {
                    let celdas: Vec<String> = f
                        .celdas
                        .iter()
                        .map(|c| {
                            let mut dentro = String::new();
                            escribir_bloques(&c.bloques, &mut dentro);
                            dentro.trim().replace('\n', " ")
                        })
                        .collect();
                    sb.push_str(&celdas.join("\t"));
                    sb.push('\n');
                }
            }
        }
    }
}

impl Presentacion {
    /// El texto llano, diapositiva a diapositiva.
    pub fn texto_llano(&self) -> String {
        let mut s = String::new();
        for (i, d) in self.diapositivas.iter().enumerate() {
            if i > 0 {
                s.push('\n');
            }
            for p in &d.piezas {
                match p {
                    Pieza::Texto(c) => {
                        for pp in &c.parrafos {
                            s.push_str(&pp.texto());
                            s.push('\n');
                        }
                    }
                    Pieza::Tabla { tabla, .. } => {
                        escribir_bloques(&[Bloque::Tabla(tabla.clone())], &mut s);
                    }
                    Pieza::Foto { .. } => {}
                }
            }
        }
        s
    }
}
