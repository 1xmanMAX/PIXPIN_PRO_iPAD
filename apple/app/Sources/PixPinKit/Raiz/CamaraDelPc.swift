// **Lo que sabe este aparato de la grabacion de un PC del grupo** (el
// `CamaraDelPc` de Android, `sincro/CamaraDelPc.kt`, 28/29-oct-2026):
// mientras un PC del grupo graba una clase o una reunion, en la pantalla
// principal sale el boton de la camara a la izquierda del «+» (para mandarle
// fotos a la reunion), y al acabar se va.
//
// Como Android (1-nov-2026, `docs/movil-como-camara.md` de Windows):
//
// - **Pregunta** `camara_remota` (`Nucleo.preguntarCamara`) a los aparatos
//   del grupo con PixPin a la vista: cada 20 s, cada 8 s a quien ya dijo
//   grabar y cada 4 s con la pantalla de la camara abierta. Con la pantalla
//   cerrada, a quien ya tuvo una grabacion y a los demas una vez cada 5 min
//   (un telefono del grupo contesta «no grabo» y no se le molesta mas).
// - **Atiende el aviso del PC** al empezar, pausar, seguir o acabar: lo
//   contesta la escucha (`Puerta`, en Rust) y queda en
//   `siguienteAvisoDeCamara()`; el `Sincronizador` lo pasa aqui tras cada
//   conexion atendida (`mirarAvisos`).
// - Con cada anuncio lleva **su propio reloj de la grabacion**
//   (`RelojDeCamara`, en Rust, sobre un reloj que solo avanza) y lo que va
//   adelantado este reloj sobre el del PC (medido como NTP).
//
// Lo arranca y lo para el `Sincronizador` (con la app a la vista). El boton
// abre la pantalla de la camara (`PantallaDeCamaraDelPc`), salvo que alguien
// ponga otra cosa en `alAbrir`.

import Foundation
import PixPinCore
import SwiftUI
import UIKit

/// Lo ultimo que dijo un PC con una grabacion (en curso o recien acabada).
public struct VistoDeCamara {
    public var anuncio: AnuncioDeCamara
    /// El id del PC y su nombre en el grupo.
    public var pcId: String
    public var pcNombre: String
    /// Lo que va adelantado el reloj de aqui sobre el del PC: va en cada foto.
    public var adelanto: Int64
    /// El reloj de la grabacion, llevado aqui.
    public var reloj: RelojDeCamara
    /// Donde contesto (para mandarle las fotos).
    public var direccion: Direccion?
    /// Cuando se supo (`relojQueAvanzaMs`).
    public var cuando: Int64

    public var grabando: Bool { camaraGrabando(anuncio: anuncio) }
    public var titulo: String { anuncio.titulo.isEmpty ? "la reunión" : anuncio.titulo }
    public var nombreDelPc: String {
        !anuncio.aparato.isEmpty ? anuncio.aparato : (pcNombre.isEmpty ? "el PC" : pcNombre)
    }
}

/// **Un reloj que solo avanza**, en ms, y que sigue contando con el aparato
/// dormido (el `elapsedRealtime` de Android): no cambia si se toca la hora.
public func relojQueAvanzaMs() -> Int64 {
    Int64(clock_gettime_nsec_np(CLOCK_MONOTONIC) / 1_000_000)
}

/// La hora de pared, ms desde 1970 (`tomada_en` y el desfase).
public func horaDeParedMs() -> Int64 {
    Int64((Date().timeIntervalSince1970 * 1000).rounded())
}

/// **A quien preguntar y en que orden** (pura, `CamaraDelPc.preguntar` de
/// Android): de `ids` (los del grupo con direccion), con `todos` a todos; si
/// no, a los que ya tuvieron una grabacion (`conCamara`) y a los demas solo
/// si hace mas de `cadaALosDemas` que no se les pregunta. Primero el PC de
/// antes (`antes`), luego los que ya grabaron.
public func aQuienPreguntarCamara(ids: [String], todos: Bool, conCamara: Set<String>,
                                  preguntadoEn: [String: Int64], ahora: Int64, antes: String?,
                                  cadaALosDemas: Int64 = CamaraDelPc.cadaALosDemas) -> [String] {
    var vistos = Set<String>()
    let unicos = ids.filter { !$0.isEmpty && vistos.insert($0).inserted }
    let elegidos = unicos.filter { id in
        todos || conCamara.contains(id) || ahora - (preguntadoEn[id] ?? 0) > cadaALosDemas
    }
    func peso(_ id: String) -> Int { (id == antes ? 2 : 0) + (conCamara.contains(id) ? 1 : 0) }
    // Estable: a igual peso, el orden de `ids`.
    return elegidos.enumerated()
        .sorted { a, b in peso(a.element) != peso(b.element) ? peso(a.element) > peso(b.element) : a.offset < b.offset }
        .map(\.element)
}

@MainActor
public final class CamaraDelPc: ObservableObject {
    public static let compartida = CamaraDelPc()

