//! Porte fiel de perfect-freehand 1.2.0 (MIT, Copyright (c) 2021 Stephen
//! Ruiz Ltd): `getStrokePoints` y `getStrokeOutlinePoints`.
//!
//! Origen: npm `perfect-freehand@1.2.0`, la version que fija Excalidraw
//! `afa3a65` en `packages/excalidraw/package.json`. No la del repositorio
//! de perfect-freehand, que va por delante.
//!
//! # Por que f64 y bucles que suman el paso
//!
//! La referencia es JavaScript: todo es f64 y los arcos se trazan con
//! `for (t = 0; t <= 1; t += 1/13)`. Sumar 1/13 trece veces no da 1 exacto,
//! y de eso depende si sale la ultima vuelta del bucle. Un porte "limpio"
//! con `0..=13` daria un punto de mas o de menos en algunas tapas y el
//! oraculo lo cazaria. Asi que se copia el bucle tal cual, en f64.
//!
//! # Que NO se porta
//!
//! El afilado (`taper`) y las tapas planas: Excalidraw no los usa. Con
//! `taper = 0` y `cap = true` sus ramas son codigo muerto.

pub type V = [f64; 2];

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Entrada {
    pub x: f64,
    pub y: f64,
    /// `None` equivale al `undefined` de JavaScript: se usa la presion por
    /// defecto (0,25 el primer punto, 0,5 el resto).
    pub presion: Option<f64>,
}

#[derive(Debug, Clone, Copy)]
pub struct Opciones {
    pub size: f64,
    pub thinning: f64,
    pub smoothing: f64,
    pub streamline: f64,
    pub simular_presion: bool,
    pub last: bool,
    pub easing: fn(f64) -> f64,
}

/// easeOutSine, el easing que pasa Excalidraw.
pub fn seno(t: f64) -> f64 {
    (t * std::f64::consts::PI / 2.0).sin()
}

const RATE_OF_PRESSURE_CHANGE: f64 = 0.275;
const FIXED_PI: f64 = std::f64::consts::PI + 0.0001;
const START_CAP_SEGMENTS: f64 = 13.0;
const END_CAP_SEGMENTS: f64 = 29.0;
const CORNER_CAP_SEGMENTS: f64 = 13.0;
const END_NOISE_THRESHOLD: f64 = 3.0;
const MIN_STREAMLINE_T: f64 = 0.15;
const STREAMLINE_T_RANGE: f64 = 0.85;
const MIN_RADIUS: f64 = 0.01;
const DEFAULT_FIRST_PRESSURE: f64 = 0.25;
const DEFAULT_PRESSURE: f64 = 0.5;

fn add(a: V, b: V) -> V {
    [a[0] + b[0], a[1] + b[1]]
}
fn sub(a: V, b: V) -> V {
    [a[0] - b[0], a[1] - b[1]]
}
fn mul(a: V, n: f64) -> V {
    [a[0] * n, a[1] * n]
}
fn neg(a: V) -> V {
    [-a[0], -a[1]]
}
fn per(a: V) -> V {
    [a[1], -a[0]]
}
fn dpr(a: V, b: V) -> f64 {
    a[0] * b[0] + a[1] * b[1]
}
fn uni(a: V) -> V {
    let l = a[0].hypot(a[1]);
    [a[0] / l, a[1] / l]
}
fn dist(a: V, b: V) -> f64 {
    (a[1] - b[1]).hypot(a[0] - b[0])
}
fn dist2(a: V, b: V) -> f64 {
    let d = sub(a, b);
    d[0] * d[0] + d[1] * d[1]
}
fn lrp(a: V, b: V, t: f64) -> V {
    add(a, mul(sub(b, a), t))
}
fn prj(a: V, b: V, c: f64) -> V {
    add(a, mul(b, c))
}
fn rot_around(a: V, c: V, r: f64) -> V {
    let (s, co) = (r.sin(), r.cos());
    let (px, py) = (a[0] - c[0], a[1] - c[1]);
    [px * co - py * s + c[0], px * s + py * co + c[1]]
}

#[derive(Debug, Clone, Copy)]
struct PuntoTrazo {
    point: V,
    pressure: f64,
    vector: V,
    distance: f64,
    running_length: f64,
}

/// `presion >= 0` en JavaScript: `undefined` y `NaN` no valen.
fn valida(p: Option<f64>) -> Option<f64> {
    p.filter(|v| *v >= 0.0)
}

fn puntos_del_trazo(entrada: &[Entrada], o: &Opciones) -> Vec<PuntoTrazo> {
    if entrada.is_empty() {
        return Vec::new();
    }
    // Solo se copia la entrada si hay que inventar puntos (uno o dos): un
    // trazo de verdad se lee tal cual (Android 10360749, sin listas
    // intermedias por punto).
    let mut corta: Vec<Entrada> = Vec::new();
    let pts: &[Entrada] = if entrada.len() > 2 {
        entrada
    } else {
        corta.extend_from_slice(entrada);
        // Dos puntos se convierten en cinco. `lrp` del original devuelve
        // solo x,y, asi que los interpolados PIERDEN la presion: se copia
        // eso.
        if corta.len() == 2 {
            let ultimo = corta[1];
            corta.truncate(1);
            for i in 1..5 {
                let q = lrp(
                    [corta[0].x, corta[0].y],
                    [ultimo.x, ultimo.y],
                    i as f64 / 4.0,
                );
                corta.push(Entrada {
                    x: q[0],
                    y: q[1],
                    presion: None,
                });
            }
        }
        // Uno se duplica desplazado (1,1), este SI conserva la presion.
        if corta.len() == 1 {
            let p = corta[0];
            corta.push(Entrada {
                x: p.x + 1.0,
                y: p.y + 1.0,
                presion: p.presion,
            });
        }
        &corta
    };

    let mut alisado = Alisado::nuevo(o, pts[0]);
    let max = pts.len() - 1;
    for (i, p) in pts.iter().enumerate().skip(1) {
        alisado.paso(i, max, *p);
    }
    let mut salida = alisado.salida;
    con_el_primer_vector(&mut salida);
    salida
}

