// **La barra de conversar** (el usuario, 1-ene-2027: «igual que Claude, una barra
// inferior como de chat que siempre está encima, vaya a donde vaya, y cuando
// quiera poder plegarla… botones independientes flotantes»). Arriba, la caja para
// escribirle (con «⋯» para lo demas); debajo, sueltos, callarla, el microfono y ✕.
// Plegada es un redondel que se arrastra, y la charla sigue.
//
// **Lo que contesta** va en su tarjeta, opaca, para que se lea encima de lo que
// sea; se queda mientras se sigue hablando, tambien plegada, y se esconde
// (el usuario, 2-ene-2027).
//
// Manos libres o **pulsando para hablar** (asi no se oye a si misma). En un chat
// ocupa el sitio de su caja de escribir (`CharlaALaVista`).
//
// La charla la lleva `ConversacionEnVivo`; aqui solo se pinta.

import PixPinCore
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

struct BarraDeCharla: View {
    @ObservedObject var c: ConversacionEnVivo
    @ObservedObject var a: AgenteGlobal
    let cerrar: () -> Void
    @State private var texto = ""
    @FocusState private var escribiendo: Bool
    @GestureState private var dedo = false

    private var ocupada: Bool { c.estado == .hablando || c.estado == .pensando }
    private var hayTexto: Bool { !texto.trimmingCharacters(in: .whitespacesAndNewlines).isEmpty }

    var body: some View {
        VStack(spacing: 14) {
            MensajeDeCharla(c: c, alto: 190, plegar: plegar)
            caja
            if !escribiendo { botones.transition(.opacity) }
        }
        .padding(.horizontal, 12)
        .padding(.bottom, escribiendo ? 8 : 4)
        .frame(maxWidth: 620)
        .frame(maxWidth: .infinity)
        .background { ResplandorDeCharla(estado: c.estado, oye: c.microfono) }
        .animation(.easeOut(duration: 0.2), value: escribiendo)
        .animation(.easeOut(duration: 0.2), value: ocupada)
    }

    private func plegar() {
        escribiendo = false
        withAnimation(.spring(duration: 0.3)) { c.plegada = true }
    }

    private func enviar() {
        guard hayTexto else { return }
        c.escribir(texto)
        texto = ""
    }

    private var caja: some View {
        HStack(alignment: .bottom, spacing: 2) {
            // Lo de menos uso, junto: la zona marcada sale en azul (tocarla la quita).
            if a.zona != nil {
                Button { a.tocarZona() } label: { redondel("checkmark.viewfinder", 38, letra: .white, fondo: Paleta.v2.azulLleno) }
                    .accessibilityLabel("Quitar la zona marcada")
            } else {
                MenuDeVoz(c: c, a: a) { redondel("ellipsis", 38, letra: Paleta.v2.texto, fondo: Paleta.v2.caja) }
            }
            TextField("Habla o escribe…", text: $texto, axis: .vertical)
                .textFieldStyle(.plain)
                .font(.system(size: 17))
                .foregroundStyle(Paleta.v2.texto)
                .lineLimit(1 ... 4)
                .focused($escribiendo)
                .submitLabel(.send)
                .onSubmit(enviar)
                .onChange(of: texto) { _, t in
                    // En una caja de varias lineas, Intro entra como un salto.
                    if t.hasSuffix("\n") { texto = String(t.dropLast()); enviar() }
                }
                .padding(.horizontal, 8)
                .frame(minHeight: 38)
            if hayTexto {
                Button(action: enviar) { redondel("arrow.up", 38, letra: Paleta.v2.fondo, fondo: Paleta.v2.texto) }
                    .accessibilityLabel("Enviar")
            } else if ocupada {
                Button(action: c.parar) { redondel("stop.fill", 38, letra: Paleta.v2.texto, fondo: Paleta.v2.caja) }
                    .accessibilityLabel("Parar la respuesta")
            } else if escribiendo {
                Button { escribiendo = false } label: { redondel("keyboard.chevron.compact.down", 38, letra: Paleta.v2.texto, fondo: Paleta.v2.caja) }
                    .accessibilityLabel("Esconder el teclado")
            }
        }
        .buttonStyle(.plain)
        .padding(7)
        .cristal(RoundedRectangle(cornerRadius: 26, style: .continuous))
    }

