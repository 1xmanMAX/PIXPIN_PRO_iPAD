//! **Los numeros de serie**: el circulito con un 1, un 2, un 3.
//!
//! Es la herramienta de anotar una captura paso a paso, y lo unico que tiene
//! de listo es de donde saca el numero: **del mayor que haya en la escena,
//! mas uno**. No es un contador del editor, y eso importa —un contador se
//! desincroniza en cuanto se deshace, se pega o se abre otro documento—. El
//! movil hace exactamente esto (`DrawController.kt:3513-3518`), con la
//! consecuencia visible de que borrar el 2 de tres circulos deja el 4 como
//! siguiente, no el 2: los numeros ya puestos no se renumeran solos.
//!
//! El pintado del circulo y su cifra ya vive en `pintado.rs`; aqui va lo que
//! decide **cual** es el numero y **de que tamano** nace el circulo.

use crate::elemento::{Elemento, Figura};
use crate::vector::Punto2;

/// **En que va metido el numero**: el circulo de siempre, un cuadrado, un
/// rombo o un triangulo.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, serde::Serialize, serde::Deserialize)]
pub enum FormaDeSerie {
    #[default]
    Circulo,
    Cuadrado,
    Rombo,
    Triangulo,
}

impl FormaDeSerie {
    pub const TODAS: [FormaDeSerie; 4] = [
        FormaDeSerie::Circulo,
        FormaDeSerie::Cuadrado,
        FormaDeSerie::Rombo,
        FormaDeSerie::Triangulo,
    ];

    /// Como se escribe en el fichero.
    pub fn palabra(self) -> &'static str {
        match self {
            FormaDeSerie::Circulo => "circulo",
            FormaDeSerie::Cuadrado => "cuadrado",
            FormaDeSerie::Rombo => "rombo",
            FormaDeSerie::Triangulo => "triangulo",
        }
    }

    pub fn de(palabra: &str) -> FormaDeSerie {
        Self::TODAS
            .into_iter()
            .find(|f| f.palabra() == palabra)
            .unwrap_or_default()
    }

    /// El contorno alrededor de (`cx`, `cy`), cerrado; el circulo lo pinta
    /// quien llama. Todas ocupan a la vista lo que el circulo de `radio`.
    pub fn contorno(self, cx: f32, cy: f32, radio: f32) -> Option<Vec<Punto2>> {
        let p = |x: f32, y: f32| Punto2::nuevo(cx + x * radio, cy + y * radio);
        let v = match self {
            FormaDeSerie::Circulo => return None,
            FormaDeSerie::Cuadrado => vec![p(-0.9, -0.9), p(0.9, -0.9), p(0.9, 0.9), p(-0.9, 0.9)],
            FormaDeSerie::Rombo => vec![p(0.0, -1.2), p(1.2, 0.0), p(0.0, 1.2), p(-1.2, 0.0)],
            FormaDeSerie::Triangulo => vec![p(0.0, -1.2), p(1.2, 0.9), p(-1.2, 0.9)],
        };
        Some(con_las_esquinas_redondas(&v, radio * 0.34))
    }

    /// Lo que baja el numero y a cuanto se queda, en veces el radio y la
    /// letra: en el triangulo el sitio esta abajo.
    pub fn letra(self) -> (f32, f32) {
        match self {
            FormaDeSerie::Triangulo => (0.3, 0.8),
            _ => (0.0, 1.0),
        }
    }
}

/// Un poligono cerrado con cada esquina redondeada: se recorta `r` a cada lado
/// de ella (como mucho, casi medio lado) y se une con una curva.
fn con_las_esquinas_redondas(v: &[Punto2], r: f32) -> Vec<Punto2> {
    const PASOS: usize = 10;
    let n = v.len();
    let mut salida = Vec::with_capacity(n * (PASOS + 1) + 1);
    for i in 0..n {
        let (a, b, c) = (v[(i + n - 1) % n], v[i], v[(i + 1) % n]);
        let hacia = |q: Punto2| {
            let (dx, dy) = (q.x - b.x, q.y - b.y);
            let l = dx.hypot(dy).max(1e-6);
            let k = r.min(l * 0.45) / l;
            Punto2::nuevo(b.x + dx * k, b.y + dy * k)
        };
        let (p, q) = (hacia(a), hacia(c));
        for k in 0..=PASOS {
            let t = k as f32 / PASOS as f32;
            let u = 1.0 - t;
            salida.push(Punto2::nuevo(
                u * u * p.x + 2.0 * u * t * b.x + t * t * q.x,
                u * u * p.y + 2.0 * u * t * b.y + t * t * q.y,
            ));
        }
    }
    let primero = salida[0];
    salida.push(primero);
    salida
}

