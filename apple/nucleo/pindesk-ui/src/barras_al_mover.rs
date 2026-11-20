//! **Las barras se apartan mientras se mueve la vista** (15-nov-2026, el
//! usuario: «copia el comportamiento de la app en Android que mientras estoy
//! moviendo el canvas o cualquier visualizador y esta en modo visualizacion,
//! entonces la barra lateral y la superior desaparecen al mismo tiempo para
//! que no oculte nada en la vista»).
//!
//! En el movil cada visor tiene un solo «a la vista» (`aLaVista`) del que
//! cuelgan la pastilla de arriba, los mandos de abajo y el riel
//! (`RielALaVista`, 57c1441a): en cuanto el dedo pasa del margen del
//! sistema, al pellizcar o mientras la lista corre (tambien la inercia),
//! se funden juntas (`fadeIn`/`fadeOut` de Compose). Mirando, nunca
//! anotando ni con los marcos.
//!
//! Lo del PC, que no tiene dedo:
//!
//! - **Se van al moverse la vista**: arrastrar, la rueda, acercar o alejar
//!   y la inercia. Quien llama no cuenta eventos: da la camara de cada
//!   vuelta ([`Entrada::vista`]) y si cambio, hubo movimiento.
//! - **Vuelven solas al parar** ([`ESPERA_MS`] sin moverse y con el boton
//!   suelto), porque el raton no tiene el toque que las saca en el movil;
//!   **y en el acto con un clic sin mover** (el toque del movil).
//! - **Se quedan** editando (anotando, enmarcando, midiendo: no
//!   [`Entrada::mirando`]) y con el raton encima de ellas o un menu
//!   abierto ([`Entrada::retener`]). Arrastrando, pasar por encima no las
//!   trae: el arrastre es de la vista.
//!
//! La salida es la opacidad de las barras en cada instante
//! ([`BarrasAlMover::opacidad`]), la misma para la de arriba y la lateral:
//! asi se van y vuelven a la vez. Puro: el tiempo lo da quien llama, en ms.

/// Lo que tarda en irse (fundido de salida), en ms: rapido, que lo que se
/// mueve se vea ya. El `fadeOut` de Compose (muelle sin rebote, rigidez
/// media-baja) queda casi del todo en unos 150 ms.
pub const IDA_MS: u64 = 150;

/// Lo que tarda en volver (fundido de entrada), en ms.
pub const VUELTA_MS: u64 = 220;

/// **Lo que tiene que estar quieta la vista para que vuelvan**, en ms. La
/// rueda no tiene «soltar»: sin esto, entre muesca y muesca (hasta ~250 ms
/// leyendo con calma) saldrian y se irian sin parar.
pub const ESPERA_MS: u64 = 700;

/// Cada cuanto conviene un fotograma mientras se funden (~60 por segundo).
pub const FOTOGRAMA_MS: u64 = 16;

/// **Lo que hay que bajar de una vez** (pixeles de la pagina) para que se
/// vayan con [`BarrasAlMover::al_desplazar`]: bajar, no un temblor.
pub const BAJAR_PARA_IR: f64 = 6.0;

/// **Lo que hay que subir de una vez** para que vuelvan: un tiron hacia
/// arriba (Android `RielALaVista.SUBIR_PARA_VER`, 61be6565).
pub const SUBIR_PARA_VER: f64 = 24.0;

/// **Desplazar como en Chrome** (Android `RielALaVista.alDesplazar`): bajar
/// mas de [`BAJAR_PARA_IR`] las aparta (`Some(false)`), subir mas de
/// [`SUBIR_PARA_VER`] las trae (`Some(true)`) y lo de en medio no cambia
/// nada (`None`). `dy` es lo que bajo la pagina (negativo: subio).
pub fn al_desplazar(dy: f64) -> Option<bool> {
    if dy > BAJAR_PARA_IR {
        Some(false)
    } else if dy < -SUBIR_PARA_VER {
        Some(true)
    } else {
        None
    }
}

