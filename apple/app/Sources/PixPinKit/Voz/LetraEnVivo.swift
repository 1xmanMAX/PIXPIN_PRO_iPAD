// **La letra de lo que suena, en la isla y en la pantalla de bloqueo** (el
// usuario, 26-dic-2026): fuera de la app se ve la linea que se canta y la que
// viene, y al tocarla baja la ventanita (`VentanitaDeLetra`). Con la musica sonando la app sigue
// viva por detras, asi que es ella quien pasa de linea a su tiempo.
//
// Solo con canciones que tengan la letra con sus minutos.

import Foundation
import PixPinCore
import SwiftUI
import UIKit

@MainActor
final class LetraEnVivo: ObservableObject {
    static let compartida = LetraEnVivo()
    static let id = "letra"

    /// De que mensaje es cada fichero que puede sonar (chat y mensaje).
    private var origen: [String: (chat: String, mensaje: String)] = [:]
    private(set) var lineas: [(ms: Int64, texto: String)] = []
    /// La letra de lo que suena (con o sin minutos); vacia, no tiene.
    @Published private(set) var escrita = ""
    /// El karaoke esta delante (la barra flotante se quita).
    @Published var abierta = false
    /// Si esta en la isla, y si ya se miro que letra tiene lo que suena.
    private var puesta = false
    private var mirada = false
    var hay: Bool { !escrita.isEmpty }
    private var url: URL?
    private var relevo: Task<Void, Never>?
    private var buscando: Task<Void, Never>?

    /// **Al salir de la app con una cancion con letra, la isla se despliega sola
    /// un momento** (es lo que iOS deja; despues, manteniendola pulsada). Con el
    /// boton de apagar no, que encenderia la pantalla: el brillo queda a cero.
    private init() {
        NotificationCenter.default.addObserver(forName: UIApplication.didEnterBackgroundNotification, object: nil, queue: .main) { [weak self] _ in
            MainActor.assumeIsolated {
                guard let self, self.puesta, !self.lineas.isEmpty, ReproductorVoz.compartido.sonando, UIScreen.main.brightness > 0 else { return }
                ActividadesEnVivo.desplegar(Self.id, titulo: ReproductorVoz.compartido.titulo)
            }
        }
    }

    /// Antes de tocarla: de donde sale su letra.
    func apuntar(_ url: URL, chat: String, mensaje: String) { origen[url.path] = (chat, mensaje) }

    /// Cambio lo que suena, por donde va o si esta en pausa.
    func alDia(_ r: ReproductorVoz) {
        guard r === ReproductorVoz.compartido else { return }
        guard let u = r.url, r.actual != nil else { return quitar() }
        if u != url {
            // La de la isla se queda y cambia de cancion: por detras no se puede
            // poner otra, y con quitarla se perdia desde la segunda.
            relevo?.cancel()
            buscando?.cancel()
            url = u
            escrita = ""
            lineas = []
            mirada = false
            let suyo = origen[u.path], nucleo = HacerPedidos.compartidos.almacenDeLaApp?.nucleo
            buscando = Task { [weak self] in
                let t = await Task.detached(priority: .userInitiated) { () -> String in
                    guard let nucleo, let o = suyo ?? nucleo.mensajeDelArchivo(ruta: u.path).map({ (chat: $0.chat, mensaje: $0.mensaje) }) else { return "" }
                    return ((try? nucleo.llamadaSecreta(chat: o.chat, mensaje: o.mensaje)) ?? nil)?.texto ?? ""
                }.value
                guard let self, !Task.isCancelled, self.url == u else { return }
                self.escrita = t.trimmingCharacters(in: .whitespacesAndNewlines).isEmpty ? "" : t
                self.lineas = Self.conTiempo(t)
                self.mirada = true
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
        guard !lineas.isEmpty else {
            if mirada, puesta { sinLetra(r) }
            return
        }
        // Acabada (vuelve al principio y se queda quieta): fuera.
        if !r.sonando, r.posicionMs == 0 { return fuera() }
        puesta = true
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
        if hay { escrita = "" }
        lineas = []
        fuera()
    }

    private func fuera() {
        if puesta { ActividadesEnVivo.quitar(Self.id) }
        puesta = false
    }

    /// La que suena ahora no tiene: con la app delante se quita; por detras se
    /// queda con el nombre, para poder ensenar la de la siguiente.
    private func sinLetra(_ r: ReproductorVoz) {
        guard UIApplication.shared.applicationState != .active, r.sonando || r.posicionMs > 0 else { return fuera() }
        let ya = Date()
        ActividadesEnVivo.poner(
            ActividadDePinDesk(id: Self.id, clase: .letra, titulo: "Música"),
            .init(cuando: ya, letra: .init(cancion: r.titulo, antes: "", ahora: "♪", luego: "", desde: ya, hasta: ya, sonando: r.sonando)))
    }

    /// Para las capturas.
    func ensenar(_ letra: String) {
        buscando?.cancel()
        escrita = letra
        lineas = Self.conTiempo(letra)
        mirada = true
    }

    /// La letra entera, a pantalla completa: el karaoke de lo que suena.
    func abrir() {
        let r = ReproductorVoz.compartido
        guard !abierta, let u = r.url, let id = r.actual, !escrita.isEmpty else { return }
        let letra = escrita, titulo = r.titulo
        Task {
            let tarjeta = await MusicaChat.tarjeta(u)
            ArribaUIKit.presentar(estilo: .fullScreen) { cerrar in
                VistaKaraoke(id: id, letraEscrita: letra, tituloDeReserva: titulo, url: u, tarjeta: tarjeta, cerrar: cerrar)
            }
        }
    }
}
