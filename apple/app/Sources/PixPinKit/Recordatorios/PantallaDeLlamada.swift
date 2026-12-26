// **La pantalla de llamada, como la del iPhone** (el usuario, 24-dic): a
// pantalla completa, con el nombre grande arriba sobre un fondo de color.
//
// - **Sonando**: abajo «desliza para contestar», y encima «Recordarme»
//   (volver a llamar mas tarde) y «Rechazar».
// - **Contestada**: el reloj sobre el nombre y los botones redondos en la
//   rejilla de siempre, con el rojo de colgar en medio.
//
// Teclado: Intro contesta, Esc cuelga.

import PixPinCore
import SwiftUI
import UIKit

struct VistaLlamada: View {
    @ObservedObject var m: ModeloLlamada

    var body: some View {
        ZStack {
            FondoDeLlamada(semilla: m.nombre).ignoresSafeArea()
            VStack(spacing: 0) {
                quien.padding(.top, conAlgoEnMedio ? 14 : 34)
                Spacer(minLength: 10)
                if m.fase == .contestada {
                    if let v = m.video {
                        CapaDeVideo(reproductor: v)
                            .frame(width: m.conTexto ? 150 : 250, height: m.conTexto ? 150 : 250)
                            .clipShape(m.forma.forma)
                            .overlay { m.forma.forma.stroke(.white.opacity(0.5), lineWidth: 3) }
                            .onTapGesture { m.repetir() }
                            .accessibilityLabel("Mensaje de vídeo")
                    }
                    if m.conTexto { escrito }
                    Spacer(minLength: 10)
                }
                if let ia = m.ia { EstadoDeLaIa(c: ia, texto: .white).padding(.bottom, 26) }
                if let dicho = m.dicho {
                    Text(dicho).font(.title3.weight(.medium)).multilineTextAlignment(.center).padding(.bottom, 90)
                        .transition(.opacity)
                } else if m.fase == .sonando {
                    entrante.transition(.opacity)
                } else {
                    enCurso.transition(.opacity)
                }
            }
            .padding(.horizontal, 30)
            .padding(.bottom, 26)
            .frame(maxWidth: 440)
        }
        .foregroundStyle(.white)
        .environment(\.colorScheme, .dark)
        .animation(.smooth(duration: 0.35), value: m.fase)
        .animation(.smooth(duration: 0.25), value: m.dicho)
        .accessibilityElement(children: .contain)
    }

    private var conAlgoEnMedio: Bool { m.fase == .contestada && (m.video != nil || m.conTexto) }

    /// Lo que dice, por escrito.
    private var escrito: some View {
        ScrollView {
            Group {
                if m.transcribiendo {
                    HStack(spacing: 10) {
                        ProgressView().tint(.white)
                        Text("Pasando a texto…")
                    }
                } else {
                    Text(m.transcripcion)
                }
            }
            .font(.system(size: 18))
            .frame(maxWidth: .infinity, alignment: .leading)
            .padding(16)
        }
        .scrollBounceBehavior(.basedOnSize)
        .frame(maxHeight: 220)
        .fixedSize(horizontal: false, vertical: true)
        .background(.black.opacity(0.22), in: RoundedRectangle(cornerRadius: 20, style: .continuous))
        .padding(.top, 10)
        .transition(.opacity)
    }

    // MARK: Quien llama

    private var quien: some View {
        VStack(spacing: 6) {
            Group {
                if m.fase == .contestada {
                    TimelineView(.periodic(from: m.desde, by: 1)) { c in
                        Text(FormatoVoz.marca(ms: Int64(max(0, c.date.timeIntervalSince(m.desde)) * 1000)))
                    }
                    .monospacedDigit()
                } else {
                    Text(m.tarea != nil ? "PinDesk · Tarea" : m.esDelHorario ? "PinDesk · Clase" : "PinDesk")
                }
            }
            .font(.system(size: 19, weight: .medium))
            .opacity(0.75)
            Text(m.nombre)
                .font(.system(size: conAlgoEnMedio ? 26 : 40, weight: .semibold))
                .lineLimit(conAlgoEnMedio ? 2 : 3)
                .minimumScaleFactor(0.55)
                .multilineTextAlignment(.center)
            if !m.detalle.isEmpty {
                Text(m.detalle).font(.system(size: 17)).opacity(0.75).multilineTextAlignment(.center)
            }
        }
        .shadow(color: .black.opacity(0.2), radius: 8, y: 2)
    }

    // MARK: Sonando

    private var entrante: some View {
        VStack(spacing: 34) {
            HStack {
                masTarde { chico("alarm.fill", "Recordarme") }
                Spacer()
                Button { m.colgar() } label: { chico("xmark", "Rechazar") }
                    .buttonStyle(.plain)
                    .keyboardShortcut(.cancelAction)
            }
            .padding(.horizontal, 14)
            DeslizarParaContestar { m.contestar() }
        }
        .background {
            Button("") { m.contestar() }.keyboardShortcut(.defaultAction).opacity(0).accessibilityHidden(true)
        }
    }

