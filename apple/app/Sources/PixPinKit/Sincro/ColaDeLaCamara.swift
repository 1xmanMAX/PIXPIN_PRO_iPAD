// **La cola de las fotos para la grabacion del PC** (1-nov-2026, la
// `ColaDeLaCamara` y `SubidaDeLaCamaraService` de Android, §7 de
// `docs/movil-como-camara.md` de Windows).
//
// Cada disparo se apunta aqui con su minuto (`ms`, el del reloj de la
// grabacion al disparar), su hora (`tomadaEn`), lo que va adelantado este
// reloj (`reloj`) y su `clave` (la misma en cada intento), y se guarda en
// el disco (`<raiz>/sincro/camara-movil-cola/`): cerrar la pantalla o la app
// no la tira. Se sube **en segundo plano** por el `suelto` de siempre
// (`Nucleo.mandarFotosALaGrabacion`), varias en la misma conexion, con
// reintentos (2, 4, 8… s hasta 1 min) y un rato pedido a iOS
// (`beginBackgroundTask`) si la app se va al fondo a medias. Lo que el PC
// niega para siempre (la grabacion ya no esta, no es una foto) no se
// reintenta. Al llegar, la foto se borra de aqui: ya esta en el PC.

import Foundation
import PixPinCore
import SwiftUI
import UIKit

/// Una foto para la grabacion del PC, como se guarda en la cola.
public struct TomaDeCamara: Codable, Identifiable, Equatable, Sendable {
    public enum Estado: String, Codable, Sendable {
        case pendiente
        case lista
        case negada
    }

    public var clave: String
    /// El nombre con que llega al PC (`IMG_20261101_100512.jpg`).
    public var nombre: String
    /// El fichero dentro de la carpeta de la cola.
    public var fichero: String
    public var grabacion: String
    /// El id del PC que graba.
    public var pc: String
    /// El minuto de la grabacion al disparar.
    public var ms: Int64
    public var tomadaEn: Int64
    public var reloj: Int64
    public var estado: Estado = .pendiente
    /// Donde quedo en el PC.
    public var msListo: Int64?
    public var error: String?
    public var fallos: Int = 0

    public var id: String { clave }
}

/// **La espera antes del siguiente intento**: 2, 4, 8… s, hasta 1 min.
public func esperaDeReintento(fallos: Int) -> TimeInterval {
    min(60, pow(2, Double(min(max(1, fallos), 6))))
}

/// **El nombre de una toma** (`nombreDeToma` de Android):
/// `IMG_20261101_100512.jpg`, con la hora de aqui al disparar.
public func nombreDeToma(prefijo: String = "IMG", cuando: Date, ext: String = "jpg",
                         zona: TimeZone = .current) -> String {
    let f = DateFormatter()
    f.locale = Locale(identifier: "en_US_POSIX")
    f.timeZone = zona
    f.dateFormat = "yyyyMMdd_HHmmss"
    return "\(prefijo)_\(f.string(from: cuando)).\(ext)"
}

/// Si por sus primeros bytes es un JPEG (lo que acepta el PC; HEIC no).
public func esJpeg(_ datos: Data) -> Bool {
    datos.count >= 3 && datos.prefix(3).elementsEqual([0xFF, 0xD8, 0xFF])
}

@MainActor
public final class ColaDeLaCamara: ObservableObject {
    public static let compartida = ColaDeLaCamara()

    /// Las tomas de la cola (las pendientes, y las de esta vez ya subidas o
    /// negadas, para la tira de miniaturas).
    @Published public private(set) var tomas: [TomaDeCamara] = []
    @Published public private(set) var subiendo = false
    /// Las miniaturas de las fotos de esta vez, por su clave.
    @Published public private(set) var miniaturas: [String: UIImage] = [:]

    private var nucleo: Nucleo?
    private var carpeta: URL?
    private var reintento: Task<Void, Never>?
    private var fallosSeguidos = 0
    /// El rato pedido a iOS mientras se sube.
    private var fondo: UIBackgroundTaskIdentifier = .invalid

    public init() {}

    private func soltarElFondo() {
        guard fondo != .invalid else { return }
        UIApplication.shared.endBackgroundTask(fondo)
        fondo = .invalid
    }

    public var pendientes: Int { tomas.filter { $0.estado == .pendiente }.count }

    /// La carpeta de datos (una vez): lee lo que quedo pendiente.
    public func poner(nucleo: Nucleo) {
        guard self.nucleo == nil else { return }
        self.nucleo = nucleo
        let c = URL(fileURLWithPath: nucleo.raiz()).appendingPathComponent("sincro/camara-movil-cola", isDirectory: true)
        carpeta = c
        try? FileManager.default.createDirectory(at: c, withIntermediateDirectories: true)
        if let datos = try? Data(contentsOf: c.appendingPathComponent("cola.json")),
           let leidas = try? JSONDecoder().decode([TomaDeCamara].self, from: datos) {
            tomas = leidas.filter { $0.estado == .pendiente }
        }
    }

