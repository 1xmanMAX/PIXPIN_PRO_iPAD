//! El color de una clase IFC cuando no hay estilo ni material: la misma
//! paleta en `lector-ifc` y en `lector-rvt`.

/// RGBA (0..1) de una clase, en mayusculas y sin el `IFC` del principio
/// (`WALL`, `WINDOW`, `FURNISHINGELEMENT`…). Lo que no se conoce, gris.
pub fn color_de_clase(t: &str) -> [f32; 4] {
    let empieza = |p: &str| t.starts_with(p);
    if empieza("WINDOW") {
        [0.55, 0.72, 0.88, 0.45]
    } else if empieza("CURTAINWALL") || empieza("PLATE") {
        [0.6, 0.75, 0.9, 0.55]
    } else if empieza("WALL") {
        [0.86, 0.84, 0.79, 1.0]
    } else if empieza("SLAB") || empieza("COVERING") {
        [0.72, 0.72, 0.7, 1.0]
    } else if empieza("ROOF") {
        [0.66, 0.36, 0.26, 1.0]
    } else if empieza("DOOR") {
        [0.62, 0.46, 0.3, 1.0]
    } else if empieza("COLUMN") || empieza("BEAM") || empieza("MEMBER") {
        [0.6, 0.63, 0.67, 1.0]
    } else if empieza("STAIR") || empieza("RAMP") {
        [0.76, 0.73, 0.68, 1.0]
    } else if empieza("RAILING") {
        [0.36, 0.36, 0.39, 1.0]
    } else if empieza("SPACE") {
        [0.55, 0.75, 0.95, 0.25]
    } else if empieza("FURNI") || empieza("SYSTEMFURNITURE") {
        [0.8, 0.65, 0.45, 1.0]
    } else if empieza("PIPE") || empieza("DUCT") || empieza("FLOW") || empieza("CABLE") {
        [0.4, 0.6, 0.8, 1.0]
    } else if empieza("SITE") || empieza("GEOGRAPHIC") {
        [0.55, 0.7, 0.45, 1.0]
    } else if empieza("FOOTING") || empieza("PILE") {
        [0.6, 0.6, 0.58, 1.0]
    } else if empieza("OPENING") {
        [1.0, 0.4, 0.3, 0.3]
    } else {
        [0.78, 0.78, 0.78, 1.0]
    }
}

#[cfg(test)]
mod pruebas {
    use super::*;

    #[test]
    fn clases_conocidas_y_gris() {
        assert_eq!(color_de_clase("WALLSTANDARDCASE"), [0.86, 0.84, 0.79, 1.0]);
        assert!(color_de_clase("WINDOW")[3] < 1.0);
        assert_eq!(color_de_clase("ALGO"), [0.78, 0.78, 0.78, 1.0]);
    }
}
