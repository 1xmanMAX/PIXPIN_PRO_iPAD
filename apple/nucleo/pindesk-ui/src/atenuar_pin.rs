//! **Atenuar un pin** (el dueno, 6-dic-2026: «la opcion de atenuar el pin
//! no me queda clara; hay que mejorar los controles»).
//!
//! El pin ya sabia verse translucido (la opacidad del rediseno v2: una capa
//! de Direct2D con alfa sobre todo el pin, sombra incluida), pero solo se
//! llegaba por un submenu «Opacidad» con ocho numeros y por Mayus + rueda
//! sin nada en pantalla que dijera cuanto. Ahora:
//!
//! - el menu del clic derecho dice **«Atenuar»**, con cuanto lo esta si lo
//!   esta, y ofrece cuatro escalones claros ([`ESCALONES`]): sin atenuar,
//!   75, 50 y 25 %;
//! - **«Atenuar y dejar pasar el clic»** lo deja tenue y que el raton
//!   atraviese, para tenerlo de calco encima de otra ventana
//!   ([`al_atenuar_y_pasar`]);
//! - **Mayus + rueda** sobre el pin sube o baja de 10 en 10 ([`tras_rueda`])
//!   y el pin ensena el tanto por ciento un momento ([`INDICADOR_MS`]).
//!
//! Aqui va lo puro (los escalones, la rueda, la etiqueta); el pin guarda la
//! opacidad como fraccion y la pinta (`pindesk_pin::ventana`).

/// Los escalones del menu, en por ciento: el primero es «Sin atenuar».
pub const ESCALONES: [u8; 4] = [100, 75, 50, 25];

/// La opacidad mas baja: por debajo el pin se pierde de vista.
pub const MINIMA: u8 = 20;

/// Lo que sube o baja cada muesca de Mayus + rueda.
pub const PASO_RUEDA: u8 = 10;

/// Lo que mide una muesca de la rueda (`WHEEL_DELTA`). Un panel tactil
/// manda trozos mas pequenos: se suman hasta llegar a una muesca.
pub const MUESCA: i32 = 120;

/// La opacidad con la que queda un pin al pedir «Atenuar y dejar pasar el
/// clic» si estaba sin atenuar.
pub const AL_PASAR: u8 = 50;

/// Cuanto se ve el tanto por ciento en el pin tras cambiarlo.
pub const INDICADOR_MS: u32 = 900;

/// Cuanto se ve el aviso de «deja pasar el clic» (es una frase, no un
/// numero: hace falta mas tiempo para leerla).
pub const AVISO_PASANTE_MS: u32 = 3200;

/// La opacidad dentro de lo que se deja: ni invisible ni mas que opaca.
pub fn valida(por_cien: i32) -> u8 {
    por_cien.clamp(MINIMA as i32, 100) as u8
}

/// Si el pin esta atenuado (algo translucido).
pub fn atenuado(por_cien: u8) -> bool {
    por_cien < 100
}

/// La opacidad tras un giro de la rueda con Mayus.
///
/// `acumulado` es lo girado que aun no llego a una muesca (un panel tactil
/// manda trocitos); se devuelve la opacidad nueva y lo que sobra para el
/// siguiente aviso. Cada muesca va al siguiente multiplo de
/// [`PASO_RUEDA`] en ese sentido: desde 75, arriba es 80 y abajo 70, asi
/// que tras un escalon del menu la rueda vuelve a numeros redondos.
pub fn tras_rueda(actual: u8, acumulado: i32, delta: i32) -> (u8, i32) {
    let mut total = acumulado.saturating_add(delta);
    let mut o = valida(actual as i32) as i32;
    let paso = PASO_RUEDA as i32;
    while total.abs() >= MUESCA {
        if total > 0 {
            o = (o / paso + 1) * paso;
            total -= MUESCA;
        } else {
            o = (o + paso - 1) / paso * paso - paso;
            total += MUESCA;
        }
        o = valida(o) as i32;
    }
    // Contra el tope no se guarda lo girado de mas: si no, al volver hacia
    // el otro lado la primera muesca no haria nada.
    if (o == 100 && total > 0) || (o == MINIMA as i32 && total < 0) {
        total = 0;
    }
    (o as u8, total)
}

/// El escalon del menu que es exactamente la opacidad de ahora, si lo es.
/// Con la rueda se llega a valores sueltos (60 %): entonces no se marca
/// ninguno, y el titulo del submenu dice cuanto es ([`rotulo`]).
pub fn escalon_marcado(por_cien: u8) -> Option<usize> {
    ESCALONES.iter().position(|e| *e == por_cien)
}