    /// **Apunta una foto** (JPEG) para la grabacion y empieza a subirla.
    public func apuntar(jpeg: Data, grabacion: String, pc: String, ms: Int64, tomadaEn: Int64,
                        reloj: Int64, miniatura: UIImage?) throws {
        guard let carpeta else { throw CocoaError(.fileNoSuchFile) }
        let clave = "toma-" + UUID().uuidString.lowercased()
        let fichero = clave + ".jpg"
        try jpeg.write(to: carpeta.appendingPathComponent(fichero), options: .atomic)
        let cuando = Date(timeIntervalSince1970: TimeInterval(tomadaEn) / 1000)
        tomas.append(TomaDeCamara(clave: clave, nombre: nombreDeToma(cuando: cuando), fichero: fichero,
                                  grabacion: grabacion, pc: pc, ms: ms, tomadaEn: tomadaEn, reloj: reloj))
        if let miniatura { miniaturas[clave] = miniatura }
        guardar()
        empujar()
    }

    /// **Sube lo pendiente ya** (si no esta subiendo).
    public func empujar() {
        reintento?.cancel()
        reintento = nil
        guard !subiendo, pendientes > 0 else { return }
        _ = Task<Void, Never> { @MainActor in await self.subir() }
    }

    private func subir() async {
        guard let nucleo, let carpeta, !subiendo else { return }
        subiendo = true
        // Si la app se va al fondo a medias, un rato para acabar.
        if fondo == .invalid {
            fondo = UIApplication.shared.beginBackgroundTask(withName: "PixPin: fotos al PC") { [weak self] in
                MainActor.assumeIsolated { self?.soltarElFondo() }
            }
        }
        defer {
            subiendo = false
            soltarElFondo()
        }
        var falta = false
        let porPc = Dictionary(grouping: tomas.filter { $0.estado == .pendiente }, by: \.pc)
        for (pc, lote) in porPc {
            guard let d = await CamaraDelPc.compartida.direccion(de: pc) else {
                fallo(lote.map(\.clave), "No se sabe dónde está el PC")
                falta = true
                continue
            }
            let fotos = lote.map { t in
                FotoParaLaGrabacion(ruta: carpeta.appendingPathComponent(t.fichero).path, nombre: t.nombre,
                                    grabacion: t.grabacion, ms: t.grabacion.isEmpty ? nil : t.ms,
                                    tomadaEn: t.tomadaEn, reloj: t.reloj, duracionMs: 0, clave: t.clave)
            }
            let r: Result<[FotoSubida], Error> = await Task.detached(priority: .userInitiated) {
                Result { try nucleo.mandarFotosALaGrabacion(host: d.host, puerto: d.puerto, fotos: fotos) }
            }.value
            switch r {
            case let .success(subidas):
                for s in subidas {
                    if let ms = s.ms {
                        acabar(s.clave, .lista, ms: ms, error: nil)
                    } else if s.paraSiempre {
                        acabar(s.clave, .negada, ms: nil, error: s.error)
                    } else {
                        fallo([s.clave], s.error ?? "No se pudo mandar")
                        falta = true
                    }
                }
            case let .failure(e):
                fallo(lote.map(\.clave), textoDeError(e))
                falta = true
            }
        }
        guardar()
        fallosSeguidos = falta ? fallosSeguidos + 1 : 0
        if falta, pendientes > 0 {
            let espera = esperaDeReintento(fallos: fallosSeguidos)
            reintento = Task<Void, Never> { @MainActor [weak self] in
                try? await Task.sleep(nanoseconds: UInt64(espera * 1_000_000_000))
                guard !Task.isCancelled else { return }
                self?.reintento = nil
                self?.empujar()
            }
        }
    }

    private func acabar(_ clave: String, _ estado: TomaDeCamara.Estado, ms: Int64?, error: String?) {
        guard let i = tomas.firstIndex(where: { $0.clave == clave }) else { return }
        tomas[i].estado = estado
        tomas[i].msListo = ms
        tomas[i].error = error
        // Ya esta en el PC (o no entrara nunca): fuera de aqui.
        if let carpeta { try? FileManager.default.removeItem(at: carpeta.appendingPathComponent(tomas[i].fichero)) }
    }

    private func fallo(_ claves: [String], _ motivo: String) {
        for c in claves {
            guard let i = tomas.firstIndex(where: { $0.clave == c }) else { continue }
            tomas[i].fallos += 1
            tomas[i].error = motivo
        }
    }

    /// Solo lo pendiente va al disco: lo demas ya no hace falta.
    private func guardar() {
        guard let carpeta else { return }
        let pendientes = tomas.filter { $0.estado == .pendiente }
        if let datos = try? JSONEncoder().encode(pendientes) {
            try? datos.write(to: carpeta.appendingPathComponent("cola.json"), options: .atomic)
        }
    }
}
