// **Lo que ya sono o ya se marco**, para que su tarjeta siga un dia en los
// widgets: al sonar, el nucleo le quita la hora a un recordatorio y dejaria
// de salir justo cuando hay que hacerlo. Aqui se apunta (en los ajustes de
// este aparato: no viaja) hasta que se marca o pasa un dia.

import Foundation
import PixPinCore

struct AtendidosDelWidget: Codable, Equatable, Sendable {
    /// Los avisos que sonaron o se marcaron, con su hora de entonces.
    var avisos: [DatosDeWidgets.Aviso] = []
    /// Las tareas marcadas como hechas desde un widget: su id y cuando (ms).
    var hechas: [String: Int64] = [:]

    static let dia: Int64 = 86_400_000
    private static let clave = "pindesk-widget-atendidos"

    static func leer(_ d: UserDefaults = .standard) -> AtendidosDelWidget {
        d.data(forKey: clave).flatMap { try? JSONDecoder().decode(Self.self, from: $0) } ?? .init()
    }

    /// Lee, cambia y guarda, sin lo de hace mas de un dia.
    static func cambiar(_ d: UserDefaults = .standard, ahoraMs: Int64 = milisegundos(), _ que: (inout Self) -> Void) {
        var a = leer(d)
        que(&a)
        a.avisos.removeAll { $0.cuando < ahoraMs - dia }
        a.hechas = a.hechas.filter { $0.value > ahoraMs - dia }
        d.set(try? JSONEncoder().encode(a), forKey: clave)
    }

    mutating func poner(_ a: DatosDeWidgets.Aviso) {
        quitar(a.id)
        avisos.append(a)
    }

    mutating func quitar(_ id: String?) { avisos.removeAll { $0.id == id } }

    // MARK: El id de un mensaje con hora

    /// `aviso/<chat>/<mensaje>/<ms>` (el de una tarea empieza por su chat).
    static func idDeMensaje(_ chat: String, _ mensaje: String, _ cuando: Int64) -> String {
        "aviso/\(chat)/\(mensaje)/\(cuando)"
    }

    static func mensaje(de id: String) -> (chat: String, mensaje: String, cuando: Int64)? {
        let p = id.split(separator: "/", omittingEmptySubsequences: false)
        guard p.count == 4, p[0] == "aviso", let ms = Int64(p[3]) else { return nil }
        return (String(p[1]), String(p[2]), ms)
    }

    // MARK: Con lo de ahora

    /// **Los avisos de ahora con los de antes**, por su hora. De lo que sono:
    /// una tarea sigue si aun esta pendiente y sin otra hora (o si ya se
    /// hizo, como hecha); un mensaje, si no se le puso otra hora.
    func juntar(_ vivos: [DatosDeWidgets.Aviso], listas: [ListaTareas], ahoraMs: Int64) -> [DatosDeWidgets.Aviso] {
        let mensajesVivos = Set(vivos.compactMap { $0.id.flatMap(Self.mensaje(de:)).map { "\($0.chat)/\($0.mensaje)" } })
        var ids = Set(vivos.compactMap(\.id))
        var salen = vivos
        for a in avisos where a.cuando > ahoraMs - Self.dia {
            guard let id = a.id else { continue }
            var este = a
            if let m = Self.mensaje(de: id) {
                if mensajesVivos.contains("\(m.chat)/\(m.mensaje)") { continue }
            } else {
                guard let (l, t) = Self.tarea(de: a, listas) else { continue }
                if !t.hecha, t.recuerda != nil { continue }
                este.id = AccionesApp.idDeTarea(l, t)
                este.hecho = t.hecha
            }
            guard ids.insert(este.id ?? "").inserted else { continue }
            salen.append(este)
        }
        return salen.sorted { $0.cuando < $1.cuando }
    }

    /// La tarea de un aviso: la de su id o, si el texto cambio al perder la
    /// hora, la de su lista que dice lo mismo.
    private static func tarea(de a: DatosDeWidgets.Aviso, _ listas: [ListaTareas]) -> (ListaTareas, Tarea)? {
        guard let id = a.id else { return nil }
        for l in listas where id.hasPrefix("\(l.chat)/\(l.mensaje)/") {
            if let t = l.tareas.first(where: { AccionesApp.idDeTarea(l, $0) == id }) { return (l, t) }
            if let t = l.tareas.first(where: { limpio($0.texto) == limpio(a.titulo) }) { return (l, t) }
        }
        return nil
    }

    private static func limpio(_ t: String) -> String { t.split(whereSeparator: \.isWhitespace).joined(separator: " ") }
}