    /// Cada cuanto se pregunta (ms): con la pantalla de la camara abierta,
    /// con un PC grabando y con la app a la vista sin mas.
    public static let cadaConLaCamara: Int64 = 4_000
    public static let cadaGrabando: Int64 = 8_000
    public static let cadaALaVista: Int64 = 20_000
    /// A los que no graban, con la pantalla cerrada, solo de vez en cuando.
    public nonisolated static let cadaALosDemas: Int64 = 5 * 60_000
    /// Lo que se sigue ensenando lo ultimo sabido si el PC deja de contestar
    /// un momento.
    static let sinNoticias: Int64 = 60_000

    /// Un PC del grupo esta grabando ahora.
    @Published public private(set) var grabando = false
    /// El nombre del PC que graba y el titulo de la grabacion (si los dijo).
    @Published public private(set) var pc: String?
    @Published public private(set) var titulo: String?
    /// El PC que graba (o acaba de grabar), o nada.
    @Published public private(set) var visto: VistoDeCamara?
    /// Si ya se pregunto a todos al menos una vez con la pantalla abierta.
    @Published public private(set) var preguntado = false

    /// Lo que hace el boton de la camara. Sin nadie que lo ponga, la
    /// pantalla de la camara (`PantallaDeCamaraDelPc`).
    public var alAbrir: (() -> Void)?

    private(set) var nucleo: Nucleo?
    private weak var sincro: Sincronizador?
    private var vigia: Task<Void, Never>?
    private var siesta: Task<Void, Never>?
    private var pantallas = 0
    private var preguntando = false
    private var conCamara: Set<String> = []
    private var preguntadoEn: [String: Int64] = [:]
    private var adelantos: [String: Int64] = [:]

    public init() {}

    // MARK: Arrancar y parar (con la app a la vista)

    /// Empieza a preguntar (y sube lo que quedo pendiente de otra vez).
    public func arrancar(sincro: Sincronizador) {
        self.sincro = sincro
        nucleo = sincro.nucleo
        ColaDeLaCamara.compartida.poner(nucleo: sincro.nucleo)
        ColaDeLaCamara.compartida.empujar()
        guard vigia == nil else {
            despertar()
            return
        }
        vigia = Task<Void, Never> { @MainActor [weak self] in
            while !Task.isCancelled, let yo = self {
                let conPantalla = yo.pantallas > 0
                await yo.preguntar(todos: conPantalla)
                if conPantalla { yo.preguntado = true }
                await yo.dormir(ms: yo.periodo())
            }
        }
    }

    /// La app se va: deja de preguntar (lo sabido se queda).
    public func parar() {
        vigia?.cancel()
        vigia = nil
        siesta?.cancel()
    }

    /// La pantalla de la camara se abre o se cierra: con ella abierta se
    /// pregunta mas a menudo y a todos.
    public func pantallaDeCamara(abierta: Bool) {
        if abierta {
            pantallas += 1
            preguntado = false
        } else {
            pantallas = max(0, pantallas - 1)
        }
        despertar()
    }

    private func periodo() -> Int64 {
        if pantallas > 0 { return Self.cadaConLaCamara }
        return visto?.grabando == true ? Self.cadaGrabando : Self.cadaALaVista
    }

    private func dormir(ms: Int64) async {
        let t = Task<Void, Never> { try? await Task.sleep(nanoseconds: UInt64(max(0, ms)) * 1_000_000) }
        siesta = t
        await t.value
    }

    private func despertar() {
        siesta?.cancel()
    }

    // MARK: Preguntar

    /// **Pregunta a los aparatos del grupo** como va su grabacion (la red,
    /// fuera del hilo principal). Deja en `visto` la grabacion en curso (o la
    /// ultima acabada).
    public func preguntar(todos: Bool) async {
        guard let nucleo, !preguntando else { return }
        preguntando = true
        defer { preguntando = false }
        let miembros = await Task.detached(priority: .utility) { (try? nucleo.miembrosDelGrupo()) ?? [] }.value
        guard !miembros.isEmpty else {
            poner(nil)
            return
        }
        let dirs = direcciones(miembros)
        let antes = visto
        let ahora = horaDeParedMs()
        let ids = aQuienPreguntarCamara(ids: miembros.map(\.id).filter { dirs[$0] != nil }, todos: todos,
                                        conCamara: conCamara, preguntadoEn: preguntadoEn, ahora: ahora,
                                        antes: antes?.pcId)
        var mejor: VistoDeCamara?
        var elDeAntesNoContesto = false
        for id in ids {
            guard let d = dirs[id] else { continue }
            preguntadoEn[id] = ahora
            let r: Result<RespuestaDeCamara?, Error> = await Task.detached(priority: .userInitiated) {
                Result { try nucleo.preguntarCamara(host: d.host, puerto: d.puerto) }
            }.value
            guard case let .success(respuesta) = r else {
                if id == antes?.pcId { elDeAntesNoContesto = true }
                continue
            }
            guard let resp = respuesta else { continue }
            adelantos[id] = resp.adelanto
            if resp.anuncio.grabacion.isEmpty { continue }
            conCamara.insert(id)
            let v = vistoDe(resp.anuncio, pc: id, nombre: resp.pcNombre, adelanto: resp.adelanto,
                            ida: resp.ida, direccion: d, antes: visto ?? antes)
            if mejor == nil || (v.grabando && mejor?.grabando != true) { mejor = v }
            if v.grabando { break }
        }
        let sigue = mejor == nil && elDeAntesNoContesto
            && antes.map { relojQueAvanzaMs() - $0.cuando < Self.sinNoticias } == true
        if !sigue { poner(mejor) }
    }

