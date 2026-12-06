//! **Una rueda que gira** (Android `bd3da91b`, `RuedaGiratoria.kt`,
//! 30-nov-2026, el usuario: «elementos que bajen como si estuviera rodando
//! una rueda»): los valores van sobre un tambor. El del centro mira de frente
//! y es el elegido; los de arriba y abajo se tumban, se achican y se apagan
//! segun se alejan, como en la cara de un cilindro ([`fila`]).
//!
//! En el PC la rueda no salta de un valor al siguiente: **gira**. Cuando lo
//! elegido cambia (la rueda del raton, una flecha, un clic en una fila), el
//! tambor sale corrido lo que se movio y rueda hasta su sitio frenando
//! ([`Giro`]), un fotograma tras otro.
//!
//! Lo comparten la hoja de elegir dia y hora (`apps/pindesk/src/hoja_fecha.rs`)
//! y la tarea del menu rapido. Aqui solo cuentas, sin pintor, para probarlas.

/// El giro de la cara del tambor: lo que se tumba una fila en el borde, en
/// grados (el `rotationX` de 72° del movil).
pub const TUMBADO_GRADOS: f32 = 72.0;
/// Lo que se achica una fila en el borde (un 18 %, como el movil).
pub const ACHICADO: f32 = 0.18;
/// Lo que se apaga una fila en el borde (hasta un 15 % de opacidad).
pub const APAGADO: f32 = 0.7;
/// Lo que tarda el tambor en llegar casi a su sitio (ms de la constante de
/// tiempo: a los tres, ya esta).
pub const GIRO_MS: f32 = 70.0;

/// **Donde cae una fila en la cara del tambor**: −1 arriba del todo, 0 en
/// el centro, 1 abajo del todo. `px` es su distancia al centro (positiva
/// hacia abajo), `alto` el de una fila y `mitad` las filas que se ven a cada
/// lado del centro.
pub fn cara(px: f32, alto: f32, mitad: i32) -> f32 {
    if alto <= 0.0 {
        return 0.0;
    }
    (px / (alto * (mitad as f32 + 0.5))).clamp(-1.0, 1.0)
}

/// El valor que esta en el centro con la rueda corrida `indice` filas y
/// `offset` pixeles.
pub fn centro_de(indice: i32, offset: f32, alto: f32) -> i32 {
    indice
        + if alto > 0.0 {
            (offset / alto).round() as i32
        } else {
            0
        }
}

/// **Como se pinta una fila** del tambor.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Fila {
    /// Donde va su centro, desde el centro de la rueda (positivo, abajo).
    pub dy: f32,
    /// Lo que mide su letra, por uno.
    pub escala: f32,
    /// Lo que se ve de su alto, por uno (tumbada, se aplasta: el coseno de
    /// su giro).
    pub aplastado: f32,
    /// Su opacidad.
    pub alfa: f32,
}

/// **La fila que esta a `px` del centro** en un tambor de filas de `alto`
/// con `mitad` filas a cada lado: tumbada sobre el cilindro (su centro se
/// acerca al del tambor como el seno del giro), mas pequena y mas apagada
/// segun se aleja.
pub fn fila(px: f32, alto: f32, mitad: i32) -> Fila {
    let d = cara(px, alto, mitad);
    let giro = (d * TUMBADO_GRADOS).to_radians();
    // El radio del cilindro: la fila del borde cae donde caeria plana.
    let borde = (TUMBADO_GRADOS.to_radians()).sin();
    let radio = alto * (mitad as f32 + 0.5) / borde;
    let dy = if px.abs() > alto * (mitad as f32 + 0.5) {
        // Fuera de la cara: sigue plana (no se ve, pero no salta).
        px
    } else {
        radio * giro.sin()
    };
    Fila {
        dy,
        escala: 1.0 - ACHICADO * d.abs(),
        aplastado: giro.cos().max(0.05),
        alfa: (1.0 - APAGADO * d.abs()).clamp(0.15, 1.0),
    }
}

/// **El giro de una rueda**: lo corrida que esta (en filas) respecto a lo
/// elegido. Al cambiar lo elegido `pasos` hacia adelante, el tambor sale
/// corrido esos pasos hacia atras ([`Giro::empujar`]) y cada fotograma se
/// acerca a cero ([`Giro::avanzar`]): se ve rodar.
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct Giro {
    /// En filas: positivo, lo que se ve esta por debajo de lo elegido (aun
    /// no llego).
    pub corrido: f32,
}

