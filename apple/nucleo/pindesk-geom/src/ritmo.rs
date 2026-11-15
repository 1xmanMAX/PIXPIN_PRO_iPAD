//! **Niveles de optimizacion medidos y aprendidos** (13-nov-2026,
//! `ControlDeNiveles.kt`, `AprendizDeNiveles.kt`, `MarchaDelGesto.kt` y
//! `RitmoEnMarcha.kt` de Android 0.213, bcd680f5 y 3fe3f4e8; el dueno: «que
//! no se decida por gama alta, media o baja; que haya niveles, del 0 sin
//! optimizar a lo maximo, y que se suba segun lo que se mida al mover»).
//!
//! - [`ControlDeNiveles`]: en que nivel se pinta, solo con el ritmo de
//!   verdad (el tiempo entre fotogramas seguidos en marcha). Sube a mitad de
//!   un gesto si va lento; prueba uno menos **en el gesto siguiente** si va
//!   sobrado un buen rato (sin ir y venir: no tiembla). Y dice que nivel «fue
//!   bien» para aprenderlo ([`ControlDeNiveles::observacion`]).
//! - [`AprendizDeNiveles`]: lo aprendido en este equipo, una curva que nunca
//!   baja de la complejidad del modelo al nivel que pide; se empieza uno
//!   menos de lo predicho. Se guarda como texto con la huella del equipo.
//! - [`MarchaDelGesto`]: en marcha o quieto, una version del modelo por
//!   gesto y la entera solo al soltar.
//! - [`Ritmo3d`]: lo que hace cada nivel del visor 3D en marcha; su
//!   regulador ([`Ritmo3d::control`]) cuenta los fotogramas lentos de
//!   verdad y sube **a saltos** (Android 0.217, e88b410b).
//!
//! Puro, sin reloj ni sistema: se prueba aqui.

/// **El regulador de niveles**: 0 = todo con su detalle entero; del 1 al
/// `maximo`, cada vez mas fluido. Dos niveles: el **medido** ([`Self::nivel`],
/// lo que pide el ritmo) y el **puesto** ([`Self::puesto`], con el que se
/// pinta): dentro de un gesto el puesto solo va a mas barato; al parar
/// ([`Self::al_parar`]) toma el medido.
#[derive(Debug, Clone)]
pub struct ControlDeNiveles {
    pub maximo: usize,
    nivel: usize,
    puesto: usize,
    /// Con el que se empezo (lo aprendido, uno menos).
    pub inicial: usize,
    /// Lo que predijo lo aprendido (para el diagnostico).
    pub predicho: Option<usize>,
    maximo_puesto: usize,
    cambios: u32,
    medidos: u64,
    /// El equipo caliente o sin enchufe (no se aprende lo medido asi).
    pub termico: bool,
    /// Mientras el modelo aun se prepara: lo medido no se aprende.
    pub cargando: bool,
    ventana: [f32; Self::MUESTRAS],
    cuenta: usize,
    sobrados: u32,
    aguante: u32,
    bajado: bool,
    calentando: u32,
    muestras_de: Vec<[f32; Self::POR_NIVEL]>,
    cuantas_de: Vec<usize>,
    siguiente_de: Vec<usize>,
    lento_de: Vec<bool>,
    /// Desde cuanto un intervalo ya no es «seguido» ([`Self::HUECO_MS`] por
    /// defecto). El 3D pasa uno mucho mayor ([`Ritmo3d::HUECO_MS`]): quien
    /// lo llama ya quita las pausas del raton ([`MarchaDelGesto::intervalo`])
    /// y un fotograma de medio segundo moviendo un modelo grande **es** ir
    /// lento, no un hueco.
    hueco_ms: f32,
    /// **A saltos si va muy lento** (Android 0.217, el dueno con modelos de
    /// Revit: «al mover el modelo vibra y al soltar se teletransporta»): dos
    /// fotogramas seguidos de mas de [`Self::MUY_LENTO_MS`] suben ya, sin
    /// esperar a [`Self::MUESTRAS`], tantos niveles como dobles de
    /// [`Self::LENTO_MS`] lleva (hasta [`Self::SALTO_MAXIMO`]). Con
    /// fotogramas de 400 ms, doce para decidir eran cinco segundos por nivel.
    a_saltos: bool,
    muy_lentos_seguidos: u32,
    muy_lentos: u64,
}

