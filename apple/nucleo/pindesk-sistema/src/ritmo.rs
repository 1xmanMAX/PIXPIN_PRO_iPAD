//! **El ritmo de las animaciones** (rendimiento, 8-nov-2026): las cuentas
//! puras del reloj de la pantalla (`pindesk_shell::reloj_pantalla`).
//!
//! Windows despierta los `SetTimer` y los topes de `MsgWaitForMultipleObjects`
//! en su reloj de 15,6 ms: pedir 15 o 16 ms y haber gastado algo pintando
//! cae en el tick siguiente, a los 31 ms, y una animacion «de 60» va a 32.
//! Lo que se hace en su lugar es despertar en el refresco del monitor (lo
//! anuncia el compositor) con un temporizador de alta resolucion. Aqui va lo
//! que no necesita a Windows para probarse.

use std::time::{Duration, Instant};

/// Un tope de espera de hasta esto (en ms) es un fotograma de animacion: se
/// despierta con el refresco y no con el reloj de 15,6 ms. Uno mas largo es
/// un latido (la rayita, un aviso) y se queda como estaba.
pub const TOPE_DE_FOTOGRAMA_MS: u32 = 20;

/// Lo que se espera despues del refresco para caer ya dentro del periodo
/// nuevo (lo mismo que hacia el video del pin).
pub const MARGEN_TRAS_EL_REFRESCO: Duration = Duration::from_millis(1);

/// Cuanto falta (en ticks del contador de rendimiento) hasta el proximo
/// refresco, sabiendo cuando fue uno (`vblank`, del pasado o del futuro) y
/// cada cuanto llegan (`periodo`). Sin periodo, cero.
pub fn hasta_el_refresco(ahora: i64, vblank: i64, periodo: i64) -> i64 {
    if periodo <= 0 {
        return 0;
    }
    let fase = (ahora - vblank).rem_euclid(periodo);
    if fase == 0 { 0 } else { periodo - fase }
}

/// Ticks del contador de rendimiento a tiempo, con su frecuencia.
pub fn ticks_a_duracion(ticks: i64, frecuencia: i64) -> Duration {
    if ticks <= 0 || frecuencia <= 0 {
        return Duration::ZERO;
    }
    Duration::from_micros((ticks as u128 * 1_000_000 / frecuencia as u128) as u64)
}

/// **Cuanto dormir con un tope corto** (`tope_ms` de 1 a
/// [`TOPE_DE_FOTOGRAMA_MS`]): hasta el proximo refresco (mas el margen), sin
/// pasar nunca del tope que se pidio. Sin saber del refresco, el tope tal
/// cual. `None` si el tope no es de fotograma (cero, o un latido largo):
/// quien llama espera como siempre.
pub fn espera_de_fotograma(tope_ms: u32, hasta_el_refresco: Option<Duration>) -> Option<Duration> {
    if tope_ms == 0 || tope_ms > TOPE_DE_FOTOGRAMA_MS {
        return None;
    }
    let tope = Duration::from_millis(tope_ms as u64);
    Some(match hasta_el_refresco {
        Some(d) => (d + MARGEN_TRAS_EL_REFRESCO).min(tope),
        None => tope,
    })
}

/// **Ritmo de los repintados por entrada** (P7, 9-nov-2026): la fraccion
/// del periodo de refresco por debajo de la cual un repintado se deja para
/// el siguiente refresco. Un raton de 1000 Hz (o la rueda de un panel
/// tactil) da muchos eventos por refresco; pintar uno por cada evento es
/// gastar el procesador en fotogramas que el monitor nunca ensena.
pub const FRACCION_PARA_ESPERAR: (u32, u32) = (4, 5);

