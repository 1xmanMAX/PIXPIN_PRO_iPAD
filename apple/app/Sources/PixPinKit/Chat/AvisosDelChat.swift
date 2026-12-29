// **Un recordatorio o una llamada desde el chat** (el usuario, 26-dic-2026):
// se escribe, se mantiene pulsado enviar y sale el arco (como en Telegram);
// en la burbuja queda como un widget de color: verde la llamada, naranja el
// recordatorio, con su hora y lo que falta.
//
// La hora va en el mensaje (`recuerdaEn`, que viaja a los demas aparatos); que
// sea una llamada, solo aqui, como en las tareas. Al sonar, el cuaderno pierde
// la hora: la que tuvo se apunta para seguir ensenandola como ya pasada.

import PixPinCore
import SwiftUI
import UIKit
import UserNotifications

/// El aviso de un mensaje, puesto o ya pasado.
struct HoraDelMensaje: Equatable {
    var cuando: Date
    var llamada: Bool

    var color: [Color] {
        llamada ? [Color(hex: 0x15803D), Color(hex: 0x27A857)] : [Color(hex: 0xD9480F), Color(hex: 0xF08C00)]
    }

    var icono: String { llamada ? "phone.fill" : "bell.fill" }
    var nombre: String { llamada ? "Llamada" : "Recordatorio" }

    /// «hoy», «mañana», «jue 31 dic».
    func dia(ahora: Date = Date(), calendario c: Calendar = .current) -> String {
        if c.isDate(cuando, inSameDayAs: ahora) { return "hoy" }
        if let m = c.date(byAdding: .day, value: 1, to: ahora), c.isDate(cuando, inSameDayAs: m) { return "mañana" }
        if let a = c.date(byAdding: .day, value: -1, to: ahora), c.isDate(cuando, inSameDayAs: a) { return "ayer" }
        return cuando.formatted(.dateTime.weekday(.abbreviated).day().month(.abbreviated))
    }

    /// Lo que falta: «en 15 min», «en 2 h 5 min», «en 3 días»; ya pasado, que
    /// llamo o que aviso.
    func falta(ahora: Date = Date()) -> String {
        guard cuando > ahora else { return llamada ? "ya llamó" : "ya avisó" }
        // Lo que dicen los relojes: de las 2:16 a las 3:16, una hora.
        let min = max(1, Int(floor(cuando.timeIntervalSince1970 / 60) - floor(ahora.timeIntervalSince1970 / 60)))
        if min < 60 { return "en \(min) min" }
        if min < 24 * 60 { return min % 60 == 0 ? "en \(min / 60) h" : "en \(min / 60) h \(min % 60) min" }
        let dias = min / (24 * 60)
        return dias == 1 ? "en 1 día" : "en \(dias) días"
    }
}

@MainActor
enum AvisosDelChat {
    private static let clave = "PinDeskAvisosDelChat"
    private static var llaman: [String: Bool] = [:]
    /// id → [ms, 1 si era llamada].
    private static var puestos: [String: [Int64]] = {
        (UserDefaults.standard.dictionary(forKey: clave) as? [String: [NSNumber]])?.mapValues { $0.map(\.int64Value) } ?? [:]
    }()

    /// El de `m`: el puesto o, si ya sono, el que tuvo.
    static func de(_ m: MensajeChat, nucleo: Nucleo) -> HoraDelMensaje? {
        if let ms = m.recuerdaEn {
            return HoraDelMensaje(cuando: fechaDe(ms: ms), llamada: llama(m, nucleo: nucleo))
        }
        guard let p = puestos[m.id], p.count == 2, p[0] <= milisegundos() else { return nil }
        return HoraDelMensaje(cuando: fechaDe(ms: p[0]), llamada: p[1] == 1)
    }

    /// Lo elegido; sin elegir (puesta en otro aparato), una nota de voz llama y
    /// lo demas avisa.
    static func llama(_ m: MensajeChat, nucleo: Nucleo) -> Bool {
        // Lo que dice el mensaje manda: vale igual en todos los aparatos y
        // para todas las personas del chat.
        if m.avisa != 0 { return m.avisa == 2 }
        if let ya = llaman[m.id] { return ya }
        let elegido = nucleo.comoAvisaMensaje(mensaje: m.id)
        let si = elegido == 2 || (elegido == 0 && QuienLlama.esLlamada(m))
        llaman[m.id] = si
        return si
    }

