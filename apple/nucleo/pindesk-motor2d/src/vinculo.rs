//! **Los vinculos**: dos zonas que no se ven y llevan la una a la otra.
//!
//! Cada zona es un rectangulo **transparente** del dibujo con un `enlace`
//! propio ([`Vinculo::a_texto`]): viaja, se guarda, se mueve y se deshace
//! como cualquier elemento, y una version que no los conoce no pinta nada.
//! Las dos de un vinculo comparten `par`; pueden estar en dibujos distintos
//! (dos hojas de un PDF).
//!
//! - **De ida**: se toca la zona de salida ([`Lado::Salida`]) y se va a la
//!   de llegada; en la de llegada no pasa nada.
//! - **De ida y vuelta**: cada una lleva a la otra.
//!
//! Al exportar salen como enlaces: en el SVG y en la pagina web, los de
//! [`en_svg`]; en el PDF los pone quien lo escribe con [`zonas`].

use crate::elemento::{ColorRgba, Elemento, Figura};
use crate::escena::Escena;
use crate::exportar_svg::num;
use crate::vector::Punto2;

/// Lo que distingue el enlace de un vinculo del de una zona mandada al chat.
pub const PREFIJO: &str = "pindesk-vinculo:";

/// El aire alrededor de un elemento tocado: su zona lo cubre entero.
pub const AIRE: f32 = 6.0;

/// Cual de las dos zonas.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Lado {
    Salida,
    Llegada,
}

/// Lo que dice el enlace de una zona.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Vinculo {
    /// El nombre del par: letras, numeros y guiones.
    pub par: String,
    pub lado: Lado,
    /// De ida y vuelta.
    pub vuelta: bool,
}

/// Una zona puesta en un dibujo.
#[derive(Debug, Clone, PartialEq)]
pub struct Zona {
    pub id: u64,
    pub vinculo: Vinculo,
    /// `(x0, y0, x1, y1)`.
    pub caja: (f32, f32, f32, f32),
}

fn par_valido(p: &str) -> bool {
    !p.is_empty() && p.len() <= 64 && p.chars().all(|c| c.is_ascii_alphanumeric() || c == '-')
}

impl Vinculo {
    /// `pindesk-vinculo:<par>:<a|b>:<1|2>` (a, la salida; 2, ida y vuelta).
    pub fn a_texto(&self) -> String {
        format!(
            "{PREFIJO}{}:{}:{}",
            self.par,
            if self.lado == Lado::Salida { 'a' } else { 'b' },
            if self.vuelta { 2 } else { 1 }
        )
    }

    /// `None` si no es un vinculo, o no se entiende.
    pub fn de_texto(t: &str) -> Option<Self> {
        let mut p = t.strip_prefix(PREFIJO)?.split(':');
        let par = p.next().filter(|p| par_valido(p))?.to_string();
        let lado = match p.next()? {
            "a" => Lado::Salida,
            "b" => Lado::Llegada,
            _ => return None,
        };
        let vuelta = p.next()? == "2";
        Some(Self { par, lado, vuelta })
    }

    /// Si tocandola se va a la otra.
    pub fn sale(&self) -> bool {
        self.vuelta || self.lado == Lado::Salida
    }

    /// Su nombre y el de la otra (`<par>-a`, `<par>-b`).
    pub fn nombres(&self) -> (String, String) {
        let (a, b) = (format!("{}-a", self.par), format!("{}-b", self.par));
        if self.lado == Lado::Salida { (a, b) } else { (b, a) }
    }
}

/// El vinculo de un elemento, si es una de sus zonas.
pub fn de(e: &Elemento) -> Option<Vinculo> {
    Vinculo::de_texto(e.enlace.as_deref()?)
}

/// Si el elemento es la zona de un vinculo.
pub fn es_zona(e: &Elemento) -> bool {
    e.enlace.as_deref().is_some_and(|t| t.starts_with(PREFIJO))
}

/// Las zonas puestas en la escena.
pub fn zonas(escena: &Escena) -> Vec<Zona> {
    escena.elementos.iter().filter(|e| !e.borrado).filter_map(|e| Some(Zona { id: e.id, vinculo: de(e)?, caja: e.caja() })).collect()
}

/// **La zona bajo `p`**: la mas pequena de las que lo cubren, que es la que
/// se queria tocar. Con `solo_las_que_salen`, sin las de llegada.
pub fn bajo(escena: &Escena, p: Punto2, solo_las_que_salen: bool) -> Option<Zona> {
    let area = |z: &Zona| (z.caja.2 - z.caja.0) * (z.caja.3 - z.caja.1);
    zonas(escena)
        .into_iter()
        .filter(|z| !solo_las_que_salen || z.vinculo.sale())
        .filter(|z| p.x >= z.caja.0 && p.x <= z.caja.2 && p.y >= z.caja.1 && p.y <= z.caja.3)
        .min_by(|a, b| area(a).total_cmp(&area(b)))
}

