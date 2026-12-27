// **Sincronizar con la app cerrada, de vez en cuando** (`BGAppRefreshTask`
// `io.github.1xmanmax.pixpin.sincronizar`, declarado en el Info.plist).
//
// En el iPad la sincronizacion vive mientras la app esta abierta (ver
// `EntornoApp`): iOS cierra la red al irse a segundo plano. Con esto, iOS
// despierta la app algun rato (cuando le parece: carga, Wi-Fi, costumbre de
// uso; no antes de 15 min) y se hace una vuelta con los del grupo que
// contesten en su direccion recordada (Bonjour no anuncia desde el fondo).
// Unos 25 s como mucho: iOS da unos 30.
//
// Como se engancha: la tarea se registra en la escena de la app con
// `.backgroundTask(.appRefresh(SincroDeFondo.identificador)) {
// await SincroDeFondo.alDespertar() }` y `SincroDeFondo.activar()` al
// arrancar (las dos cosas en `PixPinApp`, que es de otra zona). Sin
// `activar()` no se pide nunca nada: pedir una tarea sin quien la atienda
// haria fallar el despertar.
//
// Ademas (el usuario, 24-dic: «sin la necesidad de estar abierto»):
// - al salir de la app, si hay cambios sin mandar, una vuelta antes de
//   dormir (`EntornoApp.alIrseAlFondo`);
// - una tarea larga (`BGProcessingTask`), que iOS da cargando y con red: unos
//   minutos, para lo grande;
// - **al entrar en la Wi-Fi de casa**: iOS no avisa a las apps, pero Atajos
//   si. Una automatizacion «Wi-Fi» con la accion «Sincronizar ahora»
//   despierta la app y la hace sola (`SeccionSinAbrirLaApp` lo explica).

import BackgroundTasks
import Foundation
import PixPinCore
import UIKit

@MainActor
public enum SincroDeFondo {
    public static let identificador = BuzonCompartido.base + ".sincronizar"
    /// Lo antes que se pide el siguiente despertar.
    static let cadaCuanto: TimeInterval = 15 * 60
    static let identificadorLargo = identificador + ".largo"
    /// Lo que se espera a que aparezca alguno antes de darlo por perdido, y
    /// lo que se deja a los demas en cuanto aparece el primero.
    static let esperaPrimero: TimeInterval = 9
    static let esperaResto: Duration = .seconds(1.5)
    /// Cuando fue la ultima vuelta con la app cerrada, y con quien.
    static let claveUltima = "PixPinUltimaSincroDeFondo"
    static let claveConQuien = "PixPinUltimaSincroDeFondoCon"

    private static var activado = false
    private static weak var entorno: EntornoApp?
    private static var observador: NSObjectProtocol?

    /// Lo llama la app al arrancar, despues de registrar la tarea con
    /// `.backgroundTask(.appRefresh(...))`: desde aqui, al irse al fondo se
    /// pide el siguiente despertar.
    public static func activar() {
        guard !activado else { return }
        activado = true
        Arranque.apuntar { e in SincroDeFondo.entorno = e }
        BGTaskScheduler.shared.register(forTaskWithIdentifier: identificadorLargo, using: .main) { tarea in
            MainActor.assumeIsolated { SincroDeFondo.atender(tarea) }
        }
        observador = NotificationCenter.default.addObserver(
            forName: UIApplication.didEnterBackgroundNotification, object: nil, queue: .main
        ) { _ in
            MainActor.assumeIsolated { SincroDeFondo.programar() }
        }
    }

    /// Pide a iOS el siguiente despertar (sustituye al que hubiera). Solo
    /// con grupo: sin nadie con quien sincronizar no hay por que despertar.
    public static func programar() {
        guard activado, entorno?.sincro?.codigoLegible != nil else { return }
        let pedido = BGAppRefreshTaskRequest(identifier: identificador)
        pedido.earliestBeginDate = Date(timeIntervalSinceNow: cadaCuanto)
        do {
            try BGTaskScheduler.shared.submit(pedido)
        } catch {
            // En el simulador y sin «Actualizar en segundo plano» no se puede.
            NSLog("PixPin: no se pudo pedir sincronizar en segundo plano: %@", "\(error)")
        }
        let largo = BGProcessingTaskRequest(identifier: identificadorLargo)
        largo.requiresNetworkConnectivity = true
        largo.earliestBeginDate = Date(timeIntervalSinceNow: 60 * 60)
        try? BGTaskScheduler.shared.submit(largo)
    }

    /// La tarea larga: la misma vuelta, con los minutos que iOS deje.
    private static func atender(_ tarea: BGTask) {
        let trabajo = Task { @MainActor in
            await alDespertar(tope: 240)
            tarea.setTaskCompleted(success: !Task.isCancelled)
        }
        tarea.expirationHandler = { trabajo.cancel() }
    }

    /// **El despertar**: arranca la sincronizacion, deja unos segundos a las
    /// sondas de las direcciones recordadas y hace una vuelta con todos los
    /// que contestan (sin preguntar, con lo elegido la ultima vez). Si la
    /// app sigue en el fondo, lo para todo otra vez. Pide el siguiente.
    public static func alDespertar() async { await alDespertar(tope: 15) }

    /// Devuelve con quien quedo al dia (`nil`: no aparecio nadie). `pedida`:
    /// la pide el usuario (un atajo), aunque la automatica este apagada.
    @discardableResult
    static func alDespertar(tope: TimeInterval, pedida: Bool = false) async -> String? {
        // Recien arrancada por iOS, el entorno tarda un momento.
        var intentos = 0
        while entorno == nil, intentos < 20 {
            try? await Task.sleep(for: .milliseconds(200))
            intentos += 1
        }
        guard let sincro = entorno?.sincro else { return nil }
        let estabaEnMarcha = UIApplication.shared.applicationState == .active
        sincro.arrancar()
        await sincro.refrescar()
        // Ya se sabe si hay grupo: el siguiente despertar.
        programar()
        sincro.mirarRecordadas()
        // Recien entrado en la red, los demas tardan en contestar: se espera
        // al primero y un poco mas a los otros.
        let hasta = Date().addingTimeInterval(esperaPrimero)
        while Date() < hasta, !sincro.hayAlguienCerca {
            try? await Task.sleep(for: .milliseconds(300))
        }
        var con: String?
        if sincro.hayAlguienCerca {
            try? await Task.sleep(for: esperaResto)
            if !sincro.ocupado, sincro.automatica || pedida { await sincro.sincronizarAhora() }
            con = sincro.filas.filter { $0.direccion != nil }.map(\.nombre).joined(separator: ", ")
        }
        // Lo que este a medias se acaba (la vuelta sola que arranco el reloj).
        var vueltas = 0
        while sincro.ocupado, !Task.isCancelled, vueltas < Int(tope * 2) {
            try? await Task.sleep(for: .milliseconds(500))
            vueltas += 1
        }
        if !estabaEnMarcha, UIApplication.shared.applicationState != .active, !SeguirAlSalir.enMarcha {
            sincro.parar()
        }
        guard let con, !con.isEmpty else { return nil }
        UserDefaults.standard.set(Date().timeIntervalSince1970, forKey: claveUltima)
        UserDefaults.standard.set(con, forKey: claveConQuien)
        return con
    }
}
