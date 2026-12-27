// **Pone, cambia y quita lo que se ensena en vivo** (`ActividadDePinDesk`).
// Lo llaman quienes lo hacen: la nota de voz (`GrabadoraVoz`), la clase
// (`ModeloClase`) y los temporizadores (`AvisosMini`). Los botones de la
// isla llegan por `pausar` y `terminar` (`xcode/Comun/AccionesDesdeFuera.swift`).
//
// Lo que suena sale en la isla con sus mandos, como cualquier musica
// (`Voz/MandosSistema.swift`); aqui, solo la letra si la tiene
// (`Voz/LetraEnVivo.swift`).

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

    /// La isla se abre sola unos segundos, sin sonido (el fichero es silencio).
    static func desplegar(_ id: String, titulo: String) {
        enCola {
            guard let hay = Activity<ActividadDePinDesk>.activities.first(where: { $0.attributes.id == id && $0.activityState == .active }) else { return }
            await hay.update(hay.content, alertConfiguration: .init(title: "\(titulo)", body: "Letra", sound: .named("silencio.wav")))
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
    /// Con la app cerrada no se puede poner: tres horas dan margen para que ya
    /// este puesta de la ultima vez que se abrio.
    nonisolated static let antelacion: TimeInterval = 3 * 3600
    /// Cuantos lleva la lista: se pasan de tres en tres sin abrir la app. Lo de
    /// una actividad no puede pasar de 4 KB.
    nonisolated static let enLaLista = 13

    /// El que toca ensenar: el primero sin hacer que llega pronto.
    nonisolated static func proximo(_ avisos: [DatosDeWidgets.Aviso], ahora: Date = Date()) -> DatosDeWidgets.Aviso? {
        avisos.filter { $0.hecho != true && $0.fecha > ahora && $0.fecha <= ahora.addingTimeInterval(antelacion) }
            .min { $0.cuando < $1.cuando }
    }

    /// Los que vienen en una semana, del mas proximo al mas lejano.
    nonisolated static func lista(_ avisos: [DatosDeWidgets.Aviso], ahora: Date = Date()) -> [ActividadDePinDesk.Proximo] {
        avisos.filter { $0.hecho != true && $0.fecha > ahora && $0.fecha <= ahora.addingTimeInterval(7 * 86_400) }
            .sorted { $0.cuando < $1.cuando }.prefix(enLaLista)
            .map { .init(titulo: String($0.titulo.prefix(48)), cuando: $0.fecha, llamada: $0.llamada == true, marcar: $0.id) }
    }

    /// **La cuenta atras de lo proximo y la lista de lo que viene**, en la isla y
    /// la pantalla de bloqueo. Todo va en el estado: asi se cambia de uno a otro
    /// tambien por detras, que crear otra solo se puede con la app delante.
    static func ponerProximo(_ avisos: [DatosDeWidgets.Aviso]) {
        guard let a = proximo(avisos) else { return quitar(idDelAviso) }
        // Por donde se iba mirando, mientras siga siendo el mismo el primero.
        let hay = Activity<ActividadDePinDesk>.activities.first { $0.attributes.id == idDelAviso }?.content.state
        poner(ActividadDePinDesk(id: idDelAviso, clase: .aviso, titulo: "Próximos avisos"),
              .init(cuando: a.fecha, lista: lista(avisos), pagina: hay?.cuando == a.fecha ? hay?.pagina : nil))
    }

    /// **Pasa la lista de la isla** `cuantas` paginas, sin abrir la app.
    public static func pasarAvisos(_ cuantas: Int) async {
        enCola {
            guard let hay = Activity<ActividadDePinDesk>.activities.first(where: { $0.attributes.id == idDelAviso }) else { return }
            var estado = hay.content.state
            let siguen = (estado.lista ?? []).filter { $0.cuando > Date() }.count - 1
            let ahora = ActividadDePinDesk.ContentState.trozo(max(siguen, 0), pagina: estado.pagina)
            estado.pagina = min(max(ahora.pagina + cuantas, 0), ahora.de - 1)
            await hay.update(ActivityContent(state: estado, staleDate: hay.content.staleDate))
        }
        await alDia()
    }

    // MARK: Los botones de la isla

    /// Pausa la clase, o la sigue.
    public static func pausar() { ModeloClase.enMarcha?.pausa() }

    /// Pausa la musica, o la sigue.
    public static func alternarLaMusica() {
        let r = ReproductorVoz.compartido
        if r.sonando { r.pausar() } else { r.seguir() }
    }

    /// Acaba lo que se este grabando y lo guarda.
    public static func terminar() async {
        if let clase = ModeloClase.enMarcha {
            clase.terminar()
        } else {
            await GrabadoraVoz.compartida.pararDesdeFuera()
        }
    }
}
