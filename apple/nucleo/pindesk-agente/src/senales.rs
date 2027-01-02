//! **Señalar mientras habla** (el usuario, 2-ene-2027: «como un compañero que
//! te ayuda a estudiar… que mueva el mouse y me diga: esta de acá, esta»).
//!
//! El agente tiene su puntero en la pantalla del usuario. Lo mueve con marcas
//! metidas en lo que dice, justo delante de la frase que habla de eso:
//! `{{caja 120,340,200,60}}` (en pixeles de la imagen que mira) o
//! `{{subraya "a² + b² = c²"}}` (un texto tal como esta escrito). Aqui se
//! sacan del texto segun llega; la app mueve el puntero cuando dice la frase.
//! Nada de esto se guarda: dura lo que tarda en decirlo.

/// Como señala.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Gesto {
    /// Solo el puntero.
    Punto,
    /// Un recuadro alrededor.
    Caja,
    Circulo,
    Resalta,
    Subraya,
    /// Una raya de un punto a otro (a lo largo de una barra, de una cota).
    Linea,
    Flecha,
    /// Una llave al lado, que abarca un grupo.
    Llave,
    /// Lo demas de la pantalla se oscurece.
    Foco,
    /// Un numero: «1», «2»… en el orden en que lo explica.
    Numero,
    /// Se aparta.
    Nada,
}

#[derive(Debug, Clone, PartialEq)]
pub enum Donde {
    /// `x, y, ancho, alto` en pixeles de la imagen que mira.
    Caja([f64; 4]),
    /// De `x1, y1` a `x2, y2`.
    Linea([f64; 4]),
    Texto(String),
    Nada,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Senal {
    pub gesto: Gesto,
    pub donde: Donde,
}

#[derive(Debug, Clone, PartialEq)]
pub enum Trozo {
    Texto(String),
    Senal(Senal),
}

/// Lo mas largo que puede ser una marca: si no cierra, era texto.
const LARGO: usize = 240;

fn leer(dentro: &str) -> Option<Senal> {
    let t = dentro.trim();
    let (palabra, resto) = t.split_once(|c: char| c.is_whitespace() || c == ':').unwrap_or((t, ""));
    let gesto = match crate::texto::llano(palabra).as_str() {
        "punto" | "aqui" | "point" => Gesto::Punto,
        "caja" | "cuadro" | "recuadro" | "box" => Gesto::Caja,
        "circulo" | "ovalo" | "circle" | "oval" => Gesto::Circulo,
        "resalta" | "resaltar" | "resaltador" | "highlight" => Gesto::Resalta,
        "subraya" | "subrayar" | "underline" => Gesto::Subraya,
        "linea" | "raya" | "line" => Gesto::Linea,
        "flecha" | "arrow" => Gesto::Flecha,
        "llave" | "grupo" | "bracket" => Gesto::Llave,
        "foco" | "spotlight" => Gesto::Foco,
        "numero" | "number" => Gesto::Numero,
        "nada" | "quita" | "none" => return Some(Senal { gesto: Gesto::Nada, donde: Donde::Nada }),
        _ => return None,
    };
    let resto = resto.trim();
    let sin = resto.trim_matches(['"', '«', '»', '“', '”', '\'']).trim();
    if sin.len() < resto.len() {
        return (!sin.is_empty()).then(|| Senal { gesto, donde: Donde::Texto(sin.to_string()) });
    }
    let n: Vec<f64> = resto
        .split(|c: char| c == ',' || c == ';' || c.is_whitespace())
        .filter(|s| !s.is_empty())
        .map(|s| s.parse::<f64>().ok().filter(|v| v.is_finite()))
        .collect::<Option<_>>()?;
    if matches!(gesto, Gesto::Linea | Gesto::Flecha) {
        return <[f64; 4]>::try_from(n).ok().map(|l| Senal { gesto, donde: Donde::Linea(l) });
    }
    let caja = match n.as_slice() {
        [x, y] => [*x, *y, 0.0, 0.0],
        [x, y, w, h] => [*x, *y, w.max(0.0), h.max(0.0)],
        _ => return None,
    };
    Some(Senal { gesto, donde: Donde::Caja(caja) })
}

/// **Las marcas, aparte**, segun llega el texto.
#[derive(Debug, Default)]
pub struct Filtro {
    resto: String,
}

impl Filtro {
    pub fn dar(&mut self, t: &str) -> Vec<Trozo> {
        self.resto.push_str(t);
        self.sacar(false)
    }

