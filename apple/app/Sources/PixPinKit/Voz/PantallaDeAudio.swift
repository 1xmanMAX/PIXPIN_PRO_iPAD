// **Un audio a pantalla completa, con los gestos de Android**
// (`GestosDelVideo.kt` y `BarraCompactaDelReproductor.kt`):
//
// - un toque: suena o para;
// - dos toques a un lado: 10 s atras o adelante, y cada toque mas suma otros;
// - arrastrar a lo ancho, desde donde sea: avanza o retrocede **lo que se
//   mueve** el dedo (el ancho entero es el audio entero); se va al soltar;
// - mantener el dedo quieto: a 2x mientras se mantiene;
// - deslizar hacia abajo: cierra.
//
// Suena por el reproductor de la app (`ReproductorVoz`): al cerrar sigue en
// su barra, como cualquier nota de voz.

import SwiftUI
import UIKit

/// Lo que hace el dedo sobre lo que suena.
enum GestoDeAudio: Equatable {
    case tocar
    /// Dos toques o mas en un lado: -1 atras, 1 adelante.
    case salto(Int)
    /// Lo movido a lo ancho, en partes del ancho; `fin` al soltar.
    case arrastrar(Double, fin: Bool)
    case cancelar
    case sostener(Bool)
    case cerrar
}

enum CuentasDeGestos {
    /// Lo que cuenta de cada lado para los dos toques (`LADO` de Android).
    static let lado = 0.35

    /// -1 a la izquierda, 1 a la derecha, 0 en el centro.
    static func zona(_ x: CGFloat, ancho: CGFloat) -> Int {
        guard ancho > 0 else { return 0 }
        let f = Double(x / ancho)
        return f < lado ? -1 : (f > 1 - lado ? 1 : 0)
    }

    /// **El arrastre relativo** (`CuentasDeLaBarra.destino`): no salta al
    /// punto tocado, avanza lo que se mueve el dedo.
    static func destino(inicioMs: Int64, parte: Double, duracionMs: Int64) -> Int64 {
        guard duracionMs > 0, parte.isFinite else { return max(inicioMs, 0) }
        let movido = Int64((min(max(parte, -1), 1) * Double(duracionMs)).rounded())
        return min(max(inicioMs + movido, 0), duracionMs)
    }

    /// «+12 s» o «−1:05»: lo que se va a mover.
    static func diferencia(ms: Int64) -> String {
        let s = Int((Double(abs(ms)) / 1000).rounded())
        let signo = ms < 0 ? "−" : "+"
        return s < 60 ? "\(signo)\(s) s" : signo + "\(s / 60):" + String(format: "%02d", s % 60)
    }
}

/// La vista que recoge los gestos.
struct SuperficieDeGestos: UIViewRepresentable {
    var alGesto: (GestoDeAudio) -> Void

    func makeCoordinator() -> Manos { Manos() }

    func makeUIView(context: Context) -> UIView {
        let v = UIView()
        v.backgroundColor = .clear
        context.coordinator.poner(en: v)
        context.coordinator.alGesto = alGesto
        return v
    }

    func updateUIView(_ v: UIView, context: Context) { context.coordinator.alGesto = alGesto }

    @MainActor
    final class Manos: NSObject, UIGestureRecognizerDelegate {
        var alGesto: ((GestoDeAudio) -> Void)?
        /// El ultimo salto: mientras dura la racha, un toque mas salta mas.
        private var racha: (lado: Int, hasta: Date)?
        private var aLoAncho = false
        private let arrastre = UIPanGestureRecognizer()

