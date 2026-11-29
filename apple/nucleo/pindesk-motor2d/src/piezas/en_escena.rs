//! **Las piezas que ya estan en un dibujo** (`PiezasEnEscena` del movil):
//! reconocerlas por su `customData`, rehacerlas con otra receta, tener las
//! insignias numeradas de 1 a n y el acta del kit al dia, y atar la flecha
//! curva a una nota o a una insignia.

use serde_json::Value;

use super::construir::{self, Medidor};
use super::{Receta, TipoDePieza};
use crate::elemento::{Atado, Elemento, Enganche, Figura, ModoEnganche, caja_de_puntos};
use crate::escena::Escena;
use crate::vector::Punto2;

/// Una pieza puesta: su grupo, el id (de la escena) de su elemento base, su
/// receta y los ids de todos los suyos, en el orden del monton.
#[derive(Debug, Clone, PartialEq)]
pub struct Puesta {
    pub grupo: String,
    pub base: u64,
    pub receta: Receta,
    pub elementos: Vec<u64>,
}

fn palabra<'a>(e: &'a Elemento, clave: &str) -> Option<&'a str> {
    e.extras.datos.as_ref()?.get(clave)?.as_str()
}

/// El tipo de pieza de `e`, si es de una. El emoji suelto (`Figura::Emoji`)
/// no lleva `datos`: es la pegatina.
pub fn tipo_de(e: &Elemento) -> Option<TipoDePieza> {
    if matches!(e.figura, Figura::Emoji { .. }) {
        return Some(TipoDePieza::Emoji);
    }
    TipoDePieza::de(palabra(e, "pindesk")?)
}

/// Que parte de su pieza es `e` (`papel`, `titulo`, `numero`…).
pub fn rol_de(e: &Elemento) -> Option<&str> {
    palabra(e, "rol")
}

/// El grupo propio de la pieza de `e`: el primero de los suyos. Una
/// pegatina suelta, sin grupo, es su propia pieza (con su id).
pub fn grupo_de(e: &Elemento) -> Option<String> {
    tipo_de(e)?;
    e.grupos
        .first()
        .cloned()
        .or_else(|| matches!(e.figura, Figura::Emoji { .. }).then(|| format!("#{}", e.id)))
}

/// La receta que lleva `e`, si es el elemento base de su pieza.
pub fn receta_de(e: &Elemento) -> Option<Receta> {
    let tipo = tipo_de(e)?;
    if let Figura::Emoji { caracter } = &e.figura {
        // El emoji no lleva receta: es su texto y su tamano.
        return Some(
            Receta::nueva(TipoDePieza::Emoji, Default::default())
                .con("emoji", caracter.clone())
                .con_n("tamano", (e.alto * 0.8) as f64),
        );
    }
    let pieza = e.extras.datos.as_ref()?.get("pieza")?.as_object()?;
    Some(Receta::de_json(tipo, pieza))
}

/// Las piezas visibles de la escena, en el orden del monton.
pub fn piezas(escena: &Escena) -> Vec<Puesta> {
    let mut grupos: Vec<(String, Vec<u64>)> = Vec::new();
    for e in escena.visibles() {
        let Some(g) = grupo_de(e) else { continue };
        match grupos.iter_mut().find(|(gg, _)| *gg == g) {
            Some((_, v)) => v.push(e.id),
            None => grupos.push((g, vec![e.id])),
        }
    }
    grupos
        .into_iter()
        .filter_map(|(grupo, ids)| {
            ids.iter().find_map(|id| {
                let e = escena.buscar(*id)?;
                let receta = receta_de(e)?;
                Some(Puesta {
                    grupo: grupo.clone(),
                    base: *id,
                    receta,
                    elementos: ids.clone(),
                })
            })
        })
        .collect()
}

/// Si hay alguna pieza en la escena (sin piezas, todo esto sale enseguida).
pub fn hay_piezas(escena: &Escena) -> bool {
    escena.visibles().any(|e| e.extras.datos.is_some())
}

/// La pieza a la que pertenece el elemento `id`.
pub fn pieza_de(escena: &Escena, id: u64) -> Option<Puesta> {
    let g = grupo_de(escena.buscar(id)?)?;
    piezas(escena).into_iter().find(|p| p.grupo == g)
}

