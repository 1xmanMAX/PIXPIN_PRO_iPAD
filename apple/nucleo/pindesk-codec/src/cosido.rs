//! La matematica del cosido de la captura con scroll: pura, sin pantalla ni
//! GPU, para poder probarla en CI (S1 §4, D73).
//!
//! Es el puerto de `ScrollMatcher`, `ScrollPlan` y `ScrollStitcher` del
//! Android. Cada fila de un fotograma se resume en una **firma** (la suma de
//! las luminancias de uno de cada N pixeles) y el desplazamiento entre dos
//! fotogramas se busca sobre ese vector: comparar imagenes enteras seria
//! carisimo y no haria falta.
//!
//! Lo importante no es acertar siempre, sino **no acertar por casualidad**:
//! un fotograma mal cosido estropea la imagen entera sin que se note hasta el
//! final. Por eso se rechaza lo dudoso (bandas lisas, coincidencias
//! ambiguas) y se espera al siguiente fotograma, que llega en milisegundos.
//!
//! Lo que el Android no resolvia y aqui si (D74): las **franjas fijas**. Una
//! barra que no se mueve al hacer scroll se repite en cada fotograma; entre
//! dos fotogramas que si se han desplazado, las filas identicas por arriba
//! son cabecera y por abajo pie. La cabecera entra una vez, con el primer
//! fotograma; el pie se excluye de cada tira y se anade una sola vez al
//! final.

use crate::ImagenRgba;

/// `encontrar_desplazamiento` no encontro un encaje fiable.
pub const SIN_ENCAJE: i32 = -1;
/// Filas de referencia que se buscan en el fotograma siguiente.
pub const FILAS_COLA: usize = 48;
/// Cada cuantas filas se sube buscando una banda con textura para la
/// referencia cuando el final de lo acumulado es liso.
const PASO_BUSCAR_COLA: usize = 8;
/// Se muestrea uno de cada N pixeles por fila: sobra para distinguirlas.
pub const PASO_MUESTREO: usize = 5;
pub const TOLERANCIA: i64 = 40;
pub const VARIACION_MINIMA: i64 = 300;
/// Distancia minima entre dos candidatos para considerarlos alternativas.
const SEPARACION_MINIMA: i32 = 4;
/// Cuanto peor tiene que ser la segunda opcion para fiarse de la primera.
const FACTOR_AMBIGUEDAD: i64 = 2;
/// Una franja fija nunca ocupa mas de esta fraccion del fotograma: si lo
/// hiciera, seria "todo igual", no una barra.
const FRACCION_FIJA_MAXIMA: f32 = 0.4;

/// Firma de una fila RGBA (`ancho * 4` bytes), muestreando uno de cada `paso`.
pub fn firma_de_fila(fila: &[u8], paso: usize) -> i64 {
    let paso = paso.max(1);
    let mut suma: i64 = 0;
    let mut x = 0;
    while x * 4 + 2 < fila.len() {
        let r = fila[x * 4] as i64;
        let g = fila[x * 4 + 1] as i64;
        let b = fila[x * 4 + 2] as i64;
        // Luminancia entera: 0,299 / 0,587 / 0,114 en escala de 256.
        suma += (r * 77 + g * 151 + b * 28) >> 8;
        x += paso;
    }
    suma
}

/// Las firmas de todas las filas de la imagen.
pub fn firmas(imagen: &ImagenRgba, paso: usize) -> Vec<i64> {
    let fila_bytes = imagen.ancho as usize * 4;
    if fila_bytes == 0 {
        return Vec::new();
    }
    imagen
        .pixeles
        .chunks_exact(fila_bytes)
        .map(|f| firma_de_fila(f, paso))
        .collect()
}

/// Donde vuelven a aparecer, dentro de `marco`, las filas de `cola` (el
/// final de lo ya acumulado). El resultado es la fila de `marco` donde
/// empieza la cola; `SIN_ENCAJE` si no encaja con confianza o encaja en
/// varios sitios parecidos.
pub fn encontrar_desplazamiento(cola: &[i64], marco: &[i64], tolerancia: i64) -> i32 {
    if cola.is_empty() || marco.len() < cola.len() {
        return SIN_ENCAJE;
    }
    let n = marco.len() - cola.len() + 1;
    let mut puntuaciones = vec![0i64; n];
    let mut mejor = SIN_ENCAJE;
    let mut mejor_puntuacion = i64::MAX;
    for (d, puntuacion) in puntuaciones.iter_mut().enumerate() {
        let mut p: i64 = 0;
        for (k, c) in cola.iter().enumerate() {
            p += (c - marco[d + k]).abs();
        }
        *puntuacion = p;
        if p < mejor_puntuacion {
            mejor_puntuacion = p;
            mejor = d as i32;
        }
    }
    if mejor == SIN_ENCAJE {
        return SIN_ENCAJE;
    }
    let media_mejor = mejor_puntuacion / cola.len() as i64;
    if media_mejor > tolerancia {
        return SIN_ENCAJE;
    }

    // Segunda mejor opcion lo bastante lejos como para ser otra alternativa.
    let mut segunda = i64::MAX;
    for (d, p) in puntuaciones.iter().enumerate() {
        if (d as i32 - mejor).abs() < SEPARACION_MINIMA {
            continue;
        }
        if *p < segunda {
            segunda = *p;
        }
    }
    if segunda == i64::MAX {
        return mejor;
    }
    // El margen aditivo es lo que salva de los patrones que se repiten: una
    // cabecera cada N filas encaja PERFECTO en varios sitios a la vez, y
    // "el doble de malo" se cumpliria con dos ceros.
    let media_segunda = segunda / cola.len() as i64;
    if media_segunda >= media_mejor * FACTOR_AMBIGUEDAD + tolerancia / 2 {
        mejor
    } else {
        SIN_ENCAJE
    }
}

