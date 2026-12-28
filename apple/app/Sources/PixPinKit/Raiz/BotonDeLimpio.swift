// **Todo el contenido, sin nada encima** (el usuario, 26-dic-2026): viendo, al
// acercar con dos dedos se van todos los botones y se quedan fuera; en su lugar
// sale uno pequeno donde llega el pulgar. Tocarlo trae todo y otra vez lo
// quita; tirar de el hacia dentro saca las funciones rapidas de ese visor (las
// paginas de un PDF, la regla de un plano...); encima, la ✕ para cerrar, que se
// ve siempre ahi, tambien con los botones fuera (`CerrarAbajo`). Moviendose no se ve ninguno. Se sube y se baja arrastrando, y
// se pasa a la otra mano manteniendolo pulsado: se recuerda para todos.
//
// Quien esconde lo demas es `QuietudDelVisor`: para los visores, estar limpio es
// como estar moviendose.

import SwiftUI
import UIKit

/// Una funcion rapida del boton.
struct OpcionRapida: Identifiable {
    let icono: String
    let nombre: String
    var puesta = false
    let hacer: @MainActor () -> Void
    var id: String { nombre }

    /// Dia o noche, el de todos los visores.
    @MainActor static var noche: OpcionRapida {
        let n = ModoNoche.compartido
        return OpcionRapida(icono: n.activo ? "sun.max" : "moon", nombre: n.activo ? "Día" : "Noche") { n.activo.toggle() }
    }
}

struct BotonDeLimpio: View {
    @ObservedObject var quietud: QuietudDelVisor
    /// Si se esta viendo: editando o anotando hacen falta los mandos.
    var puede = true
    var opciones: [OpcionRapida] = []
    /// Como se cierra ese visor; sin el, el de la app.
    var cerrarVisor: (() -> Void)?
    /// Si se ensena la ✕ (el paseo del 3D tiene la suya, para salir de el).
    var cerrable = true
    /// Lo que ocupa abajo una tarjeta o un panel: la columna queda encima.
    var tapado: CGFloat = 0

    @EnvironmentObject private var nav: Navegacion
    @AppStorage("pindesk.limpio.izquierda") private var izquierda = false
    /// A que altura se dejo (de 0 a 1); menos de cero, la de siempre.
    @AppStorage("pindesk.limpio.altura") private var guardada = -1.0
    /// Las capturas (`-PixPinModo limpio`), con las funciones fuera.
    @State private var abierto = UserDefaults.standard.string(forKey: "PixPinModo") == "limpio"
    @State private var subido: CGFloat = 0
    @State private var aLoAncho: Bool?

    nonisolated static let lado: CGFloat = 46

    /// El centro del boton: donde se dejo o, si no, al alcance del pulgar y por
    /// debajo del riel. Siempre dentro, con la ✕ encima.
    nonisolated static func altura(alto: CGFloat, guardada: Double) -> CGFloat {
        let suya = guardada >= 0 ? alto * CGFloat(guardada) : max(alto * 0.78, alto / 2 + 135)
        return min(max(suya, 150), max(alto - lado / 2 - 14, 150))
    }

    /// Donde acaba la columna: el boton en su sitio o, sin el, la ✕ en el suyo
    /// (el mismo en los dos casos). Con algo abajo, por encima.
    nonisolated static func fondo(alto: CGFloat, guardada: Double, subido: CGFloat = 0, conBoton: Bool,
                                  tapado: CGFloat = 0) -> CGFloat {
        let suyo = altura(alto: alto, guardada: guardada) + subido + lado / 2 - (conBoton ? 0 : lado + 8)
        return tapado > 0 ? min(suyo, alto - tapado - 8) : suyo
    }

    var body: some View {
        GeometryReader { g in
            let conBoton = quietud.conBoton && puede
            if conBoton || cerrable {
                VStack(alignment: izquierda ? .leading : .trailing, spacing: 8) {
                    if cerrable, !abierto || !conBoton { salir }
                    if conBoton { pieza(g.size.height).transition(.scale(scale: 0.6).combined(with: .opacity)) }
                }
                    .padding(.horizontal, 10)
                    // Por abajo, para que el boton no se mueva al salir la ✕.
                    .frame(height: 200, alignment: .bottom)
                    .frame(maxWidth: .infinity, alignment: izquierda ? .leading : .trailing)
                    .offset(y: Self.fondo(alto: g.size.height, guardada: guardada, subido: subido, conBoton: conBoton,
                                          tapado: tapado) - 200)
                    // Moviendose, solo el documento.
                    .opacity(quietud.seMueve ? 0 : 1)
                    .allowsHitTesting(!quietud.seMueve)
                    .animation(.easeOut(duration: quietud.seMueve ? 0.12 : 0.25), value: quietud.seMueve)
                    .animation(.easeOut(duration: 0.2), value: tapado)
            }
        }
        .animation(.easeOut(duration: 0.2), value: quietud.conBoton)
        .preference(key: ClaveDelCierre.self, value: CierreDelVisor(propia: true))
        .onChange(of: puede, initial: true) { _, si in quietud.permitir(si) }
        .onChange(of: quietud.seMueve) { _, m in if m { cerrar() } }
    }