/// La pieza marcada, si lo marcado es una sola (entera o en parte).
pub fn marcada(escena: &Escena, marcados: &[u64]) -> Option<Puesta> {
    let mut grupo: Option<String> = None;
    for id in marcados {
        let e = escena.buscar(*id).filter(|e| !e.borrado)?;
        let g = grupo_de(e)?;
        match &grupo {
            Some(ya) if *ya != g => return None,
            _ => grupo = Some(g),
        }
    }
    let g = grupo?;
    piezas(escena).into_iter().find(|p| p.grupo == g)
}

/// La caja de un elemento sin el grosor del trazo: la de sus puntos o la
/// de su `x, y, ancho, alto` (`getElementAbsoluteCoords` del movil).
fn caja_cruda(e: &Elemento) -> (f32, f32, f32, f32) {
    match e.puntos() {
        Some(p) if !p.is_empty() => caja_de_puntos(p),
        _ => {
            let (x0, x1) = (e.x.min(e.x + e.ancho), e.x.max(e.x + e.ancho));
            let (y0, y1) = (e.y.min(e.y + e.alto), e.y.max(e.y + e.alto));
            (x0, y0, x1, y1)
        }
    }
}

fn centro_de(e: &Elemento) -> Punto2 {
    let (x0, y0, x1, y1) = caja_cruda(e);
    Punto2::nuevo((x0 + x1) / 2.0, (y0 + y1) / 2.0)
}

/// Gira el grupo entero `rad` alrededor de `centro`: cada elemento sobre si
/// mismo y su centro da la vuelta.
fn girar_todos(v: &mut [Elemento], centro: Punto2, rad: f32) {
    if rad == 0.0 {
        return;
    }
    for e in v {
        let c = centro_de(e);
        let n = c.girar(centro, rad);
        e.mover(n.x - c.x, n.y - c.y);
        e.angulo += rad;
    }
}

/// **La pieza del grupo `grupo`, rehecha con `nueva`** en el mismo sitio y
/// con el mismo giro, en el paso de deshacer abierto (o en uno suyo). Lo que
/// sigue existiendo conserva su id, sus atados y lo bloqueado; lo que la
/// receta nueva ya no lleva queda borrado. Devuelve si cambio algo.
pub fn rehacer(
    escena: &mut Escena,
    grupo: &str,
    nueva: &Receta,
    medidor: &Medidor,
    ahora: i64,
) -> bool {
    let suyo = |e: &Elemento| !e.borrado && grupo_de(e).as_deref() == Some(grupo);
    let viejos: Vec<Elemento> = escena
        .elementos
        .iter()
        .filter(|e| suyo(e))
        .cloned()
        .collect();
    let Some(base) = viejos.iter().find(|e| receta_de(e).is_some()).cloned() else {
        return false;
    };
    // La pegatina suelta no tiene grupo que rehacer: se cambia en su sitio.
    if let Figura::Emoji { .. } = base.figura {
        return rehacer_emoji(escena, base.id, nueva);
    }
    let mut nuevos = construir::construir_en(nueva, grupo, 0.0, 0.0, medidor, ahora);
    let Some(base_nueva) = nuevos.iter().find(|e| receta_de(e).is_some()).cloned() else {
        return false;
    };
    let giro = base.angulo - base_nueva.angulo;
    let antes = caja_cruda(&base);
    let ahora_esta = caja_cruda(&base_nueva);
    if giro.abs() > 1e-6 {
        let c = centro_de(&base_nueva);
        girar_todos(&mut nuevos, c, giro);
        let (ca, cn) = (centro_de(&base), c);
        for e in &mut nuevos {
            e.mover(ca.x - cn.x, ca.y - cn.y);
        }
    } else {
        // Sin giro de mas, manda la esquina: una nota que crece lo hace
        // hacia abajo.
        let (dx, dy) = (antes.0 - ahora_esta.0, antes.1 - ahora_esta.1);
        for e in &mut nuevos {
            e.mover(dx, dy);
        }
    }
    let por_fuera: Vec<String> = base.grupos.iter().skip(1).cloned().collect();
    let abierto_aqui = !escena.paso_abierto();
    escena.abrir_paso();
    let mut ids_nuevos: Vec<String> = Vec::new();
    let mut ultimo_del_grupo = escena
        .elementos
        .iter()
        .rposition(&suyo)
        .unwrap_or(escena.elementos.len());
    for mut n in nuevos {
        let id_texto = n.extras.id_de_fichero.clone().unwrap_or_default();
        ids_nuevos.push(id_texto.clone());
        n.grupos.extend(por_fuera.iter().cloned());
        n.bloqueado = base.bloqueado;
        match viejos
            .iter()
            .find(|v| v.extras.id_de_fichero.as_deref() == Some(id_texto.as_str()))
        {
            Some(v) => {
                n.id = v.id;
                n.version = v.version.wrapping_add(1);
                n.extras.atados = v.extras.atados.clone();
                if matches!(n.figura, Figura::Flecha { .. }) {
                    n.extras.enganche_inicio = v.extras.enganche_inicio.clone();
                    n.extras.enganche_fin = v.extras.enganche_fin.clone();
                }
                escena.apuntar_edicion(v.id);
                if let Some(e) = escena.buscar_mut(v.id) {
                    *e = n;
                }
            }
            None => {
                let id = escena.anadir(n);
                // Con los suyos en el monton, no encima de todo.
                escena.apuntar_reordenamiento();
                if let Some(i) = escena.elementos.iter().position(|e| e.id == id) {
                    let e = escena.elementos.remove(i);
                    let donde = (ultimo_del_grupo + 1).min(escena.elementos.len());
                    escena.elementos.insert(donde, e);
                    ultimo_del_grupo = donde;
                }
            }
        }
    }
    for v in &viejos {
        let sigue = v
            .extras
            .id_de_fichero
            .as_ref()
            .is_some_and(|t| ids_nuevos.contains(t));
        if !sigue {
            escena.borrar_apuntando(v.id);
        }
    }
    // Lo que esta atado a la pieza la sigue.
    let ids: Vec<u64> = escena
        .elementos
        .iter()
        .filter(|e| suyo(e))
        .map(|e| e.id)
        .collect();
    crate::enlace::seguir(escena, &ids);
    if abierto_aqui {
        escena.cerrar_paso();
    }
    true
}

