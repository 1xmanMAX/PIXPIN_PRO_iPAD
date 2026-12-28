//! **La sincronizacion por trozos por el cable** (`trozos1`): el lado que
//! dirige (Android `LoteDeTrozos`) y el que responde
//! (`RespondedorDeTrozos`). Lo puro y lo de disco estan en [crate::trozos];
//! la especificacion, en `docs/sincro-por-trozos.md` del movil (§5–§7).
//!
//! El lado que dirige mueve un lote de archivos binarios en dos fases:
//!
//! 1. **Manifiestos y previas de todos**, en el orden de la vuelta:
//!    `trozos_dame` para lo que se trae, `trozos_pon` para lo que se manda.
//! 2. **Los originales, por ventanas** que reparte la cola
//!    ([crate::trozos::cola]): la pequena adelanta a la grande y lo que una
//!    pantalla pide ([crate::trozos::urgencias]) pasa delante. Entre ventana
//!    y ventana esta el punto seguro: parar ahi no pierde nada, porque cada
//!    trozo confirmado ya esta en disco.
//!
//! Lo que el otro no quiso por trozos ([Final::Clasico]) va por `dame`/`pon`
//! de siempre, asi que un fallo de lo nuevo nunca deja un archivo sin
//! sincronizar.

use std::collections::{HashMap, VecDeque};

use super::*;
use crate::trozos::cola::{ColaDeTrozos, Tarea as TareaDeCola};
use crate::trozos::velocidad::{self, Velocidad};
use crate::trozos::{
    self as tz, Ajustes, Manifiesto, Parcial, PeticionDeTrozos, RespuestaDeTrozos, previas,
    urgencias,
};
use std::path::{Path, PathBuf};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Sentido {
    Traer,
    Mandar,
}

/// Un archivo del lote.
#[derive(Debug, Clone)]
pub(super) struct Tarea {
    pub chat: String,
    pub rel: String,
    pub sentido: Sentido,
    pub orden: usize,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) enum Final {
    /// Quedo igual en los dos, con este resumen.
    Puesto(String),
    /// Cambio por el camino, sin sitio o demasiados trozos malos.
    Saltado,
    /// El otro no lo quiso por trozos: por el camino de siempre.
    Clasico,
}

struct Estado {
    m: Manifiesto,
    /// Traer: lo que se va guardando aqui.
    parcial: Option<Parcial>,
    /// Mandar: lo que le falta al otro.
    faltan_alli: VecDeque<u32>,
    fallos: HashMap<u32, u32>,
    comprobaciones: u32,
}

enum Preparo {
    Hecho(Final),
    Sigue(Box<Estado>),
}

/// La respuesta de quien responde; su `error` es un error aqui.
fn leer_respuesta_de_trozos<F: Read + Write>(c: &mut Canal<F>) -> Resultado<RespuestaDeTrozos> {
    let (tipo, datos) = c.recibir()?;
    if tipo != Tipo::Json {
        return Err(fallo("Se esperaba una respuesta"));
    }
    let r: RespuestaDeTrozos = serde_json::from_slice(&datos)?;
    if let Some(e) = r.error {
        return Err(ErrorSincro::Remoto(e));
    }
    Ok(r)
}

/// Un corte de la conversacion: lo que llego no se puede seguir.
fn corte(t: &str) -> ErrorSincro {
    ErrorSincro::Canal(ErrorCanal::Io(io::Error::new(
        io::ErrorKind::InvalidData,
        t.to_string(),
    )))
}

/// Un trozo del canal (un tramo `Trozo`); otra cosa corta.
fn recibir_trozo<F: Read + Write>(c: &mut Canal<F>) -> Resultado<Vec<u8>> {
    let (tipo, datos) = c.recibir()?;
    if tipo != Tipo::Trozo {
        return Err(corte("Se esperaba un trozo de archivo"));
    }
    Ok(datos)
}

/// Los `n` trozos que vienen seguidos, y el corte si no llegaron todos: lo
/// llegado hasta ahi vale.
fn recibir_trozos<F: Read + Write>(
    c: &mut Canal<F>,
    n: usize,
) -> (Vec<Vec<u8>>, Option<ErrorSincro>) {
    let mut v = Vec::with_capacity(n);
    while v.len() < n {
        match recibir_trozo(c) {
            Ok(d) => v.push(d),
            Err(e) => return (v, Some(e)),
        }
    }
    (v, None)
}

/// **Se leen y se tiran los trozos de un `trozos_van` que no se atiende**:
/// si no, la conversacion se descuadra. Si no se entiende cuantos son, se
/// corta.
pub(super) fn tragar<F: Read + Write>(c: &mut Canal<F>, cruda: &[u8]) -> Resultado<()> {
    let p: PeticionDeTrozos =
        serde_json::from_slice(cruda).map_err(|_| corte("«trozos_van» ilegible"))?;
    if p.indices.len() > tz::INDICES_MAXIMOS {
        return Err(corte("Demasiados trozos en una ida"));
    }
    for _ in 0..p.indices.len() {
        recibir_trozo(c)?;
    }
    Ok(())
}

fn al_salir(rel: &str, i: u32, d: &mut [u8]) {
    gancho::aplicar(rel, i, d);
}

/// Peticiones seguidas sin esperar respuesta. Lo que se manda por delante son
/// unos KB (una previa, 45 como mucho) o, en los pequenos, [JUNTOS]: el otro
/// lee mientras tanto y lo que contesta cabe en el bufer del socket.
const DE_SEGUIDO: usize = 32;
/// Hasta aqui un archivo es de los que van juntos.
const PEQUENO: i64 = 1 << 20;
/// Lo que pesan juntos como mucho.
const JUNTOS: i64 = 2 << 20;

/// Los de `tanda` que se traen y los que se mandan, sin cambiar su orden.
fn por_sentido(tanda: &[usize], tareas: &[Tarea]) -> Vec<Vec<usize>> {
    let (traer, mandar): (Vec<usize>, Vec<usize>) = tanda
        .iter()
        .partition(|i| tareas[**i].sentido == Sentido::Traer);
    [traer, mandar]
        .into_iter()
        .filter(|v| !v.is_empty())
        .collect()
}

fn sentido_del_manifiesto(t: &Tarea) -> &'static str {
    match t.sentido {
        Sentido::Traer => tz::DAME,
        Sentido::Mandar => tz::PON,
    }
}