/// Una banda sin textura (un fondo liso, un degradado suave) encaja en
/// cualquier sitio: no sirve como referencia y hay que esperar.
pub fn es_lisa(cola: &[i64], variacion_minima: i64) -> bool {
    if cola.len() < 2 {
        return true;
    }
    let min = cola.iter().copied().min().unwrap_or(0);
    let max = cola.iter().copied().max().unwrap_or(0);
    max - min < variacion_minima
}

/// Filas identicas por arriba (cabecera) y por abajo (pie) entre dos
/// fotogramas consecutivos que SI se han desplazado (D74). Si todo es igual
/// (la pantalla no se movio) no hay nada que distinguir: `(0, 0)`.
pub fn franjas_fijas(anterior: &[i64], actual: &[i64], tolerancia: i64) -> (usize, usize) {
    let n = anterior.len().min(actual.len());
    if n == 0 {
        return (0, 0);
    }
    let tope = (n as f32 * FRACCION_FIJA_MAXIMA) as usize;
    let mut cabecera = 0;
    while cabecera < tope && (anterior[cabecera] - actual[cabecera]).abs() <= tolerancia {
        cabecera += 1;
    }
    let (la, lb) = (anterior.len(), actual.len());
    let mut pie = 0;
    while pie < tope && (anterior[la - 1 - pie] - actual[lb - 1 - pie]).abs() <= tolerancia {
        pie += 1;
    }
    // Si por arriba y por abajo llega hasta el tope, es que no se movio.
    if cabecera >= tope && pie >= tope {
        return (0, 0);
    }
    (cabecera, pie)
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Resultado {
    /// Primer fotograma: es la base.
    Primero,
    /// Se ha anadido contenido nuevo.
    Anadido,
    /// La pantalla no se ha movido desde el fotograma anterior.
    SinMovimiento,
    /// No se puede encajar con confianza: se descarta y se espera.
    Incierto,
    /// Se ha alcanzado el alto maximo.
    Lleno,
}

/// La orden: que franja del fotograma hay que quedarse. `filas` a cero
/// significa que no hay nada que copiar.
///
/// Antes de copiarla, lo acumulado se corrige por el final: `quitar` filas
/// fuera (resulto que eran un pie fijo, no contenido) o `devolver` filas
/// del principio del pie guardado (resulto que eran contenido).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Orden {
    pub resultado: Resultado,
    pub desde: usize,
    pub filas: usize,
    pub quitar: usize,
    pub devolver: usize,
}

impl Orden {
    fn solo(resultado: Resultado) -> Orden {
        Orden {
            resultado,
            desde: 0,
            filas: 0,
            quitar: 0,
            devolver: 0,
        }
    }
}

/// Que hacer con cada fotograma, sin tocar un solo pixel. Ante la duda, no
/// cose: descartar un fotograma cuesta milisegundos; coserlo mal, la imagen.
///
/// Reescrito el 7-dic-2026, cuando la captura larga se quedaba en el primer
/// fotograma. Lo que fallaba:
///
/// - La referencia se tomaba siempre del final y, si era lisa, se agrandaba
///   hasta 384 filas: con una zona de menos de 384 filas mas lo desplazado,
///   un margen en blanco al final bastaba para no encajar nunca mas.
/// - Las franjas fijas se fijaban para siempre con el primer par distinto,
///   encajara o no. Con pasos cortos (la rueda a mano) dos fotogramas con el
///   final en blanco daban un «pie» del 40 % que no existia, y desde ahi
///   solo cabian pasos minimos.
///
/// Ahora cada fotograma prueba varios pies (el de la vez anterior, el que
/// proponen las filas iguales de abajo, y ninguno), la referencia es la
/// banda con textura mas baja, y un encaje solo vale si TODO el solape
/// coincide, no solo la referencia. Un pie mal tomado se corrige despues
/// (`Orden::quitar` y `Orden::devolver`): si eran filas de contenido, el
/// fotograma siguiente las vuelve a traer.
#[derive(Debug)]
pub struct Plan {
    alto_maximo: usize,
    /// Filas de contenido cosidas (sin el pie del ultimo fotograma).
    alto: usize,
    /// Las firmas enteras del ultimo fotograma cosido.
    anterior: Vec<i64>,
    /// El pie que se tomo con el ultimo fotograma cosido.
    pie: usize,
}

impl Plan {
    pub fn nuevo(alto_maximo: usize) -> Plan {
        Plan {
            alto_maximo,
            alto: 0,
            anterior: Vec::new(),
            pie: 0,
        }
    }

    /// Lo que llevamos cosido, en filas (sin contar el pie, que va al final).
    pub fn alto(&self) -> usize {
        self.alto
    }

    pub fn esta_vacio(&self) -> bool {
        self.anterior.is_empty()
    }

    /// Filas de pie fijo con las que se cosio el ultimo fotograma.
    pub fn pie(&self) -> usize {
        self.pie
    }

    pub fn reiniciar(&mut self) {
        self.alto = 0;
        self.anterior.clear();
        self.pie = 0;
    }

