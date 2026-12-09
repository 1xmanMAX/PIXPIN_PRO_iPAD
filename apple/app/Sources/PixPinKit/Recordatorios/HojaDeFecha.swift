// **La hoja de elegir día y hora** (Windows fee52fc5, Android 0.242
// `ui/fecha`): los atajos («En 15 min», «Esta tarde», «Mañana a las 9»…),
// el calendario del mes desde el primer día de la semana del idioma, las
// horas frecuentes que aún sirven, las dos ruedas (horas y minutos de cinco
// en cinco) y el resumen que se lee en vivo («Mañana, dom 22, a las 9:00»).
// Lo decide el núcleo (`pindesk_ui::fecha_y_hora`); aquí solo se pinta.
//
// Sale en «Recordarme → Elegir día y hora…» del chat y en las tareas. Teclas
// como Windows: flechas mueven el día, Re Pág / Av Pág el mes, Intro elige y
// Esc cierra.
//
// En el iPad y el iPhone (Mac a7c7e79) sale en una hoja encima de lo que se
// vea; las teclas valen con teclado.

import PixPinCore
import SwiftUI

@MainActor
enum HojaDeFecha {

    /// Lo local de ahora en milisegundos (la hora que piensa el usuario).
    static func ahoraLocal() -> Int64 { local(Date()) }

    static func local(_ d: Date) -> Int64 {
        Int64((d.timeIntervalSince1970 + Double(TimeZone.current.secondsFromGMT(for: d))) * 1000)
    }

    static func fecha(_ ms: Int64) -> Date {
        let aprox = Date(timeIntervalSince1970: Double(ms) / 1000)
        return aprox.addingTimeInterval(-Double(TimeZone.current.secondsFromGMT(for: aprox)))
    }

    /// **Pide un momento** con la hoja: `titulo`, la pregunta («¿Cuándo te lo
    /// recuerdo?»); `alElegir`, con la fecha elegida (no se llama si se cierra).
    static func pedir(titulo: String = Lengua.t("fecha-titulo"), inicial: Date? = nil,
                      alElegir: @escaping (Date) -> Void) {
        _ = ArribaUIKit.presentar(estilo: .formSheet, tamano: CGSize(width: 420, height: 600)) { cerrar in
            VistaHojaDeFecha(titulo: titulo, inicial: inicial.map(local), alListo: { ms in
                cerrar()
                alElegir(fecha(ms))
            }, alCerrar: cerrar)
        }
    }
}

struct VistaHojaDeFecha: View {
    let titulo: String
    let inicial: Int64?
    let alListo: (Int64) -> Void
    let alCerrar: () -> Void

    @State private var momento: Int64 = 0
    @State private var anio: Int32 = 0
    @State private var mes: UInt32 = 0
    @State private var vista: VistaDeLaHoja?
    @State private var aviso: String?
    /// Lo escrito en la caja («10 min», «mañana a las 9»; Windows 72a39366).
    @State private var escrito = ""

    private func rehacer() {
        let v = vistaDeLaHojaDeFecha(momento: momento, anio: anio, mes: mes, ahora: HojaDeFecha.ahoraLocal(), textos: Lengua.catalogo)
        vista = v
        anio = v.anio
        mes = v.mes
    }

    private func poner(_ ms: Int64) {
        // Elegir con el raton deja lo escrito: el resumen dice lo pulsado.
        escrito = ""
        momento = ms
        anio = 0
        mes = 0
        aviso = nil
        rehacer()
    }

    private func cambiarMes(_ delta: Int) {
        guard let v = vista else { return }
        if delta < 0, !v.hayMesAnterior { return }
        var m = Int(v.mes) + delta, a = Int(v.anio)
        if m < 1 { m = 12; a -= 1 }
        if m > 12 { m = 1; a += 1 }
        anio = Int32(a)
        mes = UInt32(m)
        rehacer()
    }

    private func listo() {
        guard let v = vista else { return }
        if v.vale { alListo(momento) } else { aviso = Lengua.t("fecha-ya-paso") }
    }