    /// Apunta el que se esta viendo, para cuando pase (tambien el que vino de
    /// otro aparato o se pospuso).
    static func apuntar(_ m: MensajeChat, _ a: HoraDelMensaje) {
        guard m.recuerdaEn != nil else { return }
        let nuevo = [milisegundos(a.cuando), a.llamada ? 1 : 0]
        guard puestos[m.id] != nuevo else { return }
        puestos[m.id] = nuevo
        // Los mas nuevos: lo de hace meses ya no hace falta.
        if puestos.count > 400 {
            let quedan = puestos.sorted { ($0.value.first ?? 0) > ($1.value.first ?? 0) }.prefix(300)
            puestos = Dictionary(uniqueKeysWithValues: quedan.map { ($0.key, $0.value) })
        }
        guardar()
    }

    static func olvidar(_ id: String) {
        guard puestos.removeValue(forKey: id) != nil else { return }
        guardar()
    }

    private static func guardar() {
        UserDefaults.standard.set(puestos.mapValues { $0.map { NSNumber(value: $0) } }, forKey: clave)
    }

    /// **Se lo pone** a `m`. La forma antes que la hora: el vigia lee las dos.
    static func poner(_ e: AvisoElegido, a m: MensajeChat, chat: String, almacen: Almacen) async -> Bool {
        let nucleo = almacen.nucleo
        let (id, llamada) = (m.id, e.forma != .notificacion)
        await Task.detached(priority: .userInitiated) {
            try? nucleo.ponerMensajeLlama(chat: chat, mensaje: id, si: llamada)
        }.value
        llaman[id] = llamada
        let ms = Int64((e.cuando.timeIntervalSince1970 * 1000).rounded())
        guard let nuevo = await almacen.cambiar(mensaje: id, en: chat, .recordar(cuando: ms)) else { return false }
        if llamada { QuienLlama.alPonerLaHora(nuevo, nucleo: nucleo) }
        apuntar(nuevo, HoraDelMensaje(cuando: e.cuando, llamada: llamada))
        if llamada {
            UNUserNotificationCenter.current().removePendingNotificationRequests(
                withIdentifiers: [AvisosRecordatorio.identificador(chat: chat, id: id)])
        } else {
            let r = nuevo.resumen.trimmingCharacters(in: .whitespacesAndNewlines)
            ChatAbierto.programarAviso(chat: chat, id: id,
                                       texto: r.isEmpty ? (nuevo.nombre.isEmpty ? "Recordatorio" : nuevo.nombre) : r,
                                       cuando: e.cuando)
        }
        Recordatorios.compartido.releer()
        return true
    }

    /// La hoja de la hora y la forma, por encima de lo que haya.
    static func pedir(_ titulo: String, inicial: Date? = nil, forma: ComoAvisa? = nil,
                      hecho: @escaping (AvisoElegido) -> Void) {
        ArribaUIKit.presentar(estilo: .formSheet, ajustada: true) { _ in
            HojaDeAviso(tarea: titulo, inicial: inicial, conVoz: false, formaInicial: forma, sinVoz: true, hecho: hecho)
        }
    }

    /// Cambiarle la hora desde su burbuja.
    static func cambiar(_ m: MensajeChat, _ a: HoraDelMensaje, chat: String, almacen: Almacen) {
        pedir(m.resumen.isEmpty ? m.nombre : m.resumen, inicial: a.cuando > Date() ? a.cuando : nil,
              forma: a.llamada ? .llamada : .notificacion) { e in
            Task { _ = await poner(e, a: m, chat: chat, almacen: almacen) }
        }
    }
}

// MARK: - En la burbuja

/// **Una nota con hora, como un widget**: de que es, lo escrito y la hora en
/// grande. Tocar la hora la cambia; lo demas, como siempre.
struct TarjetaDeAviso<Pie: View>: View {
    let mensaje: MensajeChat
    let aviso: HoraDelMensaje
    let chat: String
    let almacen: Almacen
    @ViewBuilder let pie: () -> Pie
    @Environment(\.escalaChat) private var escala
    @Environment(\.agujaDelChat) private var aguja