/// Lo de una vuelta del bucle del visor.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Entrada {
    /// La camara de la vista (x, y y zoom, o lo que use el visor): si no es
    /// la de la vuelta anterior, la vista se movio.
    pub vista: [f64; 3],
    /// Mirando (modo visualizacion). Editando no se apartan nunca.
    pub mirando: bool,
    /// El boton del raton abajo sobre la vista (arrastrando o a punto).
    pub pulsado: bool,
    /// El raton encima de una barra, o un menu o un globo abierto: se
    /// quedan (o vuelven).
    pub retener: bool,
}

impl Default for Entrada {
    fn default() -> Self {
        Self {
            vista: [0.0; 3],
            mirando: true,
            pulsado: false,
            retener: false,
        }
    }
}

/// El estado: hacia donde van las barras y desde cuando.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct BarrasAlMover {
    /// La ultima camara vista (`None` hasta la primera vuelta: abrir no es
    /// moverse).
    vista: Option<[f64; 3]>,
    /// Si van (o estan) fuera.
    fuera: bool,
    /// Cuando empezo el fundido en curso y la opacidad que tenian entonces.
    desde: u64,
    alfa_desde: f32,
    /// La ultima vez que se movio la vista.
    movida: u64,
    /// El boton abajo en la vuelta anterior, y si con el abajo se movio.
    pulsado: bool,
    movida_pulsando: bool,
    /// Apartadas por bajar la pagina ([`Self::al_desplazar`]): no vuelven
    /// solas al parar, sino al subir (o al retenerlas).
    hasta_subir: bool,
}

impl Default for BarrasAlMover {
    fn default() -> Self {
        Self::nuevo()
    }
}

/// La curva de los fundidos: sale deprisa y llega despacio (cubica).
fn suave(t: f32) -> f32 {
    let t = t.clamp(0.0, 1.0);
    1.0 - (1.0 - t).powi(3)
}

impl BarrasAlMover {
    /// A la vista y sin moverse.
    pub const fn nuevo() -> Self {
        Self {
            vista: None,
            fuera: false,
            desde: 0,
            alfa_desde: 1.0,
            movida: 0,
            pulsado: false,
            movida_pulsando: false,
            hasta_subir: false,
        }
    }

    /// **La vuelta de una pagina que se desplaza** (el navegador del agente,
    /// 17-nov-2026, Android 61be6565: «para sacar los botones toco algo de la
    /// pagina si o si»): como la barra de Chrome, bajar la pagina aparta las
    /// barras y se quedan fuera aunque pare; subirla las trae
    /// ([`al_desplazar`]). Como en [`Self::al_dia`], editando o con el raton
    /// encima de ellas (`retener`) vuelven.
    pub fn al_desplazar(&mut self, ahora: u64, dy: f64, mirando: bool, retener: bool) {
        self.vencer(ahora);
        if !mirando || retener {
            self.traer(ahora);
            return;
        }
        match al_desplazar(dy) {
            Some(false) => {
                self.hasta_subir = true;
                self.movida = ahora;
                if !self.fuera {
                    self.cambiar(ahora, true);
                }
            }
            Some(true) => self.traer(ahora),
            None => {}
        }
    }

    /// **La vuelta del bucle**: lo que paso desde la anterior.
    pub fn al_dia(&mut self, ahora: u64, entrada: Entrada) {
        // Lo que este fundido llevaba, antes de cambiar nada.
        self.vencer(ahora);
        let movida = self.vista.is_some_and(|v| v != entrada.vista);
        self.vista = Some(entrada.vista);
        if entrada.pulsado && !self.pulsado {
            self.movida_pulsando = false;
        }
        if movida && entrada.pulsado {
            self.movida_pulsando = true;
        }
        let soltado_sin_mover =
            self.pulsado && !entrada.pulsado && !self.movida_pulsando && !movida;
        let arrastrando = entrada.pulsado && self.movida_pulsando;
        if self.pulsado && !entrada.pulsado && self.movida_pulsando {
            // Se suelta un arrastre: la espera cuenta desde aqui.
            self.movida = ahora;
        }
        self.pulsado = entrada.pulsado;
        if !entrada.mirando || (entrada.retener && !arrastrando) || soltado_sin_mover {
            self.traer(ahora);
            return;
        }
        if movida || arrastrando {
            // Arrastrando y con el raton quieto la vista no cambia, pero la
            // mano sigue en ella: no vuelven hasta soltar.
            self.movida = ahora;
            if !self.fuera {
                self.cambiar(ahora, true);
            }
        }
    }

