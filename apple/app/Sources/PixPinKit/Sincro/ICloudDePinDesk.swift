// **Sincronizar con iCloud** (lo que pidio el usuario: «una linea mas le
// dibujo, no quiero que se sincronice todo el PDF, solo el cambio»).
//
// Los chats de este aparato, en los demas de la misma persona, tambien fuera
// de casa y sin servidor propio: van a **su** iCloud. Aqui se decide cuando:
//
// - al cambiar algo, a los 2 s sin mas cambios (solo sube);
// - cuando iCloud avisa de que otro aparato cambio algo (aviso silencioso);
// - al abrir la app y cada 5 min con ella abierta, por si se perdio un aviso;
// - al irse, lo que quede sin subir.
//
// Que viaja lo decide el nucleo (`nube/apple.rs`): de un dibujo, la raya.
//
// Solo esta en la version de la App Store (`PINDESK_ICLOUD=YES`): iCloud no se
// puede firmar con una cuenta gratis, y sin ese permiso CloudKit cierra la app.

import CloudKit
import PixPinCore
import SwiftUI
import UIKit

@MainActor
public final class ICloudDePinDesk: ObservableObject {
    public static let compartida = ICloudDePinDesk()
    static let disponible = (Bundle.main.object(forInfoDictionaryKey: "PinDeskICloud") as? String)?
        .uppercased() == "YES"

    enum Estado: Equatable {
        case apagada
        case sincronizando(hechos: Int, total: Int)
        case alDia
        case sinRed, sinCuenta, sinSitio
        case fallo(String)
    }

    @Published private(set) var estado = Estado.apagada
    @Published private(set) var ultima: Date?
    @Published private(set) var encendida = UserDefaults.standard.bool(forKey: "PinDeskICloudEncendida")

    private static let claveCuenta = "PinDeskICloudCuenta"
    private static let claveSuscrita = "PinDeskICloudSuscrita"
    private static let quieto = Duration.seconds(2)
    private static let cada = Duration.seconds(300)

    private var nucleo: Nucleo?
    private var alTraer: (@MainActor () -> Void)?
    private var observadores: [NSObjectProtocol] = []
    private var espera: Task<Void, Never>?
    private var reloj: Task<Void, Never>?
    /// La ronda en marcha, y lo que se pidio mientras tanto.
    private var enMarcha: Task<Void, Never>?
    private var otra: (hay: Bool, mirar: Bool) = (false, false)
    private var fallos = 0
    private var fallosDeCompartidos = 0
    private var tareaDeFondo = UIBackgroundTaskIdentifier.invalid
    /// Se cambia desde el hilo principal y se lee desde el de la ronda.
    private let parar = Interruptor()

    private var contenedor: CKContainer { CKContainer(identifier: ArmarioDeICloud.contenedor) }

    // MARK: - Encender y apagar

    func arrancar(nucleo: Nucleo, alTraer: @escaping @MainActor () -> Void) {
        guard Self.disponible, self.nucleo == nil else { return }
        self.nucleo = nucleo
        self.alTraer = alTraer
        compartidos.nucleo = nucleo
        compartidos.releer()
        if activa { poner() }
    }

    /// Los chats compartidos por iCloud van aunque no se sincronice lo demas.
    private var compartidos: ChatsPorICloud { .compartidos }
    private var activa: Bool { encendida || !compartidos.chats.isEmpty }

    /// Se compartio un chat, llego una invitacion o cambio quien esta.
    func hayCompartidos() {
        guard activa, nucleo != nil else { return }
        if observadores.isEmpty { poner() } else { pedir(mirar: true) }
    }

    func cambiar(_ si: Bool) {
        guard Self.disponible, si != encendida else { return }
        guardar(encendida: si)
        if si {
            estado = .sincronizando(hechos: 0, total: 0)
            if observadores.isEmpty { poner() } else { pedir(mirar: true) }
        } else if activa {
            estado = .apagada
        } else {
            quitar()
        }
    }

    private func guardar(encendida si: Bool) {
        encendida = si
        UserDefaults.standard.set(si, forKey: "PinDeskICloudEncendida")
    }

