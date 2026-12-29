// **Chat compartido por iCloud**: los chats compartidos de siempre, tambien
// lejos de la Wi-Fi. No es otra clase de chat: es otro camino para los mismos
// (`Compartidos.swift`), con las mismas personas y la misma lista.
//
// - Cada chat compartido tiene su propia zona en el iCloud de quien lo
//   comparte, y se comparte esa zona y nada mas (`CKShare` de zona).
// - Invitar, quitar a alguien y dejar de compartir es la hoja del sistema
//   (`UICloudSharingController`): la de Notas y Recordatorios.
// - Que viaja y como se juntan los cambios de dos personas lo decide el
//   nucleo (`nucleo/pixpin-nucleo/src/nube_de_apple.rs`). Cuando se
//   sincroniza, `ICloudDePinDesk`.
//
// Viaja todo lo del chat: mensajes, archivos, dibujos, tareas, y las horas con
// su aviso o su llamada, que suenan a todas las personas.

import CloudKit
import PixPinCore
import SwiftUI
import UIKit

@MainActor
public final class ChatsPorICloud: ObservableObject {
    public static let compartidos = ChatsPorICloud()
    static var disponible: Bool { ICloudDePinDesk.disponible }

    @Published private(set) var chats: [ChatPorICloud] = []
    /// Preparando la invitacion de un chat (ficha).
    @Published private(set) var preparando: String?

    var nucleo: Nucleo?
    /// Zonas a medio crear: aun no se sincronizan.
    private var creando: Set<String> = []
    /// Al llegar el chat de una invitacion recien aceptada, se abre.
    private var porAbrir: Set<String> = []
    private var delegado: DelegadoDeCompartir?

    private var contenedor: CKContainer { CKContainer(identifier: ArmarioDeICloud.contenedor) }

    /// El chat de esta ficha, si va por iCloud.
    func de(ficha: String) -> ChatPorICloud? { chats.first { $0.ficha == ficha } }
    func de(chat: String) -> ChatPorICloud? { chats.first { $0.chat == chat } }

    func releer() {
        guard Self.disponible, let nucleo else { return }
        let nuevos = nucleo.icloudCompartidos()
        if nuevos != chats { chats = nuevos }
        for c in nuevos where porAbrir.contains(c.zona) {
            guard c.porConfirmar || c.ficha != nil else { continue }
            porAbrir.remove(c.zona)
            if let ficha = c.ficha, !c.porConfirmar {
                Navegacion.compartida.irAlChat(ficha)
            } else {
                avisar("Ya tienes «\(c.nombre)» en este aparato. Elige en «Chats compartidos» si es el mismo chat.")
            }
        }
    }

    private func base(_ c: ChatPorICloud) -> CKDatabase {
        c.dueno.isEmpty ? contenedor.privateCloudDatabase : contenedor.sharedCloudDatabase
    }

    private func zona(_ c: ChatPorICloud) -> CKRecordZone.ID {
        CKRecordZone.ID(zoneName: c.zona, ownerName: c.dueno.isEmpty ? CKCurrentUserDefaultName : c.dueno)
    }

    private func avisar(_ texto: String) { AvisoFlotante.compartido.mostrar(texto) }

    // MARK: - Compartir e invitar

    /// **Comparte por iCloud el chat de `ficha`** (si no lo estaba) y abre la
    /// hoja del sistema para invitar o ver quien esta.
    func invitar(ficha: String) async {
        guard Self.disponible, let nucleo, preparando == nil else { return }
        preparando = ficha
        defer { preparando = nil }
        do {
            guard try await contenedor.accountStatus() == .available else {
                avisar("Entra en iCloud en los Ajustes del \(claseDeEsteAparato()) para compartir así.")
                return
            }
            let habia = de(ficha: ficha) != nil
            let c = try await Task.detached(priority: .userInitiated) { try nucleo.icloudCompartir(ficha: ficha) }.value
            let share: CKShare
            if habia {
                do {
                    share = try await buscar(c)
                } catch let e as CKError where e.code == .unknownItem && c.dueno.isEmpty {
                    share = try await crear(c)
                }
            } else {
                creando.insert(c.zona)
                defer { creando.remove(c.zona) }
                do {
                    share = try await crear(c)
                } catch {
                    try? nucleo.icloudSoltar(zona: c.zona, dueno: c.dueno)
                    throw error
                }
            }
            releer()
            ChapasDeCompartidos.compartidas.releer(nucleo)
            ICloudDePinDesk.compartida.hayCompartidos()
            abrirHoja(share, c)
        } catch {
            avisar("No se pudo compartir por iCloud: \(Self.enPalabras(error))")
        }
    }