impl ControlDeNiveles {
    /// Los fotogramas seguidos que se miran para decidir.
    pub const MUESTRAS: usize = 12;
    /// Un fotograma lento: mas de 25 ms.
    pub const LENTO_MS: f32 = 25.0;
    /// Hasta aqui va sobrado (60 por segundo, con holgura).
    pub const SOBRADO_MS: f32 = 20.0;
    /// La mediana que tiene que dar un nivel para aprender que fue bien.
    pub const BUENO_MS: f32 = 20.0;
    /// Un tiron: tres fotogramas de pantalla.
    pub const TIRON_MS: f32 = 50.0;
    /// Los fotogramas sobrados (netos) antes de probar a pintar mas.
    pub const RECUPERAR: u32 = 240;
    /// Mas que esto entre dos fotogramas: el gesto paro, no cuenta.
    pub const HUECO_MS: f32 = 250.0;
    /// Los primeros de cada gesto, que no cuentan (subir cosas, caches frias).
    pub const CALENTAR: u32 = 2;
    /// Los que no cuentan tras cambiar de nivel.
    pub const TRAS_CAMBIO: u32 = 2;
    /// Lo que se guarda de cada nivel para su mediana.
    pub const POR_NIVEL: usize = 120;
    /// Los medidos con un nivel que hacen falta para opinar.
    pub const PARA_OPINAR: usize = 60;
    /// Un fotograma muy lento: cuatro de [`Self::LENTO_MS`]; a saltos, sube
    /// al momento.
    pub const MUY_LENTO_MS: f32 = 100.0;
    /// Lo mas que se sube de una vez.
    pub const SALTO_MAXIMO: usize = 3;

    /// Los niveles que se suben con un fotograma de `ms`: uno por cada doble
    /// de [`Self::LENTO_MS`] (de 1 a [`Self::SALTO_MAXIMO`]).
    pub fn saltos(ms: f32) -> usize {
        let (mut n, mut v) = (0, ms / Self::LENTO_MS);
        while v > 1.0 && n < Self::SALTO_MAXIMO {
            n += 1;
            v /= 2.0;
        }
        n.clamp(1, Self::SALTO_MAXIMO)
    }

    /// El regulador de los planos: hueco de [`Self::HUECO_MS`], sin saltos.
    pub fn nuevo(maximo: usize, nivel_inicial: usize) -> Self {
        Self::con(maximo, nivel_inicial, Self::HUECO_MS, false)
    }

    /// Con su hueco (desde cuanto no es seguido) y si sube a saltos cuando
    /// va muy lento (el 3D: [`Ritmo3d::control`]).
    pub fn con(maximo: usize, nivel_inicial: usize, hueco_ms: f32, a_saltos: bool) -> Self {
        let n = nivel_inicial.min(maximo);
        ControlDeNiveles {
            maximo,
            nivel: n,
            puesto: n,
            inicial: n,
            predicho: None,
            maximo_puesto: n,
            cambios: 0,
            medidos: 0,
            termico: false,
            cargando: false,
            ventana: [0.0; Self::MUESTRAS],
            cuenta: 0,
            sobrados: 0,
            aguante: Self::RECUPERAR,
            bajado: false,
            calentando: Self::CALENTAR,
            muestras_de: vec![[0.0; Self::POR_NIVEL]; maximo + 1],
            cuantas_de: vec![0; maximo + 1],
            siguiente_de: vec![0; maximo + 1],
            lento_de: vec![false; maximo + 1],
            hueco_ms,
            a_saltos,
            muy_lentos_seguidos: 0,
            muy_lentos: 0,
        }
    }

    /// Los fotogramas en marcha de mas de [`Self::HUECO_MS`] (antes ni se
    /// veian: se tomaban por pausas del raton).
    pub fn muy_lentos(&self) -> u64 {
        self.muy_lentos
    }

    /// Lo que pide lo medido.
    pub fn nivel(&self) -> usize {
        self.nivel
    }

    /// Con lo que se pinta en este gesto.
    pub fn puesto(&self) -> usize {
        self.puesto
    }

    pub fn maximo_puesto(&self) -> usize {
        self.maximo_puesto
    }

    pub fn cambios(&self) -> u32 {
        self.cambios
    }

    pub fn medidos(&self) -> u64 {
        self.medidos
    }

    fn aprendible(&self) -> bool {
        !self.cargando && !self.termico
    }