/// **Si un repintado por entrada conviene dejarlo para el refresco**, y como
/// mucho cuanto: con `desde_ultimo` desde el ultimo present y un refresco
/// cada `periodo`. Si paso menos de [`FRACCION_PARA_ESPERAR`] del periodo,
/// lo que falta para completar UN periodo (nunca mas: la entrada no espera
/// mas de un refresco); si no, `None`, y se pinta ya. Sin periodo
/// conocido, `None`.
pub fn conviene_esperar(desde_ultimo: Duration, periodo: Duration) -> Option<Duration> {
    if periodo.is_zero() {
        return None;
    }
    let (num, den) = FRACCION_PARA_ESPERAR;
    let umbral = periodo * num / den;
    if desde_ultimo >= umbral {
        return None;
    }
    Some(periodo - desde_ultimo)
}

/// Cada cuanto da su resumen [`CuentaDeFotogramas`].
pub const RESUMEN_CADA: Duration = Duration::from_secs(5);

/// Lo contado en un rato: para el registro, y para medir P7.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct Resumen {
    /// Fotogramas presentados.
    pub presentados: u32,
    /// Veces que un repintado se dejo para el refresco.
    pub esperas: u32,
    /// Lo que duro el rato, en ms.
    pub ms: u64,
}

impl Resumen {
    /// Fotogramas por segundo del rato.
    pub fn por_segundo(&self) -> f32 {
        if self.ms == 0 {
            0.0
        } else {
            self.presentados as f32 * 1000.0 / self.ms as f32
        }
    }
}

/// **Cuenta los fotogramas y las esperas de una ventana** y cada
/// [`RESUMEN_CADA`] devuelve el resumen (si hubo algo). Sin pintar nada no
/// da resumenes: en reposo no escribe en el registro.
#[derive(Debug, Clone, Default)]
pub struct CuentaDeFotogramas {
    desde: Option<Instant>,
    rato: Resumen,
}

impl CuentaDeFotogramas {
    /// Se presento un fotograma.
    pub fn presentado(&mut self, ahora: Instant) -> Option<Resumen> {
        self.rato.presentados += 1;
        self.cerrar(ahora)
    }

    /// Un repintado se dejo para el refresco.
    pub fn espera(&mut self, ahora: Instant) -> Option<Resumen> {
        self.rato.esperas += 1;
        self.cerrar(ahora)
    }

    fn cerrar(&mut self, ahora: Instant) -> Option<Resumen> {
        let desde = *self.desde.get_or_insert(ahora);
        let paso = ahora.saturating_duration_since(desde);
        if paso < RESUMEN_CADA {
            return None;
        }
        let r = Resumen {
            ms: paso.as_millis() as u64,
            ..self.rato
        };
        self.rato = Resumen::default();
        self.desde = None;
        Some(r)
    }
}

/// Un rectangulo de pixeles de la ventana: `(izquierda, arriba, derecha,
/// abajo)`, la derecha y abajo fuera.
pub type Zona = (i32, i32, i32, i32);

/// **Que hay que repintar** (P8, 9-nov-2026): en vez de un solo «hay que
/// pintar», las partes de la ventana que cambiaron. `todo` es lo de
/// siempre y lo que manda; lo demas permite repintar solo un trozo (con un
/// recorte) y presentar solo ese trozo. Quien no sabe que parte cambio
/// pide `todo`.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Sucio {
    /// Todo (cambio de tamano, de tema, dispositivo perdido, y cualquier
    /// sitio que no diga otra cosa).
    pub todo: bool,
    /// La columna de los chats (pasar el raton por las filas).
    pub lista: bool,
    /// El historial del chat abierto.
    pub historial: bool,
    /// La caja de escribir (el medidor de la voz).
    pub caja: bool,
    /// Un trozo suelto mas (la rayita de una caja de una linea).
    pub zona: Option<Zona>,
}

/// Lo que sale de [`Sucio::que_pintar`].
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Repintar {
    /// Nada cambio.
    Nada,
    /// La ventana entera.
    Todo,
    /// Solo este trozo.
    Zona(Zona),
}

/// Si la zona a repintar pasa de esta fraccion de la ventana, se pinta
/// entera: recortar ya no ahorra y copiar el mapa de delante cuesta.
pub const PARCIAL_HASTA: (i64, i64) = (1, 2);

fn vacia(z: Zona) -> bool {
    z.2 <= z.0 || z.3 <= z.1
}

