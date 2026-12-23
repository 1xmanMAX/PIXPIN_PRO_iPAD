//! **De lo que dice el modelo a valores de la coleccion, sin fiarse**
//! (`Interprete.kt`). Cada valor se lee segun el tipo de la propiedad (con
//! las lecturas de la conversion de PT1, [`LectorDeTexto`]) y **pasa
//! siempre por [`validacion::validar`]**: lo que no vale se rechaza y no se
//! escribe.

use std::collections::HashMap;

use crate::conectores::json_ordenado::Valor as V;
use crate::conversion::{ContextoDeConversion, LectorDeTexto, sin_acentos};
use crate::decimal::Decimal;
use crate::fecha::{Dia, Hora, Instante};
use crate::modelo::*;
use crate::servicios::{CodigoDeAviso, CodigoDeValidacion};
use crate::validacion::{self, ContextoDeValidacion, Validacion};

use super::indicaciones::{Indicaciones, ModoIa};
use super::lector_de_respuesta::Leido;
use super::*;

pub struct Interprete<'a> {
    base: Base,
    conversion: ContextoDeConversion<'a>,
    relaciones: TitulosDeRelacion,
}

impl<'a> Interprete<'a> {
    pub fn new(
        base: Base,
        conversion: ContextoDeConversion<'a>,
        relaciones: TitulosDeRelacion,
    ) -> Self {
        Interprete {
            base,
            conversion,
            relaciones,
        }
    }

    /// Interpreta las filas leidas de la respuesta con las propiedades
    /// `campos`.
    pub fn propuesta(
        &self,
        leido: &Leido,
        campos: &[Propiedad],
        modo: &ModoIa,
        origen: Option<ResumenDeOrigen>,
        proveedor: &str,
    ) -> Propuesta {
        let mut avisos: Vec<(AvisoDeIa, usize)> = Vec::new();
        let mut avisar = |a: AvisoDeIa, n: usize| {
            if n == 0 {
                return;
            }
            match avisos.iter_mut().find(|(x, _)| *x == a) {
                Some(e) => e.1 += n,
                None => avisos.push((a, n)),
            }
        };
        if leido.cortada {
            avisar(AvisoDeIa::RespuestaCortada, 1);
        } else if leido.reparada {
            avisar(AvisoDeIa::RespuestaReparada, 1);
        }
        if leido.filas.len() > Indicaciones::MAX_FILAS {
            avisar(
                AvisoDeIa::FilasRecortadas,
                leido.filas.len() - Indicaciones::MAX_FILAS,
            );
        }
        let existentes: HashMap<&IdFila, &Fila> = match modo {
            ModoIa::Rellenar(filas) => filas.iter().map(|f| (&f.id, f)).collect(),
            ModoIa::Crear => HashMap::new(),
        };
        let por_clave = claves_de(campos);
        let mut vistas: Vec<IdFila> = Vec::new();
        let mut filas = Vec::new();
        for (i, e) in leido.filas.iter().take(Indicaciones::MAX_FILAS).enumerate() {
            let V::Objeto(o) = e else {
                avisar(AvisoDeIa::FilasNoValidas, 1);
                continue;
            };
            let mut existente: Option<&Fila> = None;
            if matches!(modo, ModoIa::Rellenar(_)) {
                let r = o
                    .iter()
                    .find(|(k, _)| k == "_fila")
                    .and_then(|(_, v)| match v {
                        V::Texto(s) => Some(s.trim().to_string()),
                        _ => None,
                    });
                existente = r.and_then(|r| existentes.get(&IdFila::new(r)).copied());
                match existente {
                    Some(f) if !vistas.contains(&f.id) => vistas.push(f.id.clone()),
                    _ => {
                        avisar(AvisoDeIa::FueraDeLoPedido, 1);
                        continue;
                    }
                }
            }
            let mut valores: Vec<ValorPropuesto> = Vec::new();
            let mut ignoradas = Vec::new();
            for (k, v) in o {
                if k.starts_with('_') {
                    continue;
                }
                let Some(p) = por_clave
                    .get(k.as_str())
                    .or_else(|| por_clave.get(normal(k).as_str()))
                else {
                    ignoradas.push(k.clone());
                    continue;
                };
                if existente.is_some_and(|f| f.valores.contains_key(&p.id)) {
                    avisar(AvisoDeIa::FueraDeLoPedido, 1);
                    continue;
                }
                if valores.iter().any(|x| x.prop == p.id) {
                    continue;
                }
                if let Some(vp) = self.valor(p, v, existente.map(|f| &f.id)) {
                    valores.push(vp);
                }
            }
            avisar(AvisoDeIa::ClavesDesconocidas, ignoradas.len());
            if valores.is_empty() {
                continue;
            }
            filas.push(FilaPropuesta {
                clave: i,
                fila: existente.map(|f| f.id.clone()),
                valores,
                incluida: true,
                ignoradas,
            });
        }
        Propuesta {
            base: self.base.id.clone(),
            rellenar: matches!(modo, ModoIa::Rellenar(_)),
            filas,
            origen,
            avisos,
            proveedor: proveedor.into(),
        }
    }