/// Cuanto mide el radio del circulo por cada punto de letra
/// (`SERIAL_RADIUS = 0.9`, `DrawController.kt:3459`).
pub const RADIO_POR_LETRA: f32 = 0.9;

/// El numero que le toca al siguiente.
///
/// Mira **solo lo que esta en el dibujo**: un circulo borrado no cuenta, que
/// es lo que permite deshacer el ultimo y que el siguiente vuelva a ser ese
/// mismo numero. Los borrados que quedan por debajo del mayor no cambian
/// nada, y eso tambien es del movil.
pub fn siguiente(elementos: &[Elemento]) -> u32 {
    elementos
        .iter()
        .filter(|e| !e.borrado)
        .filter_map(|e| match e.figura {
            Figura::Serie { numero } => Some(numero),
            _ => None,
        })
        .max()
        .map_or(1, |m| m.saturating_add(1))
}

/// El diametro del circulo para un tamano de letra.
pub fn diametro(tam_letra: f32) -> f32 {
    (tam_letra * RADIO_POR_LETRA * 2.0).max(1.0)
}

/// La caja de un circulo de serie **centrado** en `centro`.
///
/// Centrado y no con la esquina donde se pulsa: un numero de serie se planta
/// senalando algo, y lo que senala es el punto del dedo o del cursor, no la
/// esquina de una caja que el usuario no ve.
pub fn caja(centro: Punto2, tam_letra: f32) -> (f32, f32, f32, f32) {
    let d = diametro(tam_letra);
    (centro.x - d / 2.0, centro.y - d / 2.0, d, d)
}

/// Un numero de serie nuevo, ya con el numero que le toca.
///
/// El `id` lo pone el llamante (la escena es quien reparte identificadores);
/// aqui se deja en cero a proposito para que no haya dos sitios que los
/// inventen.
pub fn nuevo(
    elementos: &[Elemento],
    centro: Punto2,
    tam_letra: f32,
    modelo: &Elemento,
) -> Elemento {
    let (x, y, ancho, alto) = caja(centro, tam_letra);
    Elemento {
        id: 0,
        figura: Figura::Serie {
            numero: siguiente(elementos),
        },
        x,
        y,
        ancho,
        alto,
        // Del estilo activo se heredan el color y el grosor, como cualquier
        // otra figura; la caja no, que la manda el tamano de letra.
        ..modelo.clone()
    }
    .con_caja(x, y, ancho, alto)
}

/// El numero mide el radio por esto (`SERIAL_TEXT_RATIO = 1.25`).
pub const TEXTO_POR_RADIO: f32 = 1.25;

/// La letra del numero: la elegida en el panel (`fontFamily`, en los
/// extras) o, sin elegir, la del sistema en negrita, que es lo que pinta el
/// movil (`paint.reset()` deja la de Android).
pub fn familia_de(e: &Elemento) -> String {
    e.extras
        .familia
        .clone()
        .unwrap_or_else(|| "Segoe UI".to_string())
}

/// **Blanco o negro, lo que se lea sobre `fondo`** (`contrastingTextColor`
/// del movil: luminancia 0,299/0,587/0,114 y el corte en 150 de 255). Con la
/// misma transparencia que el disco.
pub fn tinta_sobre(fondo: crate::elemento::ColorRgba) -> crate::elemento::ColorRgba {
    let luz = 0.299 * fondo.r + 0.587 * fondo.g + 0.114 * fondo.b;
    let v = if luz > 150.0 / 255.0 { 0.0 } else { 1.0 };
    crate::elemento::ColorRgba {
        r: v,
        g: v,
        b: v,
        a: fondo.a,
    }
}
/// Pequeno ayudante: `..modelo.clone()` pisa la caja, asi que se vuelve a
/// poner. Es feo de leer en linea y por eso esta con nombre.
trait ConCaja {
    fn con_caja(self, x: f32, y: f32, ancho: f32, alto: f32) -> Self;
}

impl ConCaja for Elemento {
    fn con_caja(mut self, x: f32, y: f32, ancho: f32, alto: f32) -> Self {
        self.x = x;
        self.y = y;
        self.ancho = ancho;
        self.alto = alto;
        self
    }
}

#[cfg(test)]
mod pruebas {
    use super::*;

    fn serie(numero: u32) -> Elemento {
        Elemento {
            figura: Figura::Serie { numero },
            ..Default::default()
        }
    }