    /// El gesto acabo (se pinta el fotograma entero): el siguiente empieza
    /// con lo que pide lo medido.
    pub fn al_parar(&mut self) {
        self.calentando = Self::CALENTAR;
        self.muy_lentos_seguidos = 0;
        if self.puesto != self.nivel {
            self.poner(self.nivel);
            self.cuenta = 0;
        }
    }

    fn poner(&mut self, n: usize) {
        self.puesto = n;
        self.cambios += 1;
        self.maximo_puesto = self.maximo_puesto.max(n);
        self.calentando = self.calentando.max(Self::TRAS_CAMBIO);
    }

    /// Un fotograma en marcha: `ms` desde el anterior (0 o un hueco: el
    /// gesto paro, no cuenta).
    pub fn anotar(&mut self, ms: f32) {
        if ms.is_nan() || ms <= 0.0 || ms > self.hueco_ms {
            self.cuenta = 0;
            self.calentando = Self::CALENTAR;
            self.muy_lentos_seguidos = 0;
            return;
        }
        self.medidos += 1;
        if ms > Self::HUECO_MS {
            self.muy_lentos += 1;
        }
        if self.calentando > 0 {
            self.calentando -= 1;
            return;
        }
        if self.aprendible() {
            self.guardar(self.puesto, ms);
        }
        self.muy_lentos_seguidos = if ms >= Self::MUY_LENTO_MS {
            self.muy_lentos_seguidos + 1
        } else {
            0
        };
        if self.a_saltos && self.muy_lentos_seguidos >= 2 && self.puesto < self.maximo {
            // Muy lento dos veces seguidas (una sola puede ser un tiron
            // suelto): no se espera a llenar la ventana. Lo medido con este
            // nivel no sirve (se deja por lento).
            self.muy_lentos_seguidos = 0;
            if self.aprendible() {
                self.lento_de[self.puesto] = true;
                self.vaciar(self.puesto);
            }
            if self.bajado {
                self.aguante = (self.aguante * 2).min(Self::RECUPERAR * 64);
                self.bajado = false;
            }
            self.nivel = (self.puesto + Self::saltos(ms)).min(self.maximo);
            self.sobrados = 0;
            self.cuenta = 0;
            self.poner(self.nivel);
            // Tras un salto basta uno de arranque (a medio segundo el
            // fotograma, dos eran un segundo mas asi).
            self.calentando = 1;
            return;
        }
        self.ventana[self.cuenta % Self::MUESTRAS] = ms;
        self.cuenta += 1;
        if self.cuenta < Self::MUESTRAS {
            return;
        }
        let (mut lentos, mut justos, mut tirones) = (0, 0, 0);
        for v in self.ventana {
            lentos += usize::from(v > Self::LENTO_MS);
            justos += usize::from(v > Self::SOBRADO_MS);
            tirones += usize::from(v > Self::TIRON_MS);
        }
        if lentos * 3 >= Self::MUESTRAS * 2 {
            self.sobrados = 0;
            if self.aprendible() {
                self.lento_de[self.puesto] = true;
                self.vaciar(self.puesto);
            }
            if self.nivel < self.puesto {
                self.nivel = self.puesto;
                self.bajado = false;
            }
            if self.nivel < self.maximo {
                if self.bajado {
                    self.aguante = (self.aguante * 2).min(Self::RECUPERAR * 64);
                    self.bajado = false;
                }
                self.nivel += 1;
                self.cuenta = 0;
                // A mas barato si se va a mitad de un gesto.
                self.poner(self.nivel);
            } else {
                self.cuenta = 0;
            }
        } else if self.nivel < self.puesto {
            // Ya hay uno mas caro pendiente de probar en el gesto siguiente.
        } else if justos <= 2 && tirones == 0 && self.nivel > 0 {
            self.sobrados += 1;
            if self.sobrados >= self.aguante {
                self.nivel -= 1;
                self.sobrados = 0;
                self.cuenta = 0;
                self.bajado = true;
            }
        } else {
            self.sobrados = self.sobrados.saturating_sub(4);
        }
    }

    fn guardar(&mut self, n: usize, ms: f32) {
        let k = self.siguiente_de[n];
        self.muestras_de[n][k] = ms;
        self.siguiente_de[n] = (k + 1) % Self::POR_NIVEL;
        self.cuantas_de[n] = (self.cuantas_de[n] + 1).min(Self::POR_NIVEL);
    }

    fn vaciar(&mut self, n: usize) {
        self.cuantas_de[n] = 0;
        self.siguiente_de[n] = 0;
    }