    /// Decide que hacer con un fotograma. Solo cambia el estado con
    /// `Primero` o `Anadido`: quien llama puede descartar el fotograma sin
    /// haber ensuciado nada.
    pub fn plan(&mut self, firmas: &[i64], filas: usize) -> Orden {
        if filas <= FILAS_COLA || firmas.len() < filas {
            return Orden::solo(Resultado::Incierto);
        }
        let firmas = &firmas[..filas];

        if self.esta_vacio() {
            if filas > self.alto_maximo {
                return Orden::solo(Resultado::Lleno);
            }
            self.alto = filas;
            self.anterior = firmas.to_vec();
            self.pie = 0;
            return Orden {
                resultado: Resultado::Primero,
                desde: 0,
                filas,
                quitar: 0,
                devolver: 0,
            };
        }

        // Igual que el ultimo cosido: la pagina no se ha movido.
        if self.anterior.len() == filas
            && self
                .anterior
                .iter()
                .zip(firmas)
                .all(|(a, b)| (a - b).abs() <= TOLERANCIA)
        {
            return Orden::solo(Resultado::SinMovimiento);
        }

        let (cabecera, pie_propuesto) = franjas_fijas(&self.anterior, firmas, TOLERANCIA);
        // Se prueban los tres pies y gana el que deja menos filas distintas
        // en el solape (a igualdad, el primero: el de la vez anterior). No
        // vale quedarse con el primero que encaja: un pie fijo de una o dos
        // filas cabe dentro de lo que se tolera y se colaria como contenido.
        let mut mejor: Option<Encaje> = None;
        let mut lleno = false;
        let mut visto = Vec::with_capacity(3);
        for pie in [self.pie, pie_propuesto, 0] {
            if visto.contains(&pie) {
                continue;
            }
            visto.push(pie);
            let Some(e) = self.encajar(firmas, cabecera, pie) else {
                continue;
            };
            if e.orden.resultado == Resultado::Lleno {
                lleno = true;
                continue;
            }
            if mejor.as_ref().is_none_or(|m| e.distintas < m.distintas) {
                mejor = Some(e);
            }
        }
        match mejor {
            Some(e) if e.orden.resultado == Resultado::Anadido => {
                self.alto = e.alto;
                self.anterior = firmas.to_vec();
                self.pie = e.pie;
                e.orden
            }
            Some(e) => e.orden,
            None if lleno => Orden::solo(Resultado::Lleno),
            None => Orden::solo(Resultado::Incierto),
        }
    }

    /// Como encaja `firmas` suponiendo un pie fijo de `pie` filas, sin
    /// cambiar nada. `None` si no encaja con confianza.
    fn encajar(&self, firmas: &[i64], cabecera: usize, pie: usize) -> Option<Encaje> {
        let anterior = &self.anterior;
        let fin_a = anterior.len().checked_sub(pie)?;
        let fin_f = firmas.len().checked_sub(pie)?;
        let cabecera = cabecera.min(fin_a);
        // La referencia, del contenido del fotograma anterior.
        let (cola, hueco) = elegir_cola(&anterior[cabecera..fin_a]);
        if es_lisa(&cola, VARIACION_MINIMA) {
            return None;
        }
        let pos_a = fin_a - hueco - cola.len();
        let d = encontrar_desplazamiento(&cola, &firmas[..fin_f], TOLERANCIA);
        if d == SIN_ENCAJE {
            return None;
        }
        // Cuanto ha subido el contenido (negativo: se volvio hacia arriba).
        let subida = pos_a as isize - d as isize;

        // Todo el solape tiene que coincidir, no solo la referencia: una
        // referencia que encaja por casualidad (o un pie que no era tal)
        // se delata en el resto.
        let mut solape = 0usize;
        let mut distintas = 0usize;
        for (r, f) in firmas.iter().enumerate().take(fin_f).skip(cabecera) {
            let ra = r as isize + subida;
            if ra < cabecera as isize {
                continue;
            }
            if ra >= fin_a as isize {
                break;
            }
            solape += 1;
            if (f - anterior[ra as usize]).abs() > TOLERANCIA {
                distintas += 1;
            }
        }
        if distintas > (solape / 25).max(2) {
            return None;
        }
        let quieto = Encaje {
            orden: Orden::solo(Resultado::SinMovimiento),
            distintas,
            alto: self.alto,
            pie,
        };
        // Quieto o hacia arriba: lo que se ve ya esta cosido.
        if subida <= 0 {
            return Some(quieto);
        }
        let subida = subida as usize;

        // Lo nuevo empieza donde acaba, en este fotograma, lo que ya habia.
        let desde = fin_a - subida;
        if desde >= fin_f {
            return Some(quieto);
        }
        let filas = fin_f - desde;
        let quitar = pie.saturating_sub(self.pie);
        let devolver = self.pie.saturating_sub(pie);
        let alto = (self.alto + devolver).saturating_sub(quitar) + filas;
        if alto + pie > self.alto_maximo {
            return Some(Encaje {
                orden: Orden::solo(Resultado::Lleno),
                ..quieto
            });
        }
        Some(Encaje {
            orden: Orden {
                resultado: Resultado::Anadido,
                desde,
                filas,
                quitar,
                devolver,
            },
            distintas,
            alto,
            pie,
        })
    }
}

/// Un encaje posible de un fotograma, con un pie supuesto.
struct Encaje {
    orden: Orden,
    /// Filas del solape que no coinciden: cuantas menos, mejor encaje.
    distintas: usize,
    /// El alto de contenido si se cose.
    alto: usize,
    pie: usize,
}

