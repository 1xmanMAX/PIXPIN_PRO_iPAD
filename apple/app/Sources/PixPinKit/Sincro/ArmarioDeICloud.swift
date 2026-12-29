// **La base privada de iCloud**, para la ronda del nucleo
// (`nucleo/pixpin-nucleo/src/nube_de_apple.rs`): leer, guardar todo o nada y
// preguntar que cambio. Que se guarda y cuando chocan dos aparatos lo decide
// Rust; aqui solo se habla con CloudKit.
//
// - Todo en una zona propia (`PinDesk`): sin zona propia no hay envios de todo
//   o nada ni lista de cambios.
// - `cabeza` y `datos` van en `encryptedValues` y lo grande en un `CKAsset`:
//   iCloud guarda las dos cosas cifradas.
// - Cada funcion **bloquea** hasta que iCloud contesta: solo desde un hilo de
//   fondo (`ICloudDePinDesk` las llama desde el suyo).
//
// La forma de los registros esta en `docs/icloud-esquema.ckdb`.

import CloudKit
import Foundation
import PixPinCore

final class ArmarioDeICloud: ArmarioICloud, @unchecked Sendable {
    static let contenedor = "iCloud." + BuzonCompartido.base
    static let zona = CKRecordZone.ID(zoneName: "PinDesk", ownerName: CKCurrentUserDefaultName)
    static let suscripcion = "chats"
    /// Los chats que otras personas comparten con esta.
    static let suscripcionDeCompartidos = "compartidos"
    private static let cabeza = "cabeza"
    private static let datos = "datos"
    private static let fichero = "fichero"

    let base: CKDatabase
    /// La zona de este armario: la de todos los chats propios, o la de un chat
    /// compartido.
    private let zona: CKRecordZone.ID
    /// De un chat compartido: si no esta, es que se dejo de compartir.
    private let compartida: Bool
    private let alAvanzar: @Sendable (Int, Int) -> Bool

    init(base: CKDatabase, zona: CKRecordZone.ID = ArmarioDeICloud.zona, compartida: Bool = false,
         alAvanzar: @escaping @Sendable (Int, Int) -> Bool) {
        self.base = base
        self.zona = zona
        self.compartida = compartida
        self.alAvanzar = alAvanzar
    }

    func avance(hechos: UInt32, total: UInt32) -> Bool { alAvanzar(Int(hechos), Int(total)) }

    // MARK: - Leer

    func leer(nombres: [String], todo: Bool) throws -> [RegistroICloud] {
        try repitiendo { try self.leerUnaVez(nombres, todo: todo) }
    }

    private func leerUnaVez(_ nombres: [String], todo: Bool) throws -> [RegistroICloud] {
        let op = CKFetchRecordsOperation(recordIDs: nombres.map(id))
        op.desiredKeys = todo ? [Self.cabeza, Self.datos, Self.fichero] : [Self.cabeza]
        let salida = Salida<[String: RegistroICloud]>([:])
        op.perRecordResultBlock = { id, r in
            switch r {
            case let .success(registro):
                do {
                    let v = try Self.aNucleo(registro)
                    salida.cambiar { $0[id.recordName] = v }
                } catch { salida.fallar(error) }
            case let .failure(e):
                // El que no esta no es un fallo.
                if (e as? CKError)?.code != .unknownItem { salida.fallar(e) }
            }
        }
        op.fetchRecordsResultBlock = { r in
            if case let .failure(e) = r, (e as? CKError)?.code != .partialFailure { salida.fallar(e) }
            salida.acabar()
        }
        do {
            let v = try hacer(op, salida)
            return nombres.compactMap { v[$0] }
        } catch let e as CKError where Self.sinZona(e) && !compartida {
            return []
        }
    }

    // MARK: - Guardar

    func guardar(poner: [RegistroICloud], quitar: [String]) throws -> [Data] {
        try repitiendo {
            do {
                return try self.guardarUnaVez(poner, quitar)
            } catch let e as CKError where Self.sinZona(e) && !self.compartida {
                try self.crearZona()
                return try self.guardarUnaVez(poner, quitar)
            }
        }
    }