    private func poner() {
        guard observadores.isEmpty else { return }
        parar.poner(false)
        let centro = NotificationCenter.default
        for nombre in [Notification.Name.pixpinCambioLocal, .pixpinTareasCambiadas] {
            observadores.append(centro.addObserver(forName: nombre, object: nil, queue: .main) { [weak self] _ in
                MainActor.assumeIsolated { self?.cambioLocal() }
            })
        }
        observadores.append(centro.addObserver(forName: .CKAccountChanged, object: nil, queue: .main) { [weak self] _ in
            MainActor.assumeIsolated {
                self?.cuentaPorMirar = true
                self?.pedir(mirar: true)
            }
        })
        observadores.append(centro.addObserver(forName: UIApplication.didBecomeActiveNotification, object: nil,
                                               queue: .main) { [weak self] _ in
            MainActor.assumeIsolated { self?.pedir(mirar: true) }
        })
        observadores.append(centro.addObserver(forName: UIApplication.didEnterBackgroundNotification, object: nil,
                                               queue: .main) { [weak self] _ in
            MainActor.assumeIsolated { self?.alIrse() }
        })
        // Sin permiso de avisos: los silenciosos no se ven ni lo necesitan.
        UIApplication.shared.registerForRemoteNotifications()
        reloj = Task { [weak self] in
            while !Task.isCancelled {
                try? await Task.sleep(for: Self.cada)
                guard !Task.isCancelled else { return }
                if UIApplication.shared.applicationState == .active { self?.pedir(mirar: true) }
            }
        }
        if encendida { estado = .sincronizando(hechos: 0, total: 0) }
        pedir(mirar: true)
    }

    private func quitar() {
        observadores.forEach(NotificationCenter.default.removeObserver)
        observadores = []
        espera?.cancel()
        espera = nil
        reloj?.cancel()
        otra = (false, false)
        parar.poner(true)
        estado = .apagada
    }

    /// **Borra de iCloud lo de PinDesk** y apaga la sincronizacion. En los
    /// aparatos no se borra nada.
    func borrarLoDeICloud() async throws {
        guardar(encendida: false)
        parar.poner(true)
        await enMarcha?.value
        if activa { estado = .apagada } else { quitar() }
        do {
            _ = try await contenedor.privateCloudDatabase.deleteRecordZone(withID: ArmarioDeICloud.zona)
        } catch let e as CKError where ArmarioDeICloud.sinZona(e) {
            // Ya no habia nada.
        }
        olvidar()
    }

    private func olvidar() {
        nucleo?.icloudOlvidar()
        UserDefaults.standard.removeObject(forKey: Self.claveSuscrita)
        UserDefaults.standard.removeObject(forKey: Self.claveCuenta)
        ultima = nil
    }

    // MARK: - Cuando

    private func cambioLocal() {
        espera?.cancel()
        espera = Task { [weak self] in
            try? await Task.sleep(for: Self.quieto)
            guard !Task.isCancelled else { return }
            self?.espera = nil
            self?.pedir(mirar: false)
        }
    }

    private func pedir(mirar: Bool) {
        guard activa, nucleo != nil else { return }
        guard enMarcha == nil else {
            otra = (true, otra.mirar || mirar)
            return
        }
        enMarcha = Task { [weak self] in
            var mira = mirar
            while let self, self.activa {
                self.otra = (false, false)
                await self.ronda(mirar: mira)
                guard self.otra.hay else { break }
                mira = self.otra.mirar
            }
            self?.enMarcha = nil
        }
    }

    /// Lo que quede por subir, con el rato que da iOS al salir.
    private func alIrse() {
        let habia = espera != nil
        guard habia || enMarcha != nil, tareaDeFondo == .invalid else { return }
        espera?.cancel()
        espera = nil
        if habia { pedir(mirar: false) }
        tareaDeFondo = UIApplication.shared.beginBackgroundTask(withName: "PinDesk: iCloud") { [weak self] in
            // Se para entre un chat y otro; lo que falte sigue la proxima vez.
            self?.parar.poner(true)
            MainActor.assumeIsolated { self?.acabarElFondo() }
        }
        Task { [weak self] in
            await self?.enMarcha?.value
            self?.acabarElFondo()
        }
    }

    private func acabarElFondo() {
        guard tareaDeFondo != .invalid else { return }
        UIApplication.shared.endBackgroundTask(tareaDeFondo)
        tareaDeFondo = .invalid
    }

    /// iCloud avisa de que otro aparato cambio algo. `true` si trajo algo.
    func llegoUnAviso(_ datos: [AnyHashable: Any]) async -> Bool {
        guard let n = CKNotification(fromRemoteNotificationDictionary: datos),
              n.subscriptionID == ArmarioDeICloud.suscripcion
                || n.subscriptionID == ArmarioDeICloud.suscripcionDeCompartidos else { return false }
        // Recien despertada, la app tarda un momento en abrir sus datos.
        for _ in 0..<25 where nucleo == nil { try? await Task.sleep(for: .milliseconds(200)) }
        guard activa, let nucleo else { return false }
        let antes = ultima
        let dormida = UIApplication.shared.applicationState != .active
        let puestos = dormida ? await Set(Recordatorios.puestos(nucleo).map(\.clave)) : []
        pedir(mirar: true)
        await enMarcha?.value
        // Con la app cerrada, las llamadas y avisos que pusieron en otro
        // aparato se dejan ya en el sistema: iOS la vuelve a dormir enseguida.
        if dormida { await Recordatorios.compartido.programarYa(nucleo: nucleo, antes: puestos) }
        return ultima != antes
    }