    /// Donde esta cada miembro: lo que ve ahora la sincronizacion (Bonjour)
    /// y, si no, su direccion recordada.
    private func direcciones(_ miembros: [MiembroGrupo]) -> [String: Direccion] {
        var dirs: [String: Direccion] = [:]
        for m in miembros {
            if let d = m.direccion { dirs[m.id] = Direccion(host: d.host, puerto: d.puerto) }
        }
        for f in sincro?.filas ?? [] {
            if let d = f.direccion { dirs[f.id] = d }
        }
        return dirs
    }

    /// **Donde mandar las fotos** de la grabacion de `pc`.
    public func direccion(de pc: String) async -> Direccion? {
        if let v = visto, v.pcId == pc, let d = v.direccion { return d }
        if let d = sincro?.filas.first(where: { $0.id == pc })?.direccion { return d }
        guard let nucleo else { return nil }
        let miembros = await Task.detached(priority: .utility) { (try? nucleo.miembrosDelGrupo()) ?? [] }.value
        return direcciones(miembros)[pc]
    }

    private func vistoDe(_ a: AnuncioDeCamara, pc: String, nombre: String, adelanto: Int64, ida: Int64,
                         direccion: Direccion?, antes: VistoDeCamara?) -> VistoDeCamara {
        let ahora = relojQueAvanzaMs()
        let reloj: RelojDeCamara
        if let antes, antes.pcId == pc {
            antes.reloj.alDia(anuncio: a, ahora: ahora, ida: ida)
            reloj = antes.reloj
        } else {
            reloj = RelojDeCamara.nuevo(anuncio: a, ahora: ahora, ida: ida)
        }
        let suya = antes?.pcId == pc ? antes?.direccion : nil
        return VistoDeCamara(anuncio: a, pcId: pc, pcNombre: nombre, adelanto: adelanto, reloj: reloj,
                             direccion: direccion ?? suya, cuando: ahora)
    }

    private func poner(_ v: VistoDeCamara?) {
        visto = v
        grabando = v?.grabando ?? false
        pc = v?.nombreDelPc
        titulo = v?.titulo
    }

    // MARK: El aviso del PC

    /// **Los avisos que contesto la escucha** (el PC empezo, pauso, siguio o
    /// acabo). Lo llama el `Sincronizador` tras cada conexion atendida.
    public func mirarAvisos() {
        while let a = siguienteAvisoDeCamara() { alAviso(a) }
    }

    /// Sin `grabacion`, el PC apago la camara (o solo preguntaba): fuera lo
    /// suyo.
    func alAviso(_ a: AvisoDeCamara) {
        let antes = visto
        if a.anuncio.grabacion.isEmpty {
            if antes?.pcId == a.pcId { poner(nil) }
            return
        }
        conCamara.insert(a.pcId)
        // Sin la vuelta no hay NTP: lo medido al preguntar, o lo que dice la
        // hora del aviso.
        let adelanto = adelantos[a.pcId] ?? (a.anuncio.reloj > 0 ? a.llegoEn - a.anuncio.reloj : 0)
        let d = sincro?.filas.first(where: { $0.id == a.pcId })?.direccion
        poner(vistoDe(a.anuncio, pc: a.pcId, nombre: a.pcNombre, adelanto: adelanto, ida: 0,
                      direccion: d, antes: antes))
        despertar()
    }

    // MARK: Lo de antes (quien lo sepa por otro camino)

    /// Un PC empezo (o sigue) grabando.
    public func grabando(pc: String?, titulo: String?) {
        self.pc = pc
        self.titulo = titulo
        grabando = true
    }

    /// La grabacion acabo (o el PC dejo de contestar).
    public func acabo() {
        poner(nil)
    }

    // MARK: El boton

    /// El boton de la camara: la pantalla de la camara a pantalla completa.
    public func abrir() {
        if let alAbrir {
            alAbrir()
            return
        }
        let escenas = UIApplication.shared.connectedScenes.compactMap { $0 as? UIWindowScene }
        let escena = escenas.first { $0.activationState == .foregroundActive } ?? escenas.first
        guard var arriba = escena?.windows.first(where: \.isKeyWindow)?.rootViewController
            ?? escena?.windows.first?.rootViewController else { return }
        while let encima = arriba.presentedViewController { arriba = encima }
        let vc = UIHostingController(rootView: PantallaDeCamaraDelPc(cerrar: {}))
        vc.rootView = PantallaDeCamaraDelPc(cerrar: { [weak vc] in vc?.dismiss(animated: true) })
        vc.modalPresentationStyle = .fullScreen
        arriba.present(vc, animated: true)
    }
}
