//! **La leyenda de los codigos de campo** (Android 0.255 y 0.256,
//! `LeyendaDeCodigos.kt`): cada codigo (`EST`, `M6`, `BORDE`...) con su
//! color, su simbolo y cuantos puntos lo llevan.
//!
//! El codigo de un punto es la primera palabra de su descripcion, en
//! mayusculas; las cifras del final se quitan si queda una palabra
//! (`BORDE1` y `BORDE2` son `BORDE`; `M6` se queda `M6`). Los colores se
//! reparten por orden, del codigo mas usado al menos (a igualdad, el que
//! sale antes en el archivo): los primeros llevan colores distintos y solo
//! se repiten pasada la paleta. Que es cada codigo (su papel, su simbolo, un
//! color fijo, si une los puntos) lo dicen las reglas (`reglas`).

use std::collections::HashMap;

use crate::papel::Papel;
use crate::puntos::Punto;
use crate::reglas::{self, Estilo, Juego};

/// Los colores de la paleta del plano.
pub const COLORES: usize = 8;

/// Un codigo: su clave, como viene escrito (los distintos, hasta tres),
/// cuantos, su color de la paleta (0..[`COLORES`]) y su estilo (el de las
/// reglas; con [`Estilo::color`], ese color manda sobre el de la paleta).
#[derive(Debug, Clone, PartialEq)]
pub struct Entrada {
    pub clave: String,
    pub escritos: Vec<String>,
    pub cuantos: usize,
    pub color: usize,
    pub papel: Papel,
    pub estilo: Estilo,
}

/// La leyenda: las entradas (de mas a menos puntos) y las reglas.
#[derive(Clone)]
pub struct Leyenda {
    pub entradas: Vec<Entrada>,
    pub juego: Juego,
    /// Donde esta cada clave en `entradas` (nov-2026, rendimiento: el plano
    /// buscaba la entrada de cada punto recorriendolas todas).
    indice: HashMap<String, usize>,
}

impl Leyenda {
    pub fn de(&self, p: &Punto) -> Option<&Entrada> {
        self.de_clave(&clave(&p.descripcion))
    }

    /// La entrada de la clave `k` (la de una linea por codigo), o `None`.
    pub fn de_clave(&self, k: &str) -> Option<&Entrada> {
        self.posicion(k).map(|i| &self.entradas[i])
    }

    /// Donde esta la clave `k` en [`Leyenda::entradas`].
    pub fn posicion(&self, k: &str) -> Option<usize> {
        self.indice.get(k).copied()
    }

    /// El color de la paleta de `p`.
    pub fn color(&self, p: &Punto) -> usize {
        self.de(p).map_or(0, |e| e.color)
    }

    /// El estilo de `p` segun las reglas (su papel lo decide cada punto).
    pub fn estilo(&self, p: &Punto) -> Estilo {
        self.juego.estilo(&clave(&p.descripcion), p)
    }
}

/// La primera palabra de una descripcion (por espacios, comas, puntos y
/// coma o tabuladores).
pub fn primera_palabra(descripcion: &str) -> Option<&str> {
    descripcion
        .trim()
        .split([' ', ',', ';', '\t'])
        .find(|w| !w.trim().is_empty())
}

/// La clave del codigo de una descripcion: su primera palabra, en
/// mayusculas, sin las cifras del final si queda una palabra.
pub fn clave(descripcion: &str) -> String {
    let primera = primera_palabra(descripcion).unwrap_or("").to_uppercase();
    let sin_cifras = primera.trim_end_matches(|c: char| c.is_ascii_digit() || "-_.".contains(c));
    if sin_cifras.chars().filter(|c| c.is_alphabetic()).count() >= 2 {
        sin_cifras.to_string()
    } else {
        primera
    }
}

