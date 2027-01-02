// **Las apariencias de la app** (el usuario, 1-ene-2027: «diferentes tipos de
// skins que voy a poder elegir… fácilmente con un clic»):
//
// - **Clásica**: la de siempre, con su color del tema.
// - **Limpia**: casi blanca, un solo azul y noche negra (se parece a las de
//   Apple).
// - **Sencilla**: neutra, sin cajas de mas, con todo lo que se usa abajo.
//
// Cambian la lista, los chats, el asistente, Tareas y Funciones. **Los
// visores no**: tienen su barra y su tono, iguales en las tres.
//
// Los colores salen de donde siempre (`Paleta`): la apariencia pone su paleta
// y los colores de dia y de noche se resuelven con ella al pintarse. Lo que
// cambia de forma (barras, filas, burbujas) lo mira en `AparienciaDeLaApp`.

import PixPinCore
import SwiftUI
import UIKit

public enum Apariencia: String, CaseIterable, Identifiable, Sendable {
    case clasica, limpia, sencilla

    public var id: String { rawValue }

    /// La puesta, para los colores (se resuelven fuera del hilo principal).
    nonisolated(unsafe) static var puesta = Apariencia(rawValue: UserDefaults.standard.string(forKey: clave) ?? "") ?? .clasica
    static let clave = "pindesk.apariencia"

    var nombre: String {
        switch self {
        case .clasica: "Clásica"
        case .limpia: "Limpia"
        case .sencilla: "Sencilla"
        }
    }

    var detalle: String {
        switch self {
        case .clasica: "La de siempre, con color"
        case .limpia: "Blanca, con un solo azul"
        case .sencilla: "Neutra, con todo abajo"
        }
    }

    /// Sus colores; la clasica, los de siempre.
    func paleta(noche: Bool) -> PaletaAurora? {
        switch self {
        case .clasica: nil
        case .limpia: noche ? Self.limpiaDeNoche : Self.limpiaDeDia
        case .sencilla: noche ? Self.sencillaDeNoche : Self.sencillaDeDia
        }
    }

    private static let limpiaDeDia = tonos(
        fondo: 0xF5F6F8, lista: 0xFFFFFF, tarjeta: 0xFFFFFF, campo: 0xEDEFF2, texto: 0x15171A, apagado: 0x6C727B,
        acento: 0x0071E3, acentoSuave: 0xE2EFFD, linea: 0xE6E8EC, mia: 0xDCEBFD, ajena: 0xFFFFFF, papel: 0xF5F6F8, elegido: 0xDDE1E6)
    private static let limpiaDeNoche = tonos(
        fondo: 0x000000, lista: 0x000000, tarjeta: 0x1A1B1E, campo: 0x26282C, texto: 0xF4F5F7, apagado: 0x969BA4,
        acento: 0x3D9BFF, acentoSuave: 0x0F2743, linea: 0x26282C, mia: 0x123A66, ajena: 0x1C1D21, papel: 0x000000, elegido: 0x35383D)
    private static let sencillaDeDia = tonos(
        fondo: 0xFAF9F6, lista: 0xFAF9F6, tarjeta: 0xFAF9F6, campo: 0xEFEDE6, texto: 0x1F1E1C, apagado: 0x716F69,
        acento: 0x2C6CBF, acentoSuave: 0xE4ECF6, linea: 0xE8E6DF, mia: 0xEFEDE6, ajena: 0xFAF9F6, papel: 0xFAF9F6, elegido: 0xE2DFD6)
    private static let sencillaDeNoche = tonos(
        fondo: 0x191919, lista: 0x191919, tarjeta: 0x191919, campo: 0x2A2A29, texto: 0xF1F0ED, apagado: 0x9B9A96,
        acento: 0x82B7F2, acentoSuave: 0x243447, linea: 0x2C2C2B, mia: 0x2A2A29, ajena: 0x191919, papel: 0x191919, elegido: 0x3A3A38)

    private static func tonos(fondo: UInt32, lista: UInt32, tarjeta: UInt32, campo: UInt32, texto: UInt32, apagado: UInt32,
                              acento: UInt32, acentoSuave: UInt32, linea: UInt32, mia: UInt32, ajena: UInt32, papel: UInt32,
                              elegido: UInt32) -> PaletaAurora {
        PaletaAurora(fondo: fondo, superficie: lista, superficieBaja: tarjeta, superficieAlta: campo, texto: texto,
                     apagado: apagado, acento: acento, sobreAcento: 0xFFFFFF, acentoSuave: acentoSuave, separador: linea,
                     burbujaMia: mia, tintaMia: texto, burbujaAjena: ajena, tintaAjena: texto, burbujaAsistente: ajena,
                     tintaAsistente: texto, papelA: papel, papelB: papel, seleccion: acentoSuave, enlace: acento,
                     cromo: campo, cromoTinta: texto, cromoElegido: elegido, pildoraArriba: campo, pildoraAbajo: campo,
                     pildoraTinta: texto)
    }
}

