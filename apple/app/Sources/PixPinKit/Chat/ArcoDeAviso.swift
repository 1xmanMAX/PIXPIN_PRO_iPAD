// **El arco de la hora** (el usuario, 26-dic-2026, con el video de Telegram):
// se mantiene pulsado enviar y, sin levantar el dedo, se desliza por el arco
// hasta la hora; al soltar, queda puesto. Dos anillos: el de cerca, naranja, es
// un recordatorio; el de fuera, verde, una llamada. Sin deslizar (o en el
// calendario) sale la hoja con cualquier hora; saliendose, no pasa nada y lo
// escrito sigue en la caja.

import SwiftUI
import UIKit

/// Las cuentas del arco, puras.
enum ArcoDeAviso {
    struct Parada: Equatable {
        /// Lo del anillo: «15m» o un simbolo.
        var corto: String
        var simbolo: String?
        /// «en 15 min», «mañana»; y cuando es (`nil`, elegirlo).
        var largo: String
        var cuando: Date?
    }

    static let dentro: CGFloat = 112, fuera: CGFloat = 170, grueso: CGFloat = 52
    /// Mas cerca que esto, aun no se ha elegido nada.
    static let quieto: CGFloat = 60

    static func paradas(ahora: Date, calendario: Calendar = .current) -> [Parada] {
        func en(_ min: Double) -> Date { ahora.addingTimeInterval(min * 60) }
        return [
            Parada(corto: "15m", largo: "en 15 min", cuando: en(15)),
            Parada(corto: "30m", largo: "en 30 min", cuando: en(30)),
            Parada(corto: "1h", largo: "en 1 hora", cuando: en(60)),
            Parada(corto: "3h", largo: "en 3 horas", cuando: en(180)),
            Parada(corto: "", simbolo: "sunrise.fill", largo: "mañana temprano",
                   cuando: AtajosDeHora.aLas(9, dias: 1, ahora: ahora, calendario: calendario)),
            Parada(corto: "", simbolo: "calendar", largo: "otra hora", cuando: nil),
        ]
    }

    /// Donde va la parada `i` de `n`: de la izquierda del boton a lo alto.
    static func sitio(_ i: Int, de n: Int, radio: CGFloat, centro: CGPoint) -> CGPoint {
        let a = CGFloat(i) / CGFloat(max(n - 1, 1)) * .pi / 2
        return CGPoint(x: centro.x - cos(a) * radio, y: centro.y - sin(a) * radio)
    }

    enum Dedo: Equatable {
        /// Aun sobre el boton, fuera del arco, o en la parada de un anillo.
        case quieto, nada, en(ComoAvisa, Int)
    }

    static func donde(_ p: CGPoint, centro: CGPoint, paradas n: Int) -> Dedo {
        let dx = centro.x - p.x, dy = centro.y - p.y
        let d = hypot(dx, dy)
        guard d >= quieto else { return .quieto }
        let grados = atan2(dy, dx) * 180 / .pi
        guard grados > -22, grados < 112, d < fuera + grueso * 1.6 else { return .nada }
        let i = Int((min(max(grados, 0), 90) / 90 * CGFloat(n - 1)).rounded())
        return .en(d < (dentro + fuera) / 2 ? .notificacion : .llamada, i)
    }
}

/// Enviar: un toque manda; mantenerlo, el arco.
struct BotonDeEnviar: View {
    let texto: String
    let lado: CGFloat
    let letra: CGFloat
    let enviar: () -> Void
    let enviarCon: (AvisoElegido) -> Void
    @State private var arco = ArcoEnPantalla()

    var body: some View {
        Image(systemName: "paperplane.fill")
            .font(.system(size: letra * 0.85, weight: .semibold))
            .foregroundStyle(.white)
            .frame(width: lado * 0.8, height: lado * 0.8)
            .background(Paleta.v2.acento, in: Circle())
            .frame(width: lado, height: lado)
            .contentShape(Circle())
            .background { SondaDeVista { arco.boton = $0 } }
            .onTapGesture(perform: enviar)
            .gesture(Mantener { g in arco.seguir(g, texto: texto, enviarCon: enviarCon) })
            .accessibilityElement()
            .accessibilityLabel("Enviar")
            .accessibilityHint("Mantén pulsado para que te lo recuerde o te llame")
            .accessibilityAddTraits(.isButton)
            .accessibilityAction { enviar() }
            .accessibilityAction(named: "Enviar con hora") { AvisosDelChat.pedir(texto, hecho: enviarCon) }
    }
}