    /// La mediana de lo medido con el nivel `n` (0 sin medir).
    pub fn mediana(&self, n: usize) -> f32 {
        let k = self.medidos_con(n);
        if k == 0 {
            return 0.0;
        }
        let mut v = self.muestras_de[n][..k].to_vec();
        v.sort_by(f32::total_cmp);
        if k % 2 == 1 {
            v[k / 2]
        } else {
            (v[k / 2 - 1] + v[k / 2]) / 2.0
        }
    }

    /// Los fotogramas medidos (y aprendibles) con el nivel `n`.
    pub fn medidos_con(&self, n: usize) -> usize {
        self.cuantas_de.get(n).copied().unwrap_or(0)
    }

    /// Si con el nivel `n` fue bien: bastantes medidos, la mediana dentro de
    /// [`Self::BUENO_MS`] y como mucho un tercio lentos.
    pub fn fue_bien(&self, n: usize) -> bool {
        let k = self.medidos_con(n);
        if k < Self::PARA_OPINAR {
            return false;
        }
        let lentos = self.muestras_de[n][..k]
            .iter()
            .filter(|v| **v > Self::LENTO_MS)
            .count();
        self.mediana(n) <= Self::BUENO_MS && lentos * 3 <= k
    }

    /// Si hubo que dejar el nivel `n` por lento (y no se midio bien despues).
    pub fn fue_lento(&self, n: usize) -> bool {
        self.lento_de.get(n).copied().unwrap_or(false) && !self.fue_bien(n)
    }

    /// **El nivel que dio buen ritmo con este modelo**, para aprenderlo;
    /// `None` si no se movio bastante para saberlo.
    pub fn observacion(&self) -> Option<usize> {
        let lento = (0..=self.maximo).rev().find(|n| self.fue_lento(*n));
        let desde = lento.map_or(0, |l| l + 1);
        if let Some(n) = (desde..=self.maximo).find(|n| self.fue_bien(*n)) {
            return Some(n);
        }
        lento.map(|l| (l + 1).min(self.maximo))
    }

    /// Se aprendio lo de esta sesion: lo medido vuelve a empezar.
    pub fn olvidar_lo_medido(&mut self) {
        for n in 0..=self.maximo {
            self.vaciar(n);
            self.lento_de[n] = false;
        }
    }
}

/// Un modelo visto: lo que pesaba y el nivel que le fue bien.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Punto {
    pub complejidad: u64,
    pub nivel: usize,
}

/// Un nudo de la curva: log2 de la complejidad, el nivel (con decimales) y
/// cuantos puntos lo sostienen.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Nudo {
    pub x: f64,
    pub nivel: f64,
    pub peso: usize,
}

/// **Lo aprendido en este equipo: que nivel pide cada tamano de modelo.**
/// Una curva que nunca baja (regresion isotona sobre tramos de media octava,
/// con la mediana de cada tramo), interpolada en log2 y extrapolada con su
/// pendiente. Se empieza uno menos de lo predicho; sin nada, en el 0.
#[derive(Debug, Clone, Default)]
pub struct AprendizDeNiveles {
    pub maximo: usize,
    lista: Vec<Punto>,
}

impl AprendizDeNiveles {
    pub const TRAMOS_POR_OCTAVA: f64 = 2.0;
    pub const POR_TRAMO: usize = 5;
    pub const MAX_PUNTOS: usize = 48;
    pub const PENDIENTE_SOLA: f64 = 1.0;
    pub const PENDIENTE_ABAJO: f64 = 1.0;
    pub const PENDIENTE_ARRIBA_MIN: f64 = 0.5;
    pub const PENDIENTE_ARRIBA_MAX: f64 = 2.0;

    pub fn nuevo(maximo: usize) -> Self {
        AprendizDeNiveles {
            maximo,
            lista: Vec::new(),
        }
    }

    pub fn puntos(&self) -> &[Punto] {
        &self.lista
    }

    fn x(complejidad: u64) -> f64 {
        (complejidad.max(1) as f64).log2()
    }

    fn tramo(complejidad: u64) -> i64 {
        (Self::x(complejidad) * Self::TRAMOS_POR_OCTAVA).floor() as i64
    }