fn area(z: Zona) -> i64 {
    if vacia(z) {
        0
    } else {
        (z.2 - z.0) as i64 * (z.3 - z.1) as i64
    }
}

/// La caja que cubre las dos (una vacia no cuenta).
pub fn unir(a: Option<Zona>, b: Zona) -> Option<Zona> {
    if vacia(b) {
        return a;
    }
    Some(match a {
        None => b,
        Some(a) => (a.0.min(b.0), a.1.min(b.1), a.2.max(b.2), a.3.max(b.3)),
    })
}

impl Sucio {
    /// Si no hay nada que pintar.
    pub fn nada(&self) -> bool {
        *self == Sucio::default()
    }

    /// Anade un trozo suelto.
    pub fn y_zona(&mut self, z: Zona) {
        self.zona = unir(self.zona, z);
        if self.zona.is_none() {
            // Un trozo vacio es que no se sabe donde: todo.
            self.todo = true;
        }
    }

    /// **Que se repinta**, con las zonas de ahora de la lista, el historial
    /// y la caja, dentro de una ventana de `ventana`. Una parte marcada sin
    /// sitio (vacia) no se sabe donde esta y pinta todo; una union grande
    /// ([`PARCIAL_HASTA`]) tambien.
    pub fn que_pintar(&self, lista: Zona, historial: Zona, caja: Zona, ventana: Zona) -> Repintar {
        if self.nada() {
            return Repintar::Nada;
        }
        if self.todo {
            return Repintar::Todo;
        }
        let mut u = self.zona;
        for (marcada, z) in [
            (self.lista, lista),
            (self.historial, historial),
            (self.caja, caja),
        ] {
            if !marcada {
                continue;
            }
            if vacia(z) {
                return Repintar::Todo;
            }
            u = unir(u, z);
        }
        let Some(u) = u else {
            return Repintar::Todo;
        };
        // Recortada a la ventana.
        let u = (
            u.0.max(ventana.0),
            u.1.max(ventana.1),
            u.2.min(ventana.2),
            u.3.min(ventana.3),
        );
        if vacia(u) {
            return Repintar::Nada;
        }
        let (num, den) = PARCIAL_HASTA;
        if area(u) * den > area(ventana) * num {
            return Repintar::Todo;
        }
        Repintar::Zona(u)
    }
}

/// Lo que se espera a que se atienda un aviso antes de mandar otro de todas
/// formas (por si se perdio: una ventana en un bucle modal que no lo vio).
pub const AVISO_PERDIDO: Duration = Duration::from_millis(250);

/// Uno que quiere un aviso en cada refresco.
#[derive(Debug, Clone)]
struct Suscrito<T> {
    destino: T,
    /// Cuando se le mando el aviso que aun no ha atendido.
    pendiente: Option<Instant>,
}

/// **Quien recibe el aviso del refresco**: como un `SetTimer` por destino,
/// pero con un solo aviso en vuelo cada uno. Si la ventana va atrasada no se
/// le amontonan (y lo suyo no pasa por delante del teclado y el raton, que
/// es lo que haria una cola llena de mensajes puestos).
#[derive(Debug, Clone)]
pub struct Suscritos<T> {
    lista: Vec<Suscrito<T>>,
}

impl<T> Default for Suscritos<T> {
    fn default() -> Self {
        Self { lista: Vec::new() }
    }
}

impl<T: PartialEq + Clone> Suscritos<T> {
    /// Empieza a avisar a `destino` (si ya estaba, nada).
    pub fn poner(&mut self, destino: T) {
        if !self.lista.iter().any(|s| s.destino == destino) {
            self.lista.push(Suscrito {
                destino,
                pendiente: None,
            });
        }
    }

    /// Deja de avisarle.
    pub fn quitar(&mut self, destino: &T) {
        self.lista.retain(|s| s.destino != *destino);
    }

    /// Su ultimo aviso ya se atendio: en el proximo refresco va otro.
    pub fn atendido(&mut self, destino: &T) {
        if let Some(s) = self.lista.iter_mut().find(|s| s.destino == *destino) {
            s.pendiente = None;
        }
    }