/// Banda de referencia del final de lo acumulado: la banda de `FILAS_COLA`
/// filas CON TEXTURA mas baja, y cuantas filas quedan por debajo de ella.
/// Si todo es liso, la del final (y `encajar` la rechaza).
fn elegir_cola(firmas: &[i64]) -> (Vec<i64>, usize) {
    let n = firmas.len();
    if n <= FILAS_COLA {
        return (firmas.to_vec(), 0);
    }
    // Primero una banda con textura de sobra; si no la hay, cualquiera que
    // no sea lisa (el encaje y la comprobacion del solape deciden despues).
    for vale in [con_textura as fn(&[i64]) -> bool, |b: &[i64]| {
        !es_lisa(b, VARIACION_MINIMA)
    }] {
        let mut fin = n;
        loop {
            let banda = &firmas[fin - FILAS_COLA..fin];
            if vale(banda) {
                return (banda.to_vec(), n - fin);
            }
            if fin < FILAS_COLA + PASO_BUSCAR_COLA {
                break;
            }
            fin -= PASO_BUSCAR_COLA;
        }
    }
    (firmas[n - FILAS_COLA..].to_vec(), 0)
}

/// Una banda que sirve de referencia sin dudas: no lisa y con bastantes
/// filas distintas del fondo. Una banda de fondo con el borde de un solo
/// renglon arriba no es lisa, pero esas pocas filas de letras encajan casi
/// igual contra otras filas del mismo renglon y el encaje sale ambiguo.
fn con_textura(banda: &[i64]) -> bool {
    if es_lisa(banda, VARIACION_MINIMA) {
        return false;
    }
    let mut orden = banda.to_vec();
    orden.sort_unstable();
    let fondo = orden[orden.len() / 2];
    let distintas = banda
        .iter()
        .filter(|f| (**f - fondo).abs() > 2 * TOLERANCIA)
        .count();
    distintas >= FILAS_COLA / 6
}

/// Va cosiendo los fotogramas en una sola imagen larga: el contenido
/// acumulado y, aparte, el pie fijo del ultimo fotograma, que va una sola
/// vez al final (D74).
#[derive(Debug)]
pub struct Cosedor {
    ancho: u32,
    plan: Plan,
    /// Las filas de contenido ya cosidas (ancho * 4 bytes por fila).
    contenido: Vec<u8>,
    /// El pie del ultimo fotograma cosido.
    ultimo_pie: Vec<u8>,
    /// Fotogramas que han aportado algo (el primero incluido).
    cosidos: usize,
}

impl Cosedor {
    pub fn nuevo(ancho: u32, alto_maximo: usize) -> Cosedor {
        Cosedor {
            ancho,
            plan: Plan::nuevo(alto_maximo),
            contenido: Vec::new(),
            ultimo_pie: Vec::new(),
            cosidos: 0,
        }
    }

    pub fn ancho(&self) -> u32 {
        self.ancho
    }

    /// Filas de contenido cosidas, sin el pie.
    pub fn alto(&self) -> usize {
        self.plan.alto()
    }

    /// El alto que tendra la imagen al terminar, pie incluido.
    pub fn alto_final(&self) -> usize {
        let fila_bytes = self.ancho as usize * 4;
        if fila_bytes == 0 {
            return 0;
        }
        (self.contenido.len() + self.ultimo_pie.len()) / fila_bytes
    }

    /// Cuantos fotogramas han aportado filas, el primero incluido.
    pub fn cosidos(&self) -> usize {
        self.cosidos
    }

    pub fn esta_vacio(&self) -> bool {
        self.cosidos == 0
    }

    /// `marco` es el recorte de la region elegida en el fotograma actual.
    pub fn anadir(&mut self, marco: &ImagenRgba) -> Resultado {
        if marco.ancho != self.ancho || marco.pixeles.len() != marco.bytes_esperados() {
            return Resultado::Incierto;
        }
        let firmas = firmas(marco, PASO_MUESTREO);
        let orden = self.plan.plan(&firmas, marco.alto as usize);
        if !matches!(orden.resultado, Resultado::Primero | Resultado::Anadido) {
            return orden.resultado;
        }
        let fila_bytes = self.ancho as usize * 4;
        // Primero se corrige el final de lo acumulado con el pie nuevo.
        let quitar = (orden.quitar * fila_bytes).min(self.contenido.len());
        self.contenido.truncate(self.contenido.len() - quitar);
        let devolver = (orden.devolver * fila_bytes).min(self.ultimo_pie.len());
        self.contenido
            .extend_from_slice(&self.ultimo_pie[..devolver]);
        let desde = orden.desde * fila_bytes;
        let hasta = (orden.desde + orden.filas) * fila_bytes;
        self.contenido
            .extend_from_slice(&marco.pixeles[desde..hasta]);
        self.ultimo_pie = marco.pixeles[hasta..].to_vec();
        self.cosidos += 1;
        orden.resultado
    }

    /// Una vista previa de lo cosido hasta ahora que quepa en
    /// `ancho_max` x `alto_max` sin deformarse (nunca mas grande que el
    /// original). Es la que se ensena al lado de la zona mientras se
    /// desplaza: tiene que costar poco, asi que muestrea sin suavizar.
    pub fn vista_previa(&self, ancho_max: u32, alto_max: u32) -> Option<ImagenRgba> {
        let fila_bytes = self.ancho as usize * 4;
        let (ancho, alto) = (self.ancho as usize, self.alto_final());
        if ancho == 0 || alto == 0 || ancho_max == 0 || alto_max == 0 {
            return None;
        }
        let filas_contenido = self.contenido.len() / fila_bytes;
        let fila = |y: usize| -> &[u8] {
            if y < filas_contenido {
                &self.contenido[y * fila_bytes..(y + 1) * fila_bytes]
            } else {
                let y = y - filas_contenido;
                &self.ultimo_pie[y * fila_bytes..(y + 1) * fila_bytes]
            }
        };
        let escala = (ancho_max as f64 / ancho as f64)
            .min(alto_max as f64 / alto as f64)
            .min(1.0);
        let w = ((ancho as f64 * escala).round() as usize).max(1);
        let h = ((alto as f64 * escala).round() as usize).max(1);
        let mut pixeles = Vec::with_capacity(w * h * 4);
        for y in 0..h {
            let f = fila((y * alto / h).min(alto - 1));
            for x in 0..w {
                let sx = (x * ancho / w).min(ancho - 1) * 4;
                pixeles.extend_from_slice(&f[sx..sx + 4]);
            }
        }
        Some(ImagenRgba {
            ancho: w as u32,
            alto: h as u32,
            pixeles,
        })
    }