    /// Apunta que con un modelo de `complejidad` fue bien el `nivel`.
    pub fn apuntar(&mut self, complejidad: u64, nivel: usize) {
        if complejidad == 0 {
            return;
        }
        let t = Self::tramo(complejidad);
        let del_tramo: Vec<usize> = (0..self.lista.len())
            .filter(|k| Self::tramo(self.lista[*k].complejidad) == t)
            .collect();
        if del_tramo.len() >= Self::POR_TRAMO {
            self.lista.remove(del_tramo[0]);
        }
        self.lista.push(Punto {
            complejidad,
            nivel: nivel.min(self.maximo),
        });
        while self.lista.len() > Self::MAX_PUNTOS {
            self.lista.remove(0);
        }
    }

    fn mediana(mut v: Vec<f64>) -> f64 {
        v.sort_by(f64::total_cmp);
        let n = v.len();
        if n % 2 == 1 {
            v[n / 2]
        } else {
            (v[n / 2 - 1] + v[n / 2]) / 2.0
        }
    }

    /// **La curva**: sus nudos de menor a mayor complejidad, sin bajar nunca.
    pub fn curva(&self) -> Vec<Nudo> {
        let mut grupos: std::collections::BTreeMap<i64, Vec<Punto>> = Default::default();
        for p in &self.lista {
            grupos
                .entry(Self::tramo(p.complejidad))
                .or_default()
                .push(*p);
        }
        let nudos: Vec<Nudo> = grupos
            .values()
            .map(|ps| Nudo {
                x: Self::mediana(ps.iter().map(|p| Self::x(p.complejidad)).collect()),
                nivel: Self::mediana(ps.iter().map(|p| p.nivel as f64).collect()),
                peso: ps.len(),
            })
            .collect();
        // Regresion isotona (PAV).
        let mut bloques: Vec<(f64, f64, usize)> = Vec::new();
        for n in &nudos {
            bloques.push((n.nivel * n.peso as f64, n.peso as f64, 1));
            while bloques.len() > 1 {
                let (a, b) = (bloques[bloques.len() - 2], bloques[bloques.len() - 1]);
                if a.0 / a.1 <= b.0 / b.1 {
                    break;
                }
                bloques.pop();
                let l = bloques.len() - 1;
                bloques[l] = (a.0 + b.0, a.1 + b.1, a.2 + b.2);
            }
        }
        let mut r = Vec::with_capacity(nudos.len());
        let mut i = 0;
        for (s, p, c) in bloques {
            for _ in 0..c {
                r.push(Nudo {
                    nivel: s / p,
                    ..nudos[i]
                });
                i += 1;
            }
        }
        r
    }

    /// **El nivel que pide** un modelo de `complejidad`, con decimales.
    pub fn prediccion(&self, complejidad: u64) -> Option<f64> {
        let c = self.curva();
        let (primero, ultimo) = (*c.first()?, *c.last()?);
        let x = Self::x(complejidad);
        let ajustada = (c.len() >= 2 && ultimo.x - primero.x > 0.25)
            .then(|| (ultimo.nivel - primero.nivel) / (ultimo.x - primero.x));
        let y = if x <= primero.x {
            let p = ajustada.map_or(Self::PENDIENTE_SOLA, |a| a.max(Self::PENDIENTE_ABAJO));
            primero.nivel - p * (primero.x - x)
        } else if x >= ultimo.x {
            let p = ajustada.map_or(Self::PENDIENTE_SOLA, |a| {
                a.clamp(Self::PENDIENTE_ARRIBA_MIN, Self::PENDIENTE_ARRIBA_MAX)
            });
            ultimo.nivel + p * (x - ultimo.x)
        } else {
            let k = (1..c.len()).find(|k| c[*k].x >= x).unwrap_or(c.len() - 1);
            let (a, d) = (c[k - 1], c[k]);
            if d.x - a.x < 1e-9 {
                d.nivel
            } else {
                a.nivel + (d.nivel - a.nivel) * (x - a.x) / (d.x - a.x)
            }
        };
        Some(y.clamp(0.0, self.maximo as f64))
    }

    /// El nivel entero que pide (redondeado).
    pub fn nivel_predicho(&self, complejidad: u64) -> Option<usize> {
        self.prediccion(complejidad)
            .map(|p| ((p + 0.5).floor() as usize).min(self.maximo))
    }

    /// **Con cual se empieza**: uno menos de lo predicho; sin nada, el 0.
    pub fn nivel_inicial(&self, complejidad: u64) -> usize {
        self.nivel_predicho(complejidad)
            .map_or(0, |n| n.saturating_sub(1))
    }