    /// Si no hay nadie a quien avisar (el hilo se puede dormir del todo).
    pub fn vacia(&self) -> bool {
        self.lista.is_empty()
    }

    /// Si `destino` esta suscrito.
    pub fn tiene(&self, destino: &T) -> bool {
        self.lista.iter().any(|s| s.destino == *destino)
    }

    /// **A quien hay que avisar en este refresco**: a los que no tienen un
    /// aviso sin atender (o lo tienen desde hace [`AVISO_PERDIDO`]). Quedan
    /// marcados con un aviso pendiente desde `ahora`.
    pub fn a_avisar(&mut self, ahora: Instant) -> Vec<T> {
        self.lista
            .iter_mut()
            .filter(|s| {
                s.pendiente
                    .is_none_or(|d| ahora.saturating_duration_since(d) >= AVISO_PERDIDO)
            })
            .map(|s| {
                s.pendiente = Some(ahora);
                s.destino.clone()
            })
            .collect()
    }
}

/// **Notar que va lento de verdad** (Android v0.200, `DetectorDeLentitud`):
/// no un tiron, sino **varios segundos** de uso a saltos.
///
/// Se le da lo que costo cada fotograma pintado (de empezar a pintar a
/// presentar). Un fotograma es **lento** si dura mas de 1,6 veces lo que
/// deberia a 60 por segundo. La regla: en los ultimos ~[`VENTANA_MS`] de uso
/// (un hueco de mas de un cuarto de segundo no es uso), al menos
/// [`USO_MINIMO_MS`] de uso y **la mitad o mas de los fotogramas lentos**.
/// Contar fotogramas y no tiempo hace que unas pausas sueltas no cuenten
/// como un equipo lento. Una vez notado se queda notado hasta que alguien lo
/// [`tomar`](DetectorDeLentitud::tomar) (el aviso).
#[derive(Debug, Clone)]
pub struct DetectorDeLentitud {
    presupuesto_ms: f32,
    uso_ms: f32,
    en_ventana: f32,
    lentos_en_ventana: f32,
    suma_ms: f32,
    ultimo: Option<Instant>,
    lentitud: Option<f32>,
}

/// Mas de esto entre dos fotogramas no es uso: se paro.
pub const HUECO_MS: f32 = 250.0;
/// La ventana de uso que se mira.
pub const VENTANA_MS: f32 = 6_000.0;
/// Lo menos que hay que llevar usando para decir nada.
pub const USO_MINIMO_MS: f32 = 4_000.0;
/// Lo que hay que llevar sin pintar por uso para que el aviso pueda salir.
pub const QUIETO: Duration = Duration::from_millis(1_200);

impl Default for DetectorDeLentitud {
    fn default() -> Self {
        DetectorDeLentitud::nuevo(60.0)
    }
}

impl DetectorDeLentitud {
    /// Para una pantalla de `hz` (sin pasar de 60 por segundo).
    pub fn nuevo(hz: f32) -> DetectorDeLentitud {
        DetectorDeLentitud {
            presupuesto_ms: 1000.0 / hz.clamp(30.0, 60.0),
            uso_ms: 0.0,
            en_ventana: 0.0,
            lentos_en_ventana: 0.0,
            suma_ms: 0.0,
            ultimo: None,
            lentitud: None,
        }
    }

    /// Lo que deberia durar un fotograma, en ms.
    pub fn presupuesto_ms(&self) -> f32 {
        self.presupuesto_ms
    }