/// El primero hereda el vector del segundo: solo no tiene direccion.
fn con_el_primer_vector(salida: &mut [PuntoTrazo]) {
    salida[0].vector = salida.get(1).map_or([0.0, 0.0], |s| s.vector);
}

/// **El alisado punto a punto**: el cuerpo del bucle de
/// [`puntos_del_trazo`], con su estado a la vista para que [`TrazoQueCrece`]
/// deje fija la parte asentada y rehaga solo la cola. Las dos lo usan igual,
/// asi que hacen las mismas cuentas en el mismo orden.
struct Alisado {
    t: f64,
    size: f64,
    last: bool,
    salida: Vec<PuntoTrazo>,
    alcanzado: bool,
    recorrido: f64,
    prev: PuntoTrazo,
}

/// Lo que hace falta para volver a un [`Alisado`] anterior.
#[derive(Clone, Copy)]
struct FotoAlisado {
    n: usize,
    alcanzado: bool,
    recorrido: f64,
    prev: PuntoTrazo,
}

impl Alisado {
    fn nuevo(o: &Opciones, primera: Entrada) -> Self {
        let prev = PuntoTrazo {
            point: [primera.x, primera.y],
            pressure: valida(primera.presion).unwrap_or(DEFAULT_FIRST_PRESSURE),
            vector: [1.0, 1.0],
            distance: 0.0,
            running_length: 0.0,
        };
        Self {
            t: MIN_STREAMLINE_T + (1.0 - o.streamline) * STREAMLINE_T_RANGE,
            size: o.size,
            last: o.last,
            salida: vec![prev],
            alcanzado: false,
            recorrido: 0.0,
            prev,
        }
    }

    /// La entrada `i` (de 1 a `max`, el indice de la ultima).
    fn paso(&mut self, i: usize, max: usize, p: Entrada) {
        let prev = self.prev;
        let point = if self.last && i == max {
            [p.x, p.y]
        } else {
            lrp(prev.point, [p.x, p.y], self.t)
        };
        if prev.point == point {
            return;
        }
        let distance = dist(point, prev.point);
        // El recorrido suma aunque el punto se descarte abajo: asi lo hace
        // el original, y cambia cuando se alcanza el largo minimo.
        self.recorrido += distance;
        if i < max && !self.alcanzado {
            if self.recorrido < self.size {
                return;
            }
            self.alcanzado = true;
        }
        self.prev = PuntoTrazo {
            point,
            pressure: valida(p.presion).unwrap_or(DEFAULT_PRESSURE),
            vector: uni(sub(prev.point, point)),
            distance,
            running_length: self.recorrido,
        };
        self.salida.push(self.prev);
    }

    fn foto(&self) -> FotoAlisado {
        FotoAlisado {
            n: self.salida.len(),
            alcanzado: self.alcanzado,
            recorrido: self.recorrido,
            prev: self.prev,
        }
    }

    fn volver(&mut self, f: FotoAlisado) {
        self.salida.truncate(f.n);
        self.alcanzado = f.alcanzado;
        self.recorrido = f.recorrido;
        self.prev = f.prev;
    }
}

fn simular_presion(anterior: f64, distancia: f64, size: f64) -> f64 {
    let sp = (distancia / size).min(1.0);
    let rp = (1.0 - sp).min(1.0);
    (anterior + (rp - anterior) * (sp * RATE_OF_PRESSURE_CHANGE)).min(1.0)
}

fn radio(size: f64, thinning: f64, presion: f64, easing: fn(f64) -> f64) -> f64 {
    size * easing(0.5 - thinning * (0.5 - presion))
}

fn contorno_de_puntos(puntos: &[PuntoTrazo], o: &Opciones) -> Vec<V> {
    if puntos.is_empty() || o.size <= 0.0 {
        return Vec::new();
    }
    let n = puntos.len();
    let total = puntos[n - 1].running_length;
    let mut c = Contorno::empezar(puntos, o);
    for i in 0..n {
        c.paso(puntos, i, total, i == n - 1);
    }
    match c.tapas(puntos) {
        Err(punto) => punto,
        Ok((tapa_inicio, tapa_fin)) => {
            let mut izquierda = c.izquierda;
            izquierda.reserve(tapa_fin.len() + c.derecha.len() + tapa_inicio.len());
            izquierda.extend(tapa_fin);
            izquierda.extend(c.derecha.into_iter().rev());
            izquierda.extend(tapa_inicio);
            izquierda
        }
    }
}