    /// **La camara de ahora sin que cuente como moverse**: lo que el visor
    /// cambia por su cuenta al pintar (el sitio donde se dejo al abrir, el
    /// tope al estirar la ventana) no es la mano del usuario.
    pub fn asentar(&mut self, vista: [f64; 3]) {
        self.vista = Some(vista);
    }

    /// **Que vuelvan ya** (un clic sin mover, pasar a editar...).
    pub fn traer(&mut self, ahora: u64) {
        self.vencer(ahora);
        self.hasta_subir = false;
        if self.fuera {
            self.cambiar(ahora, false);
        }
    }

    /// Si la espera ya se cumplio, que vuelvan desde la hora justa en que
    /// se cumplio: el resultado no depende de cada cuanto se pregunte.
    fn vencer(&mut self, ahora: u64) {
        let vuelta = self.movida.saturating_add(ESPERA_MS);
        if self.fuera
            && !self.hasta_subir
            && !(self.pulsado && self.movida_pulsando)
            && ahora >= vuelta
        {
            self.cambiar(vuelta.max(self.desde), false);
        }
    }

    fn cambiar(&mut self, cuando: u64, fuera: bool) {
        self.alfa_desde = self.alfa_en(cuando);
        self.desde = cuando;
        self.fuera = fuera;
    }

    fn alfa_en(&self, ahora: u64) -> f32 {
        let pasado = ahora.saturating_sub(self.desde) as f32;
        if self.fuera {
            let t = suave(pasado / IDA_MS as f32);
            self.alfa_desde * (1.0 - t)
        } else {
            let t = suave(pasado / VUELTA_MS as f32);
            self.alfa_desde + (1.0 - self.alfa_desde) * t
        }
    }

    /// Lo que se ve de la vuelta que todavia no se dio por hecha (la
    /// espera cumplida entre dos llamadas a [`Self::al_dia`]).
    fn visto(&self, ahora: u64) -> Self {
        let mut c = *self;
        c.vencer(ahora);
        c
    }

    /// **La opacidad de las barras** a esta hora: 1 a la vista, 0 fuera.
    pub fn opacidad(&self, ahora: u64) -> f32 {
        self.visto(ahora).alfa_en(ahora).clamp(0.0, 1.0)
    }

    /// **Si van fuera** (o lo estan): para lo que no se funde y se quita de
    /// golpe, y para que sus clics sean de la vista.
    pub fn apartadas(&self, ahora: u64) -> bool {
        self.visto(ahora).fuera
    }

    /// Si se estan fundiendo ahora (hace falta un fotograma cada
    /// [`FOTOGRAMA_MS`]).
    pub fn fundiendo(&self, ahora: u64) -> bool {
        let c = self.visto(ahora);
        let dura = if c.fuera { IDA_MS } else { VUELTA_MS };
        ahora < c.desde.saturating_add(dura)
            && (if c.fuera {
                c.alfa_en(ahora) > 0.0
            } else {
                c.alfa_en(ahora) < 1.0
            })
    }

    /// **Cuanto dormir como mucho** (ms) para no perderse nada: un
    /// fotograma mientras se funden, la hora de volver mientras estan
    /// fuera, y nada (`None`) quietas a la vista.
    pub fn proxima_ms(&self, ahora: u64) -> Option<u64> {
        if self.fundiendo(ahora) {
            return Some(FOTOGRAMA_MS);
        }
        let c = self.visto(ahora);
        (c.fuera && !c.hasta_subir && !(c.pulsado && c.movida_pulsando)).then(|| {
            c.movida
                .saturating_add(ESPERA_MS)
                .saturating_sub(ahora)
                .max(1)
        })
    }
}

#[cfg(test)]
mod pruebas {
    use super::*;

    fn quieta(v: f64) -> Entrada {
        Entrada {
            vista: [v, 0.0, 1.0],
            ..Entrada::default()
        }
    }