/// La pegatina, con otro emoji o de otro tamano, en el mismo centro.
fn rehacer_emoji(escena: &mut Escena, id: u64, nueva: &Receta) -> bool {
    let abierto_aqui = !escena.paso_abierto();
    escena.abrir_paso();
    escena.apuntar_edicion(id);
    let mut hecho = false;
    if let Some(e) = escena.buscar_mut(id) {
        let alto = (nueva.n("tamano", 48.0) / 0.8) as f32;
        let (cx, cy) = (e.x + e.ancho / 2.0, e.y + e.alto / 2.0);
        e.figura = Figura::Emoji {
            caracter: nueva.t("emoji", "📌").to_string(),
        };
        e.ancho = alto;
        e.alto = alto;
        e.x = cx - alto / 2.0;
        e.y = cy - alto / 2.0;
        e.tocar();
        hecho = true;
    }
    if abierto_aqui {
        escena.cerrar_paso();
    }
    hecho
}

// ---- Las insignias: 1, 2, 3… siempre seguidas ----

/// Las insignias del dibujo, por su numero (a igualdad, por su orden).
pub fn insignias(escena: &Escena) -> Vec<Puesta> {
    let mut v: Vec<(usize, Puesta)> = piezas(escena)
        .into_iter()
        .filter(|p| p.receta.tipo == TipoDePieza::Insignia)
        .enumerate()
        .collect();
    v.sort_by(|(ia, a), (ib, b)| {
        a.receta
            .n("numero", 1.0)
            .total_cmp(&b.receta.n("numero", 1.0))
            .then(ia.cmp(ib))
    });
    v.into_iter().map(|(_, p)| p).collect()
}

/// El numero de la insignia siguiente.
pub fn numero_siguiente(escena: &Escena) -> usize {
    insignias(escena).len() + 1
}