    /// **Un valor del modelo para `p`**, o nada si viene vacio (`null`, `""`,
    /// `[]`). Pasa por la validacion de PT1.
    pub fn valor(&self, p: &Propiedad, e: &V, fila: Option<&IdFila>) -> Option<ValorPropuesto> {
        match e {
            V::Nulo => return None,
            V::Texto(s) if s.trim().is_empty() => return None,
            V::Lista(l) if l.is_empty() => return None,
            _ => {}
        }
        let crudo = crudo_de(e);
        let Some((candidato, arreglado)) = self.leer(p, e) else {
            return Some(ValorPropuesto {
                prop: p.id.clone(),
                valor: None,
                crudo,
                estado: EstadoDeValor::Rechazado,
                motivo: Some(motivo_por_tipo(p)),
                editado: false,
            });
        };
        self.validar(p, candidato, crudo, arreglado, fila)
    }

    /// **Lo que escribe la persona en la vista previa**: mismo camino.
    pub fn desde_texto(
        &self,
        p: &Propiedad,
        texto: &str,
        fila: Option<&IdFila>,
    ) -> Option<ValorPropuesto> {
        if texto.trim().is_empty() {
            return None;
        }
        self.valor(p, &V::Texto(texto.into()), fila).map(|mut v| {
            v.editado = true;
            v
        })
    }

    /// Con un valor ya hecho (una ficha de opcion, la casilla): solo se valida.
    pub fn desde_valor(
        &self,
        p: &Propiedad,
        v: Option<Valor>,
        crudo: &str,
        fila: Option<&IdFila>,
    ) -> Option<ValorPropuesto> {
        self.validar(p, v?, crudo.into(), false, fila).map(|mut v| {
            v.editado = true;
            v
        })
    }

    fn validar(
        &self,
        p: &Propiedad,
        candidato: Valor,
        crudo: String,
        arreglado: bool,
        fila: Option<&IdFila>,
    ) -> Option<ValorPropuesto> {
        let mut ctx = ContextoDeValidacion::nuevo(self.base.id.clone());
        ctx.fila = fila.cloned();
        ctx.chat_de_la_base = Some(self.base.chat.clone());
        ctx.zona = self.conversion.zona.clone();
        ctx.permitir_id = false;
        let (valor, estado, motivo) = match validacion::validar(p, Some(&candidato), &ctx) {
            Validacion::Rechazo(c) => (None, EstadoDeValor::Rechazado, Some(c)),
            Validacion::Ok { valor: None, .. } => return None,
            Validacion::Ok {
                valor: Some(v),
                avisos,
                ..
            } => {
                let arreglo = arreglado
                    || avisos.iter().any(|a| {
                        matches!(
                            a,
                            CodigoDeAviso::Redondeado | CodigoDeAviso::FechasIntercambiadas
                        )
                    });
                let e = if arreglo {
                    EstadoDeValor::Convertido
                } else {
                    EstadoDeValor::Bien
                };
                (Some(v), e, None)
            }
        };
        Some(ValorPropuesto {
            prop: p.id.clone(),
            valor,
            crudo,
            estado,
            motivo,
            editado: false,
        })
    }