    // MARK: - La ronda

    private func ronda(mirar: Bool) async {
        guard let nucleo else { return }
        do {
            guard try await cuentaLista() else { return }
        } catch {
            poner(fallo: ArmarioDeICloud.enPalabras(error))
            return
        }
        parar.poner(false)
        if encendida { await rondaPropia(nucleo, mirar: mirar) }
        await rondaDeCompartidos(nucleo, mirar: mirar)
    }

    private func rondaDeCompartidos(_ nucleo: Nucleo, mirar: Bool) async {
        // Con lo propio en iCloud, tambien lo que comparti desde otro aparato.
        if mirar, encendida { await compartidos.descubrir() }
        guard !compartidos.chats.isEmpty else { return }
        do {
            let r = try await compartidos.ronda(mirar: mirar)
            if r.trajo {
                nucleo.vaciarCaches()
                alTraer?()
            }
            compartidos.releer()
            fallosDeCompartidos = 0
            if !encendida {
                fallos = 0
                ultima = Date()
                estado = .apagada
            }
            if r.quedan { volver(en: 10, mirar: true) }
        } catch {
            fallosDeCompartidos += 1
            decir(ArmarioDeICloud.enPalabras(error))
            volver(tras: fallosDeCompartidos)
        }
    }

    private func rondaPropia(_ nucleo: Nucleo, mirar: Bool) async {
        let armario = ArmarioDeICloud(base: contenedor.privateCloudDatabase) { [parar] hechos, total in
            // Una ronda de uno o dos chats no se ensena: es un momento.
            if total > 2 {
                Task { @MainActor in ICloudDePinDesk.compartida.va(hechos, total) }
            }
            return !parar.puesto
        }
        // El nucleo bloquea esperando a iCloud: fuera de los hilos de Swift.
        let r: Result<RondaICloud, Error> = await withCheckedContinuation { sigue in
            DispatchQueue.global(qos: .utility).async {
                sigue.resume(returning: Result { try nucleo.icloudRonda(armario: armario, mirar: mirar) })
            }
        }
        guard encendida else { return }
        switch r {
        case let .success(r):
            if r.traidos > 0 {
                nucleo.vaciarCaches()
                alTraer?()
            }
            if let f = r.fallo {
                poner(fallo: f)
            } else {
                fallos = 0
                ultima = Date()
                if r.quedan > 0 {
                    // Se estaba sincronizando por Wi-Fi, o se paro a medias.
                    if case .sincronizando = estado {} else { estado = .sincronizando(hechos: 0, total: 0) }
                    volver(en: 5, mirar: true)
                } else {
                    estado = .alDia
                }
            }
        case let .failure(e):
            estado = .fallo(textoDeError(e))
            volver(en: 60, mirar: true)
        }
    }

    private func va(_ hechos: Int, _ total: Int) {
        guard encendida, enMarcha != nil else { return }
        estado = .sincronizando(hechos: hechos, total: total)
    }

    private func poner(fallo f: FalloICloud) {
        fallos += 1
        decir(f)
        volver(tras: fallos)
    }

    private func decir(_ f: FalloICloud) {
        switch f {
        case .SinRed: estado = .sinRed
        case .SinCuenta: estado = .sinCuenta
        case .SinSitio: estado = .sinSitio
        case .Conflicto, .Cerrado: estado = .sincronizando(hechos: 0, total: 0)
        case let .Otro(detalle): estado = .fallo(detalle)
        }
    }

    /// 10 s, 20, 40… hasta 10 min.
    private func volver(tras fallos: Int) {
        volver(en: min(600, 5 * pow(2, Double(min(fallos, 8)))), mirar: true)
    }

    private func volver(en segundos: Double, mirar: Bool) {
        Task { [weak self] in
            try? await Task.sleep(for: .seconds(segundos))
            self?.pedir(mirar: mirar)
        }
    }