impl Giro {
    /// Lo elegido avanzo `pasos` valores: el tambor tiene que rodar hasta
    /// alli. Se suma a lo que aun le faltaba (girar deprisa acumula), con un
    /// tope para que una vuelta entera no tarde.
    pub fn empujar(&mut self, pasos: i32) {
        self.corrido = (self.corrido - pasos as f32).clamp(-6.0, 6.0);
    }

    /// Un paso del giro tras `ms` milisegundos: rapido al principio y
    /// frenando al llegar. Devuelve si sigue girando.
    pub fn avanzar(&mut self, ms: u64) -> bool {
        if self.corrido == 0.0 {
            return false;
        }
        let k = (-(ms as f32) / GIRO_MS).exp();
        self.corrido *= k;
        if self.corrido.abs() < 0.01 {
            self.corrido = 0.0;
        }
        self.corrido != 0.0
    }

    /// Si esta girando.
    pub fn girando(&self) -> bool {
        self.corrido != 0.0
    }

    /// Lo corrida en pixeles con filas de `alto` (lo que se suma a la
    /// distancia al centro de cada fila al pintarla).
    pub fn px(&self, alto: f32) -> f32 {
        self.corrido * alto
    }
}

#[cfg(test)]
mod pruebas {
    use super::*;

    /// Las del movil (`MenuRapido2Test`).
    #[test]
    fn el_tambor_tumba_las_filas_segun_se_alejan_del_centro() {
        let alto = 100.0;
        assert_eq!(cara(0.0, alto, 2), 0.0);
        assert!((cara(100.0, alto, 2) - 0.4).abs() < 1e-4);
        assert_eq!(cara(-900.0, alto, 2), -1.0);
        assert_eq!(cara(50.0, 0.0, 2), 0.0);
        assert_eq!(centro_de(3, 40.0, alto), 3);
        assert_eq!(centro_de(3, 60.0, alto), 4);
        assert_eq!(centro_de(3, -60.0, alto), 2);
    }

    #[test]
    fn la_del_centro_va_de_frente_y_las_demas_se_tumban() {
        let alto = 34.0;
        let c = fila(0.0, alto, 2);
        assert_eq!(c.dy, 0.0);
        assert_eq!(c.escala, 1.0);
        assert!((c.aplastado - 1.0).abs() < 1e-6);
        assert_eq!(c.alfa, 1.0);
        let una = fila(alto, alto, 2);
        let dos = fila(2.0 * alto, alto, 2);
        // Cada vez mas pequenas, aplastadas y apagadas.
        assert!(una.escala < 1.0 && dos.escala < una.escala);
        assert!(una.aplastado < 1.0 && dos.aplastado < una.aplastado);
        assert!(una.alfa < 1.0 && dos.alfa < una.alfa && dos.alfa >= 0.15);
        // Mas juntas hacia el borde (el seno del cilindro) y dentro de la
        // rueda: la ultima no pasa de su borde.
        assert!(una.dy > alto * 0.9);
        assert!(dos.dy - una.dy < una.dy);
        assert!(dos.dy + dos.aplastado * alto / 2.0 <= 2.5 * alto);
        // La del borde de la cara cae donde caeria plana.
        assert!((fila(2.5 * alto, alto, 2).dy - 2.5 * alto).abs() < 1e-3);
        // Arriba, lo mismo con el signo cambiado.
        let arriba = fila(-alto, alto, 2);
        assert!((arriba.dy + una.dy).abs() < 1e-3);
        assert_eq!(arriba.escala, una.escala);
    }

    #[test]
    fn el_giro_rueda_hasta_su_sitio_frenando() {
        let mut g = Giro::default();
        assert!(!g.avanzar(16));
        // Avanzo un valor: sale corrido una fila hacia atras.
        g.empujar(1);
        assert_eq!(g.corrido, -1.0);
        assert_eq!(g.px(34.0), -34.0);
        let antes = g.corrido.abs();
        assert!(g.avanzar(16));
        assert!(g.corrido.abs() < antes && g.corrido < 0.0);
        // Girar deprisa acumula, con su tope.
        g.empujar(20);
        assert_eq!(g.corrido, -6.0);
        // Y acaba parando del todo.
        let mut n = 0;
        while g.avanzar(16) {
            n += 1;
            assert!(n < 200);
        }
        assert_eq!(g.corrido, 0.0);
        assert!(!g.girando());
    }
}