    private func crear(_ c: ChatPorICloud) async throws -> CKShare {
        let base = contenedor.privateCloudDatabase
        let id = zona(c)
        _ = try await base.save(CKRecordZone(zoneID: id))
        let share = CKShare(recordZoneID: id)
        share[CKShare.SystemFieldKey.title] = c.nombre
        // Solo entra quien se invite; en la hoja se puede abrir a quien tenga
        // el enlace.
        share.publicPermission = .none
        guard let hecho = try await base.save(share) as? CKShare else { throw FalloICloud.Cerrado }
        return hecho
    }

    private func buscar(_ c: ChatPorICloud) async throws -> CKShare {
        let id = CKRecord.ID(recordName: CKRecordNameZoneWideShare, zoneID: zona(c))
        guard let s = try await base(c).record(for: id) as? CKShare else { throw FalloICloud.Cerrado }
        return s
    }

    private func abrirHoja(_ share: CKShare, _ c: ChatPorICloud) {
        guard let arriba = CuadrosIPad.arriba() else { return }
        let hoja = UICloudSharingController(share: share, container: contenedor)
        // Todos escriben: es un chat.
        hoja.availablePermissions = [.allowPrivate, .allowPublic, .allowReadWrite]
        let d = DelegadoDeCompartir(titulo: c.nombre) { [weak self] que in
            guard let self else { return }
            Task { @MainActor in
                switch que {
                case .guardado: await self.cuadrarPersonas(c)
                case .dejado: await self.dejado(c)
                case let .fallo(e): self.avisar(Self.enPalabras(e))
                }
            }
        }
        hoja.delegate = d
        delegado = d
        // En el iPad es un globo: sin un sitio de donde salir, no se abre.
        hoja.modalPresentationStyle = .formSheet
        hoja.popoverPresentationController?.sourceView = arriba.view
        hoja.popoverPresentationController?.sourceRect = CGRect(x: arriba.view.bounds.midX, y: arriba.view.bounds.midY,
                                                                width: 1, height: 1)
        hoja.popoverPresentationController?.permittedArrowDirections = []
        arriba.present(hoja, animated: true)
    }

    // MARK: - Aceptar una invitacion

    /// Alguien toco el enlace de una invitacion.
    func aceptar(_ m: CKShare.Metadata) {
        guard Self.disponible, m.containerIdentifier == ArmarioDeICloud.contenedor else { return }
        Task {
            // Recien abierta, la app tarda un momento en abrir sus datos.
            for _ in 0..<50 where nucleo == nil { try? await Task.sleep(for: .milliseconds(200)) }
            guard let nucleo else { return }
            let nombre = m.share[CKShare.SystemFieldKey.title] as? String ?? "Chat compartido"
            do {
                if m.participantRole != .owner, m.participantStatus != .accepted {
                    _ = try await contenedor.accept(m)
                }
                let z = m.share.recordID.zoneID
                let mio = m.participantRole == .owner
                _ = try nucleo.icloudApuntar(zona: z.zoneName, dueno: mio ? "" : z.ownerName, nombre: nombre)
                porAbrir.insert(z.zoneName)
                avisar("Trayendo «\(nombre)»…")
                releer()
                ICloudDePinDesk.compartida.hayCompartidos()
            } catch {
                avisar("No se pudo entrar en «\(nombre)»: \(Self.enPalabras(error))")
            }
        }
    }

    /// «Es el mismo chat»: el que ya habia aqui y el compartido se juntan.
    func juntar(_ c: ChatPorICloud) {
        try? nucleo?.icloudJuntar(zona: c.zona, dueno: c.dueno)
        releer()
        ICloudDePinDesk.compartida.hayCompartidos()
    }

    // MARK: - Salir, quitar y dejar de compartir

    /// La hoja del sistema dejo de compartirlo (o salio de el).
    private func dejado(_ c: ChatPorICloud) async {
        if c.dueno.isEmpty { await quitarATodos(c) }
        await cerrar(c)
        avisar("«\(c.nombre)» ya no se comparte por iCloud. Tu copia se queda aquí.")
    }

    /// Sale del chat de otra persona, o deja de compartir el propio.
    func salir(_ c: ChatPorICloud) async {
        if c.dueno.isEmpty {
            await quitarATodos(c)
        } else if let nucleo, let chat = c.chat, let ficha = c.ficha,
                  let yo = (try? nucleo.chatCompartido(ficha: ficha))??.personas.first(where: \.soyYo)?.id {
            // Que los demas sepan que me fui, antes de perder el paso.
            _ = try? nucleo.quitarDeChatCompartido(chat: chat, id: yo)
            _ = try? await sincronizar(c, mirar: false)
        }
        await cerrar(c)
    }