    /// Hay cuenta, es la de siempre y los avisos estan pedidos.
    private func cuentaLista() async throws -> Bool {
        guard try await contenedor.accountStatus() == .available else {
            poner(fallo: .SinCuenta)
            return false
        }
        let guardada = UserDefaults.standard.string(forKey: Self.claveCuenta)
        if guardada != nil, UserDefaults.standard.string(forKey: Self.claveSuscrita) == guardada, fallos == 0,
           !cuentaPorMirar { return true }
        let yo = try await contenedor.userRecordID().recordName
        cuentaPorMirar = false
        if let guardada, guardada != yo {
            // Otra cuenta de iCloud: no se le sube lo de la anterior sin que
            // la persona lo diga.
            guardar(encendida: false)
            compartidos.olvidar()
            quitar()
            olvidar()
            estado = .fallo("Cambió la cuenta de iCloud de este aparato. Enciéndelo otra vez para usar la nueva.")
            return false
        }
        UserDefaults.standard.set(yo, forKey: Self.claveCuenta)
        if UserDefaults.standard.string(forKey: Self.claveSuscrita) != yo {
            for (base, nombre) in [
                (contenedor.privateCloudDatabase, ArmarioDeICloud.suscripcion),
                (contenedor.sharedCloudDatabase, ArmarioDeICloud.suscripcionDeCompartidos),
            ] {
                let s = CKDatabaseSubscription(subscriptionID: nombre)
                s.recordType = "Chat"
                let como = CKSubscription.NotificationInfo()
                como.shouldSendContentAvailable = true
                s.notificationInfo = como
                _ = try await base.save(s)
            }
            UserDefaults.standard.set(yo, forKey: Self.claveSuscrita)
        }
        return true
    }

    /// La cuenta pudo cambiar con la app cerrada: se mira una vez al arrancar
    /// y cuando iOS lo dice.
    private var cuentaPorMirar = true
}

/// Un si o no que se lee desde otro hilo.
final class Interruptor: @unchecked Sendable {
    private let cerrojo = NSLock()
    private var valor = false
    var puesto: Bool { cerrojo.withLock { valor } }
    func poner(_ v: Bool) { cerrojo.withLock { valor = v } }
}

// MARK: - En «Aparatos»

/// «Sincronizar con iCloud»: el interruptor y como va.
struct SeccionICloud: View {
    @ObservedObject private var nube = ICloudDePinDesk.compartida
    @State private var preguntar = false
    @State private var borrando = false
    @State private var fallo: String?

    var body: some View {
        if ICloudDePinDesk.disponible {
            Section {
                Toggle(isOn: Binding(get: { nube.encendida }, set: { nube.cambiar($0) })) {
                    Label("Sincronizar con iCloud", systemImage: "icloud")
                }
                if nube.encendida || nube.estado != .apagada { como }
                if nube.encendida || borrando {
                    Button("Borrar lo guardado en iCloud", role: .destructive) { preguntar = true }
                        .disabled(borrando)
                }
                if let fallo { Text(fallo).font(.callout).foregroundStyle(.red) }
            } header: {
                Text("iCloud")
            } footer: {
                Text("Tus chats y archivos en tus otros iPhone y iPad con tu misma cuenta, también fuera de casa. "
                    + "Solo viaja lo que cambia y ocupa espacio de tu iCloud. Con Windows, Android y Linux se sigue "
                    + "sincronizando por Wi‑Fi.")
                    .font(.caption)
            }
            .confirmationDialog("¿Borrar lo que PinDesk guardó en iCloud?", isPresented: $preguntar,
                                titleVisibility: .visible) {
                Button("Borrar de iCloud", role: .destructive) { borrar() }
            } message: {
                Text("En tus aparatos no se borra nada, y los chats que compartes con otras personas siguen. iCloud se apaga en este; apágalo también en los demás o volverán a subirlo.")
            }
        }
    }

    @ViewBuilder private var como: some View {
        switch nube.estado {
        case .apagada:
            EmptyView()
        case let .sincronizando(hechos, total):
            HStack(spacing: 10) {
                ProgressView().controlSize(.small)
                Text(total > 0 ? "Chat \(hechos + 1) de \(total)" : "Sincronizando…").foregroundStyle(.secondary)
            }
        case .alDia:
            TimelineView(.periodic(from: .now, by: 60)) { _ in
                Label("Al día" + (nube.ultima.map { " · " + Self.hace($0) } ?? ""), systemImage: "checkmark.icloud")
                    .foregroundStyle(.secondary)
            }
        case .sinRed:
            Label("Sin conexión con iCloud. Se reintenta solo.", systemImage: "icloud.slash").foregroundStyle(.secondary)
        case .sinCuenta:
            Label("Entra en iCloud en los Ajustes del \(claseDeEsteAparato()) para usarlo.", systemImage: "person.icloud")
                .foregroundStyle(Paleta.v2.naranja)
        case .sinSitio:
            Label("Tu iCloud está lleno. Libera espacio y seguirá donde se quedó.", systemImage: "exclamationmark.icloud")
                .foregroundStyle(Paleta.v2.naranja)
        case let .fallo(t):
            Label(t, systemImage: "exclamationmark.icloud").foregroundStyle(Paleta.v2.naranja)
        }
    }

    private static func hace(_ d: Date) -> String {
        Date().timeIntervalSince(d) < 60 ? "ahora mismo" : d.formatted(.relative(presentation: .named))
    }

    private func borrar() {
        borrando = true
        fallo = nil
        Task {
            do { try await nube.borrarLoDeICloud() } catch { fallo = textoDeError(error) }
            borrando = false
        }
    }
}
