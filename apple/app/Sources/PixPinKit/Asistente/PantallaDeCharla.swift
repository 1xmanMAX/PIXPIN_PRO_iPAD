// **El modo conversacion, a pantalla completa** (el usuario, 1-ene-2027:
// «añade el modo conversación como en Claude»): una figura que se mueve con la
// voz, lo que se va diciendo en letra y tres botones. Lo hace
// `ConversacionEnVivo`; aqui solo se pinta.
//
// Se achica a la pildora con su boton, o sola si la IA abre algo (para verlo).
// Lo hablado queda escrito en el chat desde el que se empezo.

import SwiftUI

/// Lo fuerte que suena el microfono ahora (0 a 1). Lo pone el hilo del sonido y
/// lo lee la figura en cada fotograma.
final class NivelDeVoz: @unchecked Sendable {
    static let compartido = NivelDeVoz()
    private let cerrojo = NSLock()
    private var v = 0.0

    var ahora: Double { cerrojo.withLock { v } }

    func oir(_ pcm: [Int16]) {
        guard !pcm.isEmpty else { return }
        let suma = pcm.reduce(0.0) { $0 + Double($1) * Double($1) }
        let rms = (suma / Double(pcm.count)).squareRoot() / 32_768
        // De -50 dB (callado) a -15 (hablando cerca).
        let n = min(1, max(0, (20 * log10(max(rms, 1e-6)) + 50) / 35))
        cerrojo.withLock { v = n }
    }

    func callar() { cerrojo.withLock { v = 0 } }
}

struct PantallaDeCharla: View {
    @ObservedObject var c: ConversacionEnVivo
    let cerrar: () -> Void
    @ObservedObject private var nav = Navegacion.compartida

    private var ocupada: Bool { c.estado == .hablando || c.estado == .pensando }

    var body: some View {
        VStack(spacing: 0) {
            HStack {
                Spacer()
                boton("arrow.down.right.and.arrow.up.left", "Seguir hablando viendo la app", lado: 46) { c.grande = false }
            }
            Spacer(minLength: 12)
            FiguraDeCharla(estado: c.estado, oye: c.microfono)
                .frame(maxWidth: 300, maxHeight: 300)
                .contentShape(Circle())
                .onTapGesture { if ocupada { c.parar() } }
                .accessibilityLabel(ocupada ? "Parar la respuesta" : c.rotulo)
                .accessibilityAddTraits(.isButton)
            Text(c.rotulo)
                .font(.subheadline)
                .foregroundStyle(Paleta.v2.gris)
                .multilineTextAlignment(.center)
                .padding(.top, 10)
            Spacer(minLength: 12)
            subtitulos
            HStack(spacing: 44) {
                boton(c.microfono ? "mic" : "mic.slash", c.microfono ? "Apagar el micrófono" : "Encender el micrófono", lado: 64,
                      lleno: !c.microfono, c.alternarMicrofono)
                boton("xmark", "Terminar la conversación", lado: 64, cerrar)
            }
            .padding(.top, 20)
        }
        .padding(.horizontal, 20)
        .padding(.top, 8)
        .padding(.bottom, 18)
        .frame(maxWidth: .infinity, maxHeight: .infinity)
        .background(Paleta.v2.fondo.ignoresSafeArea())
        // Abrio un documento, un chat o una pantalla: que se vea.
        .onChange(of: nav.visor?.id) { _, v in if v != nil { c.grande = false } }
        .onChange(of: nav.seccion) { _, _ in c.grande = false }
        .onChange(of: nav.chatAbierto) { _, v in if v != nil { c.grande = false } }
    }

    /// Lo ultimo que se dijo y lo que contesta.
    private var subtitulos: some View {
        ScrollViewReader { lector in
            ScrollView {
                VStack(spacing: 10) {
                    if !c.dicho.isEmpty {
                        Text(c.dicho).font(.callout).foregroundStyle(Paleta.v2.gris)
                    }
                    if !c.contestado.isEmpty {
                        Text(FrasesParaDecir.limpia(c.contestado)).font(.title3).foregroundStyle(Paleta.v2.texto)
                    }
                    Color.clear.frame(height: 1).id("fin")
                }
                .multilineTextAlignment(.center)
                .frame(maxWidth: .infinity)
            }
            .defaultScrollAnchor(.bottom)
            .frame(maxWidth: 560)
            .frame(height: 190)
            .mask {
                LinearGradient(stops: [.init(color: .clear, location: 0), .init(color: .black, location: 0.16), .init(color: .black, location: 1)],
                               startPoint: .top, endPoint: .bottom)
            }
            .onChange(of: c.contestado) { _, _ in lector.scrollTo("fin", anchor: .bottom) }
        }
    }

