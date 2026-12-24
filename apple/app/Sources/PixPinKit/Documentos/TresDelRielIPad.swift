// **Los tres de siempre del riel**: el marcador, el lapiz y el marco, en ese
// orden, en todos los visores y en el lienzo (la isla de `lector_pin.rs` de
// Windows, `RielDelVisor` de Android, `BotonRiel` del Mac). Lo propio de cada
// formato no va aqui: va debajo, tras una raya, o en su barra.
//
// Y su sitio, tambien uno solo: `rielCentrado`, a media altura del canto
// derecho.

import SwiftUI

/// Los tres botones, sin su cristal (lo pone quien los monta).
struct TresDelRiel<MenuMarcador: View, MenuMarco: View>: View {
    /// Segun el catalogo de la edicion (el lienzo no: ahi son herramientas).
    var segunCatalogo = true
    /// Sin fichero donde guardarlos, se ven apagados.
    var hayMarcador = true
    var hayLapiz = true
    /// En un cuaderno no sale: la hoja ya es el marco.
    var hayMarco = true
    var ayudaMarcador = "Poner un marcador"
    var marcando = false
    var anotando = false
    var enmarcando = false
    let marcar: () -> Void
    let anotar: () -> Void
    let enmarcar: () -> Void
    /// Manteniendo pulsado el marcador y el marco.
    @ViewBuilder let menuMarcador: () -> MenuMarcador
    @ViewBuilder let menuMarco: () -> MenuMarco

    /// Los que se ven, en su orden (sin ninguno, ni la pastilla).
    static func visibles(segunCatalogo: Bool) -> [String] {
        [Disponible.rielMarcador, Disponible.rielLapiz, Disponible.rielMarco]
            .filter { !segunCatalogo || Disponible.ve($0) }
    }

    private func pulsar(_ clave: String, _ accion: () -> Void) {
        if segunCatalogo { Disponible.siSePuede(clave, accion) } else { accion() }
    }

    /// **De uno en uno** (el usuario, 24-dic): con uno en la mano, los otros
    /// dos se apagan; soltarlo (el mismo boton) los enciende.
    private var suelto: Bool { !marcando && !anotando && !enmarcando }

    var body: some View {
        let ve = Self.visibles(segunCatalogo: segunCatalogo)
        if ve.contains(Disponible.rielMarcador) {
            BotonRielIPad(simbolo: "bookmark", ayuda: ayudaMarcador, encendido: marcando) {
                pulsar(Disponible.rielMarcador, marcar)
            }
            .contextMenu { menuMarcador() }
            .modifier(ApagadoEnElRiel(si: !hayMarcador || !(suelto || marcando)))
        }
        if ve.contains(Disponible.rielLapiz) {
            BotonRielIPad(simbolo: "pencil.tip", ayuda: anotando ? "Dejar de anotar" : "Anotar", encendido: anotando) {
                pulsar(Disponible.rielLapiz, anotar)
            }
            .modifier(ApagadoEnElRiel(si: !hayLapiz || !(suelto || anotando)))
        }
        if hayMarco, ve.contains(Disponible.rielMarco) {
            BotonRielIPad(simbolo: "rectangle.dashed",
                          ayuda: enmarcando ? "Dejar de poner marcos" : "Marcos para imprimir",
                          encendido: enmarcando) {
                pulsar(Disponible.rielMarco, enmarcar)
            }
            .contextMenu { menuMarco() }
            .modifier(ApagadoEnElRiel(si: !(suelto || enmarcando)))
        }
    }
}

private struct ApagadoEnElRiel: ViewModifier {
    let si: Bool

    func body(content: Content) -> some View {
        content.disabled(si).opacity(si ? 0.28 : 1).animation(.easeOut(duration: 0.15), value: si)
    }
}

/// **Los tres en su isla de cristal**, lo de arriba del riel de los lectores.
struct IslaDelRiel<MenuMarcador: View, MenuMarco: View>: View {
    let tres: TresDelRiel<MenuMarcador, MenuMarco>

    var body: some View {
        if !TresDelRiel<MenuMarcador, MenuMarco>.visibles(segunCatalogo: tres.segunCatalogo).isEmpty {
            VStack(spacing: 2) { tres }
                .padding(3)
                .cristal(Capsule())
        }
    }
}

/// **Si el riel no cabe de alto** (anotando son mas de quince botones), se
/// desliza arriba y abajo; si cabe, tal cual, para que quede centrado.
struct RielDeslizable: ViewModifier {
    func body(content: Content) -> some View {
        ViewThatFits(in: .vertical) {
            content
            ScrollView(.vertical, showsIndicators: false) { content }
                .fixedSize(horizontal: true, vertical: false)
        }
    }
}

extension View {
    /// **El sitio del riel**: pegado al canto derecho y siempre a media
    /// altura. `margen` es lo que se le deja arriba y abajo (el mismo, que si
    /// no se descentra) para no pisar las barras.
    func rielCentrado(margen: CGFloat, derecha: CGFloat = 10) -> some View {
        modifier(RielDeslizable())
            .padding(.vertical, margen)
            .padding(.trailing, derecha)
            .frame(maxWidth: .infinity, maxHeight: .infinity, alignment: .trailing)
    }
}