    /// Cada uno suelto, flotando: callarla, hablar y acabar.
    private var botones: some View {
        HStack(spacing: 0) {
            Button { c.conVoz.toggle() } label: { flotante(c.conVoz ? "speaker.wave.2" : "speaker.slash") }
                .accessibilityLabel(c.conVoz ? "Que conteste solo por escrito" : "Que conteste hablando")
            Spacer(minLength: 6)
            microfono
            Spacer(minLength: 6)
            Button(action: cerrar) { redondel("xmark", 50, letra: Paleta.v2.fondo, fondo: Paleta.v2.texto) }
                .accessibilityLabel("Terminar la conversación")
        }
        .buttonStyle(.plain)
        .padding(.horizontal, 26)
        .padding(.top, 2)
    }

    private func flotante(_ icono: String) -> some View {
        Image(systemName: icono)
            .font(.system(size: 20, weight: .medium))
            .foregroundStyle(Paleta.v2.texto)
            .contentTransition(.symbolEffect(.replace))
            .frame(width: 50, height: 50)
            .contentShape(Circle())
            .cristal(Circle(), interactivo: true)
    }

    /// El grande: enciende y apaga o, pulsando para hablar, se mantiene.
    @ViewBuilder private var microfono: some View {
        let azul = c.pulsado || (!c.pulsar && c.microfono && c.estado == .escuchando)
        let dibujo = Image(systemName: c.sinManos ? "arrow.up" : c.microfono || c.pulsar ? "mic" : "mic.slash")
            .font(.system(size: 29, weight: .medium))
            .foregroundStyle(azul ? Color.white : Paleta.v2.texto)
            .frame(width: 74, height: 74)
            .contentShape(Circle())
            .cristal(Circle(), interactivo: true, tinte: azul ? Paleta.v2.azulLleno : nil)
            .background { OndaDelMicrofono(oye: azul) }
            .scaleEffect(c.pulsado ? 1.1 : 1)
            .animation(.spring(duration: 0.2), value: c.pulsado)
        if c.pulsar {
            // Con `@GestureState`: vuelve solo aunque el sistema se lleve el dedo
            // (con `onEnded` se quedaba pulsado para siempre).
            dibujo
                .gesture(DragGesture(minimumDistance: 0).updating($dedo) { _, s, _ in s = true })
                .onChange(of: dedo) { _, si in if si { c.pulsarMicrofono() } else { c.soltarMicrofono() } }
                .accessibilityElement()
                .accessibilityAddTraits(.isButton)
                .accessibilityLabel(c.pulsado ? "Enviar" : "Hablar")
                .accessibilityAction { c.pulsarMicrofono(); c.soltarMicrofono() }
        } else {
            Button(action: c.alternarMicrofono) { dibujo }
                .accessibilityLabel(c.microfono ? "Apagar el micrófono" : "Encender el micrófono")
        }
    }

    private func redondel(_ icono: String, _ lado: CGFloat, letra: Color, fondo: Color) -> some View {
        Image(systemName: icono)
            .font(.system(size: lado * 0.4, weight: .medium))
            .foregroundStyle(letra)
            .frame(width: lado, height: lado)
            .background(fondo, in: Circle())
            .contentShape(Circle())
    }
}

/// Con que voz contesta, sin salir de la charla.
private struct MenuDeVoz<Rotulo: View>: View {
    @ObservedObject var c: ConversacionEnVivo
    let a: AgenteGlobal
    @ViewBuilder let rotulo: Rotulo
    @AppStorage(HablaDePokka.claveVoz) private var voz = "mujer"
    @ObservedObject private var pokka = HablaDePokka.compartida

    var body: some View {
        Menu {
            Button { a.tocarZona() } label: { Label("Enseñarle una zona", systemImage: "plus.viewfinder") }
            Picker("Cómo hablar", selection: $c.pulsar) {
                Label("Manos libres", systemImage: "waveform").tag(false)
                Label("Pulsar para hablar", systemImage: "hand.tap").tag(true)
            }
            if HablaDePokka.lista {
                Picker("Voz", selection: $voz) {
                    Text("Mujer").tag("mujer")
                    Text("Hombre").tag("hombre")
                    ForEach(pokka.copiadas) { v in Text(v.nombre).tag(v.id) }
                }
            }
            Button {
                ConversacionEnVivo.compartida.plegada = true
                Navegacion.compartida.cerrarVisor()
                Navegacion.compartida.seccion = .ajustes
            } label: { Label("Más ajustes…", systemImage: "gearshape") }
        } label: { rotulo }
            .accessibilityLabel("Más opciones")
    }
}