    /// **Como la barra de Chrome** (el navegador): bajar las aparta y no
    /// vuelven solas al parar; un temblor hacia arriba no las trae, un tiron
    /// si; y con el raton encima vuelven.
    #[test]
    fn bajar_las_aparta_hasta_subir() {
        let mut b = BarrasAlMover::nuevo();
        b.al_desplazar(1000, 0.0, true, false);
        assert!(!b.apartadas(1000));
        b.al_desplazar(1100, 40.0, true, false);
        assert!(b.apartadas(1100));
        // Quietas mucho rato: siguen fuera, y no hace falta despertar.
        let tarde = 1100 + 10 * ESPERA_MS;
        assert!(b.apartadas(tarde));
        assert_eq!(b.opacidad(tarde), 0.0);
        assert_eq!(b.proxima_ms(tarde), None);
        // Un temblor hacia arriba no; un tiron, si.
        b.al_desplazar(tarde, -10.0, true, false);
        assert!(b.apartadas(tarde));
        b.al_desplazar(tarde + 10, -(SUBIR_PARA_VER + 1.0), true, false);
        assert!(!b.apartadas(tarde + 10));
        assert_eq!(b.opacidad(tarde + 10 + VUELTA_MS), 1.0);
        // Con el raton encima (o editando), vuelven aunque se baje.
        b.al_desplazar(tarde + 500, 50.0, true, false);
        assert!(b.apartadas(tarde + 500));
        b.al_desplazar(tarde + 600, 50.0, true, true);
        assert!(!b.apartadas(tarde + 600));
        b.al_desplazar(tarde + 700, 50.0, false, false);
        assert!(!b.apartadas(tarde + 700));
        // Lo de en medio no cambia nada.
        assert_eq!(al_desplazar(3.0), None);
        assert_eq!(al_desplazar(-20.0), None);
    }

    #[test]
    fn abrir_no_es_moverse() {
        let mut b = BarrasAlMover::nuevo();
        b.al_dia(1000, quieta(5.0));
        assert!(!b.apartadas(1000));
        assert_eq!(b.opacidad(1000), 1.0);
        assert_eq!(b.proxima_ms(1000), None);
    }

    #[test]
    fn al_mover_se_van_deprisa_y_vuelven_al_parar() {
        let mut b = BarrasAlMover::nuevo();
        b.al_dia(0, quieta(0.0));
        b.al_dia(1000, quieta(10.0));
        assert!(b.apartadas(1000));
        assert!(b.fundiendo(1001));
        assert_eq!(b.proxima_ms(1001), Some(FOTOGRAMA_MS));
        assert!(b.opacidad(1050) < 1.0 && b.opacidad(1050) > 0.0);
        assert_eq!(b.opacidad(1000 + IDA_MS), 0.0);
        // Fuera y quietas: se despierta a la hora de volver.
        assert_eq!(b.proxima_ms(1200), Some(1000 + ESPERA_MS - 1200));
        // Sigue moviendose: la cuenta empieza otra vez.
        b.al_dia(1500, quieta(20.0));
        assert!(b.apartadas(1500 + ESPERA_MS - 1));
        // Y al cumplirse vuelven, con su fundido.
        let vuelta = 1500 + ESPERA_MS;
        assert!(!b.apartadas(vuelta));
        assert_eq!(b.opacidad(vuelta), 0.0);
        assert!(b.opacidad(vuelta + 100) > 0.5);
        assert_eq!(b.opacidad(vuelta + VUELTA_MS), 1.0);
        assert_eq!(b.proxima_ms(vuelta + VUELTA_MS), None);
    }

    #[test]
    fn la_vuelta_no_depende_de_cada_cuanto_se_pregunte() {
        // Una vuelta del bucle mucho despues de cumplirse la espera: ya
        // estan del todo, no empiezan a volver entonces.
        let mut b = BarrasAlMover::nuevo();
        b.al_dia(0, quieta(0.0));
        b.al_dia(10, quieta(1.0));
        b.al_dia(10_000, quieta(1.0));
        assert_eq!(b.opacidad(10_000), 1.0);
        assert!(!b.fundiendo(10_000));
    }