    /// Un fotograma de uso que costo `duracion_ms`, pintado en `ahora`.
    pub fn anotar(&mut self, duracion_ms: f32, ahora: Instant) {
        if duracion_ms.is_nan() || duracion_ms <= 0.0 || duracion_ms > HUECO_MS {
            return;
        }
        self.ultimo = Some(ahora);
        let p = self.presupuesto_ms;
        // Un fotograma ocupa al menos un intervalo de pantalla.
        let ocupa = duracion_ms.clamp(p, p * 4.0);
        let lento = duracion_ms > p * 1.6;
        self.uso_ms += ocupa;
        self.suma_ms += ocupa;
        self.en_ventana += 1.0;
        if lento {
            self.lentos_en_ventana += 1.0;
        }
        // Lo viejo se desvanece: no hace falta guardar cada fotograma.
        if self.uso_ms > VENTANA_MS {
            let k = VENTANA_MS / self.uso_ms;
            self.uso_ms *= k;
            self.suma_ms *= k;
            self.en_ventana *= k;
            self.lentos_en_ventana *= k;
        }
        if self.lentitud.is_none()
            && self.uso_ms >= USO_MINIMO_MS
            && self.lentos_en_ventana >= self.en_ventana * 0.5
        {
            self.lentitud = Some(self.suma_ms / self.en_ventana / p);
        }
    }

    /// Lo notado (lo que dura un fotograma de media entre lo que deberia),
    /// sin tomarlo.
    pub fn lentitud(&self) -> Option<f32> {
        self.lentitud
    }

    /// Lo notado, y se olvida: lo siguiente se mide de cero.
    pub fn tomar(&mut self) -> Option<f32> {
        let l = self.lentitud.take()?;
        self.uso_ms = 0.0;
        self.en_ventana = 0.0;
        self.lentos_en_ventana = 0.0;
        self.suma_ms = 0.0;
        Some(l)
    }

    /// Si se esta usando ahora (un fotograma hace menos de [`QUIETO`]).
    pub fn en_uso(&self, ahora: Instant) -> bool {
        self.ultimo
            .is_some_and(|u| ahora.saturating_duration_since(u) < QUIETO)
    }
}

/// **Pintar solo lo que se ve** (rendimiento, 29-nov-2026): una ventana
/// minimizada no se ve, y aun asi seguia pintando y presentando cada paso de
/// lo que se anima (el giro de sincronizar, la rueda, el nivel del
/// microfono): trabajo de la GPU que nadie mira. Con esto, mientras esta
/// minimizada no se pinta (lo pedido se queda pendiente) y al volver se
/// pinta una vez entera, con lo de ahora.
///
/// Solo el pintado: lo demas del bucle (leer lo que dejan los hilos, el
/// audio, guardar) sigue igual. Quien lo usa quita tambien de la espera los
/// plazos que solo sirven para pintar ([`SiSeVe::plazo_de_animar`]).
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct SiSeVe {
    escondida: bool,
}

impl SiSeVe {
    /// Una vuelta del bucle con la ventana `minimizada` o no. Devuelve si
    /// acaba de volver a verse: entonces hay que pintarla entera.
    pub fn vuelta(&mut self, minimizada: bool) -> bool {
        let vuelve = self.escondida && !minimizada;
        self.escondida = minimizada;
        vuelve
    }

    /// Si esta escondida (lo que dijo la ultima [`SiSeVe::vuelta`]).
    pub fn escondida(&self) -> bool {
        self.escondida
    }

    /// **Si se pinta** lo que se quiere pintar: escondida, no.
    pub fn pintar(&self, quiere: bool) -> bool {
        quiere && !self.escondida
    }

    /// El plazo de algo que solo sirve para pintar (una animacion, la
    /// rayita, quitar un aviso): escondida no despierta a nadie.
    pub fn plazo_de_animar(&self, ms: Option<u32>) -> Option<u32> {
        if self.escondida { None } else { ms }
    }
}

/// **Lo que se pinto la ultima vez, en un numero** (rendimiento,
/// 29-nov-2026). Las ventanas pequenas que miran algo de otro hilo (el
/// reproductor flotante, la tarjeta del asistente) se despiertan cada pocas
/// decimas para leerlo, y pintaban y presentaban en cada despertar aunque no
/// hubiera cambiado nada: con el reproductor en pausa, cuatro fotogramas por
/// segundo iguales mientras estuviera abierto. Con esto se pinta solo si lo
/// que sale en pantalla es distinto ([`Huella::cambia`]); cualquier evento
/// de la ventana o un pintado que fallo lo olvida ([`Huella::olvidar`]) y el
/// siguiente se pinta seguro, como antes.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Huella {
    ultima: Option<u64>,
}

