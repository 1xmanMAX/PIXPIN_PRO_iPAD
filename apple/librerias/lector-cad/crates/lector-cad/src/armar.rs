//! Lo comun a los dos lectores para ir armando el [`Dibujo`]: capas y
//! bloques por nombre, sin distinguir mayusculas.

use std::collections::HashMap;

use crate::modelo::*;

pub(crate) struct Armador {
    pub d: Dibujo,
    capas: HashMap<String, u32>,
    bloques: HashMap<String, usize>,
    /// Capas por los bytes tal cual del fichero (DXF): sin decodificar ni
    /// pasar a minusculas en cada entidad.
    capas_crudas: crate::hash::Mapa<Vec<u8>, u32>,
    /// Los nombres de tipo de linea ya apuntados en `d.nombres_tipo_linea`.
    tipos_linea: crate::hash::Mapa<String, u32>,
    pub objetos: usize,
}

fn clave(n: &str) -> String {
    n.to_lowercase()
}

impl Armador {
    pub fn nuevo(formato: Formato, version: Version) -> Armador {
        Armador {
            d: Dibujo {
                formato,
                version,
                ..Default::default()
            },
            capas: HashMap::new(),
            bloques: HashMap::new(),
            capas_crudas: Default::default(),
            tipos_linea: Default::default(),
            objetos: 0,
        }
    }

    /// Agrega (o reemplaza, si ya estaba por nombre) una capa.
    pub fn poner_capa(&mut self, c: Capa) -> u32 {
        let k = clave(&c.nombre);
        if let Some(&i) = self.capas.get(&k) {
            if let Some(v) = self.d.capas.get_mut(i as usize) {
                *v = c;
            }
            return i;
        }
        let i = self.d.capas.len() as u32;
        self.capas.insert(k, i);
        self.d.capas.push(c);
        i
    }

    /// El indice de la capa `nombre`; si no existe se crea (los DXF pueden
    /// usar capas que no estan en la tabla).
    pub fn capa(&mut self, nombre: &str) -> u32 {
        let nombre = if nombre.is_empty() { "0" } else { nombre };
        if let Some(&i) = self.capas.get(&clave(nombre)) {
            return i;
        }
        let mut c = Capa::cero();
        c.nombre = nombre.to_string();
        self.poner_capa(c)
    }

    /// Como [`Armador::capa`] con los bytes del fichero.
    pub fn capa_cruda(&mut self, b: &[u8]) -> u32 {
        if let Some(&i) = self.capas_crudas.get(b) {
            return i;
        }
        let n = crate::texto::escapes_unicode_owned(crate::texto::de_pagina(b));
        let i = self.capa(&n);
        self.capas_crudas.insert(b.to_vec(), i);
        i
    }

    /// La referencia al tipo de linea `nombre` (se apunta una vez).
    pub fn ref_tipo_linea(&mut self, nombre: &str) -> RefTipoLinea {
        if let Some(&i) = self.tipos_linea.get(nombre) {
            return RefTipoLinea::Nombre(i);
        }
        let i = self.d.nombres_tipo_linea.len() as u32;
        self.d.nombres_tipo_linea.push(nombre.to_string());
        self.tipos_linea.insert(nombre.to_string(), i);
        RefTipoLinea::Nombre(i)
    }

    /// El indice del bloque `nombre` (se crea vacio si no existe).
    pub fn bloque(&mut self, nombre: &str) -> usize {
        if let Some(&i) = self.bloques.get(&clave(nombre)) {
            return i;
        }
        let i = self.d.bloques.len();
        self.bloques.insert(clave(nombre), i);
        self.d.bloques.push(Bloque {
            nombre: nombre.to_string(),
            ..Default::default()
        });
        i
    }

    pub fn agregar(&mut self, bloque: usize, e: Entidad) {
        if let Some(b) = self.d.bloques.get_mut(bloque) {
            b.entidades.push(e);
        }
    }

    pub fn terminar(mut self) -> Dibujo {
        if self.capas.is_empty() {
            self.poner_capa(Capa::cero());
        }
        self.d
    }
}