fn peticion_de_trozos(que: &str, t: &Tarea, e: &Estado, faltan: &[u32]) -> PeticionDeTrozos {
    PeticionDeTrozos {
        t: que.into(),
        chat: Some(t.chat.clone()),
        ruta: Some(t.rel.clone()),
        trozo: if que == tz::PIDE { e.m.trozo } else { 0 },
        resumen: Some(e.m.resumen.clone()),
        indices: indices(faltan),
        ..Default::default()
    }
}

/// La respuesta, o nada si el otro dijo que no a esa (la conversacion sigue).
fn respuesta_o_no<F: Read + Write>(c: &mut Canal<F>) -> Resultado<Option<RespuestaDeTrozos>> {
    match leer_respuesta_de_trozos(c) {
        Ok(r) => Ok(Some(r)),
        Err(ErrorSincro::Remoto(e)) if e != OCUPADO => Ok(None),
        Err(e) => Err(e),
    }
}

fn indices(v: &[u32]) -> Vec<i64> {
    v.iter().map(|i| i64::from(*i)).collect()
}

// ------------------------------------------------------------ quien dirige

impl<D: Disco + ?Sized, F: Read + Write> Sesion<'_, D, F> {
    /// Con el otro se habla por trozos: lo dijeron los dos, y solo dentro
    /// del grupo (con una persona, `dame`/`pon` de siempre).
    fn por_trozos(&self) -> bool {
        self.capacidades.contains(tz::CAPACIDAD) && self.acceso.is_none()
    }

    /// Lo que paso por trozos en la ultima vuelta: `"<rel> <que>"`.
    pub fn bitacora_de_trozos(&self) -> &[String] {
        &self.bitacora_de_trozos
    }

    /// **Si este paso va por trozos** y en que sentido: un archivo binario
    /// entero que pasa de un lado a otro (lo que el camino de siempre haria
    /// con `dame` o `pon`). Lo de texto, las listas que se juntan, los
    /// `.json` y lo que se junta al llegar (comentarios, urgencias, una
    /// leccion) siguen por el camino de siempre.
    pub(super) fn tarea_por_trozos(
        &self,
        prep: &PreparadoArchivos,
        p: &Paso,
        orden: usize,
    ) -> Option<Tarea> {
        if !self.por_trozos() {
            return None;
        }
        let rel = p.sena();
        if es_texto(rel)
            || disco::es_lista_que_se_junta(rel)
            || disco::se_junta_al_llegar(rel)
            || rel.ends_with(".json")
            || !permitida(rel)
            || self.vedado(&prep.chat, rel)
        {
            return None;
        }
        let mio = prep.mios.get(rel);
        let suyo = prep.suyos.get(rel);
        let mandar = match p {
            _ if self.mando == Mando::LoMioManda && mio.is_some() => true,
            Paso::Fusionar(_) => {
                mio.map_or(0, |a| a.tocado) >= suyo.map_or(0, |a| a.tocado) - self.desfase
            }
            Paso::Mandar(_) => true,
            Paso::Traer(_) => false,
        };
        if mandar {
            let m = mio?;
            let f = self.disco.ruta(&prep.chat, rel);
            let largo = std::fs::metadata(&f).ok().filter(|x| x.is_file())?.len() as i64;
            (largo == m.bytes).then(|| Tarea {
                chat: prep.chat.clone(),
                rel: rel.into(),
                sentido: Sentido::Mandar,
                orden,
            })
        } else {
            suyo.filter(|s| !s.resumen.is_empty())?;
            Some(Tarea {
                chat: prep.chat.clone(),
                rel: rel.into(),
                sentido: Sentido::Traer,
                orden,
            })
        }
    }

    fn pedir_trozos(&mut self, p: &PeticionDeTrozos) -> Resultado<RespuestaDeTrozos> {
        self.anotar(&p.t, p.chat.as_deref(), p.ruta.as_deref());
        enviar(&mut self.canal, p)?;
        leer_respuesta_de_trozos(&mut self.canal)
    }

    fn apuntar(&mut self, rel: &str, que: impl std::fmt::Display) {
        self.bitacora_de_trozos.push(format!("{rel} {que}"));
    }

    /// **El lote** (§5.3): devuelve lo que quedo de cada tarea, en su orden.
    pub(super) fn lote_de_trozos(
        &mut self,
        tareas: &[Tarea],
        hecho: &mut Hecho,
        ceder: bool,
        avance: &mut dyn FnMut(usize, u64),
    ) -> Resultado<Vec<Final>> {
        let mut salida: Vec<Option<Final>> = vec![None; tareas.len()];
        if let Err(e) = self.todo_el_lote(tareas, &mut salida, hecho, ceder, avance) {
            // Se corto (o cedio) a medias: lo que ya quedo igual en los dos
            // no se olvida.
            for (t, f) in tareas.iter().zip(salida) {
                if let Some(Final::Puesto(r)) = f {
                    self.pasados.insert(format!("f:{}:{}", t.chat, t.rel), r);
                }
            }
            return Err(e);
        }
        Ok(salida
            .into_iter()
            .map(|f| f.unwrap_or(Final::Saltado))
            .collect())
    }

    fn todo_el_lote(
        &mut self,
        tareas: &[Tarea],
        salida: &mut [Option<Final>],
        hecho: &mut Hecho,
        ceder: bool,
        avance: &mut dyn FnMut(usize, u64),
    ) -> Resultado<()> {
        let aj = tz::ajustes();
        let raiz = self.disco.raiz();
        self.bitacora_de_trozos.clear();
        tz::limpiar_viejos(&raiz, ahora_de_verdad());
        let mut estados: HashMap<usize, Estado> = HashMap::new();
        let mut cola = ColaDeTrozos::nueva(aj);
        let mut por_orden: Vec<usize> = (0..tareas.len()).collect();
        por_orden.sort_by_key(|i| tareas[*i].orden);
        // 1. Manifiestos y previas, todos antes que ningun original.
        // **Sin esperar a cada uno** (27-dic-2026): se mandan de seguido las
        // peticiones de una tanda y despues se leen sus respuestas, que
        // llegan en el mismo orden. Con mil fotos eran mil esperas.
        // **Cada tanda, en un solo sentido** (Android 8668cdeb): pedir y
        // mandar a la vez sin leer dejaba a los dos escribiendo, y a ninguno
        // leyendo, si no cabia todo por el camino.
        let tandas: Vec<Vec<usize>> = por_orden
            .chunks(self.de_seguido())
            .flat_map(|t| por_sentido(t, tareas))
            .collect();
        for tanda in &tandas {
            if ceder {
                self.ceder_si_toca()?;
            }
            let mut pedidos = Vec::with_capacity(tanda.len());
            for &i in tanda {
                let t = &tareas[i];
                match self.peticion_del_manifiesto(t, &aj) {
                    Some((p, m)) => {
                        self.anotar(&p.t, Some(&t.chat), Some(&t.rel));
                        enviar(&mut self.canal, &p)?;
                        pedidos.push((i, m));
                    }
                    None => salida[i] = Some(Final::Saltado),
                }
            }
            let mut llegadas = Vec::with_capacity(pedidos.len());
            for (i, m) in pedidos {
                let t = &tareas[i];
                self.anotar(sentido_del_manifiesto(t), Some(&t.chat), Some(&t.rel));
                let r = match leer_respuesta_de_trozos(&mut self.canal) {
                    Ok(r) => Some(r),
                    // «Ocupado» (un «Detener» alli, una manual que pide paso)
                    // para la vuelta entera, como siempre.
                    Err(ErrorSincro::Remoto(e)) if e != OCUPADO => None,
                    Err(e) => return Err(e),
                };
                llegadas.push((i, m, r));
            }
            for (i, m, r) in llegadas {
                let t = &tareas[i];
                match self.tras_el_manifiesto(t, m, r, hecho)? {
                    Preparo::Hecho(f) => salida[i] = Some(f),
                    Preparo::Sigue(mut e) => {
                        let listo = match t.sentido {
                            Sentido::Traer => {
                                e.parcial.as_ref().is_none_or(|p| p.faltan().is_empty())
                            }
                            Sentido::Mandar => e.faltan_alli.is_empty(),
                        };
                        if listo && let Some(f) = self.acabar_trozos(t, &mut e, &aj)? {
                            salida[i] = Some(f);
                            continue;
                        }
                        estados.insert(i, *e);
                    }
                }
            }
        }
        // 1b. Los pequenos, tambien de seguido.
        self.pequenos_de_seguido(tareas, &mut estados, salida, ceder, avance)?;
        for (i, e) in &estados {
            cola.meter(TareaDeCola {
                clave: *i,
                bytes: e.m.bytes,
                orden: tareas[*i].orden,
            });
        }
        // 2. Los originales, ventana a ventana.
        let mut en_cola: HashMap<String, usize> = estados
            .keys()
            .map(|i| (tareas[*i].rel.clone(), *i))
            .collect();
        let mut vel = Velocidad::default();
        let t0 = std::time::Instant::now();
        let mut ahora = aj.de_entrada();
        loop {
            for rel in urgencias::pedidos_de(en_cola.keys()) {
                if let Some(i) = en_cola.get(&rel) {
                    cola.urgente(i);
                }
                urgencias::olvidar(&rel);
                self.apuntar(&rel, "urgente");
            }
            let Some(i) = cola.siguiente() else { break };
            if ceder {
                self.ceder_si_toca()?;
            }
            let t = &tareas[i];
            let Some(e) = estados.get_mut(&i) else {
                cola.acabada(&i);
                continue;
            };
            let mut movido = |n: u64| {
                avance(i, n);
                vel.apuntar(t0.elapsed().as_millis() as i64, n as i64);
                velocidad::publicar(vel.bytes_por_segundo);
            };
            let empezo = std::time::Instant::now();
            let r = match t.sentido {
                Sentido::Traer => self.ventana_de_traer(t, e, &ahora, &mut movido)?,
                Sentido::Mandar => self.ventana_de_mandar(t, e, &ahora, &mut movido)?,
            };
            // Un archivo que cabe en una ventana no dice nada de la red.
            if e.m.bytes > i64::from(ahora.bytes_en_vuelo) {
                ahora.tras_una_ventana(&aj, empezo.elapsed());
            }
            if let Some(f) = r {
                salida[i] = Some(f);
                cola.acabada(&i);
                en_cola.remove(&t.rel);
                estados.remove(&i);
                self.apuntar(&t.rel, "acabado");
            }
        }
        Ok(())
    }

    /// Cuantas peticiones van seguidas sin esperar. De una en una si en esta
    /// vuelta ya hubo un corte ([`crate::tras_corte`]): asi se sabe con
    /// cual fue.
    fn de_seguido(&self) -> usize {
        if self.de_uno_en_uno { 1 } else { DE_SEGUIDO }
    }

    /// Lo que se pide primero de `t`, con el manifiesto si es de aqui. Nada
    /// si aqui no se pudo leer.
    fn peticion_del_manifiesto(
        &self,
        t: &Tarea,
        aj: &Ajustes,
    ) -> Option<(PeticionDeTrozos, Option<Manifiesto>)> {
        let p = PeticionDeTrozos {
            t: sentido_del_manifiesto(t).into(),
            chat: Some(t.chat.clone()),
            ruta: Some(t.rel.clone()),
            ..Default::default()
        };
        Some(match t.sentido {
            Sentido::Traer => (
                PeticionDeTrozos {
                    trozo: aj.trozo,
                    con_previa: true,
                    ..p
                },
                None,
            ),
            Sentido::Mandar => {
                let f = self.disco.ruta(&t.chat, &t.rel);
                let m = tz::manifiesto_recordado(&f, aj.trozo).ok()?;
                (
                    PeticionDeTrozos {
                        manifiesto: Some(m.clone()),
                        previa: tz::previa_a_texto(previas::sacar(&f, &t.rel).as_deref()),
                        ..p
                    },
                    Some(m),
                )
            }
        })
    }

    /// Con lo que contesto (`None`: que por trozos no).
    fn tras_el_manifiesto(
        &mut self,
        t: &Tarea,
        mio: Option<Manifiesto>,
        r: Option<RespuestaDeTrozos>,
        hecho: &mut Hecho,
    ) -> Resultado<Preparo> {
        let raiz = self.disco.raiz();
        let Some(r) = r else {
            self.apuntar(&t.rel, "clasico");
            return Ok(Preparo::Hecho(Final::Clasico));
        };
        let mut e = Estado {
            m: Manifiesto {
                bytes: 0,
                trozo: 0,
                resumen: String::new(),
                hashes: Vec::new(),
            },
            parcial: None,
            faltan_alli: VecDeque::new(),
            fallos: HashMap::new(),
            comprobaciones: 0,
        };
        match mio {
            None => {
                let Some(m) = r.manifiesto.filter(Manifiesto::valido) else {
                    self.apuntar(&t.rel, "clasico");
                    return Ok(Preparo::Hecho(Final::Clasico));
                };
                self.apuntar(&t.rel, "manifiesto");
                previas::guardar(
                    &raiz,
                    &t.rel,
                    tz::previa_de_texto(r.previa.as_deref()).as_deref(),
                );
                let p = Parcial::abrir(&raiz, &t.rel, &m)?;
                // Sin sitio aqui para lo que falta, ni se pide: lo confirmado
                // se queda y la vuelta lo dice.
                let carpeta = p
                    .parte()
                    .parent()
                    .map(Path::to_path_buf)
                    .unwrap_or(raiz.clone());
                if !disco::cabe(&raiz, &carpeta, (m.bytes - p.ya_tiene()).max(0) as u64) {
                    disco::marcar_sin_espacio(&raiz);
                    self.apuntar(&t.rel, "sin sitio");
                    return Ok(Preparo::Hecho(Final::Saltado));
                }
                hecho.ahorrados += p.ya_tiene();
                e.parcial = Some(p);
                e.m = m;
            }
            Some(m) => {
                if r.saltado {
                    self.apuntar(&t.rel, "sin sitio alli");
                    return Ok(Preparo::Hecho(Final::Saltado));
                }
                let Some(faltan) = r.faltan else {
                    return Ok(Preparo::Hecho(Final::Clasico));
                };
                self.apuntar(&t.rel, "manifiesto");
                let mut faltan: Vec<u32> = faltan
                    .into_iter()
                    .filter(|i| (0..i64::from(m.cuantos())).contains(i))
                    .map(|i| i as u32)
                    .collect();
                faltan.sort_unstable();
                faltan.dedup();
                hecho.ahorrados += (0..m.cuantos())
                    .filter(|i| faltan.binary_search(i).is_err())
                    .map(|i| m.largo_de(i) as i64)
                    .sum::<i64>();
                e.faltan_alli = faltan.into();
                e.m = m;
            }
        }
        Ok(Preparo::Sigue(Box::new(e)))
    }

    /// **Los archivos pequenos, varios de una vez** (27-dic-2026): cada foto
    /// costaba dos idas y vueltas mas despues de su manifiesto. Ahora se
    /// piden (o se mandan, con su `trozos_fin` detras) todas las que caben
    /// en una ventana y luego se leen las respuestas. Quien responde atiende
    /// en orden, asi que un PinDesk de antes lo entiende igual. Lo que no
    /// salga a la primera se queda en `estados` y sigue por la cola.
    fn pequenos_de_seguido(
        &mut self,
        tareas: &[Tarea],
        estados: &mut HashMap<usize, Estado>,
        salida: &mut [Option<Final>],
        ceder: bool,
        avance: &mut dyn FnMut(usize, u64),
    ) -> Resultado<()> {
        let de_seguido = self.de_seguido();
        if de_seguido < 2 {
            return Ok(());
        }
        // Lo que una pantalla espera ya, por la cola, que lo adelanta.
        let urgentes = urgencias::pedidos_de(tareas.iter().map(|t| &t.rel));
        let mut son: Vec<usize> = estados
            .iter()
            .filter(|(i, e)| e.m.bytes <= PEQUENO && !urgentes.contains(&tareas[**i].rel))
            .map(|(i, _)| *i)
            .collect();
        son.sort_by_key(|i| tareas[*i].orden);
        // En un solo sentido, como los manifiestos: lo que cabe de seguido
        // de uno y despues lo del otro.
        for son in son
            .chunks(de_seguido)
            .flat_map(|t| por_sentido(t, tareas))
            .collect::<Vec<_>>()
        {
            self.tanda_de_pequenos(&son, tareas, estados, salida, ceder, avance)?;
        }
        Ok(())
    }

    /// Los de [Self::pequenos_de_seguido] de un mismo sentido, en tandas que
    /// no pesen mas de [JUNTOS].
    fn tanda_de_pequenos(
        &mut self,
        son: &[usize],
        tareas: &[Tarea],
        estados: &mut HashMap<usize, Estado>,
        salida: &mut [Option<Final>],
        ceder: bool,
        avance: &mut dyn FnMut(usize, u64),
    ) -> Resultado<()> {
        let mut quedan = son;
        while !quedan.is_empty() {
            if ceder {
                self.ceder_si_toca()?;
            }
            // Con nada en el cable, lo que una pantalla espera ya.
            self.los_urgentes(tareas, estados, salida, ceder, avance)?;
            let (mut hasta, mut bytes) = (0, 0);
            for i in quedan {
                // Alguno pudo adelantarse por urgente.
                let b = estados.get(i).map_or(0, |e| e.m.bytes);
                if hasta > 0 && bytes + b > JUNTOS {
                    break;
                }
                bytes += b;
                hasta += 1;
            }
            let (esta, luego) = quedan.split_at(hasta);
            quedan = luego;
            let mut van = Vec::new();
            for &i in esta.iter().filter(|i| estados.contains_key(*i)) {
                let (t, e) = (&tareas[i], &estados[&i]);
                match t.sentido {
                    Sentido::Traer => {
                        let faltan = e.parcial.as_ref().map(Parcial::faltan).unwrap_or_default();
                        self.anotar(tz::PIDE, Some(&t.chat), Some(&t.rel));
                        enviar(&mut self.canal, &peticion_de_trozos(tz::PIDE, t, e, &faltan))?;
                        van.push((i, faltan));
                    }
                    Sentido::Mandar => {
                        let faltan: Vec<u32> = e.faltan_alli.iter().copied().collect();
                        let f = self.disco.ruta(&t.chat, &t.rel);
                        // Se leen antes de prometerlos.
                        let datos: Option<Vec<Vec<u8>>> = faltan
                            .iter()
                            .map(|&i| {
                                let mut d = tz::leer(&f, &e.m, i).ok()?;
                                (tz::sha(&d) == e.m.hashes[i as usize]).then(|| {
                                    al_salir(&t.rel, i, &mut d);
                                    d
                                })
                            })
                            .collect();
                        // Cambio aqui: por la cola, que lo dice.
                        let Some(datos) = datos else { continue };
                        self.anotar(tz::VAN, Some(&t.chat), Some(&t.rel));
                        enviar(&mut self.canal, &peticion_de_trozos(tz::VAN, t, e, &faltan))?;
                        for d in &datos {
                            self.canal.mandar(Tipo::Trozo, d)?;
                        }
                        enviar(&mut self.canal, &peticion_de_trozos(tz::FIN, t, e, &[]))?;
                        van.push((i, faltan));
                    }
                }
            }
            for (i, faltan) in van {
                let t = &tareas[i];
                let fin = match t.sentido {
                    Sentido::Traer => {
                        self.anotar(tz::PIDE, Some(&t.chat), Some(&t.rel));
                        self.leer_un_pequeno(t, &faltan, estados.get_mut(&i), i, avance)?
                    }
                    Sentido::Mandar => {
                        self.anotar(tz::VAN, Some(&t.chat), Some(&t.rel));
                        let van = respuesta_o_no(&mut self.canal)?;
                        let fin = respuesta_o_no(&mut self.canal)?;
                        let bien = |r: &Option<RespuestaDeTrozos>| {
                            r.as_ref().is_some_and(|r| !r.saltado && r.malos.is_empty())
                        };
                        if bien(&van)
                            && bien(&fin)
                            && let Some(e) = estados.get(&i)
                        {
                            for x in &faltan {
                                self.apuntar(&t.rel, format!("trozo {x}"));
                            }
                            avance(i, e.m.bytes.max(0) as u64);
                            let r = fin.and_then(|r| r.resumen);
                            Some(Final::Puesto(r.unwrap_or_else(|| e.m.resumen.clone())))
                        } else {
                            None
                        }
                    }
                };
                if let Some(f) = fin {
                    salida[i] = Some(f);
                    estados.remove(&i);
                    self.apuntar(&t.rel, "acabado");
                }
            }
        }
        Ok(())
    }

    /// **Lo que una pantalla espera ya** ([`urgencias`]), entre tanda y tanda
    /// de los pequenos (Android 6d371099): pasa delante de todos los que
    /// quedan, y lo ultimo que se pidio, primero. Un video que se abre a
    /// mitad de mil fotos no espera a las mil.
    fn los_urgentes(
        &mut self,
        tareas: &[Tarea],
        estados: &mut HashMap<usize, Estado>,
        salida: &mut [Option<Final>],
        ceder: bool,
        avance: &mut dyn FnMut(usize, u64),
    ) -> Resultado<()> {
        let aj = tz::ajustes();
        let mut cola = ColaDeTrozos::nueva(aj);
        loop {
            for rel in urgencias::pedidos_de(estados.keys().map(|i| &tareas[*i].rel)) {
                for (i, e) in estados.iter().filter(|(i, _)| tareas[**i].rel == rel) {
                    cola.meter(TareaDeCola {
                        clave: *i,
                        bytes: e.m.bytes,
                        orden: tareas[*i].orden,
                    });
                    cola.urgente(i);
                }
                urgencias::olvidar(&rel);
                self.apuntar(&rel, "urgente");
            }
            let Some(i) = cola.siguiente() else {
                return Ok(());
            };
            if ceder {
                self.ceder_si_toca()?;
            }
            let t = &tareas[i];
            let Some(e) = estados.get_mut(&i) else {
                cola.acabada(&i);
                continue;
            };
            let mut movido = |n: u64| avance(i, n);
            let r = match t.sentido {
                Sentido::Traer => self.ventana_de_traer(t, e, &aj, &mut movido)?,
                Sentido::Mandar => self.ventana_de_mandar(t, e, &aj, &mut movido)?,
            };
            if let Some(f) = r {
                salida[i] = Some(f);
                cola.acabada(&i);
                estados.remove(&i);
                self.apuntar(&t.rel, "acabado");
            }
        }
    }

    /// La respuesta a un `trozos_pide` de los que fueron seguidos.
    fn leer_un_pequeno(
        &mut self,
        t: &Tarea,
        faltan: &[u32],
        e: Option<&mut Estado>,
        i: usize,
        avance: &mut dyn FnMut(usize, u64),
    ) -> Resultado<Option<Final>> {
        let Some(r) = respuesta_o_no(&mut self.canal)? else {
            return Ok(None);
        };
        if r.cambiado {
            // Alli ya es otra version: la cola la pide otra vez y lo dice.
            return Ok(None);
        }
        let (llegados, corte) = recibir_trozos(&mut self.canal, faltan.len());
        let Some(p) = e.and_then(|e| e.parcial.as_mut()) else {
            return corte.map_or(Ok(None), Err);
        };
        let trozos: Vec<(u32, &[u8])> = faltan
            .iter()
            .copied()
            .zip(llegados.iter().map(Vec::as_slice))
            .collect();
        let (puestos, en_disco) = p.poner(&trozos);
        if let Some(c) = corte {
            return Err(c);
        }
        if en_disco.is_err() {
            disco::marcar_sin_espacio(&self.disco.raiz());
            self.apuntar(&t.rel, "sin sitio");
            return Ok(Some(Final::Saltado));
        }
        for ((x, datos), puesto) in trozos.into_iter().zip(puestos) {
            if puesto {
                avance(i, datos.len() as u64);
            }
            self.apuntar(&t.rel, format!("{} {x}", if puesto { "trozo" } else { "malo" }));
        }
        if !p.faltan().is_empty() || !p.comprobar()?.is_empty() {
            return Ok(None);
        }
        if !p.instalar(self.disco, &t.chat).unwrap_or(false) {
            return Ok(Some(Final::Saltado));
        }
        previas::quitar(&self.disco.raiz(), &t.rel);
        Ok(Some(Final::Puesto(p.manifiesto.resumen.clone())))
    }

    /// Apunta un fallo del trozo `i`; `true` si ya son demasiados.
    fn fallo_de_trozo(e: &mut Estado, i: u32, aj: &Ajustes) -> bool {
        let n = e.fallos.entry(i).or_insert(0);
        *n += 1;
        *n > aj.reintentos
    }

    /// Una ventana de lo que se trae. `Some` si el archivo acabo.
    fn ventana_de_traer(
        &mut self,
        t: &Tarea,
        e: &mut Estado,
        aj: &Ajustes,
        movido: &mut dyn FnMut(u64),
    ) -> Resultado<Option<Final>> {
        let pedidos: Vec<u32> = match e.parcial.as_ref() {
            Some(p) => p.faltan().into_iter().take(aj.ventana()).collect(),
            None => return Ok(Some(Final::Saltado)),
        };
        if pedidos.is_empty() {
            return self.acabar_trozos(t, e, aj);
        }
        let r = match self.pedir_trozos(&PeticionDeTrozos {
            t: tz::PIDE.into(),
            chat: Some(t.chat.clone()),
            ruta: Some(t.rel.clone()),
            trozo: e.m.trozo,
            resumen: Some(e.m.resumen.clone()),
            indices: indices(&pedidos),
            ..Default::default()
        }) {
            // Ya no lo tiene o no lo puede leer: este se queda para otra vez.
            Err(x) if x.no_pudo().is_some() => return Ok(Some(Final::Saltado)),
            r => r?,
        };
        if r.cambiado {
            // Alli ya es otra version: lo de esta no sirve.
            if let Some(p) = e.parcial.take() {
                p.borrar();
            }
            self.apuntar(&t.rel, "cambiado");
            return Ok(Some(Final::Saltado));
        }
        // Se leen todos los prometidos antes de nada: dejar alguno en el
        // cable descuadraria la conversacion.
        let (llegados, corte) = recibir_trozos(&mut self.canal, pedidos.len());
        let Some(p) = e.parcial.as_mut() else {
            return Ok(Some(Final::Saltado));
        };
        let trozos: Vec<(u32, &[u8])> = pedidos
            .iter()
            .copied()
            .zip(llegados.iter().map(Vec::as_slice))
            .collect();
        let (puestos, en_disco) = p.poner(&trozos);
        // Cortada a mitad de la ventana: lo que llego ya esta confirmado.
        if let Some(c) = corte {
            return Err(c);
        }
        if en_disco.is_err() {
            // El disco se lleno a medias: lo confirmado se queda.
            disco::marcar_sin_espacio(&self.disco.raiz());
            self.apuntar(&t.rel, "sin sitio");
            return Ok(Some(Final::Saltado));
        }
        let mut demasiados = false;
        for ((i, datos), puesto) in trozos.into_iter().zip(puestos) {
            if puesto {
                movido(datos.len() as u64);
                self.apuntar(&t.rel, format!("trozo {i}"));
            } else {
                self.apuntar(&t.rel, format!("malo {i}"));
                demasiados |= Self::fallo_de_trozo(e, i, aj);
            }
        }
        if demasiados {
            return Ok(Some(Final::Saltado));
        }
        if e.parcial.as_ref().is_some_and(|p| p.faltan().is_empty()) {
            return self.acabar_trozos(t, e, aj);
        }
        Ok(None)
    }

    /// Una ventana de lo que se manda. `Some` si el archivo acabo.
    fn ventana_de_mandar(
        &mut self,
        t: &Tarea,
        e: &mut Estado,
        aj: &Ajustes,
        movido: &mut dyn FnMut(u64),
    ) -> Resultado<Option<Final>> {
        if e.faltan_alli.is_empty() {
            return self.acabar_trozos(t, e, aj);
        }
        let f = self.disco.ruta(&t.chat, &t.rel);
        let mut van = Vec::new();
        while van.len() < aj.ventana()
            && let Some(i) = e.faltan_alli.pop_front()
        {
            van.push(i);
        }
        // Se leen antes de prometerlos: si alguno ya no es el del
        // manifiesto, el archivo cambio aqui y no sale nada.
        let mut datos = Vec::with_capacity(van.len());
        for &i in &van {
            match tz::leer(&f, &e.m, i) {
                Ok(d) if tz::sha(&d) == e.m.hashes[i as usize] => {
                    let mut d = d;
                    al_salir(&t.rel, i, &mut d);
                    datos.push(d);
                }
                _ => {
                    self.apuntar(&t.rel, "cambiado");
                    return Ok(Some(Final::Saltado));
                }
            }
        }
        self.anotar(tz::VAN, Some(&t.chat), Some(&t.rel));
        enviar(
            &mut self.canal,
            &PeticionDeTrozos {
                t: tz::VAN.into(),
                chat: Some(t.chat.clone()),
                ruta: Some(t.rel.clone()),
                resumen: Some(e.m.resumen.clone()),
                indices: indices(&van),
                ..Default::default()
            },
        )?;
        for d in &datos {
            self.canal.mandar(Tipo::Trozo, d)?;
            movido(d.len() as u64);
        }
        let r = match leer_respuesta_de_trozos(&mut self.canal) {
            Err(x) if x.no_pudo().is_some() => return Ok(Some(Final::Saltado)),
            r => r?,
        };
        if r.saltado {
            return Ok(Some(Final::Saltado));
        }
        let malos: Vec<u32> = van
            .iter()
            .copied()
            .filter(|i| r.malos.contains(&i64::from(*i)))
            .collect();
        for &i in &van {
            let que = if malos.contains(&i) { "malo" } else { "trozo" };
            self.apuntar(&t.rel, format!("{que} {i}"));
        }
        for &i in malos.iter().rev() {
            if Self::fallo_de_trozo(e, i, aj) {
                return Ok(Some(Final::Saltado));
            }
            e.faltan_alli.push_front(i);
        }
        if e.faltan_alli.is_empty() {
            return self.acabar_trozos(t, e, aj);
        }
        Ok(None)
    }

    /// **Todo confirmado**: se comprueba el archivo entero y se pone en su
    /// sitio (aqui o alli). `None` si hay trozos que repetir.
    fn acabar_trozos(
        &mut self,
        t: &Tarea,
        e: &mut Estado,
        aj: &Ajustes,
    ) -> Resultado<Option<Final>> {
        let raiz = self.disco.raiz();
        if t.sentido == Sentido::Traer {
            let Some(p) = e.parcial.as_mut() else {
                return Ok(Some(Final::Saltado));
            };
            let malos = p.comprobar()?;
            if !malos.is_empty() {
                let lista: Vec<String> = malos.iter().map(u32::to_string).collect();
                self.apuntar(&t.rel, format!("repetir {}", lista.join(",")));
                e.comprobaciones += 1;
                return Ok((e.comprobaciones > aj.reintentos).then_some(Final::Saltado));
            }
            if !p.instalar(self.disco, &t.chat).unwrap_or(false) {
                return Ok(Some(Final::Saltado));
            }
            previas::quitar(&raiz, &t.rel);
            return Ok(Some(Final::Puesto(e.m.resumen.clone())));
        }
        let r = match self.pedir_trozos(&PeticionDeTrozos {
            t: tz::FIN.into(),
            chat: Some(t.chat.clone()),
            ruta: Some(t.rel.clone()),
            resumen: Some(e.m.resumen.clone()),
            ..Default::default()
        }) {
            Err(x) if x.no_pudo().is_some() => return Ok(Some(Final::Saltado)),
            r => r?,
        };
        if r.saltado {
            return Ok(Some(Final::Saltado));
        }
        let mut malos: Vec<u32> = r
            .malos
            .iter()
            .filter(|i| (0..i64::from(e.m.cuantos())).contains(*i))
            .map(|i| *i as u32)
            .collect();
        malos.sort_unstable();
        malos.dedup();
        if !malos.is_empty() {
            let lista: Vec<String> = malos.iter().map(u32::to_string).collect();
            self.apuntar(&t.rel, format!("repetir {}", lista.join(",")));
            e.comprobaciones += 1;
            if e.comprobaciones > aj.reintentos {
                return Ok(Some(Final::Saltado));
            }
            e.faltan_alli.extend(malos);
            return Ok(None);
        }
        Ok(Some(Final::Puesto(
            r.resumen.unwrap_or_else(|| e.m.resumen.clone()),
        )))
    }
}

