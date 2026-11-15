//! Los materiales (`MaterialElem.m_pMaterial`, un `Material`) y su
//! apariencia (`AppearanceAssetElem`).
//!
//! Campos medidos (ver `docs/formato-rvt.md`, «Materiales»): `m_name`,
//! `m_color` (un `COLORREF` de Windows, `0x00BBGGRR`), `m_transparency` y
//! `m_smoothness` (`f32` de 0 a 1), `m_shininess` (0-128), los patrones de
//! corte y de superficie con sus colores, `m_appearanceAssetId` (el elemento
//! de apariencia), `m_sMaterialClass`, `m_sCategory` y `m_asset` (`m_sName`,
//! `m_sLibrary`).

use crate::grafo::Acceso;

/// Un color RGB de 8 bits.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize))]
pub struct Color {
    pub r: u8,
    pub g: u8,
    pub b: u8,
}

impl Color {
    /// De un `COLORREF` (`0x00BBGGRR`).
    pub fn de_colorref(v: i64) -> Self {
        let v = v as u32;
        Self {
            r: (v & 0xFF) as u8,
            g: ((v >> 8) & 0xFF) as u8,
            b: ((v >> 16) & 0xFF) as u8,
        }
    }
    /// En `#rrggbb`.
    pub fn hex(&self) -> String {
        format!("#{:02x}{:02x}{:02x}", self.r, self.g, self.b)
    }
}

/// Un material.
#[derive(Debug, Clone, PartialEq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize))]
pub struct Material {
    pub id: u32,
    pub nombre: String,
    /// El color de sombreado.
    pub color: Option<Color>,
    /// De 0 (opaco) a 1.
    pub transparencia: f64,
    /// De 0 a 1.
    pub suavidad: Option<f64>,
    /// De 0 a 128.
    pub brillo: Option<i64>,
    pub clase: Option<String>,
    pub categoria: Option<String>,
    /// El elemento de apariencia (`AppearanceAssetElem`).
    pub apariencia: Option<u32>,
    /// El nombre del recurso de apariencia (`Generic`, `Concrete`…).
    pub apariencia_nombre: Option<String>,
    pub apariencia_biblioteca: Option<String>,
    pub patron_superficie: Option<u32>,
    pub color_patron_superficie: Option<Color>,
    pub patron_corte: Option<u32>,
    pub color_patron_corte: Option<Color>,
}

fn id_pos(v: Option<i64>) -> Option<u32> {
    v.filter(|x| *x > 0).and_then(|x| u32::try_from(x).ok())
}

/// El material de un `MaterialElem` (raiz 0 de su cuerpo).
pub fn de_elemento(a: &Acceso<'_>, id: u32) -> Option<Material> {
    let m = a.sub(0, "m_pMaterial")?;
    let nombre = a.cadena(m, "m_name")?.to_string();
    let asset = a.sub(m, "m_asset");
    Some(Material {
        id,
        nombre,
        color: a.entero(m, "m_color").map(Color::de_colorref),
        transparencia: a.real(m, "m_transparency").unwrap_or(0.0),
        suavidad: a.real(m, "m_smoothness"),
        brillo: a.entero(m, "m_shininess"),
        clase: a.cadena(m, "m_sMaterialClass").map(str::to_string),
        categoria: a.cadena(m, "m_sCategory").map(str::to_string),
        apariencia: id_pos(a.id(m, "m_appearanceAssetId")),
        apariencia_nombre: asset
            .and_then(|x| a.cadena(x, "m_sName"))
            .filter(|s| !s.is_empty())
            .map(str::to_string),
        apariencia_biblioteca: asset
            .and_then(|x| a.cadena(x, "m_sLibrary"))
            .filter(|s| !s.is_empty())
            .map(str::to_string),
        patron_superficie: id_pos(a.id(m, "m_surfacePatternId")),
        color_patron_superficie: a.entero(m, "m_surfacePatternColor").map(Color::de_colorref),
        patron_corte: id_pos(a.id(m, "m_cutPatternId")),
        color_patron_corte: a.entero(m, "m_cutPatternColor").map(Color::de_colorref),
    })
}