/// El aro del microfono, que crece con quien habla.
private struct OndaDelMicrofono: View {
    let oye: Bool
    @Environment(\.accessibilityReduceMotion) private var quieto

    var body: some View {
        TimelineView(.animation(minimumInterval: 1.0 / 30, paused: quieto || !oye)) { _ in
            let n = oye ? NivelDeVoz.compartido.ahora : 0
            Circle().fill(Paleta.v2.azulLleno.opacity(0.28 * n)).scaleEffect(1 + 0.45 * n)
                .animation(.linear(duration: 0.08), value: n)
        }
        .allowsHitTesting(false)
    }
}

/// **La luz de detras**: lo que pasa por debajo se desenfoca y sube un
/// resplandor que late con la voz.
private struct ResplandorDeCharla: View {
    let estado: ConversacionEnVivo.Estado
    let oye: Bool
    @Environment(\.accessibilityReduceMotion) private var quieto

    private func luz(_ t: Double) -> Double {
        switch estado {
        case .escuchando: oye ? 0.3 + 0.4 * NivelDeVoz.compartido.ahora : 0.1
        case .hablando: 0.5 + 0.16 * sin(t * 4.3) * sin(t * 1.9)
        case .pensando: 0.34 + 0.12 * sin(t * 2.4)
        case .abriendo: 0.2
        }
    }

    var body: some View {
        ZStack {
            FundidoDelBorde(borde: .bottom, papel: Paleta.v2.fondo, asoma: 40)
            TimelineView(.animation(minimumInterval: 1.0 / 20, paused: quieto)) { tl in
                let l = luz(tl.date.timeIntervalSinceReferenceDate.truncatingRemainder(dividingBy: 10_000))
                LinearGradient(stops: [.init(color: Paleta.v2.azulLleno.opacity(l), location: 0),
                                       .init(color: Paleta.v2.azulLleno.opacity(l * 0.45), location: 0.4),
                                       .init(color: Paleta.v2.azulLleno.opacity(0), location: 1)],
                               startPoint: .bottom, endPoint: .top)
            }
            .ignoresSafeArea()
        }
        .allowsHitTesting(false)
        .accessibilityHidden(true)
    }
}

/// **Plegada**: un redondel que se arrastra donde no moleste; al tocarlo, la
/// barra otra vez.
struct RedondelDeCharla: View {
    @ObservedObject var c: ConversacionEnVivo
    @GestureState private var arrastre = CGSize.zero
    @Environment(\.accessibilityReduceMotion) private var quieto

    var body: some View {
        Image(systemName: c.pulsar ? "mic" : !c.microfono ? "mic.slash" : c.estado == .pensando ? "sparkles" : "waveform")
            .font(.system(size: 22, weight: .semibold))
            .foregroundStyle(.white)
            .symbolEffect(.variableColor.iterative, isActive: !quieto && c.microfono && !c.pulsar)
            .frame(width: 58, height: 58)
            .background(c.microfono ? Paleta.v2.azulLleno : Color.gray, in: Circle())
            .background { OndaDelMicrofono(oye: c.microfono && c.estado == .escuchando) }
            .shadow(color: .black.opacity(0.25), radius: 10, y: 4)
            .contentShape(Circle())
            .onTapGesture { withAnimation(.spring(duration: 0.3)) { c.plegada = false } }
            // Antes de moverlo: asi sus toques van donde esta, no donde nacio.
            .seQuedaLosToques()
            .offset(x: c.sitio.width + arrastre.width, y: c.sitio.height + arrastre.height)
            .gesture(DragGesture(minimumDistance: 6, coordinateSpace: .global)
                .updating($arrastre) { v, s, _ in s = v.translation }
                .onEnded { v in
                    // Nace abajo a la derecha: sin salirse de la pantalla.
                    let m = ArribaUIKit.ventana()?.bounds.size ?? CGSize(width: 375, height: 667)
                    c.sitio = CGSize(width: min(0, max(90 - m.width, c.sitio.width + v.translation.width)),
                                     height: min(60, max(240 - m.height, c.sitio.height + v.translation.height)))
                })
            .accessibilityLabel("Abrir la conversación. \(c.rotulo)")
            .accessibilityAddTraits(.isButton)
    }
}

/// **La tarjeta de lo que se dice**: como va, lo ultimo que dijiste y lo que
/// contesta. Opaca: se lee encima de cualquier cosa. El ojo la esconde.
struct MensajeDeCharla: View {
    @ObservedObject var c: ConversacionEnVivo
    /// Lo que crece antes de deslizarse.
    let alto: CGFloat
    /// Plegar la barra (`nil`, ya lo esta).
    var plegar: (() -> Void)?