    private func guardarUnaVez(_ poner: [RegistroICloud], _ quitar: [String]) throws -> [Data] {
        let registros = try poner.map(aCloudKit)
        let op = CKModifyRecordsOperation(recordsToSave: registros, recordIDsToDelete: quitar.map(id))
        op.isAtomic = true
        op.savePolicy = .ifServerRecordUnchanged
        let salida = Salida<[String: Data]>([:])
        op.perRecordSaveBlock = { id, r in
            switch r {
            case let .success(registro):
                let e = Self.etiqueta(registro)
                salida.cambiar { $0[id.recordName] = e }
            case let .failure(e):
                // Los demas del envio dicen `batchRequestFailed`: manda el que choco.
                if (e as? CKError)?.code != .batchRequestFailed { salida.fallar(e) }
            }
        }
        op.modifyRecordsResultBlock = { r in
            if case let .failure(e) = r { salida.fallar(e) }
            salida.acabar()
        }
        let v = try hacer(op, salida)
        return try poner.map {
            guard let e = v[$0.nombre] else { throw FalloICloud.Otro(detalle: "iCloud no confirmó \($0.nombre)") }
            return e
        }
    }

    private func crearZona() throws {
        let op = CKModifyRecordZonesOperation(recordZonesToSave: [CKRecordZone(zoneID: zona)],
                                              recordZoneIDsToDelete: nil)
        let salida = Salida<Void>(())
        op.modifyRecordZonesResultBlock = { r in
            if case let .failure(e) = r { salida.fallar(e) }
            salida.acabar()
        }
        try hacer(op, salida)
    }

    // MARK: - Novedades

    func novedades(marca: Data) throws -> NovedadesICloud {
        try repitiendo {
            var desde: CKServerChangeToken?
            if !marca.isEmpty {
                desde = try? NSKeyedUnarchiver.unarchivedObject(ofClass: CKServerChangeToken.self, from: marca)
            }
            do {
                return try self.cambios(desde: desde)
            } catch let e as CKError where e.code == .changeTokenExpired {
                return try self.cambios(desde: nil)
            } catch let e as CKError where Self.sinZona(e) && !self.compartida {
                try self.crearZona()
                return NovedadesICloud(marca: Data(), cabezas: [], desdeCero: true)
            }
        }
    }

    private func cambios(desde: CKServerChangeToken?) throws -> NovedadesICloud {
        let como = CKFetchRecordZoneChangesOperation.ZoneConfiguration(
            previousServerChangeToken: desde, resultsLimit: nil, desiredKeys: [Self.cabeza])
        let op = CKFetchRecordZoneChangesOperation(recordZoneIDs: [zona],
                                                   configurationsByRecordZoneID: [zona: como])
        op.fetchAllChanges = true
        let salida = Salida<(marca: CKServerChangeToken?, cabezas: [String: String])>((nil, [:]))
        op.recordWasChangedBlock = { id, r in
            guard case let .success(registro) = r, registro.recordType == "Chat",
                  let c = registro.encryptedValues[Self.cabeza] as? String else { return }
            salida.cambiar { $0.cabezas[id.recordName] = c }
        }
        op.recordZoneFetchResultBlock = { _, r in
            switch r {
            case let .success(x): salida.cambiar { $0.marca = x.serverChangeToken }
            case let .failure(e): salida.fallar(e)
            }
        }
        op.fetchRecordZoneChangesResultBlock = { r in
            if case let .failure(e) = r { salida.fallar(e) }
            salida.acabar()
        }
        let v = try hacer(op, salida)
        let marca = try v.marca.map { try NSKeyedArchiver.archivedData(withRootObject: $0, requiringSecureCoding: true) }
        return NovedadesICloud(marca: marca ?? Data(), cabezas: Array(v.cabezas.values), desdeCero: desde == nil)
    }

    // MARK: - Los registros

    private func id(_ nombre: String) -> CKRecord.ID { CKRecord.ID(recordName: nombre, zoneID: zona) }

    private static func etiqueta(_ r: CKRecord) -> Data {
        let a = NSKeyedArchiver(requiringSecureCoding: true)
        r.encodeSystemFields(with: a)
        a.finishEncoding()
        return a.encodedData
    }

    private static func aNucleo(_ r: CKRecord) throws -> RegistroICloud {
        var camino: String?
        if let f = (r[fichero] as? CKAsset)?.fileURL {
            // iCloud borra el suyo cuando quiere: el nucleo borra este al leerlo.
            let mio = FileManager.default.temporaryDirectory.appending(path: "icloud-" + UUID().uuidString)
            do {
                try FileManager.default.moveItem(at: f, to: mio)
            } catch {
                try FileManager.default.copyItem(at: f, to: mio)
            }
            camino = mio.path
        }
        return RegistroICloud(nombre: r.recordID.recordName, esChat: r.recordType == "Chat", etiqueta: etiqueta(r),
                              cabeza: r.encryptedValues[cabeza] as? String,
                              datos: r.encryptedValues[datos] as? Data, fichero: camino)
    }