    /// Para guardarlo: `v1|huella|complejidad:nivel;…`.
    pub fn a_texto(&self, huella: &str) -> String {
        let p: Vec<String> = self
            .lista
            .iter()
            .map(|p| format!("{}:{}", p.complejidad, p.nivel))
            .collect();
        format!("v1|{}|{}", huella.replace('|', "/"), p.join(";"))
    }

    /// Lo guardado con [`Self::a_texto`]; de otra huella, version o roto,
    /// vacio. Un punto roto no se lleva los demas.
    pub fn de_texto(maximo: usize, texto: Option<&str>, huella: &str) -> Self {
        let mut a = AprendizDeNiveles::nuevo(maximo);
        let Some(texto) = texto.filter(|t| !t.is_empty()) else {
            return a;
        };
        let partes: Vec<&str> = texto.trim().split('|').collect();
        if partes.len() != 3 || partes[0] != "v1" || partes[1] != huella.replace('|', "/") {
            return a;
        }
        for p in partes[2].split(';') {
            let Some((c, n)) = p.split_once(':') else {
                continue;
            };
            if let (Ok(c), Ok(n)) = (c.parse::<u64>(), n.parse::<usize>())
                && c > 0
            {
                a.apuntar(c, n);
            }
        }
        a
    }

    /// Para el diagnostico: la curva y los puntos, en una linea.
    pub fn texto(&self) -> String {
        if self.lista.is_empty() {
            return "nada aprendido aun en este equipo".into();
        }
        let miles = |n: u64| {
            if n >= 1_000_000 {
                format!("{:.1}M", n as f64 / 1e6)
            } else if n >= 10_000 {
                format!("{}k", n / 1000)
            } else {
                n.to_string()
            }
        };
        let curva: Vec<String> = self
            .curva()
            .iter()
            .map(|n| {
                format!(
                    "{}→{:.1} ({})",
                    miles(2f64.powf(n.x) as u64),
                    n.nivel,
                    n.peso
                )
            })
            .collect();
        let puntos: Vec<String> = self
            .lista
            .iter()
            .map(|p| format!("{}:{}", miles(p.complejidad), p.nivel))
            .collect();
        format!("curva {} | puntos {}", curva.join(" · "), puntos.join(" "))
    }
}

/// **En marcha o quieto, sin ir y venir**: en marcha desde que la camara
/// cambia; quieto solo tras `quieto_ms` sin cambios sin boton pulsado, o
/// `quieto_con_boton_ms` con el boton puesto (una pausa con el boton
/// pulsado es el mismo gesto); al quedarse quieto, **un** fotograma entero.
#[derive(Debug, Clone)]
pub struct MarchaDelGesto {
    quieto_ms: i64,
    quieto_con_boton_ms: i64,
    ultimo_cambio: i64,
    en_marcha: bool,
    /// Tras [`Self::fotograma`]: este es el entero de al parar.
    pub acaba_de_parar: bool,
    /// Tras [`Self::fotograma`]: empieza otro gesto sin fotograma de parada.
    pub empieza_otro: bool,
    pub paradas: u32,
}

impl Default for MarchaDelGesto {
    fn default() -> Self {
        MarchaDelGesto::con(Self::QUIETO_MS, Self::QUIETO_CON_BOTON_MS)
    }
}

impl MarchaDelGesto {
    /// Mas que esto entre acabar un fotograma y que la camara cambie: no
    /// habia nada que pintar.
    pub const OCIOSO_MS: i64 = 34;
    pub const QUIETO_MS: i64 = 220;
    pub const QUIETO_CON_BOTON_MS: i64 = 650;
    pub const MARGEN_MS: i64 = 20;
    pub const SONDEO_MS: i64 = 60;

    pub fn con(quieto_ms: i64, quieto_con_boton_ms: i64) -> Self {
        MarchaDelGesto {
            quieto_ms,
            quieto_con_boton_ms,
            ultimo_cambio: i64::MIN / 4,
            en_marcha: false,
            acaba_de_parar: false,
            empieza_otro: false,
            paradas: 0,
        }
    }

    pub fn en_marcha(&self) -> bool {
        self.en_marcha
    }

    fn espera(&self, boton: bool) -> i64 {
        if boton {
            self.quieto_con_boton_ms
        } else {
            self.quieto_ms
        }
    }