    private func cerrar(_ c: ChatPorICloud) async {
        do {
            _ = try await base(c).deleteRecordZone(withID: zona(c))
        } catch let e as CKError where ArmarioDeICloud.sinZona(e) {
            // Ya no estaba.
        } catch {
            avisar(Self.enPalabras(error))
            return
        }
        soltar(c)
    }

    private func soltar(_ c: ChatPorICloud) {
        guard let nucleo else { return }
        try? nucleo.icloudSoltar(zona: c.zona, dueno: c.dueno)
        releer()
        ChapasDeCompartidos.compartidas.releer(nucleo)
    }

    /// **Quita tambien de iCloud a `id`** (ya quitado de la lista del chat):
    /// su cuenta es la que creo su registro en la zona.
    func quitar(chat: String, id: String) async {
        guard let nucleo, let c = de(chat: chat), c.dueno.isEmpty,
              let cuenta = await self.cuenta(de: id, en: c) else { return }
        do {
            let share = try await buscar(c)
            guard let p = share.participants.first(where: { $0.role != .owner
                    && $0.userIdentity.userRecordID?.recordName == cuenta }) else { return }
            share.removeParticipant(p)
            _ = try await contenedor.privateCloudDatabase.save(share)
            // Sus otros aparatos entraron con la misma cuenta.
            await cuadrarPersonas(c, share: share)
        } catch {
            avisar("Sigue en iCloud: \(Self.enPalabras(error))")
        }
        ChapasDeCompartidos.compartidas.releer(nucleo)
    }

    /// La cuenta de iCloud de una persona del chat. `nil`: entro por la Wi-Fi.
    private func cuenta(de id: String, en c: ChatPorICloud) async -> String? {
        guard let nucleo else { return nil }
        let r = CKRecord.ID(recordName: nucleo.icloudRegistroDePersona(id: id), zoneID: zona(c))
        return (try? await base(c).record(for: r))?.creatorUserRecordID?.recordName
    }

    /// A quien ya no esta en la hoja del sistema se le quita de la lista del
    /// chat, para que tampoco siga por la Wi-Fi.
    private func cuadrarPersonas(_ c: ChatPorICloud, share ya: CKShare? = nil) async {
        guard c.dueno.isEmpty else { return }
        let share: CKShare
        if let ya { share = ya } else {
            guard let s = try? await buscar(c) else { return }
            share = s
        }
        let siguen = Set(share.participants.compactMap { $0.userIdentity.userRecordID?.recordName })
        await quitarDeLaLista(c) { !siguen.contains($0) }
    }

    private func quitarATodos(_ c: ChatPorICloud) async {
        await quitarDeLaLista(c) { _ in true }
    }

    /// Quita de la lista a las personas que entraron por iCloud y cuya cuenta
    /// diga `sobra`. Mis otros aparatos no: son mi misma cuenta.
    private func quitarDeLaLista(_ c: ChatPorICloud, _ sobra: (String) -> Bool) async {
        guard let nucleo, let chat = c.chat, let ficha = c.ficha,
              let l = (try? nucleo.chatCompartido(ficha: ficha)) ?? nil else { return }
        let yo = try? await contenedor.userRecordID().recordName
        guard let yo else { return }
        for p in l.personas where p.dentro && !p.soyYo && p.puedoQuitar {
            guard let cuenta = await cuenta(de: p.id, en: c), cuenta != yo, cuenta != CKCurrentUserDefaultName,
                  sobra(cuenta) else { continue }
            _ = try? nucleo.quitarDeChatCompartido(chat: chat, id: p.id)
        }
        ChapasDeCompartidos.compartidas.releer(nucleo)
        ICloudDePinDesk.compartida.hayCompartidos()
    }

    // MARK: - Las rondas (las pide `ICloudDePinDesk`)

    /// Lo que abrieron o aceptaron los otros aparatos de esta persona.
    func descubrir() async {
        guard let nucleo else { return }
        for (base, mia) in [(contenedor.privateCloudDatabase, true), (contenedor.sharedCloudDatabase, false)] {
            guard let zonas = try? await base.allRecordZones() else { continue }
            for z in zonas {
                _ = try? nucleo.icloudApuntar(zona: z.zoneID.zoneName, dueno: mia ? "" : z.zoneID.ownerName,
                                              nombre: "Chat compartido")
            }
        }
        releer()
    }