/// La apariencia puesta, para las vistas.
@MainActor
final class AparienciaDeLaApp: ObservableObject {
    static let compartida = AparienciaDeLaApp()
    @Published private(set) var cual = Apariencia.puesta

    /// Las nuevas comparten forma: los cuatro iconos dentro de cada chat.
    var nueva: Bool { cual != .clasica }
    var sencilla: Bool { cual == .sencilla }

    func poner(_ a: Apariencia) {
        guard a != cual else { return }
        Apariencia.puesta = a
        UserDefaults.standard.set(a.rawValue, forKey: Apariencia.clave)
        withAnimation(.easeOut(duration: 0.2)) { cual = a }
        EstiloAurora.repintar()
    }
}

// MARK: - Elegirla

/// Las tres, con su dibujo, en Ajustes › Apariencia.
struct ElegirApariencia: View {
    @ObservedObject private var apariencia = AparienciaDeLaApp.compartida

    var body: some View {
        HStack(alignment: .top, spacing: 10) {
            ForEach(Apariencia.allCases) { a in
                Button { apariencia.poner(a) } label: {
                    VStack(spacing: 7) {
                        MuestraDeApariencia(cual: a)
                            .overlay {
                                RoundedRectangle(cornerRadius: 14, style: .continuous)
                                    .strokeBorder(apariencia.cual == a ? Color.accentColor : Color.primary.opacity(0.12),
                                                  lineWidth: apariencia.cual == a ? 2.5 : 1)
                            }
                        Text(a.nombre).font(.subheadline.weight(apariencia.cual == a ? .semibold : .regular))
                        Text(a.detalle).font(.caption2).foregroundStyle(.secondary).multilineTextAlignment(.center)
                    }
                    .frame(maxWidth: .infinity)
                    .contentShape(Rectangle())
                }
                .buttonStyle(.plain)
                .accessibilityLabel("\(a.nombre). \(a.detalle)")
                .accessibilityAddTraits(apariencia.cual == a ? [.isButton, .isSelected] : .isButton)
            }
        }
    }
}

/// Un chat en pequeno, con sus colores.
private struct MuestraDeApariencia: View {
    let cual: Apariencia
    @Environment(\.colorScheme) private var esquema

    private struct Tonos { var papel: [Color], ajena: Color, mia: Color, barra: Color, acento: Color }

    private var tonos: Tonos {
        let noche = esquema == .dark
        guard let p = cual.paleta(noche: noche) else {
            return Tonos(papel: noche ? [Color(hex: 0x151E27), Color(hex: 0x10161D)] : [Color(hex: 0x86BFB2), Color(hex: 0x8AB8D2)],
                         ajena: Color(hex: noche ? 0x243447 : 0xFFFFFF), mia: Color(hex: noche ? 0x3E618A : 0xEFFFDE),
                         barra: Color(hex: noche ? 0x242F3D : 0xFFFFFF), acento: Color(hex: 0x40A7E3))
        }
        return Tonos(papel: [Color(hex: p.papelA)], ajena: Color(hex: cual == .sencilla ? p.separador : p.burbujaAjena),
                     mia: Color(hex: p.burbujaMia), barra: Color(hex: p.superficieAlta), acento: Color(hex: p.acento))
    }

    var body: some View {
        let t = tonos
        VStack(alignment: .leading, spacing: 6) {
            Capsule().fill(t.barra).frame(width: 44, height: 9).frame(maxWidth: .infinity)
            RoundedRectangle(cornerRadius: 5).fill(t.ajena).frame(width: 46, height: 15)
            RoundedRectangle(cornerRadius: 5).fill(t.mia).frame(width: 52, height: 15).frame(maxWidth: .infinity, alignment: .trailing)
            Spacer(minLength: 0)
            HStack(spacing: 4) {
                Capsule().fill(t.barra).frame(height: 13)
                Circle().fill(t.acento).frame(width: 13, height: 13)
            }
        }
        .padding(8)
        .frame(height: 104)
        .frame(maxWidth: .infinity)
        .background(LinearGradient(colors: t.papel.count > 1 ? t.papel : t.papel + t.papel, startPoint: .top, endPoint: .bottom),
                    in: RoundedRectangle(cornerRadius: 14, style: .continuous))
        .accessibilityHidden(true)
    }
}

/// Para cambiarla desde el «⋯» de la lista, con un toque.
struct MenuDeApariencia: View {
    @ObservedObject private var apariencia = AparienciaDeLaApp.compartida