/// **La leyenda de `puntos`** con las reglas `juego`.
pub fn de(puntos: &[Punto], juego: &Juego) -> Leyenda {
    struct Grupo {
        clave: String,
        primero: usize,
        cuantos: usize,
        escritos: Vec<String>,
    }
    let mut grupos: Vec<Grupo> = Vec::new();
    // La clave de cada grupo (antes se buscaba recorriendo los grupos por
    // cada punto).
    let mut donde: HashMap<String, usize> = HashMap::new();
    for (i, p) in puntos.iter().enumerate() {
        let k = clave(&p.descripcion);
        let pos = match donde.get(&k) {
            Some(&pos) => pos,
            None => {
                donde.insert(k.clone(), grupos.len());
                grupos.push(Grupo {
                    clave: k,
                    primero: i,
                    cuantos: 0,
                    escritos: Vec::new(),
                });
                grupos.len() - 1
            }
        };
        let g = &mut grupos[pos];
        g.cuantos += 1;
        let escrito = primera_palabra(&p.descripcion).unwrap_or("").to_string();
        if !escrito.is_empty() && g.escritos.len() < 3 && !g.escritos.contains(&escrito) {
            g.escritos.push(escrito);
        }
    }
    let con_vacio = grupos.iter().any(|g| g.clave.is_empty());
    grupos.sort_by(|a, b| b.cuantos.cmp(&a.cuantos).then(a.primero.cmp(&b.primero)));
    // Sin codigo lleva siempre el primer color y no gasta uno de los demas.
    let mut siguiente = 0;
    let entradas: Vec<Entrada> = grupos
        .into_iter()
        .map(|g| {
            let (color, estilo) = if g.clave.is_empty() {
                (0, Estilo::de_papel(Papel::Otro))
            } else {
                let c = (siguiente + usize::from(con_vacio)) % COLORES;
                siguiente += 1;
                (c, juego.estilo(&g.clave, &puntos[g.primero]))
            };
            Entrada {
                clave: g.clave,
                escritos: g.escritos,
                cuantos: g.cuantos,
                color,
                papel: estilo.papel,
                estilo,
            }
        })
        .collect();
    let indice = entradas
        .iter()
        .enumerate()
        .map(|(i, e)| (e.clave.clone(), i))
        .collect();
    Leyenda {
        entradas,
        juego: juego.clone(),
        indice,
    }
}

/// La leyenda con las reglas de siempre.
pub fn predeterminada(puntos: &[Punto]) -> Leyenda {
    de(puntos, &reglas::predeterminadas())
}

#[cfg(test)]
mod pruebas {
    //! `PlanoDeLosPuntosTest.kt` (la leyenda) y `ReglasDeVeredaTest.kt`.
    use super::*;
    use crate::puntos::leer;
    use crate::reglas::{Simbolo, Tipo};

    #[test]
    fn cada_codigo_con_su_color_distinto_su_simbolo_y_cuantos() {
        let ps = leer(
            "01,EST,0.000,0.000,0.000\n02,EST,0.000,5.000,0.000\n7,M6,2.440,5.048,0.131\n8,M6,2.500,5.100,0.140\n\
             9,M6,2.600,5.200,0.150\n20,BORDE1,1.000,1.000,0.000\n21,BORDE2,1.500,1.000,0.000\n30,BS,9.000,9.000,0.000\n",
            None,
        )
        .puntos;
        let l = predeterminada(&ps);
        let claves: Vec<&str> = l.entradas.iter().map(|e| e.clave.as_str()).collect();
        assert_eq!(claves, ["M6", "EST", "BORDE", "BS"]);
        assert_eq!(
            l.entradas.iter().map(|e| e.cuantos).collect::<Vec<_>>(),
            [3, 2, 2, 1]
        );
        let mut colores: Vec<usize> = l.entradas.iter().map(|e| e.color).collect();
        colores.sort_unstable();
        colores.dedup();
        assert_eq!(colores.len(), 4);
        assert_eq!(l.entradas[1].papel, Papel::Estacion);
        assert_eq!(l.entradas[3].papel, Papel::Atras);
        assert_eq!(l.entradas[2].escritos, ["BORDE1", "BORDE2"]);
        assert_eq!(l.color(&ps[0]), l.color(&ps[1]));
        assert_eq!(clave("m6"), "M6");
        assert_eq!(clave("Borde, de losa"), "BORDE");
        let sin = predeterminada(
            &leer(
                "1,,1.000,1.000,0.000\n2,,2.000,2.000,0.000\n3,M6,3.000,3.000,0.000\n",
                None,
            )
            .puntos,
        );
        assert_eq!(
            sin.entradas
                .iter()
                .find(|e| e.clave.is_empty())
                .unwrap()
                .color,
            0
        );
        assert_eq!(
            sin.entradas.iter().find(|e| e.clave == "M6").unwrap().color,
            1
        );
    }

    #[test]
    fn los_desconocidos_van_en_rojo_y_las_figuras_con_su_simbolo() {
        use crate::reglas::pruebas::p;
        let ps = [
            p("1", 0.0, 0.0, Some(10.0), "EST"),
            p("2", 1.0, 0.0, Some(10.0), "ARBOL"),
            p("3", 2.0, 0.0, Some(10.0), "QQ9"),
        ];
        let j = reglas::para_archivo(&ps);
        let l = de(&ps, &j);
        assert_eq!(l.estilo(&ps[0]).simbolo, Simbolo::Triangulo);
        assert_eq!(l.estilo(&ps[1]).simbolo, Simbolo::Arbol);
        assert_eq!(l.estilo(&ps[2]).color, Some(reglas::ROJO));
        assert_eq!(j.tipo(&ps[2]), Some(Tipo::Desconocido));
    }
}
