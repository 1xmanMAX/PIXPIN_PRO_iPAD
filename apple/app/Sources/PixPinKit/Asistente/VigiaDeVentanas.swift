// **Lo que hay delante, para el agente** (Windows 5d7ac779, Mac 29ff05f0):
// en el Mac se cuentan sus ventanas; en el iPad y el iPhone lo de delante es
// el visor abierto (`Navegacion.visor`). Con un documento, una nota o un
// lienzo delante, el asistente entra solo en modo Estudio y «búscame el
// ejercicio 3 del tema 4» abre esa pagina del documento abierto
// (`ventanas_del_mac` del nucleo).

import PixPinCore

@MainActor
enum VigiaDeVentanas {
    /// Lo cuenta cada vez que cambia el visor (lo llama `RaizIPad`).
    static func contar(_ visor: Visor?) {
        // El de delante y, detras, los que se dejaron abiertos (el agente los
        // cierra o los trae por su numero).
        let detras = visor == nil ? [] : Navegacion.compartida.abiertos.reversed().map(\.visor).filter { $0.id != visor?.id }
        let todos = (visor.map { [$0] } ?? []) + detras
        contadas = todos.map(\.id)
        ventanasDelMac(lista: todos.map(describir))
    }

    /// Los `id` de lo contado, en su orden.
    private(set) static var contadas: [String] = []

    static func titulo(_ v: Visor) -> String { describir(v).titulo }

    private static func describir(_ v: Visor) -> VentanaDelMac {
        switch v {
        case let .documento(url, titulo, _, _):
            VentanaDelMac(titulo: titulo, clase: "lector", documento: url.path)
        case let .nota(_, m):
            VentanaDelMac(titulo: m.texto.split(separator: "\n").first.map(String.init) ?? "Nota",
                          clase: "nota", documento: nil)
        case .lienzo:
            VentanaDelMac(titulo: "Lienzo", clase: "lienzo", documento: nil)
        // Con su ruta: el agente marca y dibuja en su capa.
        case let .plano(url, titulo):
            VentanaDelMac(titulo: titulo, clase: "otra", documento: url.path)
        case let .modelo3d(_, titulo), let .puntos(_, titulo), let .medio(_, titulo):
            VentanaDelMac(titulo: titulo, clase: "otra", documento: nil)
        case .hoja:
            VentanaDelMac(titulo: "Hoja", clase: "otra", documento: nil)
        case let .vistaRapida(url):
            VentanaDelMac(titulo: url.lastPathComponent, clase: "otra", documento: nil)
        }
    }
}