/// **El contorno punto a punto**: el cuerpo de [`contorno_de_puntos`] con su
/// estado a la vista. Como [`Alisado`], lo usan la funcion de siempre y
/// [`TrazoQueCrece`], con las mismas cuentas y en el mismo orden.
struct Contorno {
    size: f64,
    thinning: f64,
    simular: bool,
    easing: fn(f64) -> f64,
    min_distance: f64,
    izquierda: Vec<V>,
    derecha: Vec<V>,
    prev_pressure: f64,
    radius: f64,
    first_radius: Option<f64>,
    prev_vector: V,
    prev_left: V,
    prev_right: V,
    temp_left: V,
    temp_right: V,
    is_prev_sharp: bool,
}

/// Lo que hace falta para volver a un [`Contorno`] anterior.
#[derive(Clone, Copy)]
struct FotoContorno {
    izquierda: usize,
    derecha: usize,
    prev_pressure: f64,
    radius: f64,
    first_radius: Option<f64>,
    prev_vector: V,
    prev_left: V,
    prev_right: V,
    temp_left: V,
    temp_right: V,
    is_prev_sharp: bool,
}

impl Contorno {
    /// Necesita fijos los diez primeros puntos (la presion de partida) y el
    /// vector del primero.
    fn empezar(puntos: &[PuntoTrazo], o: &Opciones) -> Self {
        let n = puntos.len();
        let prev_pressure = puntos.iter().take(10).fold(puntos[0].pressure, |acc, p| {
            let presion = if o.simular_presion {
                simular_presion(acc, p.distance, o.size)
            } else {
                p.pressure
            };
            (acc + presion) / 2.0
        });
        let prev_left = puntos[0].point;
        Self {
            size: o.size,
            thinning: o.thinning,
            simular: o.simular_presion,
            easing: o.easing,
            min_distance: (o.size * o.smoothing).powi(2),
            izquierda: Vec::new(),
            derecha: Vec::new(),
            prev_pressure,
            // Se pisa en el primer punto que se mira (y el ultimo siempre se
            // mira): esta por fidelidad con el original.
            radius: radio(o.size, o.thinning, puntos[n - 1].pressure, o.easing),
            first_radius: None,
            prev_vector: puntos[0].vector,
            prev_left,
            prev_right: prev_left,
            temp_left: prev_left,
            temp_right: prev_left,
            is_prev_sharp: false,
        }
    }

    fn paso(&mut self, puntos: &[PuntoTrazo], i: usize, total: f64, is_last: bool) {
        let PuntoTrazo {
            point,
            vector,
            distance,
            running_length,
            mut pressure,
        } = puntos[i];
        if !is_last && total - running_length < END_NOISE_THRESHOLD {
            return;
        }
        if self.thinning != 0.0 {
            if self.simular {
                pressure = simular_presion(self.prev_pressure, distance, self.size);
            }
            self.radius = radio(self.size, self.thinning, pressure, self.easing);
        } else {
            self.radius = self.size / 2.0;
        }
        if self.first_radius.is_none() {
            self.first_radius = Some(self.radius);
        }
        // Sin afilado las dos fuerzas valen 1: queda solo el minimo.
        self.radius = self.radius.max(MIN_RADIUS);
        let radius = self.radius;

        let next_vector = if is_last {
            vector
        } else {
            puntos[i + 1].vector
        };
        let next_dpr = if is_last {
            1.0
        } else {
            dpr(vector, next_vector)
        };
        let prev_dpr = dpr(vector, self.prev_vector);
        let is_point_sharp = prev_dpr < 0.0 && !self.is_prev_sharp;
        let is_next_sharp = next_dpr < 0.0;

        if is_point_sharp || is_next_sharp {
            let offset = mul(per(self.prev_vector), radius);
            let step = 1.0 / CORNER_CAP_SEGMENTS;
            let mut t = 0.0;
            while t <= 1.0 {
                self.temp_left = rot_around(sub(point, offset), point, FIXED_PI * t);
                self.izquierda.push(self.temp_left);
                self.temp_right = rot_around(add(point, offset), point, FIXED_PI * -t);
                self.derecha.push(self.temp_right);
                t += step;
            }
            self.prev_left = self.temp_left;
            self.prev_right = self.temp_right;
            if is_next_sharp {
                self.is_prev_sharp = true;
            }
            return;
        }
        self.is_prev_sharp = false;

        if is_last {
            let offset = mul(per(vector), radius);
            self.izquierda.push(sub(point, offset));
            self.derecha.push(add(point, offset));
            return;
        }

        let offset = mul(per(lrp(next_vector, vector, next_dpr)), radius);
        self.temp_left = sub(point, offset);
        if i <= 1 || dist2(self.prev_left, self.temp_left) > self.min_distance {
            self.izquierda.push(self.temp_left);
            self.prev_left = self.temp_left;
        }
        self.temp_right = add(point, offset);
        if i <= 1 || dist2(self.prev_right, self.temp_right) > self.min_distance {
            self.derecha.push(self.temp_right);
            self.prev_right = self.temp_right;
        }
        self.prev_pressure = pressure;
        self.prev_vector = vector;
    }