    private func aCloudKit(_ r: RegistroICloud) throws -> CKRecord {
        let registro: CKRecord
        if let e = r.etiqueta {
            let d = try NSKeyedUnarchiver(forReadingFrom: e)
            d.requiresSecureCoding = true
            guard let x = CKRecord(coder: d) else { throw FalloICloud.Conflicto }
            d.finishDecoding()
            registro = x
        } else {
            registro = CKRecord(recordType: r.esChat ? "Chat" : "Pieza", recordID: id(r.nombre))
        }
        if let c = r.cabeza { registro.encryptedValues[Self.cabeza] = c }
        if let d = r.datos { registro.encryptedValues[Self.datos] = d }
        if let f = r.fichero { registro[Self.fichero] = CKAsset(fileURL: URL(filePath: f)) }
        return registro
    }

    // MARK: - Hablar con iCloud

    /// Lo que va juntando una operacion (sus avisos llegan de otro hilo).
    private final class Salida<T>: @unchecked Sendable {
        private let cerrojo = NSLock()
        private var valor: T
        private var fallo: Error?
        let fin = DispatchSemaphore(value: 0)
        init(_ v: T) { valor = v }
        func cambiar(_ f: (inout T) -> Void) { cerrojo.withLock { f(&valor) } }
        /// El primero manda: el de la operacion entera llega el ultimo y dice menos.
        func fallar(_ e: Error) { cerrojo.withLock { if fallo == nil { fallo = e } } }
        func acabar() { fin.signal() }
        func leer() throws -> T {
            try cerrojo.withLock {
                if let fallo { throw fallo }
                return valor
            }
        }
    }

    @discardableResult
    private func hacer<T>(_ op: CKDatabaseOperation, _ salida: Salida<T>) throws -> T {
        op.configuration.qualityOfService = .userInitiated
        // Sin esto CloudKit espera la red hasta siete dias.
        op.configuration.timeoutIntervalForRequest = 60
        op.configuration.timeoutIntervalForResource = 600
        base.add(op)
        salida.fin.wait()
        return try salida.leer()
    }

    static func sinZona(_ e: CKError) -> Bool {
        if e.code == .zoneNotFound || e.code == .userDeletedZone { return true }
        return e.partialErrorsByItemID?.values.contains {
            let c = ($0 as? CKError)?.code
            return c == .zoneNotFound || c == .userDeletedZone
        } ?? false
    }

    /// Si iCloud pide esperar un poco, se espera y se repite; lo demas se dice
    /// con las palabras del nucleo.
    private func repitiendo<T>(_ f: () throws -> T) throws -> T {
        var intento = 0
        while true {
            do {
                return try f()
            } catch let e as FalloICloud {
                throw e
            } catch {
                if compartida, let e = error as? CKError, Self.sinZona(e) || e.code == .permissionFailure {
                    throw FalloICloud.Cerrado
                }
                if intento < 3, let s = (error as? CKError)?.retryAfterSeconds, s <= 20 {
                    intento += 1
                    Thread.sleep(forTimeInterval: s)
                    continue
                }
                throw Self.enPalabras(error)
            }
        }
    }

    static func enPalabras(_ error: Error) -> FalloICloud {
        if let ya = error as? FalloICloud { return ya }
        guard let e = error as? CKError else { return .Otro(detalle: error.localizedDescription) }
        switch e.code {
        case .networkUnavailable, .networkFailure, .serviceUnavailable, .requestRateLimited, .zoneBusy,
             .serverResponseLost, .operationCancelled:
            return .SinRed
        case .notAuthenticated, .accountTemporarilyUnavailable, .managedAccountRestricted:
            return .SinCuenta
        case .quotaExceeded:
            return .SinSitio
        case .serverRecordChanged, .unknownItem:
            return .Conflicto
        case .partialFailure:
            let dentro = (e.partialErrorsByItemID ?? [:]).values.filter {
                ($0 as? CKError)?.code != .batchRequestFailed
            }
            if let x = dentro.first, (x as? CKError)?.code != .partialFailure { return enPalabras(x) }
            return .Otro(detalle: e.localizedDescription)
        default:
            return .Otro(detalle: e.localizedDescription)
        }
    }
}
