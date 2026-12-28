// El estado de toda la app del iPad: el nucleo abierto sobre la carpeta de
// datos (`Almacen`) y la sincronizacion con los demas aparatos del grupo.
//
// En el iPad, iOS cierra las conexiones y el anuncio de Bonjour al pasar a
// segundo plano (§4.3 del plan): se sincroniza **mientras la app esta
// abierta**, como en Android, y al volver a primer plano se arranca otra vez
// y se hace una vuelta con quien este. Al irse a segundo plano se pide un
// rato (`beginBackgroundTask`) para acabar la vuelta que hubiera a medias.

import Foundation
import PixPinCore
import SwiftUI
import UIKit

@MainActor
public final class EntornoApp: ObservableObject {
    public let almacen: Almacen?
    public let sincro: Sincronizador?
    public let error: String?

    /// El de la app en marcha, para lo que no recibe el entorno.
    static private(set) weak var almacenAbierto: Almacen?

    private var tareaDeFondo: UIBackgroundTaskIdentifier = .invalid

    public init() {
        var almacen: Almacen?
        var error: String?
        do {
            almacen = try Almacen()
        } catch let e {
            error = "\(e)"
        }
        self.almacen = almacen
        EntornoApp.almacenAbierto = almacen
        self.error = error
        // Que funciones se ven (la edicion restringida, como Android): lo
        // guardado y el catalogo del servidor. En la completa no hace nada.
        Disponible.compartido.arrancar(datos: carpetaDeDatos())
        // Gratis o completa (apagado hasta estar en la App Store).
        Compra.compartida.arrancar()
        // El informe de fallos de la vez anterior (Windows a135322f, Mac 242219d).
        InformeDeFallo.alArrancar()
        // Lo elegido en «Funciones que uso» (Windows 0.25.9, Mac 130eea2).
        FuncionesQueUso.cargar(almacen?.nucleo)
        // «Al abrir» de «Funciones que uso»: la pantalla con la que arranca
        // (si el arranque no pide otra con `-PixPinSeccion`).
        if almacen != nil, UserDefaults.standard.string(forKey: "PixPinSeccion") == nil,
           let pedido = Seccion.deArranque(FuncionesQueUso.pantallaDeInicio) {
            Navegacion.compartida.atender(pedido)
        }
        sincro = almacen.map { Sincronizador(nucleo: $0.nucleo) }
        if let almacen, let sincro {
            sincro.alTraerCambios = { [weak almacen] in
                Task { await almacen?.cargarChats() }
                NotificationCenter.default.post(name: .pixpinTrajoCambios, object: nil)
            }
            // Las tareas y los mensajes, en cuanto llegan: sin esperar a que
            // la vuelta acabe de pasar los archivos.
            almacen.nucleo.avisarAlLlegar(aviso: EnsenarLoQueLlega { [weak almacen, weak sincro] in
                almacen?.nucleo.vaciarCaches()
                sincro?.alTraerCambios?()
            })
            // La nube de los chats compartidos que van por ella
            // (`Sincro/NubeIPad.swift`, Mac a677632): sin direccion ni
            // llave no hace nada.
            NubeDelMac.compartida.arrancar(nucleo: almacen.nucleo) { [weak sincro] in
                sincro?.alTraerCambios?()
            }
        }
        // Lo mismo por el iCloud de la persona (solo la de la App Store).
        if let almacen {
            ICloudDePinDesk.compartida.arrancar(nucleo: almacen.nucleo) { [weak almacen] in
                Task { await almacen?.cargarChats() }
                NotificationCenter.default.post(name: .pixpinTrajoCambios, object: nil)
            }
        }
        DibujarJuntos.compartida.escuchar()
        // Las clases que se quedaron sin texto, de fondo (Windows 5f4616f,
        // Mac 94dd3e5).
        if let almacen { GrabarClase.retomarLosTextos(almacen: almacen) }
        // El chat «Ejemplos» recien instalado (Windows 2b6d7949, Mac 130eea2):
        // se crea una vez y se abre delante.
        if let almacen { ChatDeEjemplos.crearSiToca(almacen: almacen) }
        Arranque.alAbrir(self)
    }

    /// La app pasa a primer plano: escuchar, anunciarse y buscar a los del
    /// grupo (el `Sincronizador` hace una vuelta al ver a cada uno).
    public func alActivarse() {
        if tareaDeFondo != .invalid {
            UIApplication.shared.endBackgroundTask(tareaDeFondo)
            tareaDeFondo = .invalid
        }
        SeguirAlSalir.parar()
        sincro?.arrancar()
    }

    /// La app se va a segundo plano: se pide un rato para acabar lo que se
    /// este sincronizando y luego se para todo (iOS lo pararia igual).
    public func alIrseAlFondo() {
        guard let sincro, tareaDeFondo == .invalid else { return }
        // **Unos minutos mas despierta** (`SeguirAlSalir`), con todo en
        // marcha como si siguiera abierta; al acabar, lo de siempre.
        if sincro.codigoLegible != nil || sincro.hayCompartidos,
           SeguirAlSalir.empezar(alAcabar: { [weak self] in self?.despedirse() }) { return }
        despedirse()
    }

    private func despedirse() {
        guard tareaDeFondo == .invalid else { return }
        tareaDeFondo = UIApplication.shared.beginBackgroundTask(withName: "PixPin: acabar de sincronizar") { [weak self] in
            MainActor.assumeIsolated { self?.acabarElFondo() }
        }
        Task { [weak self] in
            // Lo cambiado aqui que nadie tiene aun: una vuelta antes de dormir.
            if let s = self?.sincro, !s.ocupado, s.quedaPorMandar { await s.sincronizarAhora() }
            // Lo que este a medias se acaba (como mucho lo que iOS deje).
            while let s = self?.sincro, s.ocupado {
                try? await Task.sleep(for: .milliseconds(500))
            }
            self?.acabarElFondo()
        }
    }

    private func acabarElFondo() {
        guard tareaDeFondo != .invalid else { return }
        sincro?.parar()
        UIApplication.shared.endBackgroundTask(tareaDeFondo)
        tareaDeFondo = .invalid
    }
}

/// Lo que cada parte de la app pone en marcha al arrancar (recordatorios,
/// avisos, pines que vuelven, automatizaciones...). Cada parte se apunta con
/// `Arranque.apuntar` desde su propio fichero, sin tocar este.
@MainActor
public enum Arranque {
    private static var pasos: [(EntornoApp) -> Void] = []
    private static var hecho: EntornoApp?

    /// Apunta algo que hacer con el entorno ya abierto. Si la app ya
    /// arranco, se hace en el momento.
    public static func apuntar(_ paso: @escaping (EntornoApp) -> Void) {
        if let hecho { paso(hecho) } else { pasos.append(paso) }
    }

    static func alAbrir(_ entorno: EntornoApp) {
        hecho = entorno
        let todos = pasos
        pasos.removeAll()
        todos.forEach { $0(entorno) }
    }
}

public extension Notification.Name {
    /// Una vuelta de sincronizar trajo cambios de otro aparato.
    static let pixpinTrajoCambios = Notification.Name("pixpin.trajoCambios")
}