    /// Las tapas del principio y del final, con todos los puntos ya pasados
    /// por [`Contorno::paso`]; o, con un solo punto, el circulo entero.
    #[allow(clippy::type_complexity)]
    fn tapas(&self, puntos: &[PuntoTrazo]) -> Result<(Vec<V>, Vec<V>), Vec<V>> {
        let n = puntos.len();
        let radius = self.radius;
        let first_point = puntos[0].point;
        let last_point = if n > 1 {
            puntos[n - 1].point
        } else {
            add(puntos[0].point, [1.0, 1.0])
        };

        // Un solo punto: un circulo. `(firstRadius || radius)` en JS: un cero
        // cuenta como ausente.
        if n == 1 {
            let r = match self.first_radius {
                Some(r) if r != 0.0 => r,
                _ => radius,
            };
            let start = prj(first_point, uni(per(sub(first_point, last_point))), -r);
            let step = 1.0 / START_CAP_SEGMENTS;
            let mut punto = Vec::new();
            let mut t = step;
            while t <= 1.0 {
                punto.push(rot_around(start, first_point, FIXED_PI * 2.0 * t));
                t += step;
            }
            return Err(punto);
        }

        let mut tapa_inicio = Vec::new();
        let step = 1.0 / START_CAP_SEGMENTS;
        let mut t = step;
        while t <= 1.0 {
            tapa_inicio.push(rot_around(self.derecha[0], first_point, FIXED_PI * t));
            t += step;
        }

        let direction = per(neg(puntos[n - 1].vector));
        let start = prj(last_point, direction, radius);
        let mut tapa_fin = Vec::new();
        let step = 1.0 / END_CAP_SEGMENTS;
        let mut t = step;
        while t < 1.0 {
            tapa_fin.push(rot_around(start, last_point, FIXED_PI * 3.0 * t));
            t += step;
        }
        Ok((tapa_inicio, tapa_fin))
    }

    /// El contorno cerrado, sin gastar el estado (para seguir creciendo).
    fn cerrado(&self, puntos: &[PuntoTrazo]) -> Vec<V> {
        match self.tapas(puntos) {
            Err(punto) => punto,
            Ok((tapa_inicio, tapa_fin)) => {
                let mut v = Vec::with_capacity(
                    self.izquierda.len() + tapa_fin.len() + self.derecha.len() + tapa_inicio.len(),
                );
                v.extend_from_slice(&self.izquierda);
                v.extend(tapa_fin);
                v.extend(self.derecha.iter().rev());
                v.extend(tapa_inicio);
                v
            }
        }
    }

    fn foto(&self) -> FotoContorno {
        FotoContorno {
            izquierda: self.izquierda.len(),
            derecha: self.derecha.len(),
            prev_pressure: self.prev_pressure,
            radius: self.radius,
            first_radius: self.first_radius,
            prev_vector: self.prev_vector,
            prev_left: self.prev_left,
            prev_right: self.prev_right,
            temp_left: self.temp_left,
            temp_right: self.temp_right,
            is_prev_sharp: self.is_prev_sharp,
        }
    }

    fn volver(&mut self, f: FotoContorno) {
        self.izquierda.truncate(f.izquierda);
        self.derecha.truncate(f.derecha);
        self.prev_pressure = f.prev_pressure;
        self.radius = f.radius;
        self.first_radius = f.first_radius;
        self.prev_vector = f.prev_vector;
        self.prev_left = f.prev_left;
        self.prev_right = f.prev_right;
        self.temp_left = f.temp_left;
        self.temp_right = f.temp_right;
        self.is_prev_sharp = f.is_prev_sharp;
    }
}

// -------------------------------------------------------------------------
// El trazo en curso: lo asentado se recuerda y solo se rehace la cola
// -------------------------------------------------------------------------

/// Cuantas muestras del final puede mover todavia el asiento al llegar mas:
/// sus tres pasadas miran un vecino por lado, asi que anadir un punto mueve
/// como mucho los cuatro ultimos. Una de holgura.
const COLA_DEL_ASIENTO: usize = 5;

/// **El contorno del trazo que se esta dibujando, sin rehacerlo entero en
/// cada fotograma** (como `TrazoQueCrece` de Android 77bdc980).
///
/// Mientras se dibuja, cada fotograma trae el mismo trazo con algun punto
/// mas, y [`contorno`] lo rehacia de punta a punta (medio milisegundo a los
/// 5.000 puntos). Pero casi todo eso ya no puede cambiar:
///
/// - El asiento ([`asentar_entrada`]): tres pasadas que miran un vecino por
///   lado. Lo que queda a [`COLA_DEL_ASIENTO`] del final es definitivo, y la
///   cola se asienta en una ventana con tres puntos de antes (lo que necesitan
///   las tres pasadas para salir exactas).
/// - El alisado encadena cada punto con el anterior y solo trata distinto el
///   ultimo: lo de antes de la cola, definitivo.
/// - El contorno mira un punto hacia delante y se salta los que quedan a
///   menos de `END_NOISE_THRESHOLD` del final. El recorrido solo crece, asi
///   que un punto que ya esta a mas de eso del ultimo punto fijo no se saltara
///   nunca; y la presion de partida sale de los diez primeros, que se esperan.
///
/// Se guarda el estado de las dos pasadas hasta donde es definitivo y en cada
/// fotograma solo se pasa la cola, se cierra y se vuelve. Las cuentas son las
/// de [`contorno`] en el mismo orden: el resultado es **identico**, bit a bit
/// (las pruebas lo comparan punto a punto en cada paso de trazos largos).
///
/// Si la entrada no empieza por la de la vez anterior (otro trazo, deshacer,
/// otras opciones), se empieza de cero: nunca da otra cosa que [`contorno`].
#[derive(Default)]
pub struct TrazoQueCrece {
    /// La entrada vista hasta ahora, sin asentar.
    crudas: Vec<Entrada>,
    /// Las opciones de esa entrada, bit a bit.
    clave: Option<[u64; 7]>,
    /// Lo asentado que ya es definitivo.
    asentadas: Vec<Entrada>,
    /// El alisado de `asentadas` (sin el ultimo, que siempre es cola).
    alisado: Option<Alisado>,
    /// Cuantas de `asentadas` lleva ya `alisado`.
    alisadas: usize,
    /// El contorno de los puntos alisados que ya no cambian, y cuantos son.
    contorno: Option<(Contorno, usize)>,
    /// Cuantas veces se rehizo de cero (lo miran las pruebas).
    desde_cero: usize,
}