/// **Las insignias, renumeradas de 1 a n** en su orden: al borrar la 2, la
/// 3 pasa a ser la 2. Devuelve si cambio alguna.
pub fn renumerar(escena: &mut Escena, medidor: &Medidor, ahora: i64) -> bool {
    let mut hecho = false;
    for (i, p) in insignias(escena).into_iter().enumerate() {
        let n = (i + 1) as f64;
        if p.receta.n("numero", 1.0) as i64 != n as i64 {
            let r = p.receta.clone().con_n("numero", n);
            hecho |= rehacer(escena, &p.grupo, &r, medidor, ahora);
        }
    }
    hecho
}

// ---- El acta del kit de revision ----

/// Lo que dice el acta: un renglon por insignia, «n. su texto».
pub fn cuerpo_del_acta(escena: &Escena) -> String {
    insignias(escena)
        .iter()
        .map(|p| {
            let n = p.receta.n("numero", 1.0) as i64;
            let texto = p.receta.t("texto", "").trim();
            if texto.is_empty() {
                format!("{n}.")
            } else {
                format!("{n}. {texto}")
            }
        })
        .collect::<Vec<_>>()
        .join("\n")
}

/// **Las actas, con los puntos de ahora.** Devuelve si cambio alguna.
pub fn actas_al_dia(escena: &mut Escena, medidor: &Medidor, ahora: i64) -> bool {
    let actas: Vec<Puesta> = piezas(escena)
        .into_iter()
        .filter(|p| p.receta.tipo == TipoDePieza::Acta)
        .collect();
    if actas.is_empty() {
        return false;
    }
    let cuerpo = cuerpo_del_acta(escena);
    let mut hecho = false;
    for a in actas {
        if a.receta.t("cuerpo", "") != cuerpo {
            let r = a.receta.clone().con("cuerpo", cuerpo.clone());
            hecho |= rehacer(escena, &a.grupo, &r, medidor, ahora);
        }
    }
    hecho
}

/// **Todo al dia tras un cambio**: las insignias seguidas y el acta con sus
/// puntos (`PiezasEnEscena.alDia`). Sin piezas sale enseguida.
pub fn al_dia(escena: &mut Escena, medidor: &Medidor, ahora: i64) -> bool {
    if !hay_piezas(escena) {
        return false;
    }
    let a = renumerar(escena, medidor, ahora);
    let b = actas_al_dia(escena, medidor, ahora);
    a || b
}

// ---- Atar la flecha curva ----

/// Si `p` cae dentro de la caja (girada) de `e`; en una elipse, del ovalo.
fn dentro(p: Punto2, e: &Elemento) -> bool {
    let (x0, y0, x1, y1) = caja_cruda(e);
    let c = Punto2::nuevo((x0 + x1) / 2.0, (y0 + y1) / 2.0);
    let q = p.girar(c, -e.angulo);
    if q.x < x0 || q.x > x1 || q.y < y0 || q.y > y1 {
        return false;
    }
    if !matches!(e.figura, Figura::Elipse) {
        return true;
    }
    let (rx, ry) = ((x1 - x0) / 2.0, (y1 - y0) / 2.0);
    if rx <= 0.0 || ry <= 0.0 {
        return false;
    }
    ((q.x - c.x) / rx).hypot((q.y - c.y) / ry) <= 1.0
}

fn atable(e: &Elemento) -> bool {
    matches!(
        e.figura,
        Figura::Rectangulo | Figura::Elipse | Figura::Rombo
    )
}

const SE_ATAN: [TipoDePieza; 6] = [
    TipoDePieza::Nota,
    TipoDePieza::Acta,
    TipoDePieza::Insignia,
    TipoDePieza::Bocadillo,
    TipoDePieza::Tarjeta,
    TipoDePieza::Banner,
];

/// **A que se engancha una flecha que toca en `p`**: la nota, la insignia,
/// el bocadillo, la tarjeta o la cabecera que haya debajo (su elemento
/// base), o si no una figura suelta con relleno. Devuelve su id.
pub fn enganche_en(escena: &Escena, p: Punto2) -> Option<u64> {
    let puestas = piezas(escena);
    if let Some(b) = puestas
        .iter()
        .filter(|pu| SE_ATAN.contains(&pu.receta.tipo))
        .filter_map(|pu| escena.buscar(pu.base))
        .filter(|b| atable(b))
        .rfind(|b| dentro(p, b))
    {
        return Some(b.id);
    }
    escena
        .elementos
        .iter()
        .filter(|e| !e.borrado)
        .filter(|e| {
            !e.bloqueado
                && tipo_de(e).is_none()
                && atable(e)
                && e.relleno.is_some_and(|c| c.a > 0.0)
        })
        .rfind(|e| dentro(p, e))
        .map(|e| e.id)
}

