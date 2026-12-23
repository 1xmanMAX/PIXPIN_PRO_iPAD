// **Pone, cambia y quita lo que se ensena en vivo** (`ActividadDePinDesk`).
// Lo llaman quienes lo hacen: la nota de voz (`GrabadoraVoz`), la clase
// (`ModeloClase`) y los temporizadores (`AvisosMini`). Los botones de la
// isla llegan por `pausar` y `terminar` (`xcode/Comun/AccionesDesdeFuera.swift`).
//
// Lo que suena no va aqui: ya sale en la isla con sus mandos, como
// cualquier musica (`Voz/MandosSistema.swift`).

import ActivityKit
import Foundation

@MainActor
public enum ActividadesEnVivo {
    static let idDeGrabar = "grabando"
    /// En orden: cambiar y quitar son asincronos.
    private static var cola: Task<Void, Never>?

    private static func enCola(_ que: @escaping @MainActor () async -> Void) {
        let antes = cola
        cola = Task {
            await antes?.value
            await que()
        }
    }

    /// Al arrancar: lo que quedo de una grabacion cortada (la app se cerro)
    /// se quita, y los temporizadores que ya pasaron.
    static func limpiar() {
        enCola {
            for a in Activity<ActividadDePinDesk>.activities
            where ![.temporizador, .aviso].contains(a.attributes.clase) || a.content.state.cuando <= Date() {
                await a.end(nil, dismissalPolicy: .immediate)
            }
        }
    }

    static func poner(_ que: ActividadDePinDesk, _ estado: ActividadDePinDesk.ContentState) {
        // Con el temporizador acabado el sistema la marca como pasada.
        let contenido = ActivityContent(state: estado, staleDate: [.temporizador, .aviso].contains(que.clase) ? estado.cuando : nil)
        enCola {
            if let hay = Activity<ActividadDePinDesk>.activities.first(where: { $0.attributes.id == que.id }) {
                if hay.attributes == que, hay.activityState == .active {
                    if hay.content.state != estado { await hay.update(contenido) }
                    return
                }
                await hay.end(nil, dismissalPolicy: .immediate)
            }
            guard ActivityAuthorizationInfo().areActivitiesEnabled else { return }
            _ = try? Activity.request(attributes: que, content: contenido)
        }
    }

    static func quitar(_ id: String) {
        enCola {
            for a in Activity<ActividadDePinDesk>.activities where a.attributes.id == id {
                await a.end(nil, dismissalPolicy: .immediate)
            }
        }
    }

    /// Espera a lo que quede por poner (desde un widget, el sistema para la
    /// app en cuanto acaba el boton).
    static func alDia() async { await cola?.value }

    // MARK: Lo que esta al caer

    static let idDelAviso = "aviso"
    /// Con cuanta antelacion sale.
    nonisolated static let antelacion: TimeInterval = 3600

    /// El que toca ensenar: el primero sin hacer que llega en una hora.
    nonisolated static func proximo(_ avisos: [DatosDeWidgets.Aviso], ahora: Date = Date()) -> DatosDeWidgets.Aviso? {
        avisos.filter { $0.hecho != true && $0.fecha > ahora && $0.fecha <= ahora.addingTimeInterval(antelacion) }
            .min { $0.cuando < $1.cuando }
    }

    /// **La cuenta atras de lo proximo** en la isla y la pantalla de bloqueo.
    static func ponerProximo(_ avisos: [DatosDeWidgets.Aviso]) {
        guard let a = proximo(avisos) else { return quitar(idDelAviso) }
        poner(ActividadDePinDesk(id: idDelAviso, clase: .aviso, titulo: a.titulo, llamada: a.llamada, marcar: a.id),
              .init(cuando: a.fecha))
    }

    // MARK: Los botones de la isla

    /// Pausa la clase, o la sigue.
    public static func pausar() { ModeloClase.enMarcha?.pausa() }

    /// Acaba lo que se este grabando y lo guarda.
    public static func terminar() async {
        if let clase = ModeloClase.enMarcha {
            clase.terminar()
        } else {
            await GrabadoraVoz.compartida.pararDesdeFuera()
        }
    }
}