/// **El elemento bajo `p`** que se puede vincular y la caja de su zona. Ni
/// otra zona ni un marco.
pub fn elemento_bajo(escena: &Escena, p: Punto2) -> Option<(u64, (f32, f32, f32, f32))> {
    let sin_zonas: Vec<Elemento> = escena
        .elementos
        .iter()
        .filter(|e| !e.borrado && !es_zona(e) && !matches!(e.figura, Figura::Marco { .. }))
        .cloned()
        .collect();
    let id = crate::impacto::elemento_en(&sin_zonas, p)?;
    let (x0, y0, x1, y1) = escena.buscar(id)?.caja();
    Some((id, (x0 - AIRE, y0 - AIRE, x1 + AIRE, y1 + AIRE)))
}

/// **Pone una zona.** Con `elemento`, se agrupa con el para que lo siga al
/// moverlo. Sin paso de deshacer: lo abre quien llama.
pub fn poner(escena: &mut Escena, v: &Vinculo, caja: (f32, f32, f32, f32), elemento: Option<u64>) -> u64 {
    let mut grupos = Vec::new();
    if let Some(id) = elemento.filter(|id| escena.buscar(*id).is_some()) {
        if escena.buscar(id).is_some_and(|e| e.grupos.is_empty()) {
            escena.apuntar_edicion(id);
            if let Some(e) = escena.buscar_mut(id) {
                e.grupos.push(format!("vinculo-{}", v.nombres().0));
            }
        }
        grupos = escena.buscar(id).map(|e| e.grupos.clone()).unwrap_or_default();
    }
    escena.anadir(Elemento {
        figura: Figura::Rectangulo,
        x: caja.0,
        y: caja.1,
        ancho: caja.2 - caja.0,
        alto: caja.3 - caja.1,
        trazo: ColorRgba { r: 0.0, g: 0.0, b: 0.0, a: 0.0 },
        relleno: None,
        grosor: 1.0,
        rugosidad: 0.0,
        enlace: Some(v.a_texto()),
        grupos,
        ..Default::default()
    })
}

/// Cambia las zonas del vinculo `par` de esta escena (`como` recibe lo que
/// dicen y da lo nuevo). Un paso de deshacer. `false` si no habia ninguna.
pub fn cambiar(escena: &mut Escena, par: &str, como: impl Fn(Vinculo) -> Vinculo) -> bool {
    let suyas: Vec<Zona> = zonas(escena).into_iter().filter(|z| z.vinculo.par == par).collect();
    if suyas.is_empty() {
        return false;
    }
    escena.abrir_paso();
    for z in suyas {
        escena.apuntar_edicion(z.id);
        let texto = como(z.vinculo).a_texto();
        if let Some(e) = escena.buscar_mut(z.id) {
            e.enlace = Some(texto);
        }
    }
    escena.cerrar_paso();
    true
}

/// Quita las zonas del vinculo `par` de esta escena, en un paso.
pub fn quitar(escena: &mut Escena, par: &str) -> bool {
    let suyas: Vec<u64> = zonas(escena).iter().filter(|z| z.vinculo.par == par).map(|z| z.id).collect();
    if suyas.is_empty() {
        return false;
    }
    escena.abrir_paso();
    for id in suyas {
        escena.borrar_apuntando(id);
    }
    escena.cerrar_paso();
    true
}

/// **Una zona como enlace de SVG**: un recuadro que no se ve y lleva a la
/// otra. El guion de la pagina web las reconoce por `data-pv` (quien es) y
/// `data-va` (adonde lleva).
pub fn en_svg(z: &Zona) -> String {
    let (yo, otra) = z.vinculo.nombres();
    let (x0, y0, x1, y1) = z.caja;
    let recuadro = format!(
        "<rect id=\"pv-{yo}\" data-pv=\"{yo}\" x=\"{}\" y=\"{}\" width=\"{}\" height=\"{}\" rx=\"6\" fill=\"#ffd400\" fill-opacity=\"0\"{}/>",
        num(x0),
        num(y0),
        num(x1 - x0),
        num(y1 - y0),
        if z.vinculo.sale() { " pointer-events=\"all\"" } else { "" }
    );
    if z.vinculo.sale() {
        format!("<a href=\"#pv-{otra}\" data-va=\"{otra}\" style=\"cursor:pointer\">{recuadro}</a>")
    } else {
        recuadro
    }
}