    /// Junta lo cosido y el pie en la imagen final. `None` si no hay nada.
    pub fn terminar(mut self) -> Option<ImagenRgba> {
        let alto = self.alto_final() as u32;
        if alto == 0 {
            return None;
        }
        self.contenido.extend_from_slice(&self.ultimo_pie);
        Some(ImagenRgba {
            ancho: self.ancho,
            alto,
            pixeles: self.contenido,
        })
    }
}

#[cfg(test)]
mod pruebas {
    use super::*;

    /// Generador determinista (LCG de Lehmer, el mismo del motor 2D): el
    /// `Random` de Kotlin no es reproducible desde Rust y aqui solo hace
    /// falta textura repetible.
    struct Azar(u32);
    impl Azar {
        fn nuevo(semilla: u32) -> Azar {
            Azar(semilla.max(1))
        }
        fn siguiente(&mut self, tope: i64) -> i64 {
            self.0 = self.0.wrapping_mul(48271) % 0x7FFF_FFFF;
            (self.0 as i64) % tope
        }
    }

    /// Una "pagina" con textura: cada fila tiene su propia firma.
    fn pagina(filas: usize, semilla: u32) -> Vec<i64> {
        let mut a = Azar::nuevo(semilla);
        (0..filas).map(|_| a.siguiente(100_000)).collect()
    }

    #[test]
    fn sin_desplazamiento_el_encaje_es_donde_estaba() {
        let contenido = pagina(200, 7);
        let cola = contenido[160..200].to_vec();
        assert_eq!(encontrar_desplazamiento(&cola, &contenido, 40), 160);
    }

    #[test]
    fn detecta_cuanto_ha_subido_el_contenido() {
        let contenido = pagina(400, 7);
        // El fotograma nuevo ensena la pagina 120 filas mas abajo.
        let marco = contenido[120..320].to_vec();
        let cola = contenido[280..320].to_vec();
        // Dentro del fotograma nuevo, esas filas empiezan en 280-120 = 160.
        assert_eq!(encontrar_desplazamiento(&cola, &marco, 40), 160);
    }

    #[test]
    fn aguanta_ruido_de_compresion() {
        let contenido = pagina(400, 7);
        let mut a = Azar::nuevo(1);
        let marco: Vec<i64> = (0..200)
            .map(|i| contenido[120 + i] + a.siguiente(17) - 8)
            .collect();
        let cola = contenido[280..320].to_vec();
        assert_eq!(encontrar_desplazamiento(&cola, &marco, 40), 160);
    }

    #[test]
    fn una_banda_lisa_se_rechaza_en_vez_de_encajar_en_cualquier_sitio() {
        let lisa = vec![5_000i64; 40];
        assert!(es_lisa(&lisa, 100));
        assert!(!es_lisa(&pagina(40, 7), 100));
    }

    #[test]
    fn un_patron_que_se_repite_se_considera_ambiguo() {
        // Cabecera repetida cada 20 filas: varios encajes igual de buenos.
        let repetido: Vec<i64> = (0..200).map(|i| (i % 20) * 1000).collect();
        let cola: Vec<i64> = (0..40).map(|i| (i % 20) * 1000).collect();
        assert_eq!(encontrar_desplazamiento(&cola, &repetido, 40), SIN_ENCAJE);
    }

    #[test]
    fn contenido_totalmente_distinto_no_encaja() {
        assert_eq!(
            encontrar_desplazamiento(&pagina(40, 1), &pagina(200, 99), 40),
            SIN_ENCAJE
        );
    }

    #[test]
    fn un_fotograma_mas_corto_que_la_referencia_no_encaja() {
        assert_eq!(
            encontrar_desplazamiento(&pagina(40, 7), &pagina(20, 7), 40),
            SIN_ENCAJE
        );
    }

    #[test]
    fn la_firma_de_una_fila_resume_su_contenido() {
        let negra = [0u8, 0, 0, 255].repeat(4);
        let blanca = [255u8, 255, 255, 255].repeat(4);
        assert_eq!(firma_de_fila(&negra, 1), 0);
        assert!(firma_de_fila(&blanca, 1) > 900);
    }

    #[test]
    fn las_firmas_se_calculan_fila_a_fila() {
        let img = ImagenRgba {
            ancho: 2,
            alto: 2,
            pixeles: vec![
                0, 0, 0, 255, 0, 0, 0, 255, 255, 255, 255, 255, 255, 255, 255, 255,
            ],
        };
        let f = firmas(&img, 1);
        assert_eq!(f.len(), 2);
        assert_eq!(f[0], 0);
        assert!(f[1] > f[0]);
    }

    // ---- lo que el Android no tenia: paginas de verdad, cosidas ----

    /// Una pagina sintetica: `ancho` px, cada fila de un gris propio con
    /// textura horizontal para que las firmas no sean lisas.
    fn pagina_imagen(ancho: u32, filas: usize, semilla: u32) -> ImagenRgba {
        let mut a = Azar::nuevo(semilla);
        let mut pixeles = Vec::with_capacity(ancho as usize * filas * 4);
        for _ in 0..filas {
            let base = a.siguiente(200) as u8;
            for x in 0..ancho {
                let v = base.wrapping_add((x * 7 % 50) as u8);
                pixeles.extend_from_slice(&[v, v, v, 255]);
            }
        }
        ImagenRgba {
            ancho,
            alto: filas as u32,
            pixeles,
        }
    }

