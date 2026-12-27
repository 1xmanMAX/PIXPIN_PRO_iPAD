// **El reproductor flotante dentro de la app** (Windows
// `ventana_chat/reproductor_flotante.rs`): si algo suena y no se ve la barra
// del chat (se fue a la galeria, a las tareas o a un visor a pantalla
// completa), sale la misma barra flotando abajo a la izquierda, encima de
// todo lo de la app; arrastrada a lo alto se pone donde estorbe menos (a lo
// ancho avanza lo que suena, como en Android) y se va al parar.
//
// ⛔ iOS no deja nada encima de otras apps: fuera de PixPin lo que suena se
// maneja con «Ahora suena» del Centro de control y la pantalla bloqueada
// (`MandosDelSistema`), y sigue sonando de fondo (el modo `audio`).
//
// Es una `UIWindow` propia (la `VentanaQueDejaPasar` de los avisos, que solo se
// queda los toques de lo suyo) que solo existe mientras hay algo cargado y
// el chat (que tiene su barra) no esta delante.

import Combine
import SwiftUI
import UIKit

@MainActor
final class ReproductorFlotante: ObservableObject {
    static let compartido = ReproductorFlotante()

    /// Donde la dejo el dedo (desde su sitio de siempre).
    @Published var desplazado: CGFloat = 0
    /// Lo que la mueve el dedo ahora.
    @Published var moviendose: CGFloat = 0
    private var ventana: UIWindow?
    private var vigias: Set<AnyCancellable> = []

    /// **Si debe salir**: algo cargado y el chat (con su barra) no delante:
    /// otra seccion, ningun chat abierto o un visor encima.
    nonisolated static func sale(hayAlgo: Bool, enProyectos: Bool, conChat: Bool, conVisor: Bool) -> Bool {
        hayAlgo && (!enProyectos || !conChat || conVisor)
    }

    /// Si el visor abierto es un audio (tiene su barra); `nil` sin visor.
    private nonisolated static func audioEnElVisor(_ v: Visor?) -> Bool? {
        guard let v else { return nil }
        if case let .medio(url, _) = v {
            return FormatoDeArchivo.familia(de: url.lastPathComponent) == FormatoDeArchivo.audio
        }
        return false
    }

    /// Empieza a mirar lo que suena (una vez; repetirlo no hace nada).
    func vigilar() {
        guard vigias.isEmpty else { return }
        let r = ReproductorVoz.compartido
        let nav = Navegacion.compartida
        r.$actual.combineLatest(LetraEnVivo.compartida.$abierta).map { $0 != nil && !$1 }
            .combineLatest(nav.$seccion.map { $0 == .proyectos }, nav.$chatAbierto.map { $0 != nil },
                           nav.$visor.map(Self.audioEnElVisor))
            .removeDuplicates { $0 == $1 }
            .receive(on: DispatchQueue.main)
            .sink { [weak self] t in
                MainActor.assumeIsolated {
                    self?.poner(ReproductorFlotante.sale(hayAlgo: t.0 && t.3 != true, enProyectos: t.1, conChat: t.2,
                                                             conVisor: t.3 != nil))
                }
            }
            .store(in: &vigias)
    }

    private func poner(_ sale: Bool) {
        guard sale else {
            ventana?.isHidden = true
            ventana = nil
            desplazado = 0
            moviendose = 0
            return
        }
        guard let escena = ArribaUIKit.escena() else { return }
        if let v = ventana, v.windowScene === escena {
            v.isHidden = false
            return
        }
        ventana?.isHidden = true
        let v = VentanaQueDejaPasar(windowScene: escena)
        // Encima de la app y del visor, debajo de los avisos y la llamada.
        v.windowLevel = UIWindow.Level(rawValue: UIWindow.Level.alert.rawValue + 1)
        v.poner(CapaReproductorFlotante(f: self))
        v.isHidden = false
        ventana = v
    }
}

/// La barra flotando abajo a la izquierda, que se arrastra.
struct CapaReproductorFlotante: View {
    @ObservedObject var f: ReproductorFlotante

    var body: some View {
        VStack {
            Spacer(minLength: 0)
            HStack {
                BarraReproductor(alMover: { y, fin in
                    if fin {
                        f.desplazado += y
                        f.moviendose = 0
                    } else {
                        f.moviendose = y
                    }
                })
                    .frame(maxWidth: 460)
                    .seQuedaLosToques()
                    .offset(y: f.desplazado + f.moviendose)
                Spacer(minLength: 0)
            }
        }
        .padding(.leading, 16)
        // Por encima de la barra de la lista de chats.
        .padding(.bottom, 92)
    }
}