/// **La flecha `flecha` (ya en la escena), enganchada** a lo que haya en sus
/// dos puntas: lleva su `startBinding`/`endBinding` con el punto del centro
/// y el destino la apunta en sus atados, como hace Excalidraw. En el paso
/// abierto. Devuelve si se ato a algo.
pub fn enganchar(escena: &mut Escena, flecha: u64, inicio: Punto2, fin: Punto2) -> bool {
    let a = enganche_en(escena, inicio).filter(|id| *id != flecha);
    let z = enganche_en(escena, fin).filter(|id| *id != flecha && Some(*id) != a);
    if a.is_none() && z.is_none() {
        return false;
    }
    let Some(texto_flecha) = escena.buscar(flecha).map(crate::enlace::id_de_texto_de) else {
        return false;
    };
    let mut ataduras = Vec::new();
    for (destino, al_final) in [(a, false), (z, true)] {
        let Some(d) = destino.and_then(|id| escena.buscar(id)) else {
            continue;
        };
        let b = Enganche {
            elemento: crate::enlace::id_de_texto_de(d),
            foco: 0.0,
            hueco: crate::enlace::hueco_de(d),
            punto_fijo: Some((0.5, 0.5)),
            modo: ModoEnganche::Orbita,
        };
        ataduras.push((d.id, b, al_final));
    }
    for (destino, b, al_final) in ataduras {
        escena.apuntar_edicion(flecha);
        if let Some(f) = escena.buscar_mut(flecha) {
            if al_final {
                f.extras.enganche_fin = Some(b);
            } else {
                f.extras.enganche_inicio = Some(b);
            }
        }
        escena.apuntar_edicion(destino);
        if let Some(d) = escena.buscar_mut(destino)
            && !d.extras.atados.iter().any(|x| x.id == texto_flecha)
        {
            d.extras.atados.push(Atado {
                id: texto_flecha.clone(),
                tipo: "arrow".into(),
            });
            d.tocar();
        }
    }
    let elementos = escena.elementos.clone();
    if let Some(f) = escena.buscar_mut(flecha) {
        crate::enlace::recolocar(f, &elementos);
        f.tocar();
    }
    true
}

/// La palabra `pindesk` de un `customData` cualquiera (para quien solo
/// tiene el JSON).
pub fn tipo_del_json(v: &Value) -> Option<TipoDePieza> {
    TipoDePieza::de(v.get("customData")?.get("pindesk")?.as_str()?)
}

/// **Las casillas de un documento** (☐ de un PDF o de un Word), para poner
/// el visto bueno de un toque.
pub mod casillas {
    /// Los signos que son una casilla.
    pub const SIGNOS: &str = "☐☑☒□▢◻❏❑";

    pub fn es_casilla(c: char) -> bool {
        SIGNOS.contains(c)
    }

    /// De las `cajas` de un visor, las que son una casilla: casi cuadradas
    /// y de un lado entre `min` y `max`.
    pub fn de_formas(cajas: &[[f32; 4]], min: f32, max: f32) -> Vec<[f32; 4]> {
        cajas
            .iter()
            .copied()
            .filter(|c| {
                let (w, h) = (c[2] - c[0], c[3] - c[1]);
                (min..=max).contains(&w)
                    && (min..=max).contains(&h)
                    && (0.8..=1.25).contains(&(w / h))
            })
            .collect()
    }

    /// La casilla bajo `p`, o la mas cercana a menos de `radio`.
    pub fn mas_cercana(casillas: &[[f32; 4]], p: (f32, f32), radio: f32) -> Option<[f32; 4]> {
        let d = |c: &[f32; 4]| {
            let dx = (c[0] - p.0).max(0.0).max(p.0 - c[2]);
            let dy = (c[1] - p.1).max(0.0).max(p.1 - c[3]);
            dx.hypot(dy)
        };
        casillas
            .iter()
            .copied()
            .min_by(|a, b| d(a).total_cmp(&d(b)))
            .filter(|c| d(c) <= radio)
    }
}
