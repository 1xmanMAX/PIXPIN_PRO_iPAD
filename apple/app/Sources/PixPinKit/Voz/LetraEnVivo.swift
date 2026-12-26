// **La letra de lo que suena, en la isla y en la pantalla de bloqueo** (el
// usuario, 26-dic-2026): fuera de la app se ve la linea que se canta y la que
// viene, y al tocarla se abre el karaoke. Con la musica sonando la app sigue
// viva por detras, asi que es ella quien pasa de linea a su tiempo.
//
// Solo con canciones que tengan la letra con sus minutos.

import Foundation
import PixPinCore
import SwiftUI

@MainActor
final class LetraEnVivo {
    static let compartida = LetraEnVivo()
    static let id = "letra"

    /// De que mensaje es cada fichero que puede sonar (chat y mensaje).
    private var origen: [String: (chat: String, mensaje: String)] = [:]
    private var lineas: [(ms: Int64, texto: String)] = []
    private var escrita = ""
    private var url: URL?
    private var relevo: Task<Void, Never>?
    private var buscando: Task<Void, Never>?

    /// Antes de tocarla: de donde sale su letra.
    func apuntar(_ url: URL, chat: String, mensaje: String) { origen[url.path] = (chat, mensaje) }

    /// Cambio lo que suena, por donde va o si esta en pausa.
    func alDia(_ r: ReproductorVoz) {
        guard r === ReproductorVoz.compartido else { return }
        guard let u = r.url, r.actual != nil else { return quitar() }
        if u != url {
            quitar()
            url = u
            guard let o = origen[u.path], let nucleo = HacerPedidos.compartidos.almacenDeLaApp?.nucleo else { return }
            buscando = Task { [weak self] in
                let t = await Task.detached(priority: .userInitiated) {
                    ((try? nucleo.llamadaSecreta(chat: o.chat, mensaje: o.mensaje)) ?? nil)?.texto ?? ""
                }.value
                guard let self, !Task.isCancelled, self.url == u else { return }
                self.escrita = t
                self.lineas = Self.conTiempo(t)
                self.pintar(r)
            }
            return
        }
        pintar(r)
    }

    /// Las lineas con su minuto, en orden.
    nonisolated static func conTiempo(_ letra: String) -> [(ms: Int64, texto: String)] {
        FormatoVoz.trozos(letra).compactMap { t in t.ms.map { ($0, t.texto.trimmingCharacters(in: .whitespacesAndNewlines)) } }
    }

    /// Lo que se ve a los `ms`: la de ahora, la de antes, la de luego y entre
    /// que momentos va.
    nonisolated static func momento(_ l: [(ms: Int64, texto: String)], ms: Int64, dura: Int64)
        -> (antes: String, ahora: String, luego: String, desde: Int64, hasta: Int64) {
        func t(_ i: Int) -> String { l.indices.contains(i) ? (l[i].texto.isEmpty ? "♪" : l[i].texto) : "" }
        guard let i = l.lastIndex(where: { $0.ms <= ms }) else { return ("", "♪", t(0), 0, l.first?.ms ?? dura) }
        return (t(i - 1), t(i), t(i + 1), l[i].ms, l.indices.contains(i + 1) ? l[i + 1].ms : max(dura, l[i].ms))
    }

    private func pintar(_ r: ReproductorVoz) {
        relevo?.cancel()
        guard !lineas.isEmpty else { return }
        // Acabada (vuelve al principio y se queda quieta): fuera.
        if !r.sonando, r.posicionMs == 0 { return ActividadesEnVivo.quitar(Self.id) }
        let ms = r.posicionMs, m = Self.momento(lineas, ms: ms, dura: r.duracionMs), v = Double(max(r.velocidad, 0.1)), ya = Date()
        func fecha(_ x: Int64) -> Date { ya.addingTimeInterval(Double(x - ms) / 1000 / v) }
        ActividadesEnVivo.poner(
            ActividadDePinDesk(id: Self.id, clase: .letra, titulo: "Música"),
            .init(cuando: ya, letra: .init(cancion: r.titulo, antes: m.antes, ahora: m.ahora, luego: m.luego,
                                           desde: fecha(m.desde), hasta: fecha(m.hasta), sonando: r.sonando)))
        guard r.sonando, m.hasta > ms else { return }
        let espera = Double(m.hasta - ms) / 1000 / v + 0.03
        relevo = Task { [weak self, weak r] in
            try? await Task.sleep(for: .seconds(espera))
            guard !Task.isCancelled, let self, let r, r.sonando else { return }
            self.pintar(r)
        }
    }

    private func quitar() {
        relevo?.cancel()
        buscando?.cancel()
        url = nil
        escrita = ""
        if !lineas.isEmpty { ActividadesEnVivo.quitar(Self.id) }
        lineas = []
    }

    /// Tocar la isla: el karaoke de lo que suena.
    func abrir() {
        let r = ReproductorVoz.compartido
        guard let u = r.url, let id = r.actual, !escrita.isEmpty else { return }
        let letra = escrita, titulo = r.titulo
        Task {
            let tarjeta = await MusicaChat.tarjeta(u)
            ArribaUIKit.presentar(estilo: .fullScreen) { cerrar in
                VistaKaraoke(id: id, letraEscrita: letra, tituloDeReserva: titulo, url: u, tarjeta: tarjeta, cerrar: cerrar)
            }
        }
    }
}