    fn recorte(pagina: &ImagenRgba, desde: usize, filas: usize) -> ImagenRgba {
        let fb = pagina.ancho as usize * 4;
        ImagenRgba {
            ancho: pagina.ancho,
            alto: filas as u32,
            pixeles: pagina.pixeles[desde * fb..(desde + filas) * fb].to_vec(),
        }
    }

    fn apilar(partes: &[&ImagenRgba]) -> ImagenRgba {
        let mut pixeles = Vec::new();
        let mut alto = 0;
        for p in partes {
            pixeles.extend_from_slice(&p.pixeles);
            alto += p.alto;
        }
        ImagenRgba {
            ancho: partes[0].ancho,
            alto,
            pixeles,
        }
    }

    #[test]
    fn una_pagina_recorrida_en_pasos_se_cose_igual_que_el_original() {
        let pagina = pagina_imagen(40, 1000, 3);
        let mut c = Cosedor::nuevo(40, 20_000);
        let ventana = 300;
        let mut desde = 0;
        let mut resultados = Vec::new();
        while desde + ventana <= 1000 {
            resultados.push(c.anadir(&recorte(&pagina, desde, ventana)));
            desde += 120;
        }
        // El ultimo tramo: la pagina termina y la ventana se queda pegada
        // al final (como una pagina real que ya no baja mas).
        resultados.push(c.anadir(&recorte(&pagina, 700, ventana)));
        resultados.push(c.anadir(&recorte(&pagina, 700, ventana)));
        assert_eq!(resultados[0], Resultado::Primero);
        assert!(resultados[1..6].iter().all(|r| *r == Resultado::Anadido));
        assert_eq!(*resultados.last().unwrap(), Resultado::SinMovimiento);
        let cosida = c.terminar().expect("hay imagen");
        assert_eq!(cosida.alto, 1000);
        assert_eq!(
            cosida.pixeles, pagina.pixeles,
            "la pagina cosida no es la original"
        );
    }

    #[test]
    fn la_cabecera_y_el_pie_fijos_salen_una_sola_vez() {
        // D74: una barra de 20 filas arriba y otra de 15 abajo que no se
        // mueven. Cada fotograma las repite; la imagen final no.
        let cabecera = pagina_imagen(40, 20, 11);
        let pie = pagina_imagen(40, 15, 13);
        let cuerpo = pagina_imagen(40, 900, 5);
        let ventana = 265; // 20 + 230 de cuerpo + 15
        let mut c = Cosedor::nuevo(40, 20_000);
        let mut desde = 0;
        while desde + 230 <= 900 {
            let marco = apilar(&[&cabecera, &recorte(&cuerpo, desde, 230), &pie]);
            assert_eq!(marco.alto as usize, ventana);
            let r = c.anadir(&marco);
            assert!(
                matches!(r, Resultado::Primero | Resultado::Anadido),
                "paso desde={desde}: {r:?}"
            );
            desde += 100;
        }
        let cosida = c.terminar().unwrap();
        let esperada = apilar(&[&cabecera, &recorte(&cuerpo, 0, desde - 100 + 230), &pie]);
        assert_eq!(
            cosida.alto, esperada.alto,
            "alto: cabecera + cuerpo + pie, una vez cada uno"
        );
        assert_eq!(cosida.pixeles, esperada.pixeles);
    }

    #[test]
    fn tres_marcos_iguales_no_anaden_nada() {
        let pagina = pagina_imagen(40, 400, 9);
        let mut c = Cosedor::nuevo(40, 20_000);
        let marco = recorte(&pagina, 0, 200);
        assert_eq!(c.anadir(&marco), Resultado::Primero);
        for _ in 0..3 {
            assert_eq!(c.anadir(&marco), Resultado::SinMovimiento);
        }
        assert_eq!(c.alto(), 200);
    }

    #[test]
    fn el_alto_maximo_devuelve_lleno() {
        let pagina = pagina_imagen(40, 600, 9);
        let mut c = Cosedor::nuevo(40, 250);
        assert_eq!(c.anadir(&recorte(&pagina, 0, 200)), Resultado::Primero);
        // 200 + 100 nuevas = 300 > 250: lleno, y no se cose.
        assert_eq!(c.anadir(&recorte(&pagina, 100, 200)), Resultado::Lleno);
        assert_eq!(c.alto(), 200);
    }

    #[test]
    fn un_marco_de_otro_ancho_es_incierto_y_no_ensucia() {
        let mut c = Cosedor::nuevo(40, 1000);
        let raro = pagina_imagen(30, 100, 1);
        assert_eq!(c.anadir(&raro), Resultado::Incierto);
        assert!(c.esta_vacio());
    }

    // ---- la captura larga a mano (7-dic-2026) ----