    var body: some View {
        TimelineView(.everyMinute) { t in
            let paso = aviso.cuando <= t.date
            VStack(alignment: .leading, spacing: 8 * escala) {
                HStack(spacing: 8 * escala) {
                    Image(systemName: aviso.icono)
                        .font(.system(size: 14 * escala, weight: .bold))
                        .frame(width: 30 * escala, height: 30 * escala)
                        .background(.white.opacity(0.22), in: Circle())
                    Text(aviso.nombre).font(.system(size: 14 * escala, weight: .semibold))
                    Spacer(minLength: 12)
                    Text(aviso.falta(ahora: t.date))
                        .font(.system(size: 12.5 * escala, weight: .semibold).monospacedDigit())
                        .padding(.horizontal, 9 * escala)
                        .padding(.vertical, 4 * escala)
                        .background(.black.opacity(0.18), in: Capsule())
                }
                Text(textoResaltado(mensaje.texto, aguja: aguja))
                    .font(.system(size: 17 * escala, weight: .medium))
                    .fixedSize(horizontal: false, vertical: true)
                Button { AvisosDelChat.cambiar(mensaje, aviso, chat: chat, almacen: almacen) } label: {
                    HStack(alignment: .firstTextBaseline, spacing: 7 * escala) {
                        Text(aviso.cuando, format: .dateTime.hour().minute())
                            .font(.system(size: 32 * escala, weight: .bold, design: .rounded).monospacedDigit())
                            .strikethrough(paso)
                        Text(aviso.dia(ahora: t.date)).font(.system(size: 15 * escala, weight: .medium)).opacity(0.9)
                    }
                    .lineLimit(1)
                    .contentShape(Rectangle())
                }
                .buttonStyle(.plain)
                .accessibilityHint("Cambiar la hora")
                pie()
            }
            .foregroundStyle(.white)
            .padding(.horizontal, 14 * escala)
            .padding(.top, 12 * escala)
            .padding(.bottom, 8 * escala)
            .frame(minWidth: 230 * escala)
            .background(LinearGradient(colors: aviso.color, startPoint: .topLeading, endPoint: .bottomTrailing),
                        in: RoundedRectangle(cornerRadius: 20 * escala, style: .continuous))
            // Lo que ya sono, apagado.
            .saturation(paso ? 0.45 : 1)
        }
        .onAppear { AvisosDelChat.apuntar(mensaje, aviso) }
    }
}

/// El aviso de lo que no es una nota sencilla (una foto, un archivo, una voz):
/// una tira de su color dentro de la burbuja.
struct TiraDeAviso: View {
    let mensaje: MensajeChat
    let aviso: HoraDelMensaje
    let chat: String
    let almacen: Almacen
    @Environment(\.escalaChat) private var escala

    var body: some View {
        TimelineView(.everyMinute) { t in
            Button { AvisosDelChat.cambiar(mensaje, aviso, chat: chat, almacen: almacen) } label: {
                HStack(spacing: 8 * escala) {
                    Image(systemName: aviso.icono).font(.system(size: 13 * escala, weight: .bold))
                    (Text(aviso.cuando, format: .dateTime.hour().minute()).font(.system(size: 17 * escala, weight: .bold, design: .rounded))
                        + Text("  \(aviso.dia(ahora: t.date))").font(.system(size: 13 * escala, weight: .medium)))
                        .lineLimit(1)
                    Spacer(minLength: 8)
                    Text(aviso.falta(ahora: t.date)).font(.system(size: 12.5 * escala, weight: .semibold)).lineLimit(1)
                }
                .foregroundStyle(.white)
                .padding(.horizontal, 11 * escala)
                .frame(minHeight: 38 * escala)
                .background(LinearGradient(colors: aviso.color, startPoint: .leading, endPoint: .trailing),
                            in: RoundedRectangle(cornerRadius: 12 * escala, style: .continuous))
                .saturation(aviso.cuando <= t.date ? 0.45 : 1)
                .contentShape(Rectangle())
            }
            .buttonStyle(.plain)
            .accessibilityLabel("\(aviso.nombre), \(AvisoElegido.momento(aviso.cuando))")
            .accessibilityHint("Cambiar la hora")
        }
        .onAppear { AvisosDelChat.apuntar(mensaje, aviso) }
    }
}