    private func chico(_ icono: String, _ rotulo: String) -> some View {
        VStack(spacing: 7) {
            Image(systemName: icono).font(.system(size: 21, weight: .medium)).frame(width: 52, height: 52)
                .background(.white.opacity(0.18), in: Circle())
            Text(rotulo).font(.system(size: 14))
        }
        .contentShape(Rectangle())
    }

    /// «Volver a llamar en…».
    private func masTarde<E: View>(@ViewBuilder _ etiqueta: () -> E) -> some View {
        Menu {
            Section("Volver a llamar en") {
                ForEach(Llamada.volverEn, id: \.self) { min in
                    Button(Llamada.rotulo(deVolver: min)) { m.volver(en: min) }
                }
            }
        } label: { etiqueta() }
            .buttonStyle(.plain)
    }

    // MARK: En curso

    private var enCurso: some View {
        Grid(horizontalSpacing: 0, verticalSpacing: 18) {
            GridRow {
                redondo("speaker.wave.3.fill", "Altavoz", encendido: m.altavoz) { m.cambiarAltavoz() }
                // Al acabar el recado se enciende: la llamada sigue ahi.
                redondo("arrow.counterclockwise", "Repetir", encendido: m.acabado) { m.repetir() }
                    .disabled(m.ia != nil).opacity(m.ia == nil ? 1 : 0.4)
                redondo("captions.bubble.fill", "Texto", encendido: m.conTexto) { withAnimation(.smooth(duration: 0.25)) { m.verTexto() } }
            }
            GridRow {
                masTarde { Redondo(icono: "alarm.fill", rotulo: "Más tarde") }.frame(maxWidth: .infinity)
                if m.tarea != nil {
                    redondo("checkmark", "Hecha") { m.hecha() }
                } else if Disponible.puede(Disponible.asistente) {
                    redondo("sparkles", "Hablar", encendido: m.ia != nil) { m.hablarConLaIa() }
                } else {
                    hueco
                }
                if m.esDelHorario {
                    hueco
                } else {
                    redondo("bubble.left.fill", "Ver") { m.ver() }
                }
            }
            GridRow {
                hueco
                redondo("phone.down.fill", "Colgar", fondo: .red) { m.colgar() }
                    .keyboardShortcut(.cancelAction)
                hueco
            }
        }
        .padding(.bottom, 14)
    }

    private var hueco: some View { Color.clear.frame(maxWidth: .infinity, maxHeight: 1) }

    private func redondo(_ icono: String, _ rotulo: String, encendido: Bool = false, fondo: Color? = nil,
                         _ accion: @escaping () -> Void) -> some View {
        Button(action: accion) { Redondo(icono: icono, rotulo: rotulo, encendido: encendido, fondo: fondo) }
            .buttonStyle(.plain)
            .frame(maxWidth: .infinity)
            .accessibilityAddTraits(encendido ? .isSelected : [])
    }
}

/// Un boton redondo de la llamada, con su rotulo debajo.
private struct Redondo: View {
    let icono: String
    let rotulo: String
    var encendido = false
    var fondo: Color?
    /// Tres filas: en un iPhone bajo, mas pequenos.
    @ScaledMetric private var base: CGFloat = 68
    private var lado: CGFloat { (ArribaUIKit.ventana()?.bounds.height ?? 800) < 750 ? 58 : min(base, 76) }

    var body: some View {
        VStack(spacing: 6) {
            Image(systemName: icono)
                .font(.system(size: 26, weight: .medium))
                .foregroundStyle(encendido ? Color.black : Color.white)
                .frame(width: lado, height: lado)
                .background(encendido ? Color.white : fondo ?? Color.white.opacity(0.18), in: Circle())
            Text(rotulo).font(.system(size: 14)).lineLimit(1)
        }
        .contentShape(Rectangle())
    }
}

/// **«Desliza para contestar»**: el boton blanco se arrastra por la pista;
/// pasado casi todo, contesta; si no, vuelve.
struct DeslizarParaContestar: View {
    let contestar: () -> Void
    @State private var x: CGFloat = 0
    @State private var hecho = false
    private let alto: CGFloat = 78
    private let bola: CGFloat = 68

    /// Si soltarlo en `x` (o con ese impulso) contesta.
    static func contesta(_ x: CGFloat, impulso: CGFloat, recorrido: CGFloat) -> Bool {
        recorrido > 0 && (x >= recorrido * 0.75 || (x > recorrido * 0.3 && impulso >= recorrido * 1.2))
    }