/// La opacidad al pedir «Atenuar y dejar pasar el clic»: la que ya tenga si
/// esta atenuado, y [`AL_PASAR`] si no lo estaba (un calco opaco que deja
/// pasar el clic engana: parece que se puede tocar).
pub fn al_atenuar_y_pasar(actual: u8) -> u8 {
    if atenuado(actual) {
        valida(actual as i32)
    } else {
        AL_PASAR
    }
}

/// El tanto por ciento como se escribe en el menu y en el indicador.
pub fn rotulo(por_cien: u8) -> String {
    format!("{por_cien} %")
}

/// El titulo del submenu: «Atenuar», y si ya lo esta, con cuanto.
pub fn titulo_del_submenu(atenuar: &str, por_cien: u8) -> String {
    if atenuado(por_cien) {
        format!("{atenuar} ({})", rotulo(por_cien))
    } else {
        atenuar.to_string()
    }
}

#[cfg(test)]
mod pruebas {
    use super::*;

    #[test]
    fn los_escalones_empiezan_sin_atenuar_y_bajan_sin_pasar_de_la_minima() {
        assert_eq!(ESCALONES[0], 100);
        assert!(ESCALONES.windows(2).all(|w| w[0] > w[1]));
        assert!(ESCALONES.iter().all(|e| *e >= MINIMA));
    }

    #[test]
    fn una_muesca_va_al_siguiente_numero_redondo() {
        assert_eq!(tras_rueda(100, 0, -MUESCA), (90, 0));
        assert_eq!(tras_rueda(90, 0, MUESCA), (100, 0));
        // Desde un escalon del menu que no es redondo.
        assert_eq!(tras_rueda(75, 0, MUESCA), (80, 0));
        assert_eq!(tras_rueda(75, 0, -MUESCA), (70, 0));
        assert_eq!(tras_rueda(25, 0, -MUESCA), (20, 0));
        // Dos muescas de golpe.
        assert_eq!(tras_rueda(100, 0, -2 * MUESCA), (80, 0));
    }

    #[test]
    fn la_rueda_no_pasa_de_los_topes_ni_guarda_lo_girado_contra_ellos() {
        assert_eq!(tras_rueda(100, 0, MUESCA), (100, 0));
        assert_eq!(tras_rueda(20, 0, -MUESCA), (20, 0));
        assert_eq!(tras_rueda(100, 0, 60), (100, 0));
        // Y de vuelta, la primera muesca ya cuenta.
        assert_eq!(tras_rueda(100, 0, -MUESCA), (90, 0));
    }

    #[test]
    fn el_panel_tactil_suma_trocitos_hasta_una_muesca() {
        let (o, resto) = tras_rueda(100, 0, -40);
        assert_eq!((o, resto), (100, -40));
        let (o, resto) = tras_rueda(o, resto, -40);
        assert_eq!((o, resto), (100, -80));
        let (o, resto) = tras_rueda(o, resto, -50);
        assert_eq!((o, resto), (90, -10));
        // Cambiar de sentido descuenta lo que llevaba.
        assert_eq!(tras_rueda(o, resto, 130), (100, 0));
    }

    #[test]
    fn una_opacidad_fuera_de_rango_vuelve_al_rango() {
        assert_eq!(valida(0), MINIMA);
        assert_eq!(valida(250), 100);
        assert_eq!(tras_rueda(5, 0, MUESCA), (30, 0));
    }

    #[test]
    fn el_menu_marca_solo_el_escalon_exacto() {
        assert_eq!(escalon_marcado(100), Some(0));
        assert_eq!(escalon_marcado(50), Some(2));
        assert_eq!(escalon_marcado(60), None);
    }

    #[test]
    fn atenuar_y_pasar_atenua_lo_opaco_y_respeta_lo_ya_atenuado() {
        assert_eq!(al_atenuar_y_pasar(100), AL_PASAR);
        assert_eq!(al_atenuar_y_pasar(30), 30);
        assert!(atenuado(AL_PASAR));
    }

    #[test]
    fn el_titulo_dice_cuanto_si_esta_atenuado() {
        assert_eq!(titulo_del_submenu("Atenuar", 100), "Atenuar");
        assert_eq!(titulo_del_submenu("Atenuar", 60), "Atenuar (60 %)");
        assert_eq!(rotulo(75), "75 %");
    }
}
