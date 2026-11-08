// **Que funciones se ven y cuales se pueden usar** (8-nov-2026), como
// `cuenta/Disponible.kt` de Android y `pindesk-licencia` de Windows: las
// cuentas son del nucleo (`funciones_disponibles.rs`).
//
// - En la **edicion completa** (`apple/edicion.txt` = `completa`, la rama
//   `claude/vibrant-gates-0lx4dc`) todo se ve y se usa.
// - En la **restringida** (la rama `restringida`) manda el catalogo firmado
//   del servidor; sin servidor, o hasta que llega, el de fabrica: visores,
//   asistente, tareas, cuenta y pines. Lo oculto no sale; lo de Pro sale,
//   pero sin Pro se ofrece Pro.
//
// Nunca se borra nada del usuario: lo que deja de verse sigue en su sitio.

import Foundation
import PixPinCore
import SwiftUI

@MainActor
public final class Disponible: ObservableObject {
    public static let compartido = Disponible()

    // Los ids del catalogo (los de Android, Windows y el servidor).
    public static let visores = "visores"
    public static let asistente = "asistente"
    public static let tareas = "tareas"
    public static let cuenta = "cuenta"
    public static let pines = "pines"
    public static let rielMarcador = "riel.marcador"
    public static let rielLapiz = "riel.lapiz"
    public static let rielMarco = "riel.marco"
    public static let marcasTexto = "marcas.texto"
    public static let comentarios = "comentarios"
    public static let exportar = "exportar"
    public static let chats = "chats"
    public static let capturas = "capturas"
    public static let grabar = "grabar"
    public static let lienzo = "lienzo"
    public static let horario = "horario"
    public static let lecciones = "lecciones"
    public static let sincronizar = "sincronizar"
    public static let escaner = "escaner"
    public static let musica = "musica"
    public static let anki = "anki"
    public static let planosMedir = "planos.medir"
    public static let widgets = "widgets"
    public static let jev = "jev"
    public static let comunidad = "comunidad"

    /// Sube cuando cambia lo que se ve (la pantalla se repinta).
    @Published public private(set) var version = 0

    /// La edicion de esta app: todo abierto.
    public nonisolated static let completa: Bool = edicionCompleta()

    /// **En las pruebas unitarias, todo abierto** (`Disponible.enPruebas`
    /// de Android): las de cada pantalla prueban la pantalla, no el
    /// catalogo (`DisponibleTests` lo cierra para probarlo).
    public nonisolated(unsafe) static var abiertoEnPruebas: Bool = NSClassFromString("XCTestCase") != nil

    /// **Si `id` se ve.** Oculta: no sale en absoluto.
    public nonisolated static func ve(_ id: String) -> Bool {
        completa || abiertoEnPruebas || funcionSeVeConCatalogo(id: id)
    }

    /// **Si `id` se puede usar ya** (una de Pro sin Pro se ve, pero no).
    public nonisolated static func puede(_ id: String) -> Bool {
        completa || abiertoEnPruebas || funcionSePuedeConCatalogo(id: id)
    }

    /// Si es de Pro y aun no se tiene: al tocarla se ofrece Pro.
    public nonisolated static func esDePro(_ id: String) -> Bool {
        !completa && ve(id) && !puede(id)
    }

    private var arrancado = false

    /// **Al arrancar**: lo guardado y, si esta compilacion trae servidor,
    /// el catalogo de ahora (`GET /v1/catalogo`), como Android al abrir y
    /// cada 6 horas.
    public func arrancar(datos: URL) {
        guard !arrancado else { return }
        arrancado = true
        guard !Self.completa else { return }
        abrirFuncionesDisponibles(datos: datos.path)
        version += 1
        pedirAlServidor()
        Timer.scheduledTimer(withTimeInterval: 6 * 3600, repeats: true) { _ in
            MainActor.assumeIsolated { Disponible.compartido.pedirAlServidor() }
        }
    }

    /// Pide el catalogo al servidor (sin cuenta) y lo aplica si su firma cuadra.
    public func pedirAlServidor() {
        guard let servidor = servidorDeFunciones(),
              let url = URL(string: servidor + "/v1/catalogo") else { return }
        var peticion = URLRequest(url: url, timeoutInterval: 20)
        peticion.setValue("application/json", forHTTPHeaderField: "Accept")
        Task {
            guard let (cuerpo, r) = try? await URLSession.shared.data(for: peticion),
                  (r as? HTTPURLResponse)?.statusCode == 200,
                  let texto = String(data: cuerpo, encoding: .utf8) else { return }
            let cambio = await Task.detached(priority: .utility) {
                recibirFuncionesDelServidor(respuesta: texto)
            }.value
            if cambio { version += 1 }
        }
    }

    /// **«Función Pro»**: lo que se dice al tocar una de Pro sin tenerla.
    public static func ofrecerPro(_ id: String) {
        let aviso = avisoDeFuncion(id: id)
        CuadrosIPad.avisar(aviso ?? "Esta función es de PinDesk Pro.", titulo: "Función Pro")
    }

    /// Hace `accion` si `id` se puede usar; si es de Pro, ofrece Pro.
    public static func siSePuede(_ id: String, _ accion: () -> Void) {
        if puede(id) { accion() } else if ve(id) { ofrecerPro(id) }
    }
}