    var body: some View {
        GeometryReader { g in
            let recorrido = max(1, g.size.width - alto)
            ZStack(alignment: .leading) {
                Capsule().fill(.white.opacity(0.2))
                LetreroQueBrilla(texto: "desliza para contestar")
                    .frame(maxWidth: .infinity)
                    .padding(.leading, bola)
                    .opacity(Double(1 - min(1, x / (recorrido * 0.45))))
                Image(systemName: "phone.fill")
                    .font(.system(size: 29))
                    .foregroundStyle(.green)
                    .frame(width: bola, height: bola)
                    .background(.white, in: Circle())
                    .padding(.leading, (alto - bola) / 2)
                    .offset(x: x)
                    .gesture(
                        DragGesture(minimumDistance: 0)
                            .onChanged { d in
                                guard !hecho else { return }
                                x = min(recorrido, max(0, d.translation.width))
                            }
                            .onEnded { d in
                                guard !hecho else { return }
                                if Self.contesta(x, impulso: d.predictedEndTranslation.width, recorrido: recorrido) {
                                    hecho = true
                                    withAnimation(.easeOut(duration: 0.12)) { x = recorrido }
                                    UIImpactFeedbackGenerator(style: .medium).impactOccurred()
                                    contestar()
                                } else {
                                    withAnimation(.spring(duration: 0.35, bounce: 0.3)) { x = 0 }
                                }
                            })
            }
        }
        .frame(height: alto)
        .accessibilityElement()
        .accessibilityLabel("Contestar")
        .accessibilityAddTraits(.isButton)
        .accessibilityAction { contestar() }
    }
}

/// El letrero con el brillo que lo recorre.
private struct LetreroQueBrilla: View {
    let texto: String
    @Environment(\.accessibilityReduceMotion) private var quieto

    var body: some View {
        let letras = Text(texto).font(.system(size: 21)).lineLimit(1).minimumScaleFactor(0.7)
        letras.opacity(0.5).overlay {
            TimelineView(.animation(minimumInterval: 1 / 30, paused: quieto)) { c in
                let t = c.date.timeIntervalSinceReferenceDate.truncatingRemainder(dividingBy: 2.4) / 2.4
                let en = CGFloat(t) * 1.6 - 0.3
                LinearGradient(colors: [.clear, .white, .clear],
                               startPoint: UnitPoint(x: en - 0.25, y: 0.5), endPoint: UnitPoint(x: en + 0.25, y: 0.5))
            }
            .mask { letras }
        }
        .allowsHitTesting(false)
    }
}

/// El fondo: manchas de color que se mueven despacio; el color sale del
/// nombre, asi cada uno llama siempre con el suyo.
private struct FondoDeLlamada: View {
    let semilla: String
    @Environment(\.accessibilityReduceMotion) private var quieto

    private var tono: Double {
        Double(semilla.unicodeScalars.reduce(UInt32(7)) { ($0 &* 31 &+ $1.value) % 360 }) / 360
    }

    private func color(_ mas: Double, _ s: Double, _ b: Double) -> Color {
        Color(hue: (tono + mas).truncatingRemainder(dividingBy: 1), saturation: s, brightness: b)
    }

    var body: some View {
        let colores: [Color] = [
            color(0, 0.6, 0.62), color(0.06, 0.55, 0.7), color(0.12, 0.6, 0.55),
            color(0.96, 0.65, 0.42), color(0.02, 0.6, 0.5), color(0.1, 0.65, 0.38),
            color(0, 0.7, 0.16), color(0.05, 0.7, 0.2), color(0.1, 0.7, 0.14),
        ]
        TimelineView(.animation(minimumInterval: 1 / 20, paused: quieto)) { c in
            let t = c.date.timeIntervalSinceReferenceDate
            let a = Float(sin(t * 0.5)) * 0.14, b = Float(cos(t * 0.37)) * 0.12
            let puntos: [SIMD2<Float>] = [
                [0, 0], [0.5 + b, 0], [1, 0],
                [0, 0.5 - b], [0.5 + a, 0.5 + b], [1, 0.5 + a],
                [0, 1], [0.5 - a, 1], [1, 1],
            ]
            MeshGradient(width: 3, height: 3, points: puntos, colors: colores)
        }
        .overlay(Color.black.opacity(0.12))
    }
}

extension Llamada {
    /// Para la guia: la llamada que suena, con lo que dice a la vista.
    @MainActor static func ensenarElTexto() { modelos.values.forEach { $0.conTexto = true } }

    /// Las capturas de la CI (`-PixPinModo llamada` y `en-llamada`).
    @MainActor
    static func paraLasCapturas(nucleo: Nucleo) {
        guard let modo = UserDefaults.standard.string(forKey: "PixPinModo"), ["llamada", "en-llamada"].contains(modo) else { return }
        sonar(LlamadaSecreta(audio: "", nombre: "Hacer la tesis", chat: "captura", mensaje: "captura"), nucleo: nucleo,
              detalle: "En Universidad", texto: "Te recuerdo: hacer la tesis. Quedaste en terminar hoy el capítulo tres y mandarlo.",
              tarea: TareaRecordada(lista: "captura", indice: 0), contestada: modo == "en-llamada")
    }
}