/// El SVG de una hoja con los enlaces de las zonas que caen en `caja`,
/// encima de todo.
pub fn con_enlaces(svg: String, escena: &Escena, caja: (f32, f32, f32, f32)) -> String {
    let dentro: Vec<Zona> = zonas(escena)
        .into_iter()
        .filter(|z| z.caja.0 < caja.2 && z.caja.2 > caja.0 && z.caja.1 < caja.3 && z.caja.3 > caja.1)
        .collect();
    let (false, Some(fin)) = (dentro.is_empty(), svg.rfind("</svg>")) else {
        return svg;
    };
    let mut s = String::with_capacity(svg.len() + dentro.len() * 260);
    s.push_str(&svg[..fin]);
    s.push_str("<g class=\"vinculos\">");
    for z in &dentro {
        s.push_str(&en_svg(z));
    }
    s.push_str("</g>\n");
    s.push_str(&svg[fin..]);
    s
}

#[cfg(test)]
mod pruebas {
    use super::*;

    fn v(lado: Lado, vuelta: bool) -> Vinculo {
        Vinculo { par: "k1".into(), lado, vuelta }
    }

    #[test]
    fn el_enlace_se_lee_como_se_escribe() {
        for lado in [Lado::Salida, Lado::Llegada] {
            for vuelta in [false, true] {
                let x = v(lado, vuelta);
                assert_eq!(Vinculo::de_texto(&x.a_texto()), Some(x));
            }
        }
        for malo in ["foto-1", "pindesk-vinculo:", "pindesk-vinculo:a\"b:a:1", "pindesk-vinculo:k:c:1", "pindesk-vinculo:k"] {
            assert_eq!(Vinculo::de_texto(malo), None, "{malo}");
        }
    }

    #[test]
    fn de_ida_solo_sale_la_salida_y_de_ida_y_vuelta_las_dos() {
        assert!(v(Lado::Salida, false).sale() && !v(Lado::Llegada, false).sale());
        assert!(v(Lado::Salida, true).sale() && v(Lado::Llegada, true).sale());
        let mut e = Escena::nueva();
        poner(&mut e, &v(Lado::Salida, false), (0.0, 0.0, 50.0, 50.0), None);
        poner(&mut e, &v(Lado::Llegada, false), (200.0, 0.0, 250.0, 50.0), None);
        let svg = con_enlaces("<svg></svg>".into(), &e, (0.0, 0.0, 300.0, 300.0));
        assert_eq!(svg.matches("<a href").count(), 1);
        assert!(svg.contains("href=\"#pv-k1-b\"") && svg.contains("id=\"pv-k1-b\""));
        assert!(svg.ends_with("</g>\n</svg>"));
        assert!(bajo(&e, Punto2::nuevo(210.0, 10.0), true).is_none());
        assert!(cambiar(&mut e, "k1", |x| Vinculo { vuelta: true, ..x }));
        assert!(bajo(&e, Punto2::nuevo(210.0, 10.0), true).is_some());
        assert!(e.deshacer());
        assert!(bajo(&e, Punto2::nuevo(210.0, 10.0), true).is_none());
    }

    #[test]
    fn la_zona_no_se_ve_ni_saca_el_icono_de_enlace_y_sobrevive_al_fichero() {
        let mut e = Escena::nueva();
        poner(&mut e, &v(Lado::Salida, true), (10.0, 20.0, 60.0, 90.0), None);
        let z = zonas(&e);
        assert_eq!(z[0].caja, (10.0, 20.0, 60.0, 90.0));
        assert_eq!(crate::zona::icono_de_enlace(&e.elementos[0]), None);
        let l = crate::excalidraw::con_escena(&crate::excalidraw::Lienzo::vacio(), &e);
        let otra = crate::excalidraw::a_escena(&crate::excalidraw::leer(&crate::excalidraw::escribir(&l)).unwrap());
        assert_eq!(zonas(&otra)[0].vinculo, z[0].vinculo);
        assert_eq!(otra.elementos[0].trazo.a, 0.0, "sigue sin verse");
    }

    #[test]
    fn la_zona_de_un_elemento_va_en_su_grupo_y_quitarla_lo_deja() {
        let mut e = Escena::nueva();
        let id = e.anadir(Elemento { figura: Figura::Elipse, ancho: 40.0, alto: 40.0, relleno: Some(ColorRgba::opaco(1.0, 0.0, 0.0)), ..Default::default() });
        let (tocado, caja) = elemento_bajo(&e, Punto2::nuevo(20.0, 20.0)).unwrap();
        assert_eq!((tocado, caja), (id, (-AIRE, -AIRE, 40.0 + AIRE, 40.0 + AIRE)));
        e.abrir_paso();
        poner(&mut e, &v(Lado::Salida, false), caja, Some(id));
        e.cerrar_paso();
        let g = e.buscar(id).unwrap().grupos.clone();
        assert_eq!(g.len(), 1);
        assert_eq!(e.elementos.last().unwrap().grupos, g);
        // Con la zona encima, se sigue tocando el elemento.
        assert_eq!(elemento_bajo(&e, Punto2::nuevo(20.0, 20.0)).unwrap().0, id);
        assert!(quitar(&mut e, "k1") && !quitar(&mut e, "k1"));
        assert!(e.buscar(id).is_some_and(|x| !x.borrado));
    }
}
