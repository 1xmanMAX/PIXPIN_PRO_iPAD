import SwiftUI

// **El cristal**: las pastillas y botones flotantes con la interfaz nueva de
// Apple (Liquid Glass, iOS 26) y, en iOS 18, un material translucido con la
// misma forma. Es el `Cristal` de Android (barras flotantes, botones redondos
// semitransparentes). Todo lo que flote encima del contenido (la barra de
// arriba de la lista, el «+», las barras de los visores) lo usa, asi el
// aspecto es uno solo y sigue al modo claro u oscuro solo.

public extension View {
    /// El fondo de cristal con la forma dada (una pastilla por defecto).
    /// `interactivo`: reacciona al toque (botones), como en iOS 26.
    @ViewBuilder
    func cristal<S: Shape>(_ forma: S, interactivo: Bool = false, tinte: Color? = nil) -> some View {
        #if compiler(>=6.2)
        if #available(iOS 26.0, *) {
            self.glassEffect(Self.vidrio(interactivo: interactivo, tinte: tinte), in: forma)
        } else {
            cristalViejo(forma, tinte: tinte)
        }
        #else
        cristalViejo(forma, tinte: tinte)
        #endif
    }

    /// La pastilla de cristal (lo mas comun).
    func cristal(interactivo: Bool = false, tinte: Color? = nil) -> some View {
        cristal(Capsule(), interactivo: interactivo, tinte: tinte)
    }

    private func cristalViejo<S: Shape>(_ forma: S, tinte: Color?) -> some View {
        self
            .background { forma.fill(.ultraThinMaterial) }
            .background { if let tinte { forma.fill(tinte.opacity(0.85)) } }
            .overlay { forma.stroke(Color.primary.opacity(0.08), lineWidth: 0.5) }
            .shadow(color: .black.opacity(0.12), radius: 10, y: 3)
    }
}

#if compiler(>=6.2)
@available(iOS 26.0, *)
private extension View {
    static func vidrio(interactivo: Bool, tinte: Color?) -> Glass {
        var g = Glass.regular
        if let tinte { g = g.tint(tinte) }
        return interactivo ? g.interactive() : g
    }
}
#endif

/// Junta varios cristales para que se fundan entre si al acercarse (iOS 26:
/// `GlassEffectContainer`); en iOS 18 no hace nada.
public struct GrupoDeCristal<Contenido: View>: View {
    private let espacio: CGFloat
    private let contenido: Contenido

    public init(espacio: CGFloat = 12, @ViewBuilder contenido: () -> Contenido) {
        self.espacio = espacio
        self.contenido = contenido()
    }

    public var body: some View {
        #if compiler(>=6.2)
        if #available(iOS 26.0, *) {
            GlassEffectContainer(spacing: espacio) { contenido }
        } else {
            contenido
        }
        #else
        contenido
        #endif
    }
}

/// Un boton redondo de cristal con un icono (buscar, ajustes, cerrar...).
public struct BotonDeCristal: View {
    private let icono: String
    private let ayuda: String
    private let tamano: CGFloat
    private let tinte: Color?
    private let accion: () -> Void

    public init(_ icono: String, ayuda: String, tamano: CGFloat = 40, tinte: Color? = nil,
                accion: @escaping () -> Void) {
        self.icono = icono
        self.ayuda = ayuda
        self.tamano = tamano
        self.tinte = tinte
        self.accion = accion
    }

    public var body: some View {
        Button(action: accion) {
            Image(systemName: icono)
                .font(.system(size: tamano * 0.42, weight: .semibold))
                .foregroundStyle(tinte == nil ? Color.primary : Color.white)
                .frame(width: tamano, height: tamano)
                .contentShape(Circle())
        }
        .buttonStyle(.plain)
        .cristal(Circle(), interactivo: true, tinte: tinte)
        .accessibilityLabel(ayuda)
    }
}
