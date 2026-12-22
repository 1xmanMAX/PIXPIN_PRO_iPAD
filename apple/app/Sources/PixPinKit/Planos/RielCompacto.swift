// **Las piezas de los visores en el iPhone**, como en Android
// (`ui/RielDelVisor.kt`, `ui/theme/Cristal.kt`):
//
// - `RielCompacto`: el riel de la derecha, el mismo en todos los visores
//   (marcador, lapiz y marco).
//   Una columna de botones en una pieza de cristal, centrada en el canto
//   derecho; se va con las barras al mover el contenido y vuelve al tocar.
// - `PastillaAbajoCompacta`: la pastilla de abajo mientras dura un modo
//   (acotar, marcos, medir en 3D): la pista y sus mandos.
// - `BarrasALaVista`: cuando se ven las barras (la cuenta de Android,
//   `RielALaVista`): se esconden al mover el contenido y un toque las trae.
//
// El riel va tambien en el iPad (los tres de siempre, `TresDelRiel`); la
// pastilla de abajo, solo en compacto (el iPhone, o el iPad estrecho).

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
            .cristal(RoundedRectangle(cornerRadius: 23))
            .fixedSize()
            .opacity(visible ? 1 : 0)
            .allowsHitTesting(visible)
            .animation(.easeInOut(duration: 0.2), value: visible)
            .rielCentrado(margen: 60, derecha: 8)
    }
}

/// **La pastilla de abajo** de un modo (Android: la de acotar del plano,
/// `BarraDeMarcos`, la medida del 3D): la pista a la izquierda y los
/// botones redondos a la derecha.
struct PastillaAbajoCompacta<Botones: View>: View {
    let pista: String
    /// Lo que va encima (la lista de los marcos).
    var encima: AnyView?
    @ViewBuilder let botones: () -> Botones

    var body: some View {
        VStack(spacing: 8) {
            if let encima { encima }
            pastilla
        }
        .padding(.horizontal, 12)
        .padding(.bottom, 12)
        .frame(maxWidth: .infinity, maxHeight: .infinity, alignment: .bottom)
    }

    private var pastilla: some View {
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