    /// Lo que quedaba a medias.
    pub fn acabar(&mut self) -> Vec<Trozo> {
        self.sacar(true)
    }

    fn sacar(&mut self, fin: bool) -> Vec<Trozo> {
        let mut v: Vec<Trozo> = Vec::new();
        let mut texto = String::new();
        loop {
            let Some(i) = self.resto.find("{{") else {
                // Una llave suelta al final puede ser media marca.
                let n = if !fin && self.resto.ends_with('{') { self.resto.len() - 1 } else { self.resto.len() };
                texto.extend(self.resto.drain(..n));
                break;
            };
            texto.extend(self.resto.drain(..i));
            let cierra = self.resto.find("}}");
            match cierra.filter(|j| *j <= LARGO).map(|j| (j, leer(&self.resto[2..j]))) {
                Some((j, Some(s))) => {
                    self.resto.drain(..j + 2);
                    if !texto.is_empty() {
                        v.push(Trozo::Texto(std::mem::take(&mut texto)));
                    }
                    v.push(Trozo::Senal(s));
                }
                None if cierra.is_none() && !fin && self.resto.len() <= LARGO => break,
                // No era una marca.
                _ => texto.extend(self.resto.drain(..2)),
            }
        }
        if !texto.is_empty() {
            v.push(Trozo::Texto(texto));
        }
        v
    }
}

/// `t` sin las marcas, para leerlo o guardarlo.
pub fn sin_senales(t: &str) -> String {
    if !t.contains("{{") {
        return t.to_string();
    }
    let mut f = Filtro::default();
    let mut v = f.dar(t);
    v.extend(f.acabar());
    let s: String = v.into_iter().filter_map(|x| if let Trozo::Texto(t) = x { Some(t) } else { None }).collect();
    s.replace("  ", " ").trim().to_string()
}

/// **Como se señala**, para las instrucciones de la conversacion hablada.
pub const REGLAS: &str = "- Tienes tu propio puntero en su pantalla (él ve una flecha con tu nombre), como un compañero que estudia a su lado. Cuando digas cuál es, dónde está o expliques algo que se ve, SEÑÁLALO mientras lo dices: escribe la marca justo delante de la frase que habla de eso. Él no ve ni oye la marca, solo el puntero moviéndose.\n\
  {{resalta x,y,ancho,alto}} rotulador semitransparente: un número, una ecuación, unas palabras · {{caja x,y,ancho,alto}} recuadro: una celda, un bloque, una pieza · {{circulo x,y,ancho,alto}} óvalo: un punto, un pico, un símbolo, un cruce · {{subraya x,y,ancho,alto}} · {{linea x1,y1,x2,y2}} a lo largo de una barra, un eje, una cota o una pendiente · {{flecha x1,y1,x2,y2}} de una cosa a otra, o hacia dónde va una fuerza o un flujo · {{llave x,y,ancho,alto}} abarca un grupo · {{foco x,y,ancho,alto}} oscurece todo lo demás: una figura entera · {{numero x,y}} pone 1, 2, 3… en los pasos de un proceso · {{punto x,y}} solo apunta. Todo en píxeles de la última imagen que te llegó (0,0 arriba a la izquierda). Si lo que señalas está escrito, mejor con su texto exacto y corto: {{subraya \"plazo de doce meses\"}}, aunque esté en otra página (se va a ella). {{nada}} lo aparta.\n\
  Ejemplo, «¿cuál es la de Pitágoras?»: «{{caja 210,480,260,70}} Es esta de acá: el cuadrado de la hipotenusa es la suma de los otros dos.»\n\
  Al explicar un diagrama o una figura, recórrela por partes: una marca y una frase corta por cada parte, en el orden en que se entiende. Elige la marca que mejor va con cada cosa y varíalas; no todo son recuadros. La caja, justa y con lo que señalas EN EL CENTRO: calcula primero su centro y luego su tamaño (la app la termina de ajustar y la inclina sola si está en diagonal). Si no has visto la pantalla y hace falta para saber dónde está, ver_pantalla primero.\n\
  Esto es temporal. Solo si pide dejarlo marcado («resáltalo», «márcalo en el PDF», «enciérralo»), usa marcar_en_imagen o anotar_documento, que sí se guardan.\n";

#[cfg(test)]
mod pruebas {
    use super::*;