    /// El valor candidato y si hubo que arreglarlo.
    fn leer(&self, p: &Propiedad, e: &V) -> Option<(Valor, bool)> {
        match p.tipo {
            TipoProp::Titulo
            | TipoProp::Texto
            | TipoProp::Url
            | TipoProp::Correo
            | TipoProp::Telefono
            | TipoProp::Lugar => match e {
                V::Texto(s) => {
                    let limpio = if p.tipo == TipoProp::Texto {
                        s.clone()
                    } else {
                        s.trim().to_string()
                    };
                    Some((
                        Valor::Texto(limpio),
                        p.tipo == TipoProp::Titulo && (s.contains('\n') || s.contains('\r')),
                    ))
                }
                V::Lista(l) if l.iter().all(es_primitivo) => Some((
                    Valor::Texto(l.iter().map(contenido).collect::<Vec<_>>().join(", ")),
                    true,
                )),
                otro if es_primitivo(otro) => Some((Valor::Texto(contenido(otro)), true)),
                _ => None,
            },
            TipoProp::Numero => self.numero(e),
            TipoProp::Seleccion | TipoProp::Estado => {
                let t = textos(e);
                if t.len() != 1 {
                    return None;
                }
                let (o, exacta) = opcion(p, &t[0])?;
                Some((
                    Valor::Opcion(o.id.clone()),
                    !exacta || matches!(e, V::Lista(_)),
                ))
            }
            TipoProp::Multi => {
                let sueltos: Vec<String> = textos(e)
                    .iter()
                    .flat_map(|t| {
                        t.split([',', ';'])
                            .map(|x| x.trim().to_string())
                            .collect::<Vec<_>>()
                    })
                    .filter(|x| !x.is_empty())
                    .collect();
                let halladas: Vec<Option<(&Opcion, bool)>> =
                    sueltos.iter().map(|s| opcion(p, s)).collect();
                let ids: std::collections::BTreeSet<IdOpcion> = halladas
                    .iter()
                    .flatten()
                    .map(|(o, _)| o.id.clone())
                    .collect();
                if ids.is_empty() {
                    return None;
                }
                let arreglo =
                    !matches!(e, V::Lista(_)) || halladas.iter().any(|h| h.is_none_or(|(_, x)| !x));
                Some((Valor::Opciones(ids), arreglo))
            }
            TipoProp::Fecha => self.fecha(p, e),
            TipoProp::Casilla => match e {
                V::Logico(b) => Some((Valor::Casilla(*b), false)),
                otro if es_primitivo(otro) => {
                    LectorDeTexto::si_no(&contenido(otro)).map(|b| (Valor::Casilla(b), true))
                }
                _ => None,
            },
            TipoProp::Persona => {
                let es_lista = matches!(e, V::Lista(_));
                let mut nombres: Vec<String> = Vec::new();
                for t in textos(e) {
                    let partes: Vec<String> = if es_lista {
                        vec![t]
                    } else {
                        t.split([',', ';']).map(str::to_string).collect()
                    };
                    for n in partes {
                        let n = n.trim().to_string();
                        if !n.is_empty() && !nombres.contains(&n) {
                            nombres.push(n);
                        }
                    }
                }
                if nombres.is_empty() {
                    return None;
                }
                let varias = matches!(p.config, ConfigProp::Persona { varias: true });
                let usados: Vec<&String> = if varias {
                    nombres.iter().collect()
                } else {
                    nombres.iter().take(1).collect()
                };
                let personas = usados
                    .iter()
                    .map(|n| {
                        (self.conversion.persona_por_nombre)(n)
                            .unwrap_or_else(|| RefPersona::nueva(&format!("nom:{n}"), n))
                    })
                    .collect();
                Some((
                    Valor::Personas(personas),
                    usados.len() != nombres.len() || es_lista != varias,
                ))
            }
            TipoProp::Relacion => {
                let titulos: Vec<String> = textos(e)
                    .iter()
                    .map(|t| t.trim().to_string())
                    .filter(|t| !t.is_empty())
                    .collect();
                let destino = match &p.config {
                    ConfigProp::Relacion { destino, .. } => Some(destino),
                    _ => None,
                };
                let mut filas = std::collections::BTreeSet::new();
                for t in &titulos {
                    let f = destino
                        .and_then(|d| self.relaciones.buscar(d, t))
                        .or_else(|| (self.conversion.fila_por_titulo)(t))?;
                    filas.insert(f);
                }
                if filas.is_empty() {
                    None
                } else {
                    Some((Valor::Relacion(filas), false))
                }
            }
            _ => None,
        }
    }