fn clave_de(o: &Opciones) -> [u64; 7] {
    [
        o.size.to_bits(),
        o.thinning.to_bits(),
        o.smoothing.to_bits(),
        o.streamline.to_bits(),
        o.simular_presion as u64,
        o.last as u64,
        o.easing as usize as u64,
    ]
}

fn misma_entrada(a: &Entrada, b: &Entrada) -> bool {
    a.x.to_bits() == b.x.to_bits()
        && a.y.to_bits() == b.y.to_bits()
        && a.presion.map(f64::to_bits) == b.presion.map(f64::to_bits)
}

impl TrazoQueCrece {
    pub fn nuevo() -> Self {
        Self::default()
    }

    /// Cuantas veces se empezo de cero.
    pub fn desde_cero(&self) -> usize {
        self.desde_cero
    }

    /// Si `entrada` sigue a la de la vez anterior (la misma por delante y
    /// las mismas opciones). Lee la entrada con `leer`, sin copiarla.
    fn sigue(&self, n: usize, leer: &impl Fn(usize) -> Entrada, o: &Opciones) -> bool {
        self.clave == Some(clave_de(o))
            && self.crudas.len() <= n
            && self
                .crudas
                .iter()
                .enumerate()
                .all(|(i, c)| misma_entrada(c, &leer(i)))
    }

    /// **[`contorno`] de la entrada asentada** (`asentar_entrada` y luego
    /// `contorno`) de las `n` entradas que da `leer`, rehaciendo solo la cola
    /// si la entrada sigue a la anterior.
    pub fn contorno_asentado(
        &mut self,
        n: usize,
        leer: impl Fn(usize) -> Entrada,
        o: &Opciones,
    ) -> Vec<V> {
        // Corto, lo de siempre: no hay nada que ahorrar y las tres reglas de
        // arriba (asiento, puntos inventados, presion de partida) piden mas.
        if n < 4 * COLA_DEL_ASIENTO || o.size <= 0.0 {
            let mut entrada: Vec<Entrada> = (0..n).map(&leer).collect();
            asentar_entrada(&mut entrada);
            return contorno(&entrada, o);
        }
        if !self.sigue(n, &leer, o) {
            self.crudas.clear();
            self.asentadas.clear();
            self.alisado = None;
            self.alisadas = 0;
            self.contorno = None;
            self.clave = Some(clave_de(o));
            self.desde_cero += 1;
        }
        for i in self.crudas.len()..n {
            self.crudas.push(leer(i));
        }

        // 1. El asiento: la cola, en una ventana que empieza tres antes de
        // lo fijo (o en el principio de verdad).
        let fijas = self.asentadas.len();
        let desde = fijas.saturating_sub(3);
        let mut ventana = self.crudas[desde..n].to_vec();
        asentar_entrada(&mut ventana);
        let cola_asentada = &ventana[fijas - desde..];
        let nuevas_fijas = n - COLA_DEL_ASIENTO;
        self.asentadas
            .extend_from_slice(&cola_asentada[..nuevas_fijas - fijas]);
        let cola = &cola_asentada[nuevas_fijas - fijas..];

        // 2. El alisado de lo fijo (nunca el ultimo: ese es siempre cola).
        let max = n - 1;
        let alisado = self
            .alisado
            .get_or_insert_with(|| Alisado::nuevo(o, self.asentadas[0]));
        for i in self.alisadas.max(1)..nuevas_fijas {
            alisado.paso(i, max, self.asentadas[i]);
        }
        self.alisadas = nuevas_fijas;
        let foto_alisado = alisado.foto();
        let fijos = alisado.salida.len();

        // 3. El contorno de los puntos alisados que ya no cambian: el
        // siguiente fijo tambien (mira uno hacia delante), los diez primeros
        // (la presion de partida) y lejos del ultimo fijo (el ruido del
        // final no los saltara nunca).
        if fijos >= 10 {
            con_el_primer_vector(&mut alisado.salida);
            let puntos = &alisado.salida[..fijos];
            let hasta = puntos[fijos - 1].running_length;
            let limite = (0..fijos - 1)
                .find(|&i| hasta - puntos[i].running_length < END_NOISE_THRESHOLD)
                .unwrap_or(fijos - 1);
            let desde = self.contorno.as_ref().map_or(0, |(_, k)| *k);
            if limite > desde {
                let (c, k) = self
                    .contorno
                    .get_or_insert_with(|| (Contorno::empezar(puntos, o), 0));
                for i in *k..limite {
                    c.paso(puntos, i, hasta, false);
                }
                *k = limite;
            }
        }

        // 4. La cola de este fotograma, el cierre y la vuelta.
        for (j, e) in cola.iter().enumerate() {
            alisado.paso(nuevas_fijas + j, max, *e);
        }
        con_el_primer_vector(&mut alisado.salida);
        let puntos = &alisado.salida;
        let total = puntos[puntos.len() - 1].running_length;
        let salida = match &mut self.contorno {
            Some((c, k)) => {
                let foto = c.foto();
                for i in *k..puntos.len() {
                    c.paso(puntos, i, total, i == puntos.len() - 1);
                }
                let v = c.cerrado(puntos);
                c.volver(foto);
                v
            }
            None => contorno_de_puntos(puntos, o),
        };
        alisado.volver(foto_alisado);
        salida
    }
}
/// Cuantas veces se repasa lo rapido. Las del movil.
const PASADAS_DE_ASIENTO: usize = 3;
/// Por debajo de este paso medio entre muestras no se toca nada: es escritura.
const PASO_LENTO: f64 = 5.0;
/// Desde este paso se asienta del todo (la mitad hacia el medio de los vecinos).
const PASO_RAPIDO: f64 = 16.0;