    #[test]
    fn cada_forma_va_y_vuelve_y_el_numero_cae_dentro() {
        for f in FormaDeSerie::TODAS {
            assert_eq!(FormaDeSerie::de(f.palabra()), f);
            let Some(c) = f.contorno(100.0, 100.0, 10.0) else {
                continue;
            };
            assert_eq!(c.first(), c.last());
            let (x0, x1) = c.iter().fold((f32::MAX, f32::MIN), |a, p| (a.0.min(p.x), a.1.max(p.x)));
            assert!((x0 + x1 - 200.0).abs() < 1e-3);
            let (baja, _) = f.letra();
            let (y0, y1) = c.iter().fold((f32::MAX, f32::MIN), |a, p| (a.0.min(p.y), a.1.max(p.y)));
            assert!((y0..y1).contains(&(100.0 + baja * 10.0)));
        }
        assert_eq!(FormaDeSerie::de("estrella"), FormaDeSerie::Circulo);
    }

    #[test]
    fn el_primero_es_el_uno() {
        assert_eq!(siguiente(&[]), 1);
        assert_eq!(
            siguiente(&[Elemento::default()]),
            1,
            "un dibujo sin circulos empieza por el uno"
        );
    }

    #[test]
    fn borrar_el_dos_de_tres_deja_el_cuatro_como_siguiente() {
        // El caso del movil, y es el que explica por que no hay contador:
        // los numeros ya puestos no se renumeran, asi que el siguiente sale
        // del mayor que se ve, no de cuantos hay.
        let mut es = vec![serie(1), serie(2), serie(3)];
        es[1].borrado = true;
        assert_eq!(siguiente(&es), 4);
    }

    #[test]
    fn deshacer_el_ultimo_devuelve_su_numero() {
        // Caso negativo del anterior: si `siguiente` contara los elementos en
        // vez de mirar el mayor vivo, aqui saldria un 3 y habria dos doses.
        let mut es = vec![serie(1), serie(2)];
        es[1].borrado = true;
        assert_eq!(siguiente(&es), 2);
    }

    #[test]
    fn el_circulo_nace_centrado_en_donde_se_pulsa() {
        // Si naciera con la esquina en el cursor, el numero senalaria un
        // palmo abajo y a la derecha de lo que se queria senalar.
        let (x, y, ancho, alto) = caja(Punto2::nuevo(100.0, 50.0), 20.0);
        assert_eq!(ancho, 36.0, "20 de letra por 0,9 de radio, por dos");
        assert_eq!(alto, 36.0);
        assert_eq!((x + ancho / 2.0, y + alto / 2.0), (100.0, 50.0));
    }

    #[test]
    fn un_tamano_de_letra_absurdo_no_produce_un_circulo_de_area_cero() {
        let (_, _, ancho, alto) = caja(Punto2::nuevo(0.0, 0.0), 0.0);
        assert!(ancho >= 1.0 && alto >= 1.0, "{ancho}x{alto}");
    }

    #[test]
    fn el_nuevo_hereda_el_estilo_pero_no_la_caja_del_modelo() {
        let modelo = Elemento {
            grosor: 7.0,
            x: -999.0,
            ancho: 1.0,
            ..Default::default()
        };
        let e = nuevo(&[serie(5)], Punto2::nuevo(10.0, 10.0), 10.0, &modelo);
        assert_eq!(e.figura, Figura::Serie { numero: 6 });
        assert_eq!(e.grosor, 7.0, "el estilo activo se hereda");
        assert_eq!(e.ancho, 18.0, "la caja la manda el tamano de letra");
        assert_eq!(e.x, 1.0);
        assert_eq!(e.id, 0, "los identificadores los reparte la escena");
    }

    #[test]
    fn sobre_un_disco_oscuro_el_numero_va_en_blanco_y_sobre_uno_claro_en_negro() {
        use crate::elemento::ColorRgba;
        let negro = tinta_sobre(ColorRgba::opaco(0.12, 0.12, 0.12));
        assert_eq!((negro.r, negro.g, negro.b), (1.0, 1.0, 1.0));
        // Caso negativo: sobre amarillo un numero blanco no se leeria.
        let amarillo = tinta_sobre(ColorRgba::opaco(1.0, 0.85, 0.0));
        assert_eq!((amarillo.r, amarillo.g, amarillo.b), (0.0, 0.0, 0.0));
        // Con la transparencia del disco.
        let medio = tinta_sobre(ColorRgba {
            a: 0.5,
            ..ColorRgba::opaco(0.0, 0.0, 0.0)
        });
        assert_eq!(medio.a, 0.5);
    }

    #[test]
    fn el_numero_va_en_la_letra_elegida_y_sin_elegir_en_la_del_sistema() {
        let mut e = serie(1);
        assert_eq!(familia_de(&e), "Segoe UI");
        e.extras.familia = Some("Caveat".into());
        assert_eq!(familia_de(&e), "Caveat");
    }
}