        func poner(en v: UIView) {
            let dos = UITapGestureRecognizer(target: self, action: #selector(dosToques(_:)))
            dos.numberOfTapsRequired = 2
            dos.delegate = self
            let uno = UITapGestureRecognizer(target: self, action: #selector(unToque(_:)))
            uno.require(toFail: dos)
            let quieto = UILongPressGestureRecognizer(target: self, action: #selector(sostener(_:)))
            quieto.minimumPressDuration = 0.45
            arrastre.addTarget(self, action: #selector(arrastrar(_:)))
            arrastre.maximumNumberOfTouches = 1
            arrastre.delegate = self
            for g in [dos, uno, quieto, arrastre] { v.addGestureRecognizer(g) }
        }

        /// En plena racha, cada toque suelto ya cuenta: no espera a otro.
        func gestureRecognizer(_ g: UIGestureRecognizer, shouldReceive t: UITouch) -> Bool {
            guard g is UITapGestureRecognizer, let r = racha, r.hasta > Date(), let v = g.view else { return true }
            return CuentasDeGestos.zona(t.location(in: v).x, ancho: v.bounds.width) != r.lado
        }

        /// De lado, o hacia abajo.
        func gestureRecognizerShouldBegin(_ g: UIGestureRecognizer) -> Bool {
            guard g === arrastre, let v = g.view else { return true }
            let p = arrastre.velocity(in: v)
            aLoAncho = abs(p.x) > abs(p.y)
            return aLoAncho || p.y > 0
        }

        @objc private func unToque(_ g: UITapGestureRecognizer) {
            if let r = racha, r.hasta > Date(), let v = g.view,
               CuentasDeGestos.zona(g.location(in: v).x, ancho: v.bounds.width) == r.lado {
                saltar(r.lado)
            } else {
                alGesto?(.tocar)
            }
        }

        @objc private func dosToques(_ g: UITapGestureRecognizer) {
            guard let v = g.view else { return }
            let lado = CuentasDeGestos.zona(g.location(in: v).x, ancho: v.bounds.width)
            if lado == 0 { alGesto?(.tocar) } else { saltar(lado) }
        }

        private func saltar(_ lado: Int) {
            racha = (lado, Date().addingTimeInterval(0.65))
            alGesto?(.salto(lado))
        }

        @objc private func sostener(_ g: UILongPressGestureRecognizer) {
            switch g.state {
            case .began: alGesto?(.sostener(true))
            case .ended, .cancelled, .failed: alGesto?(.sostener(false))
            default: break
            }
        }

        @objc private func arrastrar(_ g: UIPanGestureRecognizer) {
            guard let v = g.view else { return }
            let t = g.translation(in: v)
            if aLoAncho {
                let parte = Double(t.x / max(v.bounds.width, 1))
                switch g.state {
                case .began, .changed: alGesto?(.arrastrar(parte, fin: false))
                case .ended: alGesto?(.arrastrar(parte, fin: true))
                default: alGesto?(.cancelar)
                }
            } else if g.state == .ended, t.y > 90 || g.velocity(in: v).y > 900 {
                alGesto?(.cerrar)
            }
        }
    }
}

/// **El audio a pantalla completa**: su icono, los gestos y la misma barra de
/// lo que suena de toda la app.
struct PantallaDeAudio: View {
    let archivo: String
    @ObservedObject private var r = ReproductorVoz.compartido
    /// Arrastrando: por donde iba al empezar y a donde se ira.
    @State private var inicio: Int64?
    @State private var destino: Int64?
    /// Lo que acaba de hacer un gesto («+20 s», «2×»).
    @State private var letrero: String?
    @State private var sumado: Int64 = 0
    @State private var turno = 0

    init(archivo: String) { self.archivo = archivo }

    var body: some View {
        ZStack {
            SuperficieDeGestos { hacer($0) }
                .ignoresSafeArea()
                .accessibilityLabel(r.sonando ? "Pausa" : "Escuchar")
                .accessibilityAddTraits(.isButton)
                .accessibilityAction { alternar() }
                .accessibilityAdjustableAction { d in
                    if d == .increment { r.adelante() } else { r.atras() }
                }
            VStack(spacing: 24) {
                IconoDeFormato(archivo: archivo, lado: 120)
                    .scaleEffect(r.sonando ? 1 : 0.92)
                    .animation(.spring(duration: 0.3), value: r.sonando)
                Text(rotulo)
                    .font(.system(size: 28, weight: .semibold, design: .rounded).monospacedDigit())
                    .foregroundStyle(.white)
                    // Siempre ocupa: la caratula no salta al salir.
                    .opacity(rotulo == " " ? 0 : 1)
            }
            .allowsHitTesting(false)
            VStack {
                Spacer(minLength: 0)
                BarraReproductor(conCerrar: false, destinoDeFuera: destino)
                    .frame(maxWidth: 520)
                    .padding(.horizontal, 12)
                    .padding(.bottom, 8)
            }
        }
        .onDisappear { r.deprisa(false) }
    }

    private var rotulo: String {
        if let destino, let inicio {
            return FormatoVoz.marca(ms: destino) + "   " + CuentasDeGestos.diferencia(ms: destino - inicio)
        }
        return letrero ?? " "
    }

    private func alternar() { if r.sonando { r.pausar() } else { r.seguir() } }

    private func hacer(_ g: GestoDeAudio) {
        switch g {
        case .tocar:
            alternar()
        case let .salto(lado):
            if letrero == nil || sumado.signum() != Int64(lado) { sumado = 0 }
            sumado += Int64(lado) * ReproductorVoz.saltoMs
            r.saltar(ms: Int64(lado) * ReproductorVoz.saltoMs)
            avisar(CuentasDeGestos.diferencia(ms: sumado))
        case let .arrastrar(parte, fin):
            let desde = inicio ?? r.posicionMs
            if inicio == nil { UISelectionFeedbackGenerator().selectionChanged() }
            inicio = desde
            let a = CuentasDeGestos.destino(inicioMs: desde, parte: parte, duracionMs: r.duracionMs)
            destino = a
            if fin {
                r.irA(ms: a)
                soltar()
            }
        case .cancelar:
            soltar()
        case let .sostener(si):
            r.deprisa(si)
            turno += 1
            letrero = si && r.sonando ? "2×" : nil
        case .cerrar:
            Navegacion.compartida.cerrarVisor()
        }
    }

    private func soltar() {
        inicio = nil
        destino = nil
    }

    /// El letrero, un momento.
    private func avisar(_ t: String) {
        letrero = t
        turno += 1
        let este = turno
        DispatchQueue.main.asyncAfter(deadline: .now() + 0.9) {
            MainActor.assumeIsolated { if turno == este { letrero = nil } }
        }
    }
}