    /// Una pagina como las de verdad: fondo blanco, renglones de texto de
    /// 14 filas con 10 de interlineado, y de vez en cuando un hueco en
    /// blanco grande (el margen entre secciones). Es lo que hacia fallar
    /// la referencia que se agrandaba hasta 384 filas.
    fn pagina_texto(ancho: u32, filas: usize, semilla: u32) -> ImagenRgba {
        let mut a = Azar::nuevo(semilla);
        let mut pixeles = Vec::with_capacity(ancho as usize * filas * 4);
        let mut y = 0;
        while y < filas {
            // Un renglon: cada fila con su propio dibujo de letras.
            let renglon = 14;
            let blanco = if a.siguiente(6) == 0 {
                60 + a.siguiente(60) as usize
            } else {
                10
            };
            for _ in 0..renglon {
                if y >= filas {
                    break;
                }
                // Letras: uno de cada tres pixeles con tinta, mas o menos
                // oscura; el resto, papel.
                for _ in 0..ancho {
                    let v = if a.siguiente(3) == 0 {
                        a.siguiente(160) as u8
                    } else {
                        255
                    };
                    pixeles.extend_from_slice(&[v, v, v, 255]);
                }
                y += 1;
            }
            for _ in 0..blanco {
                if y >= filas {
                    break;
                }
                for _ in 0..ancho {
                    pixeles.extend_from_slice(&[255, 255, 255, 255]);
                }
                y += 1;
            }
        }
        ImagenRgba {
            ancho,
            alto: filas as u32,
            pixeles,
        }
    }

    /// Recorre la pagina como lo haria una persona con la rueda: pasos
    /// cortos y desiguales, con fotogramas repetidos de por medio (se
    /// sondea mas deprisa de lo que se mueve la pagina).
    fn recorrer(pagina: &ImagenRgba, ventana: usize, pasos: &[usize]) -> Cosedor {
        let mut c = Cosedor::nuevo(pagina.ancho, 20_000);
        let mut desde = 0;
        let tope = pagina.alto as usize - ventana;
        assert_eq!(c.anadir(&recorte(pagina, 0, ventana)), Resultado::Primero);
        let mut i = 0;
        while desde < tope {
            desde = (desde + pasos[i % pasos.len()]).min(tope);
            i += 1;
            let marco = recorte(pagina, desde, ventana);
            let r = c.anadir(&marco);
            assert!(
                matches!(r, Resultado::Anadido | Resultado::SinMovimiento),
                "paso {i} desde={desde}: {r:?}"
            );
            // El mismo fotograma otra vez: no tiene que duplicar nada.
            assert_eq!(c.anadir(&marco), Resultado::SinMovimiento);
        }
        c
    }

    #[test]
    fn a_mano_con_pasos_pequenos_y_desiguales_sale_la_pagina_entera() {
        let pagina = pagina_texto(60, 1500, 21);
        let c = recorrer(&pagina, 180, &[3, 17, 1, 40, 9, 64, 5]);
        let cosida = c.terminar().expect("hay imagen");
        assert_eq!(cosida.alto, pagina.alto);
        assert_eq!(cosida.pixeles, pagina.pixeles);
    }

    #[test]
    fn una_zona_baja_con_margenes_en_blanco_no_se_queda_en_el_primer_fotograma() {
        // 200 filas de zona: con la referencia de antes (agrandada hasta
        // 384 filas en cuanto el final era blanco) esto no pasaba del
        // primer fotograma. Es la queja del dueno.
        let pagina = pagina_texto(60, 1200, 5);
        let c = recorrer(&pagina, 200, &[8, 25, 12, 5]);
        assert!(c.cosidos() > 10, "solo {} fotogramas cosidos", c.cosidos());
        let cosida = c.terminar().unwrap();
        assert_eq!(cosida.alto, pagina.alto);
        assert_eq!(cosida.pixeles, pagina.pixeles);
    }

    #[test]
    fn cabecera_y_pie_pegajosos_con_pasos_pequenos() {
        let cabecera = pagina_imagen(60, 24, 11);
        let pie = pagina_imagen(60, 18, 13);
        let cuerpo = pagina_texto(60, 1000, 8);
        let alto_cuerpo = 200;
        let marco_en =
            |desde: usize| apilar(&[&cabecera, &recorte(&cuerpo, desde, alto_cuerpo), &pie]);
        let mut c = Cosedor::nuevo(60, 20_000);
        assert_eq!(c.anadir(&marco_en(0)), Resultado::Primero);
        let mut desde = 0;
        let pasos = [7, 2, 30, 11, 45];
        let mut i = 0;
        while desde < 1000 - alto_cuerpo {
            desde = (desde + pasos[i % pasos.len()]).min(1000 - alto_cuerpo);
            i += 1;
            let r = c.anadir(&marco_en(desde));
            assert!(
                matches!(r, Resultado::Anadido | Resultado::SinMovimiento),
                "desde={desde}: {r:?}"
            );
            assert_eq!(c.anadir(&marco_en(desde)), Resultado::SinMovimiento);
        }
        let cosida = c.terminar().unwrap();
        let esperada = apilar(&[&cabecera, &cuerpo, &pie]);
        assert_eq!(cosida.alto, esperada.alto, "cabecera y pie una sola vez");
        assert_eq!(cosida.pixeles, esperada.pixeles);
    }

    #[test]
    fn un_salto_mas_largo_que_la_zona_se_descarta_y_se_recupera_al_volver() {
        let pagina = pagina_imagen(40, 1000, 3);
        let mut c = Cosedor::nuevo(40, 20_000);
        assert_eq!(c.anadir(&recorte(&pagina, 0, 200)), Resultado::Primero);
        assert_eq!(c.anadir(&recorte(&pagina, 100, 200)), Resultado::Anadido);
        // Un salto de 300 filas: no queda solape. Esto es lo que pasaba con
        // las tres muescas de rueda por paso del modo automatico.
        assert_eq!(c.anadir(&recorte(&pagina, 400, 200)), Resultado::Incierto);
        assert_eq!(c.alto(), 300, "lo dudoso no se cose");
        // La persona vuelve un poco atras: vuelve a encajar.
        assert_eq!(c.anadir(&recorte(&pagina, 250, 200)), Resultado::Anadido);
        assert_eq!(c.anadir(&recorte(&pagina, 400, 200)), Resultado::Anadido);
        let cosida = c.terminar().unwrap();
        assert_eq!(cosida.pixeles, recorte(&pagina, 0, 600).pixeles);
    }