    fn numero(&self, e: &V) -> Option<(Valor, bool)> {
        match e {
            V::Logico(_) => return None,
            V::Numero(n) => return Decimal::leer(n).map(|d| (Valor::Numero(d), false)),
            _ => {}
        }
        let s = match e {
            V::Texto(s) | V::Literal(s) => s.clone(),
            V::Lista(l) if l.len() == 1 && es_primitivo(&l[0]) => contenido(&l[0]),
            _ => return None,
        };
        let regional = &self.conversion.formateador.regional;
        if let Some(n) = LectorDeTexto::numero(&s, regional) {
            return Some((Valor::Numero(n), true));
        }
        // «12,5 m²», «aprox. 3 ud»: el primer numero del texto.
        let (ini, fin) = numero_dentro(&s)?;
        let pct = s[fin..].trim_start().starts_with('%');
        let t = format!("{}{}", s[ini..fin].trim(), if pct { "%" } else { "" });
        LectorDeTexto::numero(&t, regional).map(|n| (Valor::Numero(n), true))
    }

    fn fecha(&self, p: &Propiedad, e: &V) -> Option<(Valor, bool)> {
        let rango = match &p.config {
            ConfigProp::Fecha { rango, .. } => Some(*rango),
            _ => None,
        };
        if let V::Objeto(o) = e {
            let buscar = |ks: &[&str]| {
                ks.iter().find_map(|k| {
                    o.iter()
                        .find(|(c, v)| c == k && es_primitivo(v))
                        .map(|(_, v)| contenido(v))
                })
            };
            let ini = buscar(&["inicio", "i", "start", "desde", "from"])?;
            let fin = buscar(&["fin", "f", "end", "hasta", "to"]);
            let (a, a_arr) = self.instante(&ini)?;
            let b = fin.as_deref().and_then(|f| self.instante(f));
            return match b {
                Some((b, b_arr)) if rango != Some(false) => {
                    Some((Valor::rango(a, b), a_arr || b_arr))
                }
                b => Some((Valor::fecha(a), a_arr || b.is_some() || fin.is_some())),
            };
        }
        let V::Texto(s) = e else {
            return None;
        };
        let (a, arr) = self.instante(s)?;
        Some((Valor::fecha(a), arr))
    }

    /// Una fecha escrita: ISO tal cual (sin arreglos) o cualquiera de las de
    /// [`LectorDeTexto::fecha`] (arreglada).
    fn instante(&self, s0: &str) -> Option<(Instante, bool)> {
        let s = s0.trim();
        if s.len() == 10 {
            if let Some(d) = Dia::leer(s) {
                return Some((Instante::dia(d), false));
            }
        }
        let sin_z = s.strip_suffix('Z').unwrap_or(s);
        if let Some((d, h)) = sin_z.split_once('T') {
            if let (Some(d), Some(h)) = (Dia::leer(d), Hora::leer(h)) {
                return Some((Instante::con_hora(d, h.sin_nanos(), None), false));
            }
        }
        LectorDeTexto::fecha(s, &self.conversion.formateador.regional).map(|i| (i, true))
    }
}