    /// Un fotograma a los `ahora` ms; `se_movio`: la camara es otra que en
    /// el anterior. Dice si se pinta en marcha.
    pub fn fotograma(&mut self, ahora: i64, se_movio: bool, boton: bool) -> bool {
        let desde = ahora - self.ultimo_cambio;
        let moviendose = se_movio || desde < self.espera(boton);
        self.acaba_de_parar = !moviendose && self.en_marcha;
        self.empieza_otro = se_movio && self.en_marcha && desde >= self.espera(boton);
        if self.acaba_de_parar {
            self.paradas += 1;
        }
        if se_movio {
            self.ultimo_cambio = ahora;
        }
        self.en_marcha = moviendose;
        moviendose
    }

    /// Lo que falta (ms) para que ya cuente como quieto; 0 o menos, ya.
    pub fn falta_para_parar(&self, ahora: i64, boton: bool) -> i64 {
        self.ultimo_cambio + self.espera(boton) + Self::MARGEN_MS - ahora
    }

    /// **El intervalo que cuenta para el ritmo**: de `anterior` (el
    /// fotograma en marcha de antes; 0: no lo hubo) a `ahora`; 0 si el
    /// primer cambio de camara tras el llego mas de [`Self::OCIOSO_MS`]
    /// despues de acabarlo (el raton parado, no la tarjeta).
    pub fn intervalo(ahora: i64, anterior: i64, fin_del_anterior: i64, cambio_desde: i64) -> f32 {
        if anterior <= 0 || ahora <= anterior {
            return 0.0;
        }
        if cambio_desde > 0 && cambio_desde - fin_del_anterior > Self::OCIOSO_MS {
            return 0.0;
        }
        (ahora - anterior) as f32
    }
}

/// **Los niveles del visor 3D del PC en marcha** (como `RitmoEnMarcha`,
/// sin el lienzo a menos pixeles de Android: aqui se pinta a toda
/// resolucion). Quieto, todo; en marcha, de lo que menos se nota a lo que
/// mas:
///
/// | nivel | en marcha |
/// |-------|-----------|
/// | 0 | todo, con aristas y sin cajas |
/// | 1 | sin aristas |
/// | 2 | ademas, sin lo que mide menos de [`Ritmo3d::DIMINUTO_PX`] |
/// | 3 | ademas, sin lo que mide menos de [`Ritmo3d::PEQUENO_PX`] |
/// | 4 | **cajas**: lo detallado de menos de [`Ritmo3d::BARATO_FINO_PX`] va con su caja |
/// | 5 | cajas bajo [`Ritmo3d::BARATO_MEDIO_PX`] — lo maximo |
///
/// Las cajas, de lo ultimo: solo si lo medido las pide (nunca por la gama).
pub struct Ritmo3d;

impl Ritmo3d {
    pub const NIVEL_MAXIMO: usize = 5;
    /// **En el 3D, un hueco es de mas de dos segundos** (Android 0.217; antes
    /// 250 ms, como en los planos). Las pausas del raton ya las quita
    /// [`MarchaDelGesto::intervalo`]; lo que queda es lo que tarda de verdad.
    /// Con 250 ms, mover un Revit grande a 300-500 ms por fotograma no
    /// contaba **nada**: ni subia de nivel, ni se aprendia, ni el diagnostico
    /// lo veia.
    pub const HUECO_MS: f32 = 2_000.0;
    pub const DIMINUTO_PX: f32 = 6.0;
    pub const PEQUENO_PX: f32 = 12.0;
    pub const BARATO_FINO_PX: f32 = 32.0;
    pub const BARATO_MEDIO_PX: f32 = 64.0;

    /// El regulador del 3D: empieza en `nivel_inicial`, con hueco de
    /// [`Self::HUECO_MS`] y a saltos.
    pub fn control(nivel_inicial: usize) -> ControlDeNiveles {
        ControlDeNiveles::con(Self::NIVEL_MAXIMO, nivel_inicial, Self::HUECO_MS, true)
    }

    pub fn sin_aristas(n: usize) -> bool {
        n >= 1
    }

    /// Lo que tiene que medir un elemento para pintarse en marcha.
    pub fn minimo_px(n: usize, base: f32) -> f32 {
        match n {
            0 | 1 => base,
            2 => base.max(Self::DIMINUTO_PX),
            _ => base.max(Self::PEQUENO_PX),
        }
    }