impl Huella {
    /// La huella de lo que se va a pintar: todo lo que lo decide.
    pub fn de(lo_que_se_ve: impl std::hash::Hash) -> u64 {
        use std::hash::{BuildHasher, BuildHasherDefault, DefaultHasher};
        BuildHasherDefault::<DefaultHasher>::default().hash_one(lo_que_se_ve)
    }

    /// Si `huella` no es la de la ultima vez (o no hubo ultima): entonces hay
    /// que pintar, y se apunta.
    pub fn cambia(&mut self, huella: u64) -> bool {
        if self.ultima == Some(huella) {
            return false;
        }
        self.ultima = Some(huella);
        true
    }

    /// Que el siguiente se pinte sea como sea.
    pub fn olvidar(&mut self) {
        self.ultima = None;
    }
}

#[cfg(test)]
mod pruebas {
    #[test]
    fn el_detector_nota_segundos_a_saltos_y_no_un_tiron() {
        let t0 = Instant::now();
        let mut d = DetectorDeLentitud::default();
        // Cinco segundos a 40 ms el fotograma: lento.
        let mut t = t0;
        for _ in 0..125 {
            t += Duration::from_millis(40);
            d.anotar(40.0, t);
        }
        let l = d.lentitud().expect("va lento");
        assert!(l > 1.6, "{l}");
        assert!(d.en_uso(t) && !d.en_uso(t + Duration::from_secs(2)));
        assert_eq!(d.tomar(), Some(l));
        assert_eq!(d.lentitud(), None, "tomado, se olvida");
        // Caso negativo: fluido con unos tirones sueltos no es lento.
        let mut d = DetectorDeLentitud::default();
        for i in 0..400 {
            d.anotar(if i % 20 == 0 { 80.0 } else { 9.0 }, t0);
        }
        assert_eq!(d.lentitud(), None);
        // Ni un rato corto lento (menos del uso minimo).
        let mut d = DetectorDeLentitud::default();
        for _ in 0..40 {
            d.anotar(45.0, t0);
        }
        assert_eq!(d.lentitud(), None);
        // Y una pausa del dedo (mas que un hueco) no cuenta.
        d.anotar(900.0, t0);
        assert_eq!(d.lentitud(), None);
    }

    use super::*;

    #[test]
    fn escondida_no_se_pinta_y_al_volver_se_pinta_entera() {
        let mut v = SiSeVe::default();
        assert!(!v.vuelta(false), "visible de entrada: nada que recuperar");
        assert!(v.pintar(true));
        assert!(!v.pintar(false));
        assert_eq!(v.plazo_de_animar(Some(16)), Some(16));
        assert!(!v.vuelta(true));
        assert!(v.escondida());
        assert!(!v.pintar(true), "minimizada no se pinta");
        assert_eq!(v.plazo_de_animar(Some(16)), None);
        assert!(!v.vuelta(true), "sigue escondida: no vuelve");
        assert!(v.vuelta(false), "al volver, una vez entera");
        assert!(!v.vuelta(false), "y solo una");
        assert!(v.pintar(true));
    }

    #[test]
    fn la_huella_solo_pinta_lo_que_cambia() {
        let mut h = Huella::default();
        let a = Huella::de(("pausa", 1_000i64, false));
        assert!(h.cambia(a), "lo primero se pinta");
        assert!(!h.cambia(a), "igual: no se repinta");
        assert!(!h.cambia(Huella::de(("pausa", 1_000i64, false))));
        let b = Huella::de(("pausa", 1_050i64, false));
        assert_ne!(a, b);
        assert!(h.cambia(b));
        // Caso negativo: olvidada, lo mismo se vuelve a pintar.
        h.olvidar();
        assert!(h.cambia(b));
        assert!(!h.cambia(b));
    }