    private var respuesta: String { FrasesParaDecir.limpia(c.contestado) }
    private var hay: Bool { c.verMensaje && !(c.dicho.isEmpty && respuesta.isEmpty) }

    var body: some View {
        VStack(alignment: .leading, spacing: 8) {
            HStack(spacing: 4) {
                Text(c.rotulo).font(.footnote.weight(.medium)).foregroundStyle(Paleta.v2.gris).lineLimit(1).minimumScaleFactor(0.8)
                Spacer(minLength: 8)
                boton(c.verMensaje ? "eye" : "eye.slash", c.verMensaje ? "Esconder los mensajes" : "Ver los mensajes") {
                    withAnimation(.easeOut(duration: 0.2)) { c.verMensaje.toggle() }
                }
                if let plegar { boton("chevron.down", "Plegar la conversación", plegar) }
            }
            .frame(height: 30)
            if hay {
                ScrollViewReader { lector in
                    ScrollView {
                        VStack(alignment: .leading, spacing: 6) {
                            if !c.dicho.isEmpty {
                                Text(c.dicho).font(.footnote).foregroundStyle(Paleta.v2.gris)
                            }
                            if !respuesta.isEmpty {
                                Text(respuesta).font(.callout).foregroundStyle(Paleta.v2.texto)
                                    .opacity(c.deAntes ? 0.55 : 1)
                                    .textSelection(.enabled)
                            }
                            Color.clear.frame(height: 1).id("final")
                        }
                        .frame(maxWidth: .infinity, alignment: .leading)
                    }
                    .scrollBounceBehavior(.basedOnSize)
                    .frame(maxHeight: alto)
                    .fixedSize(horizontal: false, vertical: true)
                    .onChange(of: c.contestado) { _, _ in lector.scrollTo("final", anchor: .bottom) }
                }
            }
        }
        .padding(.leading, 16)
        .padding(.trailing, 8)
        .padding(.top, 6)
        .padding(.bottom, hay ? 13 : 6)
        .background(Paleta.v2.tarjeta, in: RoundedRectangle(cornerRadius: 22, style: .continuous))
        .overlay { RoundedRectangle(cornerRadius: 22, style: .continuous).strokeBorder(Color.primary.opacity(0.1), lineWidth: 0.5) }
        .shadow(color: .black.opacity(0.18), radius: 14, y: 5)
    }

    private func boton(_ icono: String, _ nombre: String, _ hacer: @escaping () -> Void) -> some View {
        Button(action: hacer) {
            Image(systemName: icono).font(.system(size: 15, weight: .medium)).foregroundStyle(Paleta.v2.gris)
                .frame(width: 38, height: 30).contentShape(Rectangle())
        }
        .buttonStyle(.plain)
        .accessibilityLabel(nombre)
    }
}

/// **Plegada**: el redondel y, a su lado, lo que contesta, para seguir leyendo
/// en cualquier pantalla. La tarjeta se sube o se baja arrastrandola.
struct PlegadaConMensaje: View {
    @ObservedObject var c: ConversacionEnVivo
    @GestureState private var arrastre: CGFloat = 0

    var body: some View {
        ZStack(alignment: .bottomTrailing) {
            if c.verMensaje, !(c.contestado.isEmpty && c.dicho.isEmpty) {
                MensajeDeCharla(c: c, alto: 120)
                    .frame(maxWidth: 420)
                    .seQuedaLosToques()
                    .offset(y: c.sitioDelMensaje.height + arrastre)
                    .gesture(DragGesture(minimumDistance: 12, coordinateSpace: .global)
                        .updating($arrastre) { v, s, _ in s = v.translation.height }
                        .onEnded { v in
                            let m = ArribaUIKit.ventana()?.bounds.height ?? 667
                            c.sitioDelMensaje.height = min(60, max(330 - m, c.sitioDelMensaje.height + v.translation.height))
                        })
                    .padding(.leading, 12)
                    .padding(.trailing, 12)
                    .padding(.bottom, 142)
                    .transition(.opacity)
            }
            RedondelDeCharla(c: c)
                .padding(.trailing, 20)
                .padding(.bottom, 70)
        }
        .frame(maxWidth: .infinity, maxHeight: .infinity, alignment: .bottomTrailing)
    }
}