    /// Lo detallado que mide menos que esto va con su caja (0: ninguna).
    pub fn barato_bajo_px(n: usize) -> f32 {
        match n {
            0..=3 => 0.0,
            4 => Self::BARATO_FINO_PX,
            _ => Self::BARATO_MEDIO_PX,
        }
    }

    /// Lo que pesa un modelo para aprender su nivel: los triangulos mas la
    /// mitad de las aristas.
    pub fn complejidad(triangulos: u64, aristas: u64) -> u64 {
        (triangulos + aristas / 2).max(1)
    }

    /// Lo que hace el nivel `n`, para el diagnostico.
    pub fn que_hace(n: usize) -> &'static str {
        match n {
            0 => "todo entero",
            1 => "sin aristas",
            2 => "sin aristas ni lo de menos de 6 px",
            3 => "sin aristas ni lo de menos de 12 px",
            4 => "lo del 3 y cajas bajo 32 px",
            _ => "lo del 3 y cajas bajo 64 px",
        }
    }
}

/// **Lo que se entrega al moverlo en el 3D** (Android 0.217, el diagnostico
/// de `Pintor3D`: «vibra y al soltar se teletransporta»): los fotogramas en
/// marcha por nivel, las veces que hubo que esperar a la tarjeta antes de
/// mandar el siguiente (uno solo en la tarjeta), la mayor espera, las que se
/// agotaron y lo que va lo pintado por detras del raton (de tomar la camara a
/// que la tarjeta acaba el fotograma).
#[derive(Debug, Clone, Default)]
pub struct TarjetaEnMarcha {
    pub por_nivel: [u64; Ritmo3d::NIVEL_MAXIMO + 1],
    pub esperas: u64,
    pub espera_maxima_ms: f32,
    pub agotadas: u64,
    pub retraso_maximo_ms: f32,
    retraso_suma_ms: f64,
    retrasos: u64,
    /// La tarjeta no da vallas (se pinta sin esperar).
    pub sin_vallas: bool,
}

impl TarjetaEnMarcha {
    /// Lo mas que se espera a que la tarjeta acabe el fotograma anterior
    /// (si no, se sigue: nunca se cuelga).
    pub const ESPERA_MAXIMA_MS: u64 = 250;

    /// Un fotograma en marcha pintado con el nivel `puesto`.
    pub fn fotograma(&mut self, puesto: usize) {
        self.por_nivel[puesto.min(Ritmo3d::NIVEL_MAXIMO)] += 1;
    }

    /// Lo que se espero (ms) a la tarjeta antes de un fotograma en marcha, si
    /// se agoto la espera y lo que iba por detras del raton (`retraso_ms`).
    pub fn espera(&mut self, ms: f32, agotada: bool, retraso_ms: f32) {
        if ms >= 1.0 {
            self.esperas += 1;
        }
        self.espera_maxima_ms = self.espera_maxima_ms.max(ms);
        self.agotadas += u64::from(agotada);
        self.retraso_maximo_ms = self.retraso_maximo_ms.max(retraso_ms);
        self.retraso_suma_ms += f64::from(retraso_ms);
        self.retrasos += 1;
    }

    /// El retraso medio (ms); `None` sin medir.
    pub fn retraso_medio_ms(&self) -> Option<f32> {
        (self.retrasos > 0).then(|| (self.retraso_suma_ms / self.retrasos as f64) as f32)
    }

    /// Para el diagnostico, en una linea.
    pub fn texto(&self) -> String {
        let niveles: Vec<String> = self
            .por_nivel
            .iter()
            .enumerate()
            .filter(|(_, n)| **n > 0)
            .map(|(k, n)| format!("{k}: {n}"))
            .collect();
        let niveles = if niveles.is_empty() {
            "sin fotogramas en marcha".to_string()
        } else {
            niveles.join(" · ")
        };
        let retraso = self
            .retraso_medio_ms()
            .map_or("sin medir".to_string(), |m| {
                format!(
                    "{} ms de media, {} el peor",
                    m as u32, self.retraso_maximo_ms as u32
                )
            });
        let esperas = if self.sin_vallas {
            "sin vallas (la tarjeta no las da)".to_string()
        } else {
            format!(
                "{} esperas a la tarjeta (la mayor {} ms, {} agotadas)",
                self.esperas, self.espera_maxima_ms as u32, self.agotadas
            )
        };
        format!("en marcha por nivel {niveles} · por detras del raton {retraso} · {esperas}")
    }
}

#[cfg(test)]
mod pruebas;