    #[test]
    fn el_refresco_siguiente() {
        assert_eq!(hasta_el_refresco(100, 100, 10), 0);
        assert_eq!(hasta_el_refresco(103, 100, 10), 7);
        // Un vblank del futuro tambien vale.
        assert_eq!(hasta_el_refresco(103, 120, 10), 7);
        assert_eq!(hasta_el_refresco(103, 100, 0), 0);
    }

    #[test]
    fn ticks_a_tiempo() {
        assert_eq!(
            ticks_a_duracion(16_667, 1_000_000),
            Duration::from_micros(16_667)
        );
        assert_eq!(ticks_a_duracion(-5, 1_000_000), Duration::ZERO);
        assert_eq!(ticks_a_duracion(5, 0), Duration::ZERO);
    }

    #[test]
    fn un_tope_corto_despierta_en_el_refresco_sin_pasarse() {
        let d = |ms| Some(Duration::from_millis(ms));
        // El refresco llega antes que el tope: en el refresco (mas el margen).
        assert_eq!(espera_de_fotograma(15, d(4)), d(5));
        // Llega despues: el tope manda, nunca se duerme mas de lo pedido.
        assert_eq!(espera_de_fotograma(5, d(12)), d(5));
        // Sin compositor, el tope tal cual (pero ya fino, no de 15,6 ms).
        assert_eq!(espera_de_fotograma(15, None), d(15));
    }

    #[test]
    fn ni_cero_ni_un_latido_largo_son_fotogramas() {
        assert_eq!(espera_de_fotograma(0, Some(Duration::ZERO)), None);
        assert_eq!(espera_de_fotograma(21, Some(Duration::ZERO)), None);
        assert_eq!(espera_de_fotograma(250, None), None);
        assert!(espera_de_fotograma(TOPE_DE_FOTOGRAMA_MS, None).is_some());
    }

    #[test]
    fn un_repintado_por_entrada_espera_al_refresco_sin_pasar_de_uno() {
        let ms = Duration::from_millis;
        let p = Duration::from_micros(16_667);
        // Recien presentado: se espera lo que falta del periodo.
        assert_eq!(conviene_esperar(ms(2), p), Some(p - ms(2)));
        assert_eq!(conviene_esperar(Duration::ZERO, p), Some(p));
        // Pasado el 80 %: se pinta ya.
        assert_eq!(conviene_esperar(ms(14), p), None);
        assert_eq!(
            conviene_esperar(ms(40), p),
            None,
            "caso negativo: hace mucho"
        );
        // Justo en el umbral: ya no se espera.
        assert_eq!(conviene_esperar(p * 4 / 5, p), None);
        // Sin periodo no se sabe nada: pintar ya.
        assert_eq!(conviene_esperar(ms(1), Duration::ZERO), None);
        // A 144 Hz el umbral es otro, y la espera nunca pasa de un periodo.
        let p144 = Duration::from_micros(6_944);
        assert!(conviene_esperar(ms(3), p144).unwrap() <= p144);
        assert_eq!(conviene_esperar(ms(6), p144), None);
    }

    #[test]
    fn la_cuenta_da_un_resumen_cada_rato_y_empieza_de_cero() {
        let t0 = Instant::now();
        let mut c = CuentaDeFotogramas::default();
        assert_eq!(c.presentado(t0), None);
        assert_eq!(c.espera(t0 + Duration::from_millis(5)), None);
        assert_eq!(c.presentado(t0 + Duration::from_secs(1)), None);
        let r = c.presentado(t0 + RESUMEN_CADA).unwrap();
        assert_eq!(r.presentados, 3);
        assert_eq!(r.esperas, 1);
        assert_eq!(r.ms, RESUMEN_CADA.as_millis() as u64);
        assert!((r.por_segundo() - 0.6).abs() < 1e-3);
        // Caso negativo: el rato siguiente empieza de cero.
        let t1 = t0 + RESUMEN_CADA + Duration::from_secs(60);
        assert_eq!(c.presentado(t1), None);
        let r = c.presentado(t1 + RESUMEN_CADA).unwrap();
        assert_eq!((r.presentados, r.esperas), (2, 0));
        assert_eq!(Resumen::default().por_segundo(), 0.0);
    }