fn claves_de(campos: &[Propiedad]) -> HashMap<String, &Propiedad> {
    let mut m: HashMap<String, &Propiedad> = HashMap::new();
    for p in campos {
        m.entry(p.id.as_str().to_string()).or_insert(p);
    }
    // Por el nombre, solo si no se repite.
    let mut por_nombre: HashMap<String, Vec<&Propiedad>> = HashMap::new();
    for p in campos {
        por_nombre.entry(normal(&p.nombre)).or_default().push(p);
    }
    for (k, l) in por_nombre {
        if !k.is_empty() && l.len() == 1 {
            m.entry(k).or_insert(l[0]);
        }
    }
    m
}

fn motivo_por_tipo(p: &Propiedad) -> CodigoDeValidacion {
    match p.tipo {
        TipoProp::Numero => CodigoDeValidacion::NumeroNoValido,
        TipoProp::Seleccion | TipoProp::Estado | TipoProp::Multi => {
            CodigoDeValidacion::OpcionNoExiste
        }
        TipoProp::Relacion => CodigoDeValidacion::RelacionDestinoNoExiste,
        TipoProp::Persona => CodigoDeValidacion::PersonaNoValida,
        _ => CodigoDeValidacion::TipoNoCoincide,
    }
}

fn es_primitivo(e: &V) -> bool {
    !matches!(e, V::Lista(_) | V::Objeto(_))
}

/// `JsonPrimitive.content`.
fn contenido(e: &V) -> String {
    match e {
        V::Nulo => "null".into(),
        V::Logico(b) => b.to_string(),
        V::Numero(s) | V::Texto(s) | V::Literal(s) => s.clone(),
        otro => crudo_de(otro),
    }
}

fn textos(e: &V) -> Vec<String> {
    match e {
        V::Lista(l) => l
            .iter()
            .filter_map(|x| match x {
                V::Objeto(o) => nombre_de_objeto(o),
                V::Lista(_) => None,
                p => Some(contenido(p)),
            })
            .collect(),
        V::Objeto(o) => nombre_de_objeto(o).into_iter().collect(),
        p => vec![contenido(p)],
    }
}

/// `{"nombre": "…"}` o `{"name": …}`.
fn nombre_de_objeto(o: &[(String, V)]) -> Option<String> {
    ["nombre", "name", "valor", "value", "titulo", "title"]
        .iter()
        .find_map(|k| {
            o.iter()
                .find(|(c, v)| c == k && es_primitivo(v))
                .map(|(_, v)| contenido(v))
        })
}

/// Lo que escribio el modelo, para ensenarlo (como mucho 500 caracteres).
pub fn crudo_de(e: &V) -> String {
    let s = match e {
        V::Lista(l) => l.iter().map(crudo_de).collect::<Vec<_>>().join(", "),
        V::Objeto(o) => o
            .iter()
            .map(|(k, v)| format!("{k}: {}", crudo_de(v)))
            .collect::<Vec<_>>()
            .join(", "),
        p => contenido(p),
    };
    s.chars().take(500).collect()
}

/// `[+\-−]?\d[\d.,  ]*\d|[+\-−]?\d`: el primer numero dentro de un texto
/// (posiciones en bytes).
fn numero_dentro(s: &str) -> Option<(usize, usize)> {
    let c: Vec<(usize, char)> = s.char_indices().collect();
    for (k, &(_, ch)) in c.iter().enumerate() {
        if !ch.is_ascii_digit() {
            continue;
        }
        let ini = if k > 0 && matches!(c[k - 1].1, '+' | '-' | '−') {
            c[k - 1].0
        } else {
            c[k].0
        };
        let mut ultimo_digito = k;
        let mut j = k + 1;
        while j < c.len()
            && (c[j].1.is_ascii_digit() || matches!(c[j].1, '.' | ',' | ' ' | '\u{a0}'))
        {
            if c[j].1.is_ascii_digit() {
                ultimo_digito = j;
            }
            j += 1;
        }
        let fin = c[ultimo_digito].0 + c[ultimo_digito].1.len_utf8();
        return Some((ini, fin));
    }
    None
}