    #[test]
    fn volver_hacia_arriba_no_duplica() {
        let pagina = pagina_imagen(40, 800, 4);
        let mut c = Cosedor::nuevo(40, 20_000);
        assert_eq!(c.anadir(&recorte(&pagina, 0, 200)), Resultado::Primero);
        assert_eq!(c.anadir(&recorte(&pagina, 120, 200)), Resultado::Anadido);
        // Sube un poco: lo que se ve ya estaba cosido, no se anade nada.
        assert!(matches!(
            c.anadir(&recorte(&pagina, 60, 200)),
            Resultado::SinMovimiento | Resultado::Incierto
        ));
        assert!(matches!(
            c.anadir(&recorte(&pagina, 90, 200)),
            Resultado::SinMovimiento | Resultado::Incierto
        ));
        assert_eq!(c.anadir(&recorte(&pagina, 200, 200)), Resultado::Anadido);
        let cosida = c.terminar().unwrap();
        assert_eq!(cosida.pixeles, recorte(&pagina, 0, 400).pixeles);
    }

    #[test]
    fn un_parpadeo_antes_de_mover_no_fija_franjas_falsas() {
        // Antes: el primer fotograma distinto fijaba cabecera y pie aunque
        // no encajara. Un cursor que parpadea en el centro dejaba un 40 %
        // arriba y otro abajo como "fijos" y ya no se cosia nada mas.
        let pagina = pagina_imagen(40, 900, 6);
        let mut c = Cosedor::nuevo(40, 20_000);
        let primero = recorte(&pagina, 0, 200);
        assert_eq!(c.anadir(&primero), Resultado::Primero);
        let mut parpadeo = primero.clone();
        let fb = 40 * 4;
        for b in &mut parpadeo.pixeles[150 * fb..151 * fb] {
            *b = b.wrapping_add(120);
        }
        let r = c.anadir(&parpadeo);
        assert!(
            matches!(r, Resultado::SinMovimiento | Resultado::Incierto),
            "{r:?}"
        );
        for desde in [50, 130, 260, 400, 520, 650, 700] {
            assert_eq!(c.anadir(&recorte(&pagina, desde, 200)), Resultado::Anadido);
        }
        let cosida = c.terminar().unwrap();
        assert_eq!(cosida.pixeles, pagina.pixeles);
    }

    #[test]
    fn la_vista_previa_cabe_y_no_se_deforma() {
        let pagina = pagina_imagen(40, 1000, 3);
        let mut c = Cosedor::nuevo(40, 20_000);
        assert!(c.vista_previa(100, 100).is_none());
        c.anadir(&recorte(&pagina, 0, 200));
        c.anadir(&recorte(&pagina, 150, 200));
        assert_eq!(c.alto_final(), 350);
        let v = c.vista_previa(100, 175).unwrap();
        assert_eq!((v.ancho, v.alto), (20, 175));
        assert_eq!(v.pixeles.len(), v.bytes_esperados());
        // Nunca mas grande que el original.
        let v = c.vista_previa(400, 4000).unwrap();
        assert_eq!((v.ancho, v.alto), (40, 350));
    }

    #[test]
    fn muchas_paginas_al_azar_salen_identicas() {
        // Anchos, zonas, pasos, cabeceras y pies al azar (repetible). Lo
        // que se cosa tiene que ser EXACTAMENTE la pagina hasta el ultimo
        // fotograma cosido: ni una fila de mas, ni una de menos.
        for semilla in 1..40u32 {
            let mut a = Azar::nuevo(semilla * 7919);
            let ancho = 30 + a.siguiente(200) as u32;
            let alto_cuerpo = 900 + a.siguiente(900) as usize;
            let cuerpo = pagina_texto(ancho, alto_cuerpo, semilla);
            let cab = a.siguiente(2) as usize * a.siguiente(40) as usize;
            let pie = a.siguiente(2) as usize * a.siguiente(40) as usize;
            let cabecera = pagina_imagen(ancho, cab.max(1), semilla + 100);
            let pie_img = pagina_imagen(ancho, pie.max(1), semilla + 200);
            let vista = 150 + a.siguiente(250) as usize;
            let marco = |d: usize| {
                let cuerpo = recorte(&cuerpo, d, vista);
                let mut partes = Vec::new();
                if cab > 0 {
                    partes.push(&cabecera);
                }
                partes.push(&cuerpo);
                if pie > 0 {
                    partes.push(&pie_img);
                }
                apilar(&partes)
            };
            let mut c = Cosedor::nuevo(ancho, 1_000_000);
            assert_eq!(c.anadir(&marco(0)), Resultado::Primero);
            let (mut d, mut ultimo) = (0, 0);
            while d < alto_cuerpo - vista {
                d = (d + 1 + a.siguiente(vista as i64 / 5) as usize).min(alto_cuerpo - vista);
                if c.anadir(&marco(d)) == Resultado::Anadido {
                    ultimo = d;
                }
            }
            assert!(c.cosidos() > 5, "semilla {semilla}: casi nada cosido");
            let cosida = c.terminar().unwrap();
            let hasta = recorte(&cuerpo, 0, ultimo + vista);
            let mut partes = Vec::new();
            if cab > 0 {
                partes.push(&cabecera);
            }
            partes.push(&hasta);
            if pie > 0 {
                partes.push(&pie_img);
            }
            let esperada = apilar(&partes);
            assert_eq!(cosida.alto, esperada.alto, "semilla {semilla}");
            assert!(cosida.pixeles == esperada.pixeles, "semilla {semilla}");
        }
    }
}