    var body: some View {
        VStack(alignment: .leading, spacing: 12) {
            Text(titulo).font(.title3.bold())
            if let v = vista {
                // Los atajos.
                ScrollView(.horizontal, showsIndicators: false) {
                    HStack(spacing: 6) {
                        ForEach(v.atajos, id: \.titulo) { a in
                            Button(a.titulo) { poner(a.momento) }
                                .buttonStyle(.bordered).controlSize(.small)
                        }
                    }
                }
                // Lo escrito: se lee en el resumen al momento e Intro acepta.
                TextField(Lengua.t("fecha-escribir-pista"), text: $escrito)
                    .textFieldStyle(.roundedBorder)
                    .onChange(of: escrito) { _, t in
                        let limpio = t.trimmingCharacters(in: .whitespaces)
                        guard !limpio.isEmpty else { aviso = nil; return }
                        if let ms = fechaEscrita(texto: limpio, ahora: HojaDeFecha.ahoraLocal()) {
                            let antes = escrito
                            poner(ms)
                            escrito = antes
                        } else {
                            aviso = Lengua.t("fecha-escrito-no")
                        }
                    }
                    .onSubmit { listo() }
                // El calendario.
                HStack {
                    Button { cambiarMes(-1) } label: { Image(systemName: "chevron.left") }
                        .buttonStyle(.borderless).disabled(!v.hayMesAnterior)
                        .help(Lengua.t("fecha-mes-anterior"))
                    Spacer()
                    Text(v.tituloDelMes).font(.headline)
                    Spacer()
                    Button { cambiarMes(1) } label: { Image(systemName: "chevron.right") }
                        .buttonStyle(.borderless).help(Lengua.t("fecha-mes-siguiente"))
                }
                Grid(horizontalSpacing: 4, verticalSpacing: 4) {
                    GridRow {
                        ForEach(Array(v.diasDeLaSemana.enumerated()), id: \.offset) { _, d in
                            Text(d).font(.caption).foregroundStyle(.secondary).frame(width: 44)
                        }
                    }
                    ForEach(Array(v.semanas.enumerated()), id: \.offset) { _, s in
                        GridRow {
                            ForEach(Array(s.dias.enumerated()), id: \.offset) { _, d in
                                if let d {
                                    Button { poner(fechaConDia(momento: momento, dia: d.dia)) } label: {
                                        Text("\(d.numero)")
                                            .font(.body.monospacedDigit().weight(d.hoy ? .bold : .regular))
                                            .frame(width: 40, height: 32)
                                            .background(d.elegido ? Color.accentColor : Color.clear, in: Circle())
                                            .overlay(Circle().strokeBorder(d.hoy && !d.elegido ? Color.accentColor : .clear, lineWidth: 1))
                                            .foregroundStyle(d.elegido ? Color.white : (d.elegible ? Color.primary : Color.secondary.opacity(0.5)))
                                            .contentShape(Circle())
                                    }
                                    .buttonStyle(.plain)
                                    .disabled(!d.elegible)
                                } else {
                                    Color.clear.frame(width: 40, height: 32)
                                }
                            }
                        }
                    }
                }
                // La hora: las frecuentes y las dos ruedas.
                Text(Lengua.t("fecha-hora-titulo")).font(.caption).foregroundStyle(.secondary)
                HStack(spacing: 6) {
                    ForEach(v.horas, id: \.self) { h in
                        Button("\(h):00") { poner(fechaConHora(momento: momento, hora: h, minuto: 0)) }
                            .buttonStyle(.bordered).controlSize(.small)
                            .tint(v.hora == h && v.minuto == 0 ? Color.accentColor : nil)
                    }
                }
                HStack(spacing: 4) {
                    Picker(Lengua.t("fecha-rueda-horas"), selection: Binding(
                        get: { v.hora }, set: { poner(fechaConHora(momento: momento, hora: $0, minuto: v.minuto)) })) {
                        ForEach(0 ..< 24, id: \.self) { h in Text(String(format: "%02d", h)).tag(UInt32(h)) }
                    }
                    .labelsHidden().frame(width: 70)
                    Text(":").font(.title3)
                    Picker(Lengua.t("fecha-rueda-minutos"), selection: Binding(
                        get: { v.minuto }, set: { poner(fechaConHora(momento: momento, hora: v.hora, minuto: $0)) })) {
                        // De cinco en cinco, y el suelto de un atajo («En 15 min»).
                        let minutos = Set(stride(from: 0, to: 60, by: 5).map(UInt32.init)).union([v.minuto]).sorted()
                        ForEach(minutos, id: \.self) { m in Text(String(format: "%02d", m)).tag(m) }
                    }
                    .labelsHidden().frame(width: 70)
                    Spacer()
                }
                Divider()
                Text(v.resumen).font(.headline).foregroundStyle(v.vale ? Color.primary : Color.red)
                if let aviso { Text(aviso).font(.caption).foregroundStyle(.red) }
                HStack {
                    Button(Lengua.t("levantamiento-cancelar"), role: .cancel) { alCerrar() }
                        .keyboardShortcut(.cancelAction)
                    Spacer()
                    Button(Lengua.t("fecha-listo")) { listo() }
                        .keyboardShortcut(.defaultAction)
                        .disabled(!v.vale)
                }
            }
        }
        .padding(18)
        // A lo sumo 420 (en el movil, la hoja es mas estrecha).
        .frame(maxWidth: 420)
        .onAppear {
            momento = fechaInicio(inicial: inicial, ahora: HojaDeFecha.ahoraLocal())
            rehacer()
        }
        .onKeyPress(.leftArrow) { poner(momento - 86_400_000); return .handled }
        .onKeyPress(.rightArrow) { poner(momento + 86_400_000); return .handled }
        .onKeyPress(.upArrow) { poner(momento - 7 * 86_400_000); return .handled }
        .onKeyPress(.downArrow) { poner(momento + 7 * 86_400_000); return .handled }
        .onKeyPress(.pageUp) { cambiarMes(-1); return .handled }
        .onKeyPress(.pageDown) { cambiarMes(1); return .handled }
    }
}