    var body: some View {
        Picker(selection: Binding(get: { apariencia.cual }, set: { apariencia.poner($0) })) {
            ForEach(Apariencia.allCases) { a in Text(a.nombre).tag(a) }
        } label: { Label("Apariencia", systemImage: "paintbrush") }
            .pickerStyle(.menu)
    }
}

// MARK: - Piezas de las nuevas

/// **El degradado de los bordes**: lo que pasa por detras de las barras se va
/// desenfocando poco a poco hacia el borde y se tine apenas del papel, por
/// igual de un extremo al otro. Se sigue viendo lo que hay: no lo tapa (el
/// usuario, 1-ene-2027: «más suave y uniforme, como en Claude»).
struct FundidoDelBorde: View {
    let borde: VerticalEdge
    let papel: Color
    /// Lo que asoma mas alla de la barra.
    var asoma: CGFloat = 30

    /// Cuanto tine junto al borde.
    private static let tinte = 0.82

    /// De 1 en el borde a 0 al final, sin codos.
    private static func curva(_ t: Double) -> Double {
        let x = min(1, max(0, t))
        return 1 - x * x * (3 - 2 * x)
    }

    @Environment(\.colorScheme) private var esquema

    /// El papel ya resuelto: de noche, siempre el de noche.
    private var papelDeAhora: Color {
        Color(uiColor: UIColor(papel).resolvedColor(with: UITraitCollection(userInterfaceStyle: esquema == .dark ? .dark : .light)))
    }

    private var color: LinearGradient {
        let papel = papelDeAhora
        return LinearGradient(stops: (0 ... 10).map { k in
            let t = Double(k) / 10
            return Gradient.Stop(color: papel.opacity(Self.curva(t) * Self.tinte), location: t)
        }, startPoint: borde == .top ? .top : .bottom, endPoint: borde == .top ? .bottom : .top)
    }

    var body: some View {
        ZStack {
            // De noche, sin desenfoque: el del sistema aclara y dejaba una franja
            // blanca junto a la hora (el usuario, 2-ene-2027).
            if esquema == .light { DesenfoqueProgresivo(arriba: borde == .top) }
            color
        }
        .padding(borde == .top ? .bottom : .top, -asoma)
        .ignoresSafeArea(.container, edges: borde == .top ? .top : .bottom)
        .allowsHitTesting(false)
        .accessibilityHidden(true)
    }
}

/// **Un desenfoque que crece hacia el borde**: tres, cada uno mas fuerte y mas
/// pegado a el, que se funden entre si.
struct DesenfoqueProgresivo: UIViewRepresentable {
    let arriba: Bool
    func makeUIView(context: Context) -> VistaDesenfoque { VistaDesenfoque(arriba: arriba) }
    func updateUIView(_ v: VistaDesenfoque, context: Context) {}
    static func dismantleUIView(_ v: VistaDesenfoque, coordinator: ()) { v.soltar() }
}

final class VistaDesenfoque: UIView {
    private struct Capa {
        let vista: UIVisualEffectView
        let mascara: Degradado
        var animador: UIViewPropertyAnimator?
    }

    private final class Degradado: UIView {
        override class var layerClass: AnyClass { CAGradientLayer.self }
        var capa: CAGradientLayer { layer as! CAGradientLayer }
    }

    /// Cuanto desenfoca cada una, y desde donde (entera) hasta donde (nada),
    /// contado desde el borde.
    private static let pasos: [(fuerza: CGFloat, entera: Double, nada: Double)] = [(0.06, 0.62, 1), (0.1, 0.34, 0.76), (0.18, 0.06, 0.5)]

    private var capas: [Capa] = []