/// **Una raya tirada deprisa sale derecha** (F4, `asentarLoRapido` de
/// `Freehand.kt`, v0.76 del movil).
///
/// No es de perfect-freehand: es un paso previo del PinDesk. Una linea rapida
/// salia «medio ondulada, levemente, pero se nota». No es el pulso —un gesto
/// rapido es recto por naturaleza—: es el **digitalizador**, que entrega cada
/// muestra con un error de un pixel o dos, y a esa velocidad las muestras caen
/// tan separadas que el `streamline` ya no las junta y el error se queda
/// dibujado como una onda.
///
/// Se asienta **solo lo rapido**: cada punto se acerca al medio de sus dos
/// vecinos tanto mas cuanto mas separados estan. Escribiendo —muestras a dos o
/// tres unidades— no se toca nada y la letra no se redondea; en una raya
/// lanzada —a quince o treinta— el error desaparece. Las puntas no se mueven
/// ni cambia el numero de puntos, para que las presiones sigan casando una a
/// una.
///
/// En el sitio y sin asignar: cada pasada guarda el valor viejo del vecino
/// anterior en una variable, que es lo unico que la version con lista nueva
/// necesitaba de la copia.
pub fn asentar_lo_rapido(puntos: &mut [V]) {
    asentar_con(puntos, |p| *p, |p, v| *p = v);
}

/// [`asentar_lo_rapido`] sobre la entrada del trazo, sin tocar las presiones.
pub fn asentar_entrada(entrada: &mut [Entrada]) {
    asentar_con(
        entrada,
        |e| [e.x, e.y],
        |e, v| {
            e.x = v[0];
            e.y = v[1];
        },
    );
}

fn asentar_con<T>(puntos: &mut [T], leer: impl Fn(&T) -> V, poner: impl Fn(&mut T, V)) {
    let n = puntos.len();
    if n < 4 {
        return;
    }
    // Se pinta en cada fotograma del trazo entero (puerta de 5.000 puntos en
    // dos milisegundos), asi que una raiz por punto y pasada y no dos: el
    // tramo q-p de un punto es el p-r del anterior, ambos con valores viejos.
    // Y la escritura, que es casi todo lo que se pinta, ni llega a la raiz:
    // con los dos tramos por debajo de PASO_LENTO la media tambien lo esta.
    let cuadrado = |a: V, b: V| (a[0] - b[0]) * (a[0] - b[0]) + (a[1] - b[1]) * (a[1] - b[1]);
    const LENTO2: f64 = PASO_LENTO * PASO_LENTO;
    for _ in 0..PASADAS_DE_ASIENTO {
        let mut q = leer(&puntos[0]);
        let mut izquierda = cuadrado(leer(&puntos[1]), q);
        for i in 1..n - 1 {
            let p = leer(&puntos[i]);
            let r = leer(&puntos[i + 1]);
            let derecha = cuadrado(r, p);
            let lento = izquierda < LENTO2 && derecha < LENTO2;
            let paso = if lento {
                0.0
            } else {
                (izquierda.sqrt() + derecha.sqrt()) / 2.0
            };
            izquierda = derecha;
            let cuanto = ((paso - PASO_LENTO) / (PASO_RAPIDO - PASO_LENTO)).clamp(0.0, 1.0) * 0.5;
            if cuanto > 0.0 {
                let medio = [(q[0] + r[0]) / 2.0, (q[1] + r[1]) / 2.0];
                poner(
                    &mut puntos[i],
                    [
                        p[0] + (medio[0] - p[0]) * cuanto,
                        p[1] + (medio[1] - p[1]) * cuanto,
                    ],
                );
            }
            // El vecino de la izquierda del siguiente es el valor de ANTES de
            // esta pasada, como en el movil, que escribia en una lista nueva.
            q = p;
        }
    }
}

/// `getStroke`: puntos de entrada a contorno cerrado, listo para rellenar.
pub fn contorno(entrada: &[Entrada], o: &Opciones) -> Vec<V> {
    contorno_de_puntos(&puntos_del_trazo(entrada, o), o)
}

#[cfg(test)]
mod anterior;

#[cfg(test)]
mod pruebas {
    use super::*;

    fn opciones() -> Opciones {
        Opciones {
            size: 4.25,
            thinning: 0.6,
            smoothing: 0.5,
            streamline: 0.5,
            simular_presion: true,
            last: true,
            easing: seno,
        }
    }

    fn e(x: f64, y: f64) -> Entrada {
        Entrada {
            x,
            y,
            presion: None,
        }
    }