private struct Mantener: UIGestureRecognizerRepresentable {
    let alMover: @MainActor (UILongPressGestureRecognizer) -> Void

    func makeUIGestureRecognizer(context: Context) -> UILongPressGestureRecognizer {
        let g = UILongPressGestureRecognizer()
        g.minimumPressDuration = 0.28
        return g
    }

    func handleUIGestureRecognizerAction(_ g: UILongPressGestureRecognizer, context: Context) { alMover(g) }
}

/// El arco encima de todo mientras dura el dedo.
@MainActor
final class ArcoEnPantalla {
    weak var boton: UIView?
    private var encima: UIViewController?
    private let estado = EstadoDelArco()

    func seguir(_ g: UILongPressGestureRecognizer, texto: String, enviarCon: @escaping (AvisoElegido) -> Void) {
        guard let ventana = boton?.window else { return cerrar() }
        switch g.state {
        case .began:
            guard let boton, encima == nil else { return }
            estado.paradas = ArcoDeAviso.paradas(ahora: Date())
            estado.centro = boton.convert(CGPoint(x: boton.bounds.midX, y: boton.bounds.midY), to: ventana)
            estado.arribaSeguro = ventana.safeAreaInsets.top
            estado.texto = texto.trimmingCharacters(in: .whitespacesAndNewlines)
            estado.dedo = .quieto
            let h = UIHostingController(rootView: VistaDelArco(e: estado).ignoresSafeArea())
            h.view.backgroundColor = .clear
            h.view.isUserInteractionEnabled = false
            h.view.frame = ventana.bounds
            h.view.alpha = 0
            ventana.addSubview(h.view)
            encima = h
            UIView.animate(withDuration: 0.16) { h.view.alpha = 1 }
            UIImpactFeedbackGenerator(style: .medium).impactOccurred()
        case .changed:
            let d = ArcoDeAviso.donde(g.location(in: ventana), centro: estado.centro, paradas: estado.paradas.count)
            guard d != estado.dedo else { return }
            withAnimation(.easeOut(duration: 0.14)) { estado.dedo = d }
            UISelectionFeedbackGenerator().selectionChanged()
        case .ended:
            guard encima != nil else { return }
            let (dedo, paradas, dicho) = (estado.dedo, estado.paradas, estado.texto)
            cerrar()
            switch dedo {
            case .nada: break
            case .quieto: AvisosDelChat.pedir(dicho, hecho: enviarCon)
            case let .en(forma, i):
                if let cuando = paradas[safe: i]?.cuando {
                    UINotificationFeedbackGenerator().notificationOccurred(.success)
                    enviarCon(AvisoElegido(cuando: cuando, forma: forma))
                } else {
                    AvisosDelChat.pedir(dicho, forma: forma, hecho: enviarCon)
                }
            }
        case .cancelled, .failed:
            cerrar()
        default:
            break
        }
    }

    private func cerrar() {
        guard let h = encima else { return }
        encima = nil
        UIView.animate(withDuration: 0.16) { h.view.alpha = 0 } completion: { _ in h.view.removeFromSuperview() }
    }
}

@MainActor
final class EstadoDelArco: ObservableObject {
    @Published var dedo = ArcoDeAviso.Dedo.quieto
    var paradas: [ArcoDeAviso.Parada] = []
    var centro = CGPoint.zero
    var arribaSeguro: CGFloat = 0
    var texto = ""
}

struct VistaDelArco: View {
    @ObservedObject var e: EstadoDelArco

    private var elegido: (forma: ComoAvisa, i: Int)? {
        if case let .en(f, i) = e.dedo { return (f, i) }
        return nil
    }

    var body: some View {
        ZStack(alignment: .topLeading) {
            Rectangle().fill(.ultraThinMaterial)
            Color.black.opacity(0.35)
            anillo(.notificacion, ArcoDeAviso.dentro)
            anillo(.llamada, ArcoDeAviso.fuera)
            Image(systemName: elegido?.forma.icono ?? "clock.fill")
                .font(.system(size: 20, weight: .semibold))
                .foregroundStyle(.white)
                .frame(width: 48, height: 48)
                .background(elegido?.forma.color ?? Paleta.chat.enviar, in: Circle())
                .position(e.centro)
            tarjeta
        }
        .environment(\.colorScheme, .dark)
    }