    private func pieza(_ alto: CGFloat) -> some View {
        HStack(spacing: 0) {
            if izquierda { boton(alto) }
            if abierto { funciones }
            if !izquierda { boton(alto) }
        }
        .frame(height: abierto ? 54 : Self.lado)
        .cristal(Capsule(), interactivo: true)
        .opacity(quietud.limpio && !abierto ? 0.8 : 1)
    }

    /// Cerrar y, con otros documentos abiertos, pasar a ellos.
    private var salir: some View {
        VStack(spacing: 8) {
            // Con los botones a la vista, este ya esta en la barra.
            if quietud.limpio, BotonDejarAbierto<EmptyView>.hace(falta: nav), nav.abiertos.count > 1 {
                BotonDejarAbierto(nav: nav) { _ in RedondoDeAbajo.icono("square.on.square") }
            }
            RedondoDeAbajo(simbolo: "xmark") { if let cerrarVisor { cerrarVisor() } else { nav.cerrarVisor() } }
                .keyboardShortcut(.cancelAction)
                .accessibilityLabel("Cerrar")
        }
        .opacity(quietud.limpio ? 0.8 : 1)
        .transition(.opacity)
    }

    private func boton(_ alto: CGFloat) -> some View {
        Image(systemName: abierto ? "xmark" : quietud.limpio ? "arrow.down.right.and.arrow.up.left"
                                                             : "arrow.up.left.and.arrow.down.right")
            .font(.system(size: 16, weight: .semibold))
            .foregroundStyle(Color.primary)
            .contentTransition(.symbolEffect(.replace))
            .frame(width: Self.lado, height: Self.lado)
            // La rayita dice por donde tirar.
            .overlay(alignment: izquierda ? .trailing : .leading) {
                if !abierto, !opciones.isEmpty {
                    Capsule().fill(Color.secondary.opacity(0.6)).frame(width: 2.5, height: 14).padding(.horizontal, 5)
                }
            }
            .contentShape(Rectangle())
            .onTapGesture {
                UIImpactFeedbackGenerator(style: .light).impactOccurred()
                if abierto { cerrar() } else { quietud.alternarLimpio() }
            }
            .gesture(tirar(alto))
            .contextMenu {
                Button { izquierda.toggle() } label: {
                    Label(izquierda ? "Pasar a la derecha" : "Pasar a la izquierda", systemImage: "hand.point.up.left")
                }
            }
            .accessibilityElement()
            .accessibilityAddTraits(.isButton)
            .accessibilityLabel(quietud.limpio ? "Mostrar los botones" : "Pantalla completa")
            .accessibilityAction { quietud.alternarLimpio() }
            .accessibilityAction(named: "Funciones rápidas") { abrir() }
    }

    /// Hacia dentro, las funciones; hacia fuera, se guardan; a lo alto, se mueve.
    private func tirar(_ alto: CGFloat) -> some Gesture {
        DragGesture(minimumDistance: 8, coordinateSpace: .global)
            .onChanged { v in
                let t = v.translation
                if aLoAncho == nil { aLoAncho = abs(t.width) >= abs(t.height) }
                if aLoAncho == true {
                    let dentro = izquierda ? t.width : -t.width
                    if dentro > 22 { abrir() } else if dentro < -14 { cerrar() }
                } else {
                    subido = t.height
                }
            }
            .onEnded { _ in
                if aLoAncho == false, alto > 1 {
                    let y = Self.altura(alto: alto, guardada: guardada) + subido
                    guardada = Double(min(max(y / alto, 0), 1))
                }
                subido = 0
                aLoAncho = nil
            }
    }

    private var funciones: some View {
        HStack(spacing: 0) {
            ForEach(opciones.prefix(5)) { o in
                Button {
                    cerrar()
                    o.hacer()
                } label: {
                    VStack(spacing: 3) {
                        Image(systemName: o.icono).font(.system(size: 17, weight: .medium)).frame(height: 20)
                        Text(o.nombre).font(.system(size: 10, weight: .medium)).lineLimit(1).minimumScaleFactor(0.8)
                    }
                    .foregroundStyle(o.puesta ? Paleta.v2.acento : Color.primary)
                    .frame(width: 54, height: 50)
                    .contentShape(Rectangle())
                }
                .buttonStyle(.plain)
            }
        }
        .padding(.horizontal, 6)
        .transition(.opacity)
    }

    private func abrir() {
        guard !abierto, !opciones.isEmpty else { return }
        UISelectionFeedbackGenerator().selectionChanged()
        withAnimation(.spring(duration: 0.28)) { abierto = true }
    }

    private func cerrar() {
        guard abierto else { return }
        withAnimation(.easeOut(duration: 0.18)) { abierto = false }
    }
}

/// Para los visores con la tinta comun: si se esta mirando (ni anotando ni
/// marcando).
struct ConLaTintaQuieta<Contenido: View>: View {
    @ObservedObject var modelo: ModeloLectorIPad
    @ObservedObject var marcos: MarcosDoc
    @ViewBuilder let contenido: (Bool) -> Contenido

    var body: some View { contenido(!modelo.anotando && !modelo.poniendoMarca && !marcos.activo) }
}

/// Lo de la regla se queda a la vista aunque este limpio: solo se va mientras
/// se mueve.
struct SeQuedaMidiendo: ViewModifier {
    @ObservedObject var quietud: QuietudDelVisor
    let midiendo: Bool

    func body(content: Content) -> some View {
        content.seVaAlMoverse(midiendo ? quietud.seMueve : quietud.moviendo)
    }
}