    /// Una vuelta de cada chat. Devuelve si trajo algo y si queda algo por
    /// hacer; lanza el primer fallo que no es de un chat suelto.
    func ronda(mirar: Bool) async throws -> (trajo: Bool, quedan: Bool) {
        var trajo = false, quedan = false
        for c in chats where !c.porConfirmar && !creando.contains(c.zona) {
            let r = try await sincronizar(c, mirar: mirar)
            trajo = trajo || r.traidos > 0
            quedan = quedan || r.quedan > 0
            if r.meVoy {
                await salir(c)
            } else if let f = r.fallo {
                if f == .Cerrado {
                    soltar(c)
                    avisar("«\(c.nombre)» ya no se comparte contigo. Tu copia se queda aquí.")
                } else {
                    throw f
                }
            }
        }
        if trajo, let nucleo { ChapasDeCompartidos.compartidas.releer(nucleo) }
        return (trajo, quedan)
    }

    private func sincronizar(_ c: ChatPorICloud, mirar: Bool) async throws -> RondaICloud {
        guard let nucleo else { return RondaICloud(traidos: 0, subidos: 0, quedan: 0, fallo: nil, meVoy: false) }
        let armario = ArmarioDeICloud(base: base(c), zona: zona(c), compartida: true) { _, _ in true }
        // El nucleo bloquea esperando a iCloud: fuera de los hilos de Swift.
        let r: Result<RondaICloud, Error> = await withCheckedContinuation { sigue in
            DispatchQueue.global(qos: .utility).async {
                sigue.resume(returning: Result {
                    try nucleo.icloudRondaCompartido(armario: armario, zona: c.zona, dueno: c.dueno, mirar: mirar)
                })
            }
        }
        return try r.get()
    }

    /// Otra cuenta de iCloud: los chats se quedan, pero ya no van por alli.
    func olvidar() {
        try? nucleo?.icloudOlvidarCompartidos()
        releer()
    }

    static func enPalabras(_ e: Error) -> String {
        switch e as? FalloICloud ?? ArmarioDeICloud.enPalabras(e) {
        case .SinRed: "sin conexión con iCloud. Prueba otra vez."
        case .SinCuenta: "falta entrar en iCloud en los Ajustes."
        case .SinSitio: "no queda sitio en el iCloud de quien comparte el chat."
        case .Conflicto: "otro aparato lo cambió a la vez. Prueba otra vez."
        case .Cerrado: "ya no se comparte."
        case let .Otro(detalle): detalle
        }
    }
}

/// Lo que cuenta la hoja del sistema.
@MainActor
private final class DelegadoDeCompartir: NSObject, UICloudSharingControllerDelegate {
    enum Que { case guardado, dejado, fallo(Error) }
    let titulo: String
    let alPasar: (Que) -> Void

    init(titulo: String, alPasar: @escaping (Que) -> Void) {
        self.titulo = titulo
        self.alPasar = alPasar
    }

    func itemTitle(for csc: UICloudSharingController) -> String? { titulo }
    func cloudSharingController(_ csc: UICloudSharingController, failedToSaveShareWithError error: Error) {
        alPasar(.fallo(error))
    }
    func cloudSharingControllerDidSaveShare(_ csc: UICloudSharingController) { alPasar(.guardado) }
    func cloudSharingControllerDidStopSharing(_ csc: UICloudSharingController) { alPasar(.dejado) }
}

// MARK: - En «Chats compartidos»

/// Los que aun no estan en la lista: el que esta llegando y el que hay que
/// decir si es el mismo.
struct ChatsDeICloudPorLlegar: View {
    @ObservedObject private var nube = ChatsPorICloud.compartidos
    /// Los chats que ya salen en la lista de siempre.
    let yaEstan: Set<String>

    var body: some View {
        ForEach(nube.chats.filter { $0.porConfirmar || !yaEstan.contains($0.chat ?? "") }, id: \.zona) { c in
            VStack(alignment: .leading, spacing: 6) {
                Label(c.nombre, systemImage: "icloud").font(.headline)
                if c.porConfirmar {
                    Text("Ya tienes este chat aquí. Si es el mismo, se juntan y lo que hay en los dos lo verán todas las personas.")
                        .font(.caption).foregroundStyle(.secondary)
                    HStack {
                        Button("Juntarlos") { nube.juntar(c) }
                        Spacer()
                        Button("No entrar", role: .destructive) { Task { await nube.salir(c) } }
                    }
                } else {
                    HStack(spacing: 8) {
                        ProgressView().controlSize(.small)
                        Text("Trayéndolo de iCloud…").font(.caption).foregroundStyle(.secondary)
                    }
                }
            }
            .buttonStyle(.borderless)
        }
    }
}