    #[test]
    fn arrastrando_con_la_mano_quieta_no_vuelven_hasta_soltar() {
        let mut b = BarrasAlMover::nuevo();
        let mut e = quieta(0.0);
        b.al_dia(0, e);
        e.pulsado = true;
        b.al_dia(10, e);
        e.vista[0] = 30.0;
        b.al_dia(20, e);
        assert!(b.apartadas(20));
        // La mano se para sin soltar: siguen fuera mucho despues.
        b.al_dia(5000, e);
        assert!(b.apartadas(5000 + ESPERA_MS + 1));
        assert_eq!(b.proxima_ms(5000 + IDA_MS + 1), None);
        // Pasar por encima de una barra arrastrando no las trae.
        e.retener = true;
        b.al_dia(5100, e);
        assert!(b.apartadas(5100));
        // Al soltar empieza la espera.
        e.retener = false;
        e.pulsado = false;
        b.al_dia(6000, e);
        assert!(b.apartadas(6000 + ESPERA_MS - 1));
        assert!(!b.apartadas(6000 + ESPERA_MS));
    }

    #[test]
    fn un_clic_sin_mover_las_trae_en_el_acto() {
        let mut b = BarrasAlMover::nuevo();
        let mut e = quieta(0.0);
        b.al_dia(0, e);
        e.vista[0] = 5.0;
        b.al_dia(100, e);
        assert!(b.apartadas(200));
        e.pulsado = true;
        b.al_dia(300, e);
        assert!(b.apartadas(300));
        e.pulsado = false;
        b.al_dia(350, e);
        assert!(!b.apartadas(350));
    }

    #[test]
    fn editando_no_se_apartan_y_pasar_a_editar_las_trae() {
        let mut b = BarrasAlMover::nuevo();
        let mut e = quieta(0.0);
        e.mirando = false;
        b.al_dia(0, e);
        e.vista[0] = 50.0;
        b.al_dia(10, e);
        assert!(!b.apartadas(10));
        assert_eq!(b.opacidad(10), 1.0);
        // Mirando se van; al pasar a editar a media ida vuelven desde donde
        // estaban, sin salto.
        e.mirando = true;
        e.vista[0] = 60.0;
        b.al_dia(100, e);
        let a = b.opacidad(160);
        e.mirando = false;
        b.al_dia(160, e);
        assert!(!b.apartadas(160));
        assert!((b.opacidad(160) - a).abs() < 1e-6);
        assert_eq!(b.opacidad(160 + VUELTA_MS), 1.0);
    }

    #[test]
    fn con_el_raton_encima_o_un_menu_se_quedan() {
        let mut b = BarrasAlMover::nuevo();
        let mut e = quieta(0.0);
        e.retener = true;
        b.al_dia(0, e);
        e.vista[0] = 1.0;
        b.al_dia(10, e);
        assert!(!b.apartadas(10));
        // Se mueve sin el raton encima: fuera; vuelve encima: vuelven.
        e.retener = false;
        e.vista[0] = 2.0;
        b.al_dia(20, e);
        assert!(b.apartadas(20));
        e.retener = true;
        b.al_dia(30, e);
        assert!(!b.apartadas(30));
    }

    #[test]
    fn lo_que_el_visor_cambia_al_pintar_no_cuenta() {
        let mut b = BarrasAlMover::nuevo();
        b.al_dia(0, quieta(0.0));
        b.asentar([300.0, 0.0, 1.0]);
        b.al_dia(10, quieta(300.0));
        assert!(!b.apartadas(10));
    }

    #[test]
    fn la_opacidad_no_salta_al_cambiar_de_sentido() {
        let mut b = BarrasAlMover::nuevo();
        b.al_dia(0, quieta(0.0));
        b.al_dia(100, quieta(1.0));
        let a = b.opacidad(150);
        b.traer(150);
        assert!((b.opacidad(150) - a).abs() < 1e-6);
        // Y moviendose otra vez a media vuelta, se va desde ahi.
        let c = b.opacidad(200);
        b.al_dia(200, quieta(2.0));
        assert!((b.opacidad(200) - c).abs() < 1e-6);
        assert!(b.apartadas(200));
    }
}