    #[test]
    fn lo_rapido_se_asienta_y_lo_lento_no_se_toca() {
        // Una recta tirada deprisa, con el error del digitalizador: +-1,5
        // alternando. La prueba del movil, tal cual.
        let original: Vec<V> = (0..30)
            .map(|i| [i as f64 * 20.0, if i % 2 == 0 { 1.5 } else { -1.5 }])
            .collect();
        let mut rapida = original.clone();
        asentar_lo_rapido(&mut rapida);
        assert_eq!(rapida.len(), original.len());
        assert_eq!(rapida[0], original[0]);
        assert_eq!(rapida[29], original[29]);
        let peor = rapida[3..27].iter().map(|p| p[1].abs()).fold(0.0, f64::max);
        assert!(peor < 0.25, "la onda sigue ahi: {peor}");

        // Letra: muestras a dos unidades. Ni se mueve.
        let lenta: Vec<V> = (0..30)
            .map(|i| [i as f64 * 2.0, if i % 2 == 0 { 1.0 } else { -1.0 }])
            .collect();
        let mut tocada = lenta.clone();
        asentar_lo_rapido(&mut tocada);
        assert_eq!(tocada, lenta);
    }

    #[test]
    fn con_tres_puntos_o_menos_no_hay_nada_que_asentar() {
        let mut tres: Vec<V> = vec![[0.0, 0.0], [50.0, 9.0], [100.0, 0.0]];
        let antes = tres.clone();
        asentar_lo_rapido(&mut tres);
        assert_eq!(tres, antes);
    }

    #[test]
    fn asentar_la_entrada_no_toca_las_presiones() {
        let mut entrada: Vec<Entrada> = (0..10)
            .map(|i| Entrada {
                x: i as f64 * 25.0,
                y: if i % 2 == 0 { 2.0 } else { -2.0 },
                presion: Some(0.1 * i as f64),
            })
            .collect();
        asentar_entrada(&mut entrada);
        for (i, e) in entrada.iter().enumerate() {
            assert_eq!(e.presion, Some(0.1 * i as f64));
        }
        assert!(entrada[4].y.abs() < 2.0, "lo rapido tenia que moverse");
    }

    #[test]
    fn una_lista_vacia_da_un_contorno_vacio_sin_panico() {
        assert!(contorno(&[], &opciones()).is_empty());
    }

    // El original de la brief asumia un circulo de trece puntos, pero un
    // solo punto se duplica en `puntos_del_trazo` (desplazado (1,1)) antes
    // de llegar aqui: el contorno sale con tapas, no como el circulo de un
    // solo punto de `contorno_de_puntos`. El oraculo es la autoridad; esta
    // prueba solo verifica que el contorno quede cerca del clic.
    #[test]
    fn un_clic_sin_arrastrar_da_un_contorno_cerrado_alrededor_del_punto() {
        let size = opciones().size;
        let c = contorno(&[e(10.0, 10.0)], &opciones());
        assert!(!c.is_empty());
        for p in &c {
            assert!(p[0].is_finite() && p[1].is_finite());
            let r = (p[0] - 10.5).hypot(p[1] - 10.5);
            assert!(r <= size, "punto fuera del rango esperado: {p:?} r={r}");
        }
    }

    #[test]
    fn un_tamano_de_cero_no_dibuja_nada() {
        let o = Opciones {
            size: 0.0,
            ..opciones()
        };
        assert!(contorno(&[e(0.0, 0.0), e(10.0, 0.0)], &o).is_empty());
    }

    #[test]
    fn ningun_punto_del_contorno_es_nan_ni_infinito() {
        let entrada: Vec<Entrada> = (0..200)
            .map(|i| e(i as f64 * 3.0, ((i as f64) / 5.0).sin() * 30.0))
            .collect();
        assert!(
            contorno(&entrada, &opciones())
                .iter()
                .all(|p| p[0].is_finite() && p[1].is_finite())
        );
    }

    #[test]
    fn con_presion_real_apretar_engorda_el_trazo() {
        let recta = |p: f64| -> Vec<Entrada> {
            (0..30)
                .map(|i| Entrada {
                    x: i as f64 * 4.0,
                    y: 0.0,
                    presion: Some(p),
                })
                .collect()
        };
        let o = Opciones {
            simular_presion: false,
            ..opciones()
        };
        let alto = |c: Vec<V>| {
            let (mn, mx) = c
                .iter()
                .fold((f64::MAX, f64::MIN), |(a, b), p| (a.min(p[1]), b.max(p[1])));
            mx - mn
        };
        assert!(alto(contorno(&recta(1.0), &o)) > alto(contorno(&recta(0.1), &o)));
    }

    /// Trazos de prueba variados: ondas con temblor, zigzag de esquinas
    /// cerradas, puntos repetidos, rayas rapidas (que se asientan), vueltas
    /// atras y, si `con_presion`, presion real que cambia.
    fn trazos(con_presion: bool) -> Vec<Vec<Entrada>> {
        let mut semilla = 0x2545_F491u64;
        let mut azar = move || {
            semilla = semilla
                .wrapping_mul(6_364_136_223_846_793_005)
                .wrapping_add(1);
            ((semilla >> 33) as f64) / (1u64 << 31) as f64 - 0.5
        };
        let mut v = Vec::new();
        for forma in 0..6 {
            let mut t: Vec<Entrada> = Vec::new();
            for i in 0..400 {
                let f = i as f64;
                let (x, y) = match forma {
                    0 => (f * 2.0, (f / 9.0).sin() * 40.0 + azar()),
                    1 => (f * 6.0, if (i / 7) % 2 == 0 { 0.0 } else { 30.0 }),
                    2 => ((i / 3) as f64 * 4.0, (i / 3) as f64),
                    3 => (f * 18.0 + azar() * 3.0, azar() * 3.0),
                    4 => ((f / 20.0).cos() * 80.0, (f / 20.0).sin() * 80.0 + f * 0.1),
                    _ => (
                        f * 1.5 + azar() * 8.0,
                        (f / 30.0).sin() * 60.0 + azar() * 8.0,
                    ),
                };
                let presion = con_presion.then(|| 0.5 + 0.45 * (f / 13.0).sin());
                t.push(Entrada { x, y, presion });
            }
            v.push(t);
        }
        v
    }

