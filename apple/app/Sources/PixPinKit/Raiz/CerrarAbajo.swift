// **La ✕ de los visores, siempre abajo** (el usuario, 28-dic-2026): donde ya
// estaba a pantalla completa, al alcance del pulgar, y no arriba. En todos el
// mismo sitio: el del boton de pantalla completa, encima de el.
//
// La barra del visor (`BarraVisorIPad`) dice como se cierra; la pone
// `BotonDeLimpio` en los que lo tienen y, en los demas (las notas, el audio, una
// carpeta, lo que aun se esta abriendo), quien envuelve al visor
// (`conCierreAbajo`). Se va mientras se mueve, como la barra.

import SwiftUI

/// Lo que un visor cuenta hacia fuera de como se cierra.
struct CierreDelVisor {
    /// Lo que hace la ✕; sin el, aqui no hay visor con barra.
    var cerrar: (() -> Void)?
    /// El tono de lo que tiene debajo.
    var tono: ColorScheme = .light
    /// Moviendose, no se ve.
    var oculto = false
    /// El visor ya pone la suya (`BotonDeLimpio`).
    var propia = false
}

struct ClaveDelCierre: PreferenceKey {
    static var defaultValue: CierreDelVisor { CierreDelVisor() }

    static func reduce(value: inout CierreDelVisor, nextValue: () -> CierreDelVisor) {
        let n = nextValue()
        let propia = value.propia || n.propia
        if n.cerrar != nil { value = n }
        value.propia = propia
    }
}

extension View {
    /// La ✕ de abajo de lo que haya dentro, si no la pone el mismo.
    func conCierreAbajo() -> some View {
        overlayPreferenceValue(ClaveDelCierre.self) { c in
            if let cerrar = c.cerrar, !c.propia {
                CerrarAbajo(cerrar: cerrar)
                    .modifier(SeVaAlMoverse(moviendo: c.oculto))
                    .environment(\.colorScheme, c.tono)
            }
        }
    }
}

/// La ✕ sola, en su sitio.
struct CerrarAbajo: View {
    let cerrar: () -> Void
    @AppStorage("pindesk.limpio.izquierda") private var izquierda = false
    @AppStorage("pindesk.limpio.altura") private var guardada = -1.0

    var body: some View {
        GeometryReader { g in
            RedondoDeAbajo(simbolo: "xmark", hacer: cerrar)
                .keyboardShortcut(.cancelAction)
                .accessibilityLabel("Cerrar")
                .padding(.horizontal, 10)
                .frame(maxWidth: .infinity, alignment: izquierda ? .leading : .trailing)
                .offset(y: BotonDeLimpio.fondo(alto: g.size.height, guardada: guardada, conBoton: false) - BotonDeLimpio.lado)
        }
    }
}

/// Un redondel de cristal de la columna de abajo.
struct RedondoDeAbajo: View {
    let simbolo: String
    let hacer: () -> Void

    var body: some View {
        Button(action: hacer) { Self.icono(simbolo) }.buttonStyle(.plain)
    }

    static func icono(_ s: String) -> some View {
        Image(systemName: s)
            .font(.system(size: 15, weight: .semibold))
            .foregroundStyle(Color.primary)
            .frame(width: BotonDeLimpio.lado, height: BotonDeLimpio.lado)
            .contentShape(Circle())
            .cristal(Circle(), interactivo: true)
    }
}