// ------------------------------------------------------------ quien responde

impl<D: Disco + ?Sized> Respondedor<'_, D> {
    /// **Las cinco peticiones de los trozos** (§5). Solo con quien lo
    /// negocio; si no, «No sé qué es», tragando lo que traiga detras.
    pub(super) fn atender_trozos<F: Read + Write>(
        &self,
        canal: &mut Canal<F>,
        p: &Peticion,
        cruda: &[u8],
        con: &mut Conexion,
    ) -> Resultado<()> {
        if p.t == tz::VAN {
            return self.recibir_ventana(canal, cruda, con);
        }
        if !con.trozos {
            return Err(fallo(format!("No sé qué es «{}»", p.t)));
        }
        let q: PeticionDeTrozos = serde_json::from_slice(cruda)?;
        match p.t.as_str() {
            tz::DAME => self.trozos_dame(canal, &q, con),
            tz::PIDE => self.trozos_pide(canal, &q, con),
            tz::PON => self.trozos_pon(canal, &q, con),
            tz::FIN => self.trozos_fin(canal, &q, con),
            otra => Err(fallo(format!("No sé qué es «{otra}»"))),
        }
    }

    /// Lo que `dame` comprueba: ruta permitida, no de texto, del chat y que
    /// existe.
    fn legible(&self, q: &PeticionDeTrozos, con: &mut Conexion) -> Resultado<(String, PathBuf)> {
        let d = self.disco;
        let c = q.chat.clone().ok_or_else(|| fallo("Falta el chat"))?;
        let rel = q.ruta.clone().ok_or_else(|| fallo("Falta la ruta"))?;
        if !(permitida(&rel) && !es_texto(&rel) && suyo(d, &mut con.alcances, &c, &rel)?) {
            return Err(fallo(format!("No es de este chat: {rel}")));
        }
        let f = d.ruta(&c, &rel);
        if !f.is_file() {
            return Err(fallo(format!("No está: {rel}")));
        }
        Ok((rel, f))
    }

    /// Lo que `pon` comprueba: ruta permitida, binaria, que no se junte al
    /// llegar (eso va por `pon`, que junta) y con chat.
    fn escribible(&self, q: &PeticionDeTrozos) -> Resultado<(String, String)> {
        let c = q
            .chat
            .clone()
            .filter(|c| !c.trim().is_empty() && !turno::es_local(Some(c)))
            .ok_or_else(|| fallo("Falta el chat"))?;
        let rel = q.ruta.clone().ok_or_else(|| fallo("Falta la ruta"))?;
        if !permitida(&rel) || es_texto(&rel) || disco::se_junta_al_llegar(&rel) {
            return Err(fallo(format!("No es de este chat: {rel}")));
        }
        Ok((c, rel))
    }

    fn nombre(rel: &str) -> &str {
        rel.rsplit('/').next().unwrap_or(rel)
    }

    fn trozos_dame<F: Read + Write>(
        &self,
        canal: &mut Canal<F>,
        q: &PeticionDeTrozos,
        con: &mut Conexion,
    ) -> Resultado<()> {
        let (rel, f) = self.legible(q, con)?;
        let trozo = if tz::trozo_valido(q.trozo) {
            q.trozo
        } else {
            tz::ajustes().trozo
        };
        let m = tz::manifiesto_recordado(&f, trozo)?;
        let previa = if q.con_previa {
            tz::previa_a_texto(previas::sacar(&f, &rel).as_deref())
        } else {
            None
        };
        enviar(
            canal,
            &RespuestaDeTrozos {
                manifiesto: Some(m),
                previa,
                ..Default::default()
            },
        )
    }

    fn trozos_pide<F: Read + Write>(
        &self,
        canal: &mut Canal<F>,
        q: &PeticionDeTrozos,
        con: &mut Conexion,
    ) -> Resultado<()> {
        let (rel, f) = self.legible(q, con)?;
        if q.indices.is_empty() || q.indices.len() > tz::INDICES_MAXIMOS {
            return Err(fallo(format!(
                "Pide entre 1 y {} trozos",
                tz::INDICES_MAXIMOS
            )));
        }
        // La version: la del manifiesto que se dio. Si ya no es esa, se dice
        // y no va nada.
        let trozo = if tz::trozo_valido(q.trozo) {
            q.trozo
        } else {
            tz::ajustes().trozo
        };
        let m = tz::manifiesto_recordado(&f, trozo).ok();
        let Some(m) = m.filter(|m| Some(&m.resumen) == q.resumen.as_ref()) else {
            return enviar(
                canal,
                &RespuestaDeTrozos {
                    cambiado: true,
                    ..Default::default()
                },
            );
        };
        if !q
            .indices
            .iter()
            .all(|i| (0..i64::from(m.cuantos())).contains(i))
        {
            return Err(fallo("Trozo fuera del archivo"));
        }
        (self.estado)(&format!("Mandando {}", Self::nombre(&rel)));
        // Se leen todos antes de contestar: si algo falla, un error y no
        // trozos a medias.
        let mut datos = Vec::with_capacity(q.indices.len());
        for &i in &q.indices {
            let mut d = tz::leer(&f, &m, i as u32)?;
            al_salir(&rel, i as u32, &mut d);
            datos.push(d);
        }
        enviar(canal, &RespuestaDeTrozos::default())?;
        for d in &datos {
            canal.mandar(Tipo::Trozo, d)?;
        }
        Ok(())
    }

    fn trozos_pon<F: Read + Write>(
        &self,
        canal: &mut Canal<F>,
        q: &PeticionDeTrozos,
        con: &mut Conexion,
    ) -> Resultado<()> {
        let (c, rel) = self.escribible(q)?;
        let m = q
            .manifiesto
            .clone()
            .filter(Manifiesto::valido)
            .ok_or_else(|| fallo("Manifiesto no válido"))?;
        let raiz = self.disco.raiz();
        let parcial = Parcial::abrir(&raiz, &rel, &m)?;
        // Lo que falta del `.parte` (al acabar se renombra, sin copia).
        let carpeta = parcial
            .parte()
            .parent()
            .map(Path::to_path_buf)
            .unwrap_or(raiz.clone());
        if !disco::cabe(
            &raiz,
            &carpeta,
            (m.bytes - parcial.ya_tiene()).max(0) as u64,
        ) {
            disco::marcar_sin_espacio(&raiz);
            return enviar(
                canal,
                &RespuestaDeTrozos {
                    saltado: true,
                    ..Default::default()
                },
            );
        }
        previas::guardar(
            &raiz,
            &rel,
            tz::previa_de_texto(q.previa.as_deref()).as_deref(),
        );
        let faltan = indices(&parcial.faltan());
        con.alcances.remove(&c);
        con.conocidos.remove(&rel);
        con.llegando.insert(rel, parcial);
        enviar(
            canal,
            &RespuestaDeTrozos {
                faltan: Some(faltan),
                ..Default::default()
            },
        )
    }

    /// `trozos_van`: **primero se leen todos los tramos** y luego, si hay
    /// a quien, se confirman los buenos.
    fn recibir_ventana<F: Read + Write>(
        &self,
        canal: &mut Canal<F>,
        cruda: &[u8],
        con: &mut Conexion,
    ) -> Resultado<()> {
        let q: PeticionDeTrozos =
            serde_json::from_slice(cruda).map_err(|_| corte("«trozos_van» ilegible"))?;
        if q.indices.len() > tz::INDICES_MAXIMOS {
            return Err(corte("Demasiados trozos en una ida"));
        }
        let (datos, corte) = recibir_trozos(canal, q.indices.len());
        // Un indice que no cabe no es de ningun archivo: sale en `malos`.
        let trozos: Vec<(u32, &[u8])> = q
            .indices
            .iter()
            .map(|i| u32::try_from(*i).unwrap_or(u32::MAX))
            .zip(datos.iter().map(Vec::as_slice))
            .collect();
        if let Some(c) = corte {
            // Cortada a mitad de la ventana: lo que llego se confirma, y la
            // vuelta siguiente sigue desde ahi.
            if con.trozos
                && let Some(p) = q.ruta.as_ref().and_then(|r| con.llegando.get_mut(r))
                && Some(&p.manifiesto.resumen) == q.resumen.as_ref()
            {
                let _ = p.poner(&trozos);
            }
            return Err(c);
        }
        if !con.trozos {
            return Err(fallo(format!("No sé qué es «{}»", tz::VAN)));
        }
        let ruta = q.ruta.clone().unwrap_or_default();
        let Some(parcial) = con
            .llegando
            .get_mut(&ruta)
            .filter(|p| Some(&p.manifiesto.resumen) == q.resumen.as_ref())
        else {
            return Err(fallo(format!("Sin «{}» de {ruta}", tz::PON)));
        };
        (self.estado)(&format!("Recibiendo {}", Self::nombre(&ruta)));
        let (puestos, _) = parcial.poner(&trozos);
        let malos = q
            .indices
            .iter()
            .zip(puestos)
            .filter(|(_, bueno)| !bueno)
            .map(|(i, _)| *i)
            .collect();
        enviar(
            canal,
            &RespuestaDeTrozos {
                malos,
                ..Default::default()
            },
        )
    }

    fn trozos_fin<F: Read + Write>(
        &self,
        canal: &mut Canal<F>,
        q: &PeticionDeTrozos,
        con: &mut Conexion,
    ) -> Resultado<()> {
        let (c, rel) = self.escribible(q)?;
        let Some(parcial) = con
            .llegando
            .get_mut(&rel)
            .filter(|p| Some(&p.manifiesto.resumen) == q.resumen.as_ref())
        else {
            return Err(fallo(format!("Sin «{}» de {rel}", tz::PON)));
        };
        let malos = parcial.comprobar()?;
        if !malos.is_empty() {
            return enviar(
                canal,
                &RespuestaDeTrozos {
                    malos: indices(&malos),
                    ..Default::default()
                },
            );
        }
        let puesto = parcial.instalar(self.disco, &c).unwrap_or(false);
        let resumen = parcial.manifiesto.resumen.clone();
        con.llegando.remove(&rel);
        con.conocidos.remove(&rel);
        con.alcances.remove(&c);
        if !puesto {
            return enviar(
                canal,
                &RespuestaDeTrozos {
                    saltado: true,
                    ..Default::default()
                },
            );
        }
        previas::quitar(&self.disco.raiz(), &rel);
        enviar(
            canal,
            &RespuestaDeTrozos {
                resumen: Some(resumen),
                ..Default::default()
            },
        )
    }
}

/// **Solo para las pruebas**: ve (y puede estropear) cada trozo justo antes
/// de salir, en los dos lados, por ruta. Simula un disco o una memoria que
/// fallan sin que nadie lo note, que es lo que caza el resumen por trozo.
#[cfg(test)]
pub(crate) mod gancho {
    use std::sync::Mutex;

    type Gancho = Box<dyn Fn(u32, &mut [u8]) + Send>;
    static GANCHOS: Mutex<Vec<(String, Gancho)>> = Mutex::new(Vec::new());

    pub fn poner(rel: &str, f: Gancho) {
        GANCHOS.lock().unwrap().push((rel.to_string(), f));
    }

    pub fn quitar(rel: &str) {
        GANCHOS.lock().unwrap().retain(|(r, _)| r != rel);
    }

    pub(super) fn aplicar(rel: &str, i: u32, d: &mut [u8]) {
        for (r, f) in GANCHOS.lock().unwrap().iter() {
            if r == rel {
                f(i, d);
            }
        }
    }
}

#[cfg(not(test))]
mod gancho {
    pub(super) fn aplicar(_rel: &str, _i: u32, _d: &mut [u8]) {}
}
