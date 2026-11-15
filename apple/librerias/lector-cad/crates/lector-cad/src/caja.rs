//! **La caja de cada entidad** (`Entidad::caja`), en el sistema del bloque
//! que la contiene. La de un INSERT es la de su bloque transformada (con las
//! filas y columnas de un MINSERT); la de una cota, la de su bloque anonimo.
//! Las cajas de los bloques se calculan una vez y se guardan.

use crate::geom::{ocs, Caja, Matriz};
use crate::modelo::*;
use crate::teselar::puntos_de;

/// Calcula `caja` de todas las entidades de todos los bloques.
pub fn calcular(d: &mut Dibujo, max_profundidad: u8) {
    let n = d.bloques.len();
    let mut c = Calculo::nuevo(d, max_profundidad, true);
    for b in 0..n {
        c.de_bloque(b, 0);
    }
    let Calculo { entidades, .. } = c;
    for (b, cajas) in d.bloques.iter_mut().zip(entidades) {
        b.cajas = cajas;
    }
}

/// La caja de todo un bloque (con los INSERT desplegados), sin guardar la
/// de cada entidad: solo se recorren el bloque y los que inserta. Es la
/// union de las cajas que [`calcular`] pone a sus entidades (salvo en un
/// plano con bloques que se insertan a si mismos en ciclo, que se corta en
/// otro sitio).
pub fn de_un_bloque(d: &Dibujo, b: usize, max_profundidad: u8) -> Caja {
    Calculo::nuevo(d, max_profundidad, false).de_bloque(b, 0)
}

/// La caja de una forma sin desplegar bloques (la de [`Entidad::caja`]
/// para todo lo que no es INSERT, cota ni solido).
pub fn de_forma(f: &Forma) -> Option<Caja> {
    caja_de_puntos(&puntos_de(f, 0.01))
}

struct Calculo<'d> {
    d: &'d Dibujo,
    ix: IndiceBloques,
    // 0 sin hacer, 1 haciendose (ciclo), 2 hecha.
    estado: Vec<u8>,
    cajas: Vec<Caja>,
    /// La de cada entidad de cada bloque (vacio si no se guardan).
    entidades: Vec<Vec<Option<Caja>>>,
    guardar: bool,
    max: u8,
}

fn caja_de_puntos(p: &[P2]) -> Option<Caja> {
    let mut c = Caja::VACIA;
    for q in p {
        c.sumar(*q);
    }
    c.si_tiene()
}

impl<'d> Calculo<'d> {
    fn nuevo(d: &'d Dibujo, max: u8, guardar: bool) -> Calculo<'d> {
        let n = d.bloques.len();
        Calculo {
            d,
            ix: IndiceBloques::nuevo(d),
            estado: vec![0u8; n],
            cajas: vec![Caja::VACIA; n],
            entidades: if guardar {
                d.bloques.iter().map(|_| Vec::new()).collect()
            } else {
                Vec::new()
            },
            guardar,
            max,
        }
    }

    /// Calcula (si falta) la caja del bloque `b` y las de sus entidades.
    fn de_bloque(&mut self, b: usize, prof: u8) -> Caja {
        let d = self.d;
        match self.estado.get(b) {
            Some(2) => return self.cajas.get(b).copied().unwrap_or(Caja::VACIA),
            Some(1) | None => return Caja::VACIA,
            _ => {}
        }
        if prof > self.max {
            return Caja::VACIA;
        }
        if let Some(e) = self.estado.get_mut(b) {
            *e = 1;
        }
        let ents: &'d [Entidad] = d.bloques.get(b).map_or(&[], |x| x.entidades.as_slice());
        let mut propias: Vec<Option<Caja>> = if self.guardar {
            Vec::with_capacity(ents.len())
        } else {
            Vec::new()
        };
        let mut total = Caja::VACIA;
        for e in ents {
            let caja = match &e.forma {
                Forma::Insercion(fv) => {
                    let Insercion {
                        bloque,
                        pos,
                        escala,
                        giro,
                        normal,
                        columnas,
                        filas,
                        esp_columnas,
                        esp_filas,
                        atributos,
                    } = &**fv;
                    let (pos, escala, giro, normal) = (*pos, *escala, *giro, *normal);
                    let (nc, nf, ec, ef) = (*columnas, *filas, *esp_columnas, *esp_filas);
                    let mut c_at = Caja::VACIA;
                    for a in atributos {
                        if let Some(k) = caja_de_puntos(&puntos_de(&a.forma, 0.01)) {
                            c_at.unir(&k);
                        }
                    }
                    let mut c = Caja::VACIA;
                    if let Some(hijo) = self.ix.get(bloque) {
                        let base = d.bloques.get(hijo).map_or([0.0; 3], |x| x.base);
                        let kb = self.de_bloque(hijo, prof + 1);
                        if !kb.vacia() {
                            let m = ocs(normal)
                                .por(&Matriz::traslacion(pos))
                                .por(&Matriz::giro_z(giro))
                                .por(&Matriz::escala(escala))
                                .por(&Matriz::traslacion([-base[0], -base[1], -base[2]]));
                            c.unir(&m.caja(&kb));
                            if nc > 1 || nf > 1 {
                                // La ultima celda (las filas y columnas van en el
                                // sistema girado del INSERT).
                                let ultima = ocs(normal)
                                    .por(&Matriz::traslacion(pos))
                                    .por(&Matriz::giro_z(giro))
                                    .por(&Matriz::traslacion([
                                        (nc.max(1) - 1) as f64 * ec,
                                        (nf.max(1) - 1) as f64 * ef,
                                        0.0,
                                    ]))
                                    .por(&Matriz::escala(escala))
                                    .por(&Matriz::traslacion([-base[0], -base[1], -base[2]]));
                                c.unir(&ultima.caja(&kb));
                            }
                        }
                    }
                    c.unir(&c_at);
                    c.si_tiene()
                }
                Forma::Cota(k) => {
                    let def = k.def;
                    let mut c = match self.ix.get(&k.bloque) {
                        Some(hijo) => self.de_bloque(hijo, prof + 1),
                        None => Caja::VACIA,
                    };
                    if c.vacia() {
                        c.sumar([def[0], def[1]]);
                    }
                    c.si_tiene()
                }
                // Solidos, superficies y MESH: la planta de su caja 3D.
                Forma::Desconocida { .. } => {
                    crate::tres_d::caja_de_entidad(e).and_then(|(a, b)| {
                        let mut c = Caja::VACIA;
                        c.sumar([a[0], a[1]]);
                        c.sumar([b[0], b[1]]);
                        c.si_tiene()
                    })
                }
                f => caja_de_puntos(&puntos_de(f, 0.01)),
            };
            if self.guardar {
                propias.push(caja);
            }
            if let Some(c) = caja {
                total.unir(&c);
            }
        }
        if let Some(e) = self.estado.get_mut(b) {
            *e = 2;
        }
        if let Some(c) = self.cajas.get_mut(b) {
            *c = total;
        }
        if let Some(x) = self.entidades.get_mut(b) {
            *x = propias;
        }
        total
    }
}