    init(arriba: Bool) {
        super.init(frame: .zero)
        isUserInteractionEnabled = false
        for p in Self.pasos {
            let m = Degradado()
            m.capa.colors = [UIColor.black.cgColor, UIColor.black.cgColor, UIColor.clear.cgColor]
            m.capa.locations = [0, NSNumber(value: p.entera), NSNumber(value: p.nada)]
            m.capa.startPoint = CGPoint(x: 0.5, y: arriba ? 0 : 1)
            m.capa.endPoint = CGPoint(x: 0.5, y: arriba ? 1 : 0)
            let v = UIVisualEffectView(effect: nil)
            v.mask = m
            addSubview(v)
            capas.append(Capa(vista: v, mascara: m))
        }
        // iOS lo pone entero al volver a la app.
        NotificationCenter.default.addObserver(self, selector: #selector(poner), name: UIApplication.willEnterForegroundNotification, object: nil)
        NotificationCenter.default.addObserver(self, selector: #selector(poner), name: UIApplication.didBecomeActiveNotification, object: nil)
        registerForTraitChanges([UITraitUserInterfaceStyle.self]) { (v: VistaDesenfoque, _: UITraitCollection) in v.poner() }
    }

    @available(*, unavailable)
    required init?(coder: NSCoder) { fatalError("no se usa") }

    override func didMoveToWindow() {
        super.didMoveToWindow()
        if window == nil { soltar() } else { poner() }
    }

    override func layoutSubviews() {
        super.layoutSubviews()
        for c in capas {
            c.vista.frame = bounds
            c.mascara.frame = c.vista.bounds
        }
    }

    /// Un desenfoque a medias: la animacion hasta el entero, parada donde toca.
    @objc private func poner() {
        soltar()
        guard window != nil, !UIAccessibility.isReduceTransparencyEnabled else { return }
        for i in capas.indices {
            let v = capas[i].vista
            let a = UIViewPropertyAnimator(duration: 1, curve: .linear) { v.effect = UIBlurEffect(style: .light) }
            a.pausesOnCompletion = true
            a.fractionComplete = Self.pasos[i].fuerza
            capas[i].animador = a
        }
    }

    func soltar() {
        for i in capas.indices {
            // Una animacion a medias no se puede dejar suelta: hay que pararla.
            if let a = capas[i].animador {
                a.pausesOnCompletion = false
                a.stopAnimation(true)
            }
            capas[i].animador = nil
            capas[i].vista.effect = nil
        }
    }
}

/// Uno de los cuatro iconos de abajo.
struct IconoDeAbajo: Identifiable {
    let id: String
    let icono: String
    let nombre: String
    let puesto: Bool
    let hacer: () -> Void
}

/// **Los cuatro iconos**: el puesto, en su pastilla. Sin letras, con su nombre
/// para quien usa VoiceOver y al mantener pulsado.
struct CuatroIconos: View {
    let iconos: [IconoDeAbajo]

    var body: some View {
        HStack(spacing: 0) {
            ForEach(iconos) { i in
                Button {
                    if !i.puesto { UISelectionFeedbackGenerator().selectionChanged() }
                    i.hacer()
                } label: {
                    Image(systemName: i.icono)
                        .font(.system(size: 20, weight: .medium))
                        .foregroundStyle(i.puesto ? Paleta.proyectos.texto : Paleta.proyectos.apagado)
                        .frame(width: 68, height: 42)
                        .background(i.puesto ? Paleta.v2.cajaElegida : .clear, in: Capsule())
                        .frame(maxWidth: .infinity)
                        .contentShape(Rectangle())
                }
                .buttonStyle(.plain)
                .contextMenu { Text(i.nombre) }
                .accessibilityLabel(i.nombre)
                .accessibilityAddTraits(i.puesto ? [.isButton, .isSelected] : .isButton)
            }
        }
        .frame(maxWidth: 460)
        .padding(.horizontal, 10)
    }
}

/// **El anillo de sincronizar**: gira mientras sincroniza, rojo si fallo; al
/// tocarlo, tus aparatos.
struct AnilloDeSincronizar: View {
    @ObservedObject private var vuelta = EstadoDeLaVuelta.compartido

    var body: some View {
        Button {
            vuelta.olvidarFallo()
            Navegacion.compartida.seccion = .aparatos
        } label: {
            TimelineView(.animation(minimumInterval: 1.0 / 30, paused: vuelta.desde == nil)) { tl in
                Circle()
                    .trim(from: 0, to: vuelta.desde == nil ? 1 : 0.68)
                    .stroke(vuelta.fallo ? Color.red : vuelta.desde == nil ? Paleta.proyectos.apagado.opacity(0.45) : Paleta.proyectos.contador,
                            style: StrokeStyle(lineWidth: 2.4, lineCap: .round))
                    .rotationEffect(.degrees(GiroDeSincronizar.angulo(desde: vuelta.desde, tl.date)))
            }
            .frame(width: 26, height: 26)
            .overlay {
                Image(systemName: "arrow.triangle.2.circlepath").font(.system(size: 10.5, weight: .semibold))
                    .foregroundStyle(Paleta.proyectos.texto)
            }
            .frame(width: 42, height: 42)
            .contentShape(Rectangle())
        }
        .buttonStyle(.plain)
        .accessibilityLabel("Sincronizar")
        .accessibilityValue(vuelta.desde != nil ? "Sincronizando" : vuelta.fallo ? "Falló la última vez" : "")
    }
}

extension View {
    /// Con `si`, la vista de `f`; si no, la misma.
    @ViewBuilder func cuando<V: View>(_ si: Bool, @ViewBuilder _ f: (Self) -> V) -> some View {
        if si { f(self) } else { self }
    }
}