    #[test]
    fn las_marcas_salen_del_texto_aunque_lleguen_a_trozos() {
        let t = "Mira. {{caja 210, 480,260,70}} Es esta: {{subraya \"a + b\"}}la suma. {{punto 3 4}}Fin{{nada}}";
        let mut entero = Filtro::default();
        let mut a = entero.dar(t);
        a.extend(entero.acabar());
        assert_eq!(a[1], Trozo::Senal(Senal { gesto: Gesto::Caja, donde: Donde::Caja([210.0, 480.0, 260.0, 70.0]) }));
        assert!(a.contains(&Trozo::Senal(Senal { gesto: Gesto::Subraya, donde: Donde::Texto("a + b".into()) })));
        assert!(a.contains(&Trozo::Senal(Senal { gesto: Gesto::Punto, donde: Donde::Caja([3.0, 4.0, 0.0, 0.0]) })));
        // Letra a letra, lo mismo.
        let mut f = Filtro::default();
        let mut b: Vec<Trozo> = t.chars().flat_map(|c| f.dar(&c.to_string())).collect();
        b.extend(f.acabar());
        let senales = |v: &[Trozo]| v.iter().filter(|x| matches!(x, Trozo::Senal(_))).cloned().collect::<Vec<_>>();
        let texto = |v: &[Trozo]| v.iter().filter_map(|x| if let Trozo::Texto(t) = x { Some(t.as_str()) } else { None }).collect::<String>();
        assert_eq!(senales(&a), senales(&b));
        assert_eq!(texto(&a), texto(&b));
        assert_eq!(sin_senales(t), "Mira. Es esta: la suma. Fin");
    }

    #[test]
    fn cada_marca_con_lo_suyo() {
        let una = |t: &str| match Filtro::default().dar(t).into_iter().next() {
            Some(Trozo::Senal(s)) => Some(s),
            _ => None,
        };
        assert_eq!(una("{{linea 300,200,100,50}}"), Some(Senal { gesto: Gesto::Linea, donde: Donde::Linea([300.0, 200.0, 100.0, 50.0]) }));
        assert_eq!(una("{{flecha 1,2,3,4}}").unwrap().gesto, Gesto::Flecha);
        assert_eq!(una("{{óvalo 1,2,3,4}}").unwrap().gesto, Gesto::Circulo);
        assert_eq!(una("{{numero 5,6}}").unwrap().donde, Donde::Caja([5.0, 6.0, 0.0, 0.0]));
        assert_eq!(una("{{foco 1,2,3,4}}").unwrap().gesto, Gesto::Foco);
        assert!(una("{{linea 1,2}}").is_none());
    }

    #[test]
    fn sabe_cuando_piden_un_dibujo() {
        use crate::planificador::pide_dibujo;
        for t in ["Dibuja un pingüino", "¿me dibujas una casa aquí?", "Hazme un esquema de la fotosíntesis", "draw a cat, please"] {
            assert!(pide_dibujo(t), "{t}");
        }
        for t in ["¿qué significa este dibujo?", "explícame el dibujo de la página 3", "resalta lo importante"] {
            assert!(!pide_dibujo(t), "{t}");
        }
    }

    #[test]
    fn lo_que_no_es_una_marca_se_queda() {
        for t in ["\\frac{{a}}{b}", "{{caja}}", "{{caja mucho}}", "un {{ suelto", "{", "{{\"\"}}"] {
            assert_eq!(sin_senales(t), t);
        }
    }
}
