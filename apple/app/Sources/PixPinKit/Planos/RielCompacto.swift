// **Las piezas de los visores en el iPhone**, como en Android
// (`ui/RielDelVisor.kt`, `ui/theme/Cristal.kt`):
//
// - `RielCompacto`: el riel de la derecha, el mismo en todos los visores
//   (marcador, lapiz y marco, y debajo lo propio del formato tras una raya).
//   Una columna de botones en una pieza de cristal, centrada en el canto
//   derecho; se va con las barras al mover el contenido y vuelve al tocar.
// - `PastillaAbajoCompacta`: la pastilla de abajo mientras dura un modo
//   (acotar, marcos, medir en 3D): la pista y sus mandos.
// - `BarrasALaVista`: cuando se ven las barras (la cuenta de Android,
//   `RielALaVista`): se esconden al mover el contenido y un toque las trae.
//
// Solo en compacto (el iPhone, o el iPad estrecho): en el iPad los visores
// siguen con su barra de arriba de siempre.

import SwiftUI

/// **Si se ven las barras de un visor** (`RielALaVista` de Android): con un
/// modo puesto (acotar, marcos, anotar) se ven siempre, que de el se sale
/// con ellas; si no, lo que diga el toque.
enum BarrasALaVista {
    static func visibles(aLaVista: Bool, enModo: Bool, cargando: Bool) -> Bool {
        aLaVista || enModo || cargando
    }
}

/// El riel de la derecha (Android: `RielDelVisor`), en una pieza de cristal
/// con los botones de `BotonRielIPad` (los mismos que el riel del lector).
struct RielCompacto<Contenido: View>: View {
    var visible = true
    @ViewBuilder let contenido: () -> Contenido

    var body: some View {
        VStack(spacing: 2) { contenido() }
            .padding(3)
            .cristal(RoundedRectangle(cornerRadius: 14))
            .fixedSize()
            .opacity(visible ? 1 : 0)
            .allowsHitTesting(visible)
            .animation(.easeInOut(duration: 0.2), value: visible)
            .padding(.trailing, 8)
            .frame(maxWidth: .infinity, maxHeight: .infinity, alignment: .trailing)
    }
}

/// La raya entre los tres de siempre y lo propio del formato.
struct RayaRielCompacto: View {
    var body: some View {
        Rectangle().fill(Color.primary.opacity(0.2)).frame(width: 22, height: 1).padding(.vertical, 3)
    }
}

/// Los marcadores puestos, numerados, en el riel: un toque va; mantener,
/// quitar (Android: `RielDeMarcas`, los puntos bajo el riel).
struct MarcasRielCompacto: View {
    let cuantos: Int
    let ir: (Int) -> Void
    let quitar: (Int) -> Void

    var body: some View {
        ForEach(0 ..< cuantos, id: \.self) { i in
            Button { ir(i) } label: {
                Text("\(i + 1)")
                    .font(.system(size: 13, weight: .semibold).monospacedDigit())
                    .foregroundStyle(Color.primary)
                    .frame(width: 28, height: 28)
                    .background(Circle().fill(Color.primary.opacity(0.1)))
                    .frame(width: 36, height: 32)
                    .contentShape(Rectangle())
            }
            .buttonStyle(.plain)
            .accessibilityLabel("Marcador \(i + 1)")
            .contextMenu { Button("Quitar", role: .destructive) { quitar(i) } }
        }
    }
}

/// **La pastilla de abajo** de un modo (Android: la de acotar del plano,
/// `BarraDeMarcos`, la medida del 3D): la pista a la izquierda y los
/// botones redondos a la derecha.
struct PastillaAbajoCompacta<Botones: View>: View {
    let pista: String
    @ViewBuilder let botones: () -> Botones

    var body: some View {
        HStack(spacing: 2) {
            Text(pista)
                .font(.footnote)
                .foregroundStyle(.primary)
                .lineLimit(2)
                .minimumScaleFactor(0.85)
                .frame(maxWidth: .infinity, alignment: .leading)
                .padding(.leading, 14)
                .padding(.vertical, 8)
            HStack(spacing: 0) { botones() }
                .buttonStyle(.borderless)
                .fixedSize()
        }
        .padding(.trailing, 4)
        .frame(minHeight: 48)
        .frame(maxWidth: 520)
        .cristal(Capsule())
        .padding(.horizontal, 12)
        .padding(.bottom, 12)
        .frame(maxWidth: .infinity, maxHeight: .infinity, alignment: .bottom)
    }
}

/// Un boton redondo de la pastilla de abajo (Android: `IconButton` de 40).
struct BotonPastillaCompacta: View {
    let simbolo: String
    let ayuda: String
    var activo = true
    let accion: () -> Void

    var body: some View {
        Button(action: accion) {
            Image(systemName: simbolo)
                .font(.system(size: 17, weight: .medium))
                .foregroundStyle(Color.primary.opacity(activo ? 1 : 0.35))
                .frame(width: 40, height: 40)
                .contentShape(Circle())
        }
        .buttonStyle(.plain)
        .disabled(!activo)
        .accessibilityLabel(ayuda)
    }
}

/// Los marcadores de un plano o de un modelo en el riel, tras su raya
/// (observa la lista: al poner uno sale ya).
struct MarcasDeVistaRiel: View {
    @ObservedObject var marcadores: MarcadoresDeVista
    /// Los del 3D (con todo su estado) en vez de los del plano.
    var del3d = false
    let ir: (Int) -> Void
    let quitar: (Int) -> Void

    var body: some View {
        let n = del3d ? marcadores.del3d.count : marcadores.lista.count
        if n > 0 {
            RayaRielCompacto()
            MarcasRielCompacto(cuantos: n, ir: ir, quitar: quitar)
        }
    }
}