    private func boton(_ icono: String, _ nombre: String, lado: CGFloat, lleno: Bool = false, _ accion: @escaping () -> Void) -> some View {
        Button(action: accion) {
            Image(systemName: icono)
                .font(.system(size: lado * 0.36, weight: .medium))
                .foregroundStyle(lleno ? Paleta.v2.fondo : Paleta.v2.texto)
                .frame(width: lado, height: lado)
                .background(lleno ? Paleta.v2.texto : Paleta.v2.caja, in: Circle())
                .contentShape(Circle())
        }
        .buttonStyle(.plain)
        .hoverEffect(.highlight)
        .accessibilityLabel(nombre)
    }
}

/// **La figura**: tres manchas que respiran; oyendo, se mueven con quien habla;
/// pensando, giran despacio; hablando, laten.
struct FiguraDeCharla: View {
    let estado: ConversacionEnVivo.Estado
    let oye: Bool
    @Environment(\.accessibilityReduceMotion) private var quieto
    @State private var suave = Suave()

    /// Lo de antes, para que no de saltos.
    private final class Suave { var fuerza = 0.0 }

    private func fuerza(_ t: Double) -> Double {
        switch estado {
        case .escuchando: oye ? 0.12 + 0.88 * NivelDeVoz.compartido.ahora : 0.04
        case .hablando: 0.42 + 0.34 * abs(sin(t * 5.1)) * abs(sin(t * 2.3 + 1)) + 0.12 * sin(t * 9.7)
        case .pensando: 0.2 + 0.08 * sin(t * 2.2)
        case .abriendo: 0.08
        }
    }

    /// Un contorno cerrado que ondula.
    private static func contorno(centro: CGPoint, radio: Double, fuerza: Double, t: Double, fase: Double) -> Path {
        let n = 72
        var p = Path()
        for i in 0 ... n {
            let a = Double(i) / Double(n) * 2 * .pi
            let onda = sin(a * 3 + t * 1.1 + fase) * 0.5 + sin(a * 5 - t * 1.7 + fase * 2) * 0.3 + sin(a * 2 + t * 0.7 - fase) * 0.4
            let r = radio * (1 + 0.16 * fuerza * onda)
            let q = CGPoint(x: centro.x + CGFloat(cos(a) * r), y: centro.y + CGFloat(sin(a) * r))
            if i == 0 { p.move(to: q) } else { p.addLine(to: q) }
        }
        p.closeSubpath()
        return p
    }

    var body: some View {
        TimelineView(.animation(minimumInterval: 1.0 / 30, paused: quieto)) { tl in
            Canvas { ctx, medida in
                let t = tl.date.timeIntervalSinceReferenceDate.truncatingRemainder(dividingBy: 10_000)
                suave.fuerza += (fuerza(t) - suave.fuerza) * 0.28
                let f = suave.fuerza
                let lado = Double(min(medida.width, medida.height))
                let centro = CGPoint(x: medida.width / 2, y: medida.height / 2)
                let base = lado * 0.29 * (1 + 0.22 * f)
                let color = estado == .escuchando && !oye ? Color.gray : Paleta.v2.azulLleno
                for (k, capa) in [(1.34, 0.14), (1.17, 0.26), (1.0, 1.0)].enumerated() {
                    let p = Self.contorno(centro: centro, radio: base * capa.0, fuerza: f + 0.1, t: t * (estado == .pensando ? 2 : 1), fase: Double(k) * 1.9)
                    ctx.fill(p, with: capa.1 < 1
                        ? .color(color.opacity(capa.1))
                        : .linearGradient(Gradient(colors: [color.opacity(0.72), color]),
                                          startPoint: CGPoint(x: centro.x - base, y: centro.y - base),
                                          endPoint: CGPoint(x: centro.x + base, y: centro.y + base)))
                }
            }
        }
        .aspectRatio(1, contentMode: .fit)
    }
}