    private func anillo(_ f: ComoAvisa, _ radio: CGFloat) -> some View {
        let n = e.paradas.count
        let suyo = elegido?.forma == f ? elegido?.i : nil
        return ZStack {
            TrozoDeArco(centro: e.centro, radio: radio, hasta: 1)
                .stroke(f.color.opacity(elegido == nil || suyo != nil ? 0.32 : 0.16),
                        style: StrokeStyle(lineWidth: ArcoDeAviso.grueso, lineCap: .round))
            if let suyo {
                TrozoDeArco(centro: e.centro, radio: radio, hasta: CGFloat(suyo) / CGFloat(max(n - 1, 1)))
                    .stroke(f.color.opacity(0.75), style: StrokeStyle(lineWidth: ArcoDeAviso.grueso, lineCap: .round))
            }
            ForEach(e.paradas.indices, id: \.self) { i in
                parada(e.paradas[i], f, puesta: suyo == i)
                    .position(ArcoDeAviso.sitio(i, de: n, radio: radio, centro: e.centro))
            }
        }
    }

    private func parada(_ p: ArcoDeAviso.Parada, _ f: ComoAvisa, puesta: Bool) -> some View {
        Group {
            if let s = p.simbolo { Image(systemName: s) } else { Text(p.corto) }
        }
        .font(.system(size: 14, weight: .bold, design: .rounded))
        .foregroundStyle(puesta ? f.color : Color.white)
        .frame(width: 42, height: 42)
        .background { if puesta { Circle().fill(.white) } }
        .scaleEffect(puesta ? 1.12 : 1)
    }

    /// Como va a quedar, encima del arco.
    private var tarjeta: some View {
        let parada = elegido.flatMap { e.paradas[safe: $0.i] }
        let aviso = HoraDelMensaje(cuando: parada?.cuando ?? Date(), llamada: elegido?.forma == .llamada)
        return VStack(alignment: .leading, spacing: 6) {
            if let elegido, let parada {
                Label(elegido.forma == .llamada ? "Te llamará" : "Te avisará", systemImage: elegido.forma.icono)
                    .font(.system(size: 14, weight: .semibold))
                Text(parada.largo).font(.system(size: 26, weight: .bold, design: .rounded))
                Text(parada.cuando.map { AvisoElegido.momento($0) } ?? "Suelta para elegir el día y la hora")
                    .font(.system(size: 15, weight: .medium)).opacity(0.9)
            } else if e.dedo == .nada {
                Text("Suelta para cancelar").font(.system(size: 20, weight: .bold, design: .rounded))
            } else {
                Text("Desliza hasta la hora").font(.system(size: 20, weight: .bold, design: .rounded))
                Label("Cerca, un recordatorio", systemImage: "bell.fill").foregroundStyle(.orange)
                Label("Lejos, una llamada", systemImage: "phone.fill").foregroundStyle(.green)
            }
            if !e.texto.isEmpty { Text(e.texto).font(.system(size: 15)).lineLimit(1).opacity(0.85) }
        }
        .font(.system(size: 15, weight: .medium))
        .foregroundStyle(.white)
        .padding(16)
        .frame(width: 250, alignment: .leading)
        .background(elegido == nil ? AnyShapeStyle(Color.white.opacity(0.12))
                                   : AnyShapeStyle(LinearGradient(colors: aviso.color, startPoint: .topLeading, endPoint: .bottomTrailing)),
                    in: RoundedRectangle(cornerRadius: 20, style: .continuous))
        .frame(height: 130, alignment: .bottomLeading)
        // Por encima del anillo de fuera, sin meterse en la isla del iPhone.
        .offset(x: max(16, e.centro.x - 325),
                y: max(e.arribaSeguro + 8, e.centro.y - ArcoDeAviso.fuera - ArcoDeAviso.grueso / 2 - 145))
    }
}

/// De la izquierda del centro (0) a lo alto (1).
private struct TrozoDeArco: Shape {
    let centro: CGPoint
    let radio: CGFloat
    var hasta: CGFloat

    var animatableData: CGFloat {
        get { hasta }
        set { hasta = newValue }
    }

    func path(in _: CGRect) -> Path {
        var p = Path()
        p.addArc(center: centro, radius: radio, startAngle: .degrees(180), endAngle: .degrees(180 + 90 * Double(max(hasta, 0.001))),
                 clockwise: false)
        return p
    }
}