    #[test]
    fn sucio_de_una_parte_repinta_solo_su_trozo() {
        let ventana = (0, 0, 1000, 800);
        let lista = (0, 0, 300, 800);
        let historial = (300, 60, 1000, 700);
        let caja = (300, 700, 1000, 800);
        let nada = Sucio::default();
        assert!(nada.nada());
        assert_eq!(
            nada.que_pintar(lista, historial, caja, ventana),
            Repintar::Nada
        );
        let s = Sucio {
            lista: true,
            ..Sucio::default()
        };
        assert_eq!(
            s.que_pintar(lista, historial, caja, ventana),
            Repintar::Zona(lista)
        );
        let s = Sucio {
            caja: true,
            zona: Some((320, 680, 400, 700)),
            ..Sucio::default()
        };
        // La union de la caja y el trozo suelto.
        assert_eq!(
            s.que_pintar(lista, historial, caja, ventana),
            Repintar::Zona((300, 680, 1000, 800))
        );
    }

    #[test]
    fn sucio_entero_o_sin_saber_donde_repinta_todo() {
        let ventana = (0, 0, 1000, 800);
        let lista = (0, 0, 300, 800);
        let historial = (300, 60, 1000, 700);
        let caja = (300, 700, 1000, 800);
        // Todo manda sobre lo demas.
        let s = Sucio {
            todo: true,
            lista: true,
            ..Sucio::default()
        };
        assert_eq!(
            s.que_pintar(lista, historial, caja, ventana),
            Repintar::Todo
        );
        // Media ventana o mas: entera.
        let s = Sucio {
            historial: true,
            ..Sucio::default()
        };
        assert_eq!(
            s.que_pintar(lista, historial, caja, ventana),
            Repintar::Todo
        );
        // Una parte marcada que no se ve (vacia): no se sabe donde, todo.
        let s = Sucio {
            lista: true,
            ..Sucio::default()
        };
        assert_eq!(
            s.que_pintar((0, 0, 0, 0), historial, caja, ventana),
            Repintar::Todo
        );
        // Un trozo suelto vacio, igual.
        let mut s = Sucio::default();
        s.y_zona((5, 5, 5, 9));
        assert!(s.todo);
        // Caso negativo: un trozo fuera de la ventana no pinta nada.
        let mut s = Sucio::default();
        s.y_zona((2000, 0, 2010, 10));
        assert_eq!(
            s.que_pintar(lista, historial, caja, ventana),
            Repintar::Nada
        );
    }

    #[test]
    fn unir_cubre_las_dos_y_una_vacia_no_cuenta() {
        assert_eq!(unir(None, (1, 2, 3, 4)), Some((1, 2, 3, 4)));
        assert_eq!(unir(Some((0, 0, 2, 2)), (5, 5, 6, 7)), Some((0, 0, 6, 7)));
        assert_eq!(unir(Some((0, 0, 2, 2)), (9, 9, 9, 9)), Some((0, 0, 2, 2)));
        assert_eq!(unir(None, (9, 9, 1, 1)), None);
    }

    #[test]
    fn un_solo_aviso_en_vuelo_por_destino() {
        let t0 = Instant::now();
        let mut s: Suscritos<(isize, usize)> = Suscritos::default();
        assert!(s.vacia());
        s.poner((1, 3));
        s.poner((1, 3));
        s.poner((2, 7));
        assert_eq!(s.a_avisar(t0), vec![(1, 3), (2, 7)]);
        // Sin atender, el refresco siguiente no les manda nada.
        assert!(s.a_avisar(t0 + Duration::from_millis(16)).is_empty());
        s.atendido(&(2, 7));
        assert_eq!(s.a_avisar(t0 + Duration::from_millis(33)), vec![(2, 7)]);
        // Uno que no se atendio en mucho rato se da por perdido: va otro.
        assert_eq!(s.a_avisar(t0 + AVISO_PERDIDO), vec![(1, 3)]);
        s.quitar(&(1, 3));
        assert!(!s.tiene(&(1, 3)));
        s.quitar(&(2, 7));
        assert!(s.vacia());
    }
}