    fn asentado_y_contorno_de_antes(entrada: &[Entrada], o: &Opciones) -> Vec<V> {
        let mut e = entrada.to_vec();
        asentar_entrada(&mut e);
        anterior::contorno(&e, o)
    }

    #[test]
    fn el_contorno_da_lo_mismo_que_el_de_antes() {
        for con_presion in [false, true] {
            let o = Opciones {
                simular_presion: !con_presion,
                ..opciones()
            };
            for t in trazos(con_presion) {
                for n in [1, 2, 3, 4, 10, 57, 400] {
                    assert_eq!(
                        contorno(&t[..n], &o),
                        anterior::contorno(&t[..n], &o),
                        "{n}"
                    );
                }
            }
        }
    }

    #[test]
    fn el_trazo_que_crece_da_en_cada_paso_lo_mismo_que_rehacerlo_entero() {
        for con_presion in [false, true] {
            for (thinning, streamline) in [(0.6, 0.5), (0.0, 0.15), (0.6, 0.2)] {
                let o = Opciones {
                    thinning,
                    streamline,
                    simular_presion: !con_presion,
                    ..opciones()
                };
                for (k, t) in trazos(con_presion).into_iter().enumerate() {
                    let mut vivo = TrazoQueCrece::nuevo();
                    for n in 0..=t.len() {
                        let rapido = vivo.contorno_asentado(n, |i| t[i], &o);
                        let entero = asentado_y_contorno_de_antes(&t[..n], &o);
                        assert_eq!(
                            rapido, entero,
                            "trazo {k}, {n} puntos, presion {con_presion}"
                        );
                    }
                    assert_eq!(vivo.desde_cero(), 1, "crecer no tiene que empezar de cero");
                }
            }
        }
    }

    #[test]
    fn el_trazo_que_crece_empieza_de_cero_si_le_cambian_lo_de_delante() {
        let o = opciones();
        let t = &trazos(false)[0];
        let mut vivo = TrazoQueCrece::nuevo();
        let _ = vivo.contorno_asentado(200, |i| t[i], &o);
        // Otro trazo de la misma longitud, mas corto (deshacer) y movido.
        let otro = &trazos(false)[4];
        assert_eq!(
            vivo.contorno_asentado(200, |i| otro[i], &o),
            asentado_y_contorno_de_antes(&otro[..200], &o)
        );
        assert_eq!(
            vivo.contorno_asentado(150, |i| otro[i], &o),
            asentado_y_contorno_de_antes(&otro[..150], &o)
        );
        let movido: Vec<Entrada> = otro
            .iter()
            .map(|e| Entrada { x: e.x + 1.0, ..*e })
            .collect();
        assert_eq!(
            vivo.contorno_asentado(300, |i| movido[i], &o),
            asentado_y_contorno_de_antes(&movido[..300], &o)
        );
        assert_eq!(vivo.desde_cero(), 4);
    }

    #[test]
    fn el_trazo_que_crece_no_rehace_lo_fijo() {
        // Medida: un trazo de 5.000 puntos dibujado punto a punto, todo lo
        // de cada fotograma rehecho (antes) frente a solo la cola (ahora).
        let o = opciones();
        let t: Vec<Entrada> = (0..5_000)
            .map(|i| {
                let f = i as f64 * 0.1;
                e(f * 8.0, 300.0 + f.sin() * 120.0)
            })
            .collect();
        let pasos: Vec<usize> = (4_000..5_000).step_by(10).collect();
        let reloj = std::time::Instant::now();
        for &n in &pasos {
            std::hint::black_box(asentado_y_contorno_de_antes(&t[..n], &o));
        }
        let antes = reloj.elapsed() / pasos.len() as u32;
        let mut vivo = TrazoQueCrece::nuevo();
        let _ = vivo.contorno_asentado(pasos[0], |i| t[i], &o);
        let reloj = std::time::Instant::now();
        for &n in &pasos {
            std::hint::black_box(vivo.contorno_asentado(n, |i| t[i], &o));
        }
        let ahora = reloj.elapsed() / pasos.len() as u32;
        // Y lo que cuesta de mas empezar de cero (otro trazo cada vez).
        let reloj = std::time::Instant::now();
        for (k, &n) in pasos.iter().enumerate() {
            let desde = k % 2;
            std::hint::black_box(vivo.contorno_asentado(n - 1, |i| t[i + desde], &o));
        }
        let de_cero = reloj.elapsed() / pasos.len() as u32;
        println!(
            "trazo en curso de 4.000-5.000 puntos, por fotograma: antes {antes:?}, ahora {ahora:?}; \
             otro trazo cada vez {de_cero:?}"
        );
        assert!(vivo.desde_cero() > pasos.len());
    }
}