/// La opcion de `p` que casa con `nombre`: exacta, sin tildes ni
/// mayusculas, o la unica que empieza o contiene; o a una letra de
/// distancia. El `bool`: si fue exacta.
fn opcion<'p>(p: &'p Propiedad, nombre: &str) -> Option<(&'p Opcion, bool)> {
    let vivas: Vec<&Opcion> = p.config.opciones().map(|o| o.vivas()).unwrap_or_default();
    let limpio = nombre.trim().trim_matches(['«', '»', '"', '\'', '.']);
    if let Some(o) = vivas.iter().find(|o| o.nombre == limpio) {
        return Some((o, limpio == nombre));
    }
    let n = normal(limpio);
    if n.is_empty() {
        return None;
    }
    if let Some(o) = vivas.iter().find(|o| normal(&o.nombre) == n) {
        return Some((o, false));
    }
    let largo = |s: &str| s.chars().count();
    let corto = |a: &str, b: &str| largo(a).min(largo(b)) >= 3;
    let unica = |f: &dyn Fn(&str) -> bool| {
        let l: Vec<&&Opcion> = vivas.iter().filter(|o| f(&normal(&o.nombre))).collect();
        (l.len() == 1).then(|| *l[0])
    };
    if let Some(o) = unica(&|o: &str| corto(o, &n) && (o.starts_with(&n) || n.starts_with(o))) {
        return Some((o, false));
    }
    if let Some(o) = unica(&|o: &str| corto(o, &n) && (o.contains(&n) || n.contains(o))) {
        return Some((o, false));
    }
    let sin_cifras = |s: &str| !s.chars().any(|c| c.is_ascii_digit());
    if largo(&n) >= 5 && sin_cifras(&n) {
        if let Some(o) = unica(&|o: &str| sin_cifras(o) && distancia(o, &n) == 1) {
            return Some((o, false));
        }
    }
    vivas
        .iter()
        .find(|o| o.id.as_str() == limpio)
        .map(|o| (*o, false))
}

fn distancia(a: &str, b: &str) -> usize {
    let a: Vec<char> = a.chars().collect();
    let b: Vec<char> = b.chars().collect();
    if a.len().abs_diff(b.len()) > 1 {
        return 2;
    }
    let mut d: Vec<usize> = (0..=b.len()).collect();
    for i in 1..=a.len() {
        let mut previo = d[0];
        d[0] = i;
        for j in 1..=b.len() {
            let t = d[j];
            d[j] = (d[j] + 1)
                .min(d[j - 1] + 1)
                .min(previo + usize::from(a[i - 1] != b[j - 1]));
            previo = t;
        }
    }
    d[b.len()]
}

/// Para comparar nombres: sin tildes, minusculas, solo letras y numeros
/// separados por un espacio.
pub fn normal(s: &str) -> String {
    let base: String = sin_acentos(s).chars().map(sin_marca).collect();
    let mut r = String::new();
    let mut hueco = false;
    for c in base.chars() {
        if c.is_alphanumeric() {
            if hueco && !r.is_empty() {
                r.push(' ');
            }
            hueco = false;
            r.extend(c.to_lowercase());
        } else {
            hueco = true;
        }
    }
    r
}

/// Las letras con marca que `sin_acentos` no quita (lo que hace NFKD en
/// Android con las latinas mas comunes).
fn sin_marca(c: char) -> char {
    match c {
        'ã' | 'å' | 'ā' | 'ă' | 'ą' => 'a',
        'ç' | 'ć' | 'č' => 'c',
        'ď' => 'd',
        'ē' | 'ė' | 'ę' | 'ě' => 'e',
        'ğ' => 'g',
        'ī' | 'į' | 'ı' => 'i',
        'ł' | 'ľ' => 'l',
        'ń' | 'ň' => 'n',
        'õ' | 'ø' | 'ō' | 'ő' => 'o',
        'ř' => 'r',
        'ś' | 'š' | 'ş' => 's',
        'ť' | 'ţ' => 't',
        'ū' | 'ů' | 'ű' | 'ų' => 'u',
        'ý' | 'ÿ' => 'y',
        'ź' | 'ż' | 'ž' => 'z',
        otro => otro,
    }
}
