// **El replanteo y el levantamiento en campo** (Windows 0.24.4 y 0.24.5,
// `apps/pindesk/src/replanteo.rs`; Android 0.238-0.239,
// `planos/replanteo/ReplanteoActivity.kt`; el usuario, topografo: «ver las
// coordenadas de replanteo que se pasan a traves de Civil 3D, ir marcando
// los que ya hice y los que faltan; y seguir ingresando los puntos que tome
// en campo, como un levantamiento funcional»).
//
// Un `.csv` o `.txt` de puntos de Civil 3D (o un levantamiento nuevo del «+»
// del chat) se abre aqui: **el plano a escala** (la malla, la escala, el
// norte, los puntos con sus nombres, lo unido y las lineas) y **la ficha**
// del elegido (sus coordenadas enteras; desde la estacion, el azimut, el
// angulo horizontal con el punto atras, la distancia y el desnivel; lo que
// se separo lo tomado del diseño) con **la lista** (Todos/Faltan/Hechos/
// Tomados y el buscador). El plano va a pantalla completa (el usuario,
// 24-dic): la lista y el buscador salen con la lupa de la barra, y la ficha
// del elegido, en una tarjeta pequeña abajo.
//
// Todo lo que se cuenta es del nucleo (`ReplanteoMac`, de
// `pindesk_replanteo`); el avance va en `anot-<uid>.replanteo.json` y viaja
// con su chat. Lo que llega de otro aparato se junta solo (se mira cada
// 2,5 s). Sin GPS por ahora.

import PixPinCore
import SwiftUI
import UniformTypeIdentifiers
import UIKit

@MainActor
final class ModeloReplanteo: ObservableObject {
    let r: ReplanteoMac
    let nombre: String
    let url: URL
    let nucleo: Nucleo
    @Published private(set) var vista: VistaReplanteo
    @Published var filtro = "todos" { didSet { refrescar() } }
    @Published var buscar = "" { didSet { refrescar() } }
    @Published private(set) var ficha: FichaReplanteo?
    @Published private(set) var perfil: PerfilReplanteo?
    /// El formulario abierto (meter o editar un punto tomado).
    @Published var formulario: FormularioReplanteo?
    @Published var aviso: String?
    /// El encuadre del plano: el centro (este, norte) y los puntos por metro.
    @Published var centroE = 0.0
    @Published var centroN = 0.0
    @Published var escala = 1.0
    private var encuadrado = false
    private var reloj: Timer?
    /// Lo que tapan las barras y la ficha: lo de en medio se centra en lo
    /// que queda a la vista.
    @Published private(set) var hueco = EdgeInsets()
    let quietud = QuietudDelVisor()
    private var tamanoDelPlano: CGSize = .zero
    /// Si ya se movio a mano (entonces no se vuelve a encuadrar solo).
    private var movidoAMano = false

    func ponerHueco(_ h: EdgeInsets) {
        guard h != hueco else { return }
        hueco = h
        if encuadrado, !movidoAMano { encuadrar(tamanoDelPlano) }
    }

    /// La pantalla giro o cambio de tamano.
    func ponerTamano(_ t: CGSize) {
        tamanoDelPlano = t
        if encuadrado, !movidoAMano { encuadrar(t) }
    }

    /// **El punto que se acaba de pedir** (en la lista, «Siguiente»): late un
    /// momento en el plano para verlo de un vistazo.
    @Published private(set) var senalado: Senal?

    struct Senal: Equatable {
        let nombre: String
        let id = UUID()
    }

    /// Lo que mide la tarjeta del elegido (lo de en medio, por encima).
    var altoTarjeta: CGFloat = 0

    /// **Ensena donde esta `nombre`**: en el centro de lo que queda a la
    /// vista, a un aumento en el que se distinga de sus vecinos, y latiendo.
    func mostrar(_ nombre: String) {
        guard let p = vista.puntos.first(where: { $0.nombre == nombre }) else { return }
        let tapado = max(altoTarjeta, 150)
        switch modoVista {
        case .tres:
            let t = CGSize(width: max(tamanoDelPlano.width - hueco.trailing, 1),
                           height: max(tamanoDelPlano.height - hueco.top - hueco.bottom, 1))
            let v = r.vista3d(c: camara3D, ancho: Float(t.width), alto: Float(t.height), exageracion: exageracion, porCota: colorPorCota)
            if let q = v.puntos.first(where: { $0.nombre == nombre }) {
                camara3D = camaraDePuntosMovida(c: camara3D, dx: Float(t.width / 2) - q.x, dy: Float((t.height - tapado) / 2) - q.y)
            }
        case .plano, .perfil:
            modoVista = .plano
            let vecino = vista.puntos.filter { $0.nombre != nombre }
                .map { hypot($0.este - p.este, $0.norte - p.norte) }.filter { $0 > 1e-6 }.min()
            escala = Self.aumento(escala, vecino: vecino)
            centroE = p.este
            centroN = p.norte - Double(tapado) / 2 / escala
            movidoAMano = true
        }
        let s = Senal(nombre: nombre)
        senalado = s
        DispatchQueue.main.asyncAfter(deadline: .now() + 3.2) { [weak self] in
            MainActor.assumeIsolated { if self?.senalado == s { self?.senalado = nil } }
        }
    }

    /// El punto tocado no se queda debajo de su ficha: si cae ahi, el plano
    /// sube lo justo.
    private func despejar(_ p: PuntoReplanteo, _ t: CGSize) {
        let y = aPantalla(p.este, p.norte, t).y
        let tope = t.height - hueco.bottom - max(altoTarjeta, 230) - 30
        guard y > tope, tope > hueco.top + 40 else { return }
        centroN -= Double(y - tope) / escala
        movidoAMano = true
    }

    /// El aumento para ver un punto: el que hay, o mas si su vecino mas
    /// cercano (a `vecino` metros) cae a menos de 44 puntos; sin pasarse de
    /// ocho veces, que se pierde de vista lo de alrededor.
    nonisolated static func aumento(_ escala: Double, vecino: Double?) -> Double {
        guard let vecino, vecino > 0 else { return escala }
        return min(max(escala, 44 / vecino), escala * 8)
    }

    /// El dedo mueve el plano.
    func alMoverElPlano() {
        movidoAMano = true
        quietud.movido()
    }

    /// El centro de lo que se ve en una vista de `t`.
    func medio(_ t: CGSize) -> CGPoint {
        CGPoint(x: hueco.leading + max(t.width - hueco.leading - hueco.trailing, 1) / 2,
                y: hueco.top + max(t.height - hueco.top - hueco.bottom, 1) / 2)
    }

    // MARK: Lo del visor v2 y el satelite (Windows 0.24.9-0.25.2, Mac 04f4b98)

    /// Los puntos como los da la fachada comun (con `seVe`, el color...).
    @Published private(set) var puntos: [PuntoDeReplanteo] = []
    /// La leyenda con el filtro por categoria (Windows 79a54c7d).
    @Published private(set) var leyenda: [EntradaDeLeyenda] = []
    /// El fondo de satelite (Windows 143cd308): si esta puesto y con que
    /// sistema; la hoja de elegirlo si falta.
    @Published var satelite = false
    @Published private(set) var sistema: String?
    @Published var eligiendoSistema = false
    private var sateliteAlElegir = false
    let fondo = FondoSatelite()
    /// El visor v2 (Windows `replanteo/visor.rs`): la vista, la camara 3D,
    /// la exageracion, el color por cota, medir y la seccion.
    @Published var modoVista: VistaDePuntos = .plano
    @Published var camara3D = camaraDePuntosInicial()
    @Published var mover3D = false
    @Published var exageracion: Double = 1
    @Published var colorPorCota = false
    @Published var midiendo = false { didSet { if !midiendo { borrarMedidas() } } }
    @Published private(set) var medidas: [MedidaDePuntos] = []
    @Published private(set) var trazandoSeccion = false
    @Published private(set) var inicioDeSeccion: (Double, Double)?
    @Published private(set) var seccion: SeccionEnPlanta?
    @Published private(set) var perfilDeSeccion: [PuntoEnSeccion] = []

    /// Los que se ven con el filtro de la leyenda.
    func seVe(_ nombre: String) -> Bool { puntos.first { $0.nombre == nombre }?.seVe ?? true }

    /// El elegido (las vistas v2 y la revision lo leen y lo cambian).
    var elegido: String? {
        get { vista.elegido }
        set {
            r.tocar(nombre: newValue)
            refrescar()
            if let n = newValue { centrarEn(n) }
        }
    }

    /// **Pone o quita el satelite**: sin sistema, se pide; con coordenadas
    /// locales, se dice por que no.
    func alternarSatelite() {
        if satelite {
            satelite = false
            fondo.apagar()
            return
        }
        // La zona UTM sin preguntar (Windows 82a82ba0): la elegida, la del
        // archivo o la deducida por el pais y la zona horaria del iPad.
        let (pais, hora) = (Locale.current.region?.identifier, TimeZone.current.identifier)
        if let motivo = r.motivoSinSatelite(pais: pais, zonaHoraria: hora, textos: Lengua.catalogo) {
            if r.sistemaParaElMapa(pais: pais, zonaHoraria: hora) == nil {
                sateliteAlElegir = true
                eligiendoSistema = true
            } else {
                avisar(motivo)
            }
            return
        }
        sistema = r.sistemaParaElMapa(pais: pais, zonaHoraria: hora)
        satelite = true
    }

    func elegirSistema(_ s: SistemaPorPartes?) {
        eligiendoSistema = false
        _ = r.ponerSistema(sistema: s)
        cambio()
        sistema = r.sistema()
        if satelite, sistema == nil { satelite = false; fondo.apagar() }
        if sateliteAlElegir {
            sateliteAlElegir = false
            if s != nil { alternarSatelite() }
        }
    }

    func refrescarSeccion() {
        seccion = r.seccionEnPlanta()
        perfilDeSeccion = r.perfilDeSeccion()
    }

    /// Un toque en un punto de cualquier vista: con «Medir», a la cadena; si
    /// no, se elige.
    func tocarEnVista(_ n: String) {
        if midiendo {
            _ = r.medirEn(nombre: n)
            medidas = r.medidas()
        }
        elegir(n)
    }

    func borrarMedidas() {
        r.borrarMedidas()
        medidas = []
    }

    /// «Trazar en planta»: dos toques en la planta.
    func empezarSeccion() {
        modoVista = .plano
        trazandoSeccion = true
        inicioDeSeccion = nil
        avisar(Lengua.t("puntos-trazar-ayuda"))
    }

    /// Un toque en la planta mientras se traza: el primero fija el inicio; el
    /// segundo, la seccion, y al perfil.
    func clicDeSeccion(este: Double, norte: Double) {
        guard let inicio = inicioDeSeccion else {
            inicioDeSeccion = (este, norte)
            return
        }
        let (e0, n0) = inicio
        trazandoSeccion = false
        inicioDeSeccion = nil
        if r.trazarSeccion(e0: e0, n0: n0, e1: este, n1: norte) {
            refrescarSeccion()
            modoVista = .perfil
        }
    }

    func girarSeccion(_ azimut: Double) {
        r.girarSeccion(azimut: azimut)
        refrescarSeccion()
    }

    func ponerBanda(_ b: Double) {
        r.ponerBanda(banda: b > 0 ? b : nil)
        refrescarSeccion()
    }

    /// **Importar de la estacion total** (Windows 6350065e): GSI, SDR, RAW,
    /// JobXML, DXF o CSV, como puntos tomados.
    func importar(_ urls: [URL]) {
        let avisos = urls.map { u -> String in
            let dentro = u.startAccessingSecurityScopedResource()
            defer { if dentro { u.stopAccessingSecurityScopedResource() } }
            return r.importarDeEstacion(ruta: u.path, textos: Lengua.catalogo)
        }
        cambio()
        let dicho = avisos.filter { !$0.isEmpty }
        if !dicho.isEmpty { avisar(dicho.joined(separator: " — ")) }
    }

    func deshacer() {
        if r.deshacer() { cambio() }
    }

    func exportarPdenz() { exportar(r.exportarPdenz(), nombre: "\(base)-PDENZ.csv") }
    private var guardarPendiente: DispatchWorkItem?

    init(r: ReplanteoMac, nombre: String, url: URL, nucleo: Nucleo) {
        self.r = r
        self.nombre = nombre
        self.url = url
        self.nucleo = nucleo
        vista = r.vista(filtro: "todos", buscar: "")
        let t = Timer(timeInterval: 2.5, repeats: true) { [weak self] _ in
            MainActor.assumeIsolated {
                guard let self else { return }
                if self.r.recargar() { self.refrescar() }
            }
        }
        RunLoop.main.add(t, forMode: .common)
        reloj = t
        // Los puntos con su simbolo y la leyenda desde el principio, no al
        // primer toque.
        refrescar()
    }

    /// Lo de la pantalla, otra vez del nucleo.
    func refrescar() {
        vista = r.vista(filtro: filtro, buscar: buscar)
        puntos = r.puntos()
        leyenda = r.leyenda()
        medidas = r.medidas()
        if modoVista == .perfil || seccion != nil { refrescarSeccion() }
        ficha = vista.elegido.flatMap { r.ficha(nombre: $0) }
        perfil = vista.conPerfil ? r.perfil(textos: Lengua.catalogo) : nil
    }

    /// Tras un cambio: se repinta y se guarda en un momento (juntando con lo
    /// que haya llegado).
    func cambio() {
        refrescar()
        guardarPendiente?.cancel()
        let g = DispatchWorkItem { [weak self] in MainActor.assumeIsolated { self?.guardarYa() } }
        guardarPendiente = g
        DispatchQueue.main.asyncAfter(deadline: .now() + 0.8, execute: g)
    }

    func guardarYa() {
        guardarPendiente?.cancel()
        guardarPendiente = nil
        _ = r.guardar()
        refrescar()
    }

    func cerrar() {
        fondo.apagar()
        reloj?.invalidate()
        reloj = nil
        guardarYa()
    }

    func avisar(_ t: String) {
        aviso = t
        let este = t
        DispatchQueue.main.asyncAfter(deadline: .now() + 2.6) { [weak self] in
            MainActor.assumeIsolated { if self?.aviso == este { self?.aviso = nil } }
        }
    }

    // MARK: El encuadre

    /// Todos los puntos a la vista en `tamano` (con un margen).
    func encuadrar(_ tamano: CGSize) {
        let ps = vista.puntos
        tamanoDelPlano = tamano
        movidoAMano = false
        guard !ps.isEmpty, tamano.width > 40, tamano.height > 40 else { return }
        let libre = CGSize(width: tamano.width - hueco.leading - hueco.trailing,
                           height: tamano.height - hueco.top - hueco.bottom)
        let es = ps.map(\.este), ns = ps.map(\.norte)
        let (e0, e1, n0, n1) = (es.min()!, es.max()!, ns.min()!, ns.max()!)
        centroE = (e0 + e1) / 2
        let ancho = max(e1 - e0, 1), alto = max(n1 - n0, 1)
        // Abajo van «Siguiente que falta» y «+ Punto»: los puntos, por encima.
        let botones: CGFloat = libre.height > 200 ? 56 : 0
        escala = max(min((libre.width - 80) / ancho, (libre.height - botones - 80) / alto), 1e-4)
        centroN = (n0 + n1) / 2 - Double(botones) / 2 / escala
        encuadrado = true
    }

    func encuadrarSiHaceFalta(_ tamano: CGSize) {
        if !encuadrado { encuadrar(tamano) }
    }

    func aPantalla(_ e: Double, _ n: Double, _ t: CGSize) -> CGPoint {
        let o = medio(t)
        return CGPoint(x: o.x + (e - centroE) * escala, y: o.y - (n - centroN) * escala)
    }

    func aTerreno(_ p: CGPoint, _ t: CGSize) -> (Double, Double) {
        let o = medio(t)
        return (centroE + (p.x - o.x) / escala, centroN - (p.y - o.y) / escala)
    }

    /// Lo lleva con los dedos.
    func moverElPlano(_ d: CGSize) {
        centroE -= d.width / escala
        centroN += d.height / escala
        alMoverElPlano()
    }

    /// Acerca o aleja **hacia `p`**: el terreno que hay bajo los dedos se
    /// queda bajo ellos.
    func acercarElPlano(_ factor: CGFloat, en p: CGPoint, _ t: CGSize) {
        let (e, n) = aTerreno(p, t)
        escala = min(max(escala * factor, 1e-4), 1e4)
        let o = medio(t)
        centroE = e - (p.x - o.x) / escala
        centroN = n + (p.y - o.y) / escala
        alMoverElPlano()
    }

    /// Lo mismo en la vista 3D de `t` puntos: lo de debajo de los dedos no se
    /// mueve (acercar abre la imagen desde su centro ya movido).
    func acercar3D(_ factor: Double, en p: CGPoint, _ t: CGSize) {
        let antes = camara3D
        let acercada = camaraDePuntosAcercada(c: antes, factor: factor)
        let k = Float(acercada.zoom / antes.zoom)
        let x = Float(p.x - t.width / 2) - antes.panX
        let y = Float(p.y - t.height / 2) - antes.panY
        camara3D = camaraDePuntosMovida(c: acercada, dx: x * (1 - k), dy: y * (1 - k))
    }

    func centrarEn(_ nombre: String) {
        guard let p = vista.puntos.first(where: { $0.nombre == nombre }) else { return }
        centroE = p.este
        centroN = p.norte
        movidoAMano = true
    }

    // MARK: Tocar

    /// Un toque en el plano: el punto mas cercano (a 24 pt) o una linea.
    func tocar(en q: CGPoint, _ t: CGSize) {
        if trazandoSeccion {
            let (e, n) = aTerreno(q, t)
            return clicDeSeccion(este: e, norte: n)
        }
        let cerca = vista.puntos.map { ($0, hypot(aPantalla($0.este, $0.norte, t).x - q.x, aPantalla($0.este, $0.norte, t).y - q.y)) }
            .filter { $0.1 < 24 }
            .min { $0.1 < $1.1 }
        if let c = cerca, seVe(c.0.nombre) {
            if midiendo { return tocarEnVista(c.0.nombre) }
            elegir(c.0.nombre)
            despejar(c.0, t)
            return
        }
        if vista.trazando == nil, vista.eligiendo == nil, let l = lineaCercana(q, t) {
            r.elegirLinea(id: l)
            refrescar()
            return
        }
        r.tocar(nombre: nil)
        if vista.lineaElegida != nil { r.elegirLinea(id: nil) }
        refrescar()
    }

    private func lineaCercana(_ q: CGPoint, _ t: CGSize) -> String? {
        var mejor: (String, CGFloat)?
        for l in vista.lineas {
            var ps = zip(l.este, l.norte).map { aPantalla($0, $1, t) }
            if l.cerrada, let f = ps.first { ps.append(f) }
            for (a, b) in zip(ps, ps.dropFirst()) {
                let d = Self.distancia(q, a, b)
                if d < 16, d < (mejor?.1 ?? .infinity) { mejor = (l.id, d) }
            }
        }
        return mejor?.0
    }

    private static func distancia(_ p: CGPoint, _ a: CGPoint, _ b: CGPoint) -> CGFloat {
        let ab = CGPoint(x: b.x - a.x, y: b.y - a.y)
        let l2 = ab.x * ab.x + ab.y * ab.y
        let t = l2 > 0 ? max(0, min(1, ((p.x - a.x) * ab.x + (p.y - a.y) * ab.y) / l2)) : 0
        return hypot(p.x - (a.x + ab.x * t), p.y - (a.y + ab.y * t))
    }

    func elegir(_ nombre: String) {
        r.tocar(nombre: nombre)
        // Trazando o uniendo por toques, cambia el avance: se guarda.
        if vista.trazando != nil || vista.union == "toques" || vista.eligiendo != nil { cambio() } else { refrescar() }
    }

    // MARK: Lo que se hace

    func alternar(_ nombre: String) {
        r.alternar(nombre: nombre)
        cambio()
    }

    func siguiente() {
        let n = r.siguiente()
        refrescar()
        if let n { mostrar(n) } else { avisar(Lengua.t("replanteo-todos-hechos")) }
    }

    func copiar(_ p: PuntoReplanteo) {
        var t = "\(p.textoNorte), \(p.textoEste)"
        if let z = p.textoCota { t += ", \(z)" }
        UIPasteboard.general.string = t
        avisar(Lengua.t("replanteo-copiado", ["texto": t]))
    }

    func nuevoPunto() {
        formulario = r.abrirFormulario(tomado: nil)
    }

    func editar(_ nombre: String) {
        formulario = r.abrirFormulario(tomado: nombre)
    }

    /// Lo que falta para guardar, dicho (`nil`: se puede).
    func falta(_ f: FormularioReplanteo) -> String? {
        switch r.revisarPunto(nombre: f.nombre, este: f.este, norte: f.norte, cota: f.cota, id: f.id) {
        case nil: nil
        case .nombre: Lengua.t("levantamiento-falta-nombre")
        case .nombreUsado: Lengua.t("levantamiento-nombre-repetido")
        case .este: Lengua.t("levantamiento-falta-numero", ["campo": "E"])
        case .norte: Lengua.t("levantamiento-falta-numero", ["campo": "N"])
        case .cota: Lengua.t("levantamiento-falta-numero", ["campo": "Z"])
        }
    }

    /// `false` si no se pudo (falta una cifra o el nombre ya existe).
    func guardarFormulario(_ f: FormularioReplanteo, otro: Bool) -> Bool {
        if let t = falta(f) {
            avisar(t)
            return false
        }
        guard r.guardarFormulario(formulario: f) else {
            avisar(Lengua.t("levantamiento-nombre-repetido"))
            return false
        }
        formulario = otro ? r.formularioParaOtro(formulario: f) : nil
        cambio()
        return true
    }

    func hacer(_ f: (ReplanteoMac) -> Void) {
        f(r)
        cambio()
    }

    // MARK: Exportar

    /// El texto a un fichero de paso y la hoja de compartir del sistema.
    func exportar(_ texto: String, nombre: String) {
        let u = FileManager.default.temporaryDirectory.appendingPathComponent(nombre)
        do {
            try Data(texto.utf8).write(to: u, options: .atomic)
        } catch {
            avisar(Lengua.t("replanteo-no-se-guardo", ["motivo": error.localizedDescription]))
            return
        }
        let a = UIActivityViewController(activityItems: [u], applicationActivities: nil)
        a.popoverPresentationController?.sourceView = ArribaUIKit.controladorDeArriba()?.view
        a.popoverPresentationController?.sourceRect = CGRect(x: 40, y: 40, width: 1, height: 1)
        ArribaUIKit.presentar(a)
    }

    var base: String { (nombre as NSString).deletingPathExtension }

    func exportarCsv() {
        let desfase = Int64(TimeZone.current.secondsFromGMT()) * 1000
        exportar(r.exportarCsv(desfaseMs: desfase, hecho: Lengua.t("replanteo-estado-hecho"), falta: Lengua.t("replanteo-estado-falta")),
                 nombre: "\(base)-avance.csv")
    }

    func exportarPnezd() { exportar(r.exportarPnezd(), nombre: "\(base)-PNEZD.csv") }
    func exportarDxf() { exportar(r.exportarDxf(), nombre: "\(base).dxf") }
}

/// **El visor de los puntos** de un levantamiento: uno mas de la app, que se
/// deja abierto con los otros (`Raiz/VisoresAbiertos.swift`) y se saca a otra
/// ventana en el iPad. Si no se lee como puntos, se abre en su visor de siempre.
struct VisorDePuntos: View {
    let url: URL
    let titulo: String
    let nucleo: Nucleo
    @EnvironmentObject private var nav: Navegacion
    @State private var modelo: ModeloReplanteo?

    var body: some View {
        Group {
            if let modelo {
                ReplanteoIPad(m: modelo)
                    // Escondido sigue vivo: que lo apuntado quede en el disco.
                    .onReceive(NotificationCenter.default.publisher(for: .pindeskVisorSeEsconde)) { n in
                        if n.object as? String == Visor.puntos(url: url, titulo: titulo).id { modelo.guardarYa() }
                    }
            } else {
                VStack(spacing: 0) {
                    BarraVisorIPad(tipo: "", icono: "scope", titulo: titulo, archivo: url.lastPathComponent) {}
                    ProgressView().frame(maxWidth: .infinity, maxHeight: .infinity)
                }
            }
        }
        .task {
            guard modelo == nil else { return }
            let (ruta, nombre, nucleo) = (url.path, titulo, self.nucleo)
            let r = await Task.detached(priority: .userInitiated) {
                try? nucleo.abrirReplanteo(ruta: ruta, nombre: nombre)
            }.value
            guard !Task.isCancelled else { return }
            if let r {
                modelo = ModeloReplanteo(r: r, nombre: nombre, url: url, nucleo: nucleo)
            } else {
                nav.abrirFichero(url, titulo: nombre, sinReplanteo: true)
            }
        }
    }
}

/// La pantalla.
struct ReplanteoIPad: View {
    @ObservedObject var m: ModeloReplanteo
    @EnvironmentObject private var nav: Navegacion
    @Environment(\.horizontalSizeClass) private var clase
    @State private var eligiendo: Eleccion?
    @State private var porCodigo = false
    @State private var umbrales = false
    @State private var importando = false
    /// La lista y el buscador (la barra del nombre), con la lupa.
    @StateObject private var buscador = BuscarEnElVisor()
    /// Lo que ocupan arriba la barra y los mandos.
    @State private var arribaMedido: CGFloat = 0
    /// Lo que ocupan abajo la tarjeta, las medidas y el perfil.
    @State private var tapadoAbajo: CGFloat = 0
    /// La mano del boton de pantalla completa.
    @AppStorage("pindesk.limpio.izquierda") private var izquierda = false
    /// Si se mueve el plano (entonces, a pantalla completa).
    @ObservedObject private var quietud: QuietudDelVisor

    init(m: ModeloReplanteo) {
        self.m = m
        _quietud = ObservedObject(wrappedValue: m.quietud)
    }

    enum Eleccion: Identifiable {
        case estacion, atras, malla, union
        var id: Int { hashValue }
    }

    var body: some View {
        Group {
            if m.vista.puntos.isEmpty && m.vista.tomados == 0 {
                VStack(spacing: 0) {
                    barra
                    vacio
                }
            } else {
                GeometryReader { geo in entero(geo) }
            }
        }
        .background(Color(uiColor: .systemBackground).ignoresSafeArea())
        .overlay(alignment: .bottom) {
            if let a = m.aviso {
                Text(a).font(.callout).padding(.horizontal, 14).padding(.vertical, 8)
                    .background(.regularMaterial, in: Capsule()).padding(.bottom, 24)
            }
        }
        .sheet(item: Binding(get: { m.formulario.map { CajaFormulario(f: $0) } },
                             set: { if $0 == nil { m.formulario = nil } })) { c in
            FormularioPuntoIPad(m: m, f: c.f)
        }
        .confirmationDialog(tituloDeEleccion, isPresented: Binding(get: { eligiendo != nil }, set: { if !$0 { eligiendo = nil } }),
                            titleVisibility: .visible) { opcionesDeEleccion }
        .sheet(isPresented: $porCodigo) { PorCodigoIPad(m: m) }
        .sheet(isPresented: $umbrales) { UmbralesIPad(m: m) }
        .sheet(isPresented: $m.eligiendoSistema) {
            HojaDeSistema(propuesto: m.r.sistemaPropuesto()) { m.elegirSistema($0) }
                .padding()
                .presentationDetents([.medium])
        }
        .fileImporter(isPresented: $importando, allowedContentTypes: [.data, .commaSeparatedText, .plainText, .xml],
                      allowsMultipleSelection: true) { res in
            if case let .success(urls) = res { m.importar(urls) }
        }
        .onAppear {
            buscador.invitacion = Lengua.t("replanteo-buscar")
            buscador.alAbrir = { quietud.buscando = true }
            buscador.alBuscar = { q in
                m.buscar = q
                if !q.isEmpty { buscador.decir(m.vista.lista.count, 0) }
            }
            buscador.alCerrar = {
                m.buscar = ""
                quietud.buscando = false
            }
            // Las capturas (`-PixPinModo puntos`, `puntos-lista`, `puntos-limpio`).
            let modo = UserDefaults.standard.string(forKey: "PixPinModo")
            guard ["puntos", "puntos-lista", "puntos-limpio"].contains(modo) else { return }
            DispatchQueue.main.asyncAfter(deadline: .now() + 2) {
                MainActor.assumeIsolated {
                    if modo == "puntos-lista" { buscador.abrir() } else if let n = m.vista.lista.dropFirst(9).first { ver(n) }
                    if modo == "puntos-limpio" { quietud.limpiar() }
                }
            }
        }
        .onDisappear { m.cerrar() }
    }

    /// **De borde a borde**: el plano llena la pantalla; la barra, los mandos
    /// y la ficha van encima y se van mientras se mueve.
    private func entero(_ geo: GeometryProxy) -> some View {
        let reloj = MargenDelReloj.arriba(geo.safeAreaInsets.top, ancho: geo.size.width)
        let ficha = altoDelPerfil
        return ZStack(alignment: .top) {
            Group {
                switch m.modoVista {
                case .plano: PlanoReplanteoIPad(m: m)
                case .tres: Vista3DDePuntos(m: m, quietud: quietud)
                case .perfil:
                    PerfilDeSeccion(m: m)
                        .padding(.top, m.hueco.top)
                        .padding(.bottom, m.hueco.bottom)
                        .padding(.trailing, m.hueco.trailing)
                }
            }
            .ignoresSafeArea()
            VStack(spacing: 0) {
                barra
                if buscador.abierto { panel } else { filaDeVistas }
            }
            .fixedSize(horizontal: false, vertical: true)
            .onGeometryChange(for: CGFloat.self, of: { $0.size.height }) { arribaMedido = $0 }
            .seVaAlMoverse(quietud.moviendo)
            abajo
        }
        .overlay { BotonDeLimpio(quietud: quietud, puede: m.perfil == nil && m.modoVista != .perfil, opciones: rapidas,
                                 // Buscando, la ✕ es la de la busqueda; el teclado sube lo de abajo.
                                 cerrable: !buscador.abierto, tapado: tapadoAbajo) }
        .pantallaCompleta(quietud.moviendo)
        .alBuscar(buscador)
        .onChange(of: EdgeInsets(top: arribaMedido + reloj, leading: 0, bottom: ficha + geo.safeAreaInsets.bottom, trailing: 0),
                  initial: true) { _, h in
            m.ponerHueco(h)
        }
    }

    /// Lo del boton de pantalla completa, al tirar de el.
    private var rapidas: [OpcionRapida] {
        let tres = m.modoVista == .tres
        let todas: [OpcionRapida] = [
            OpcionRapida(icono: "ruler", nombre: "Medir", puesta: m.midiendo) { m.midiendo.toggle() },
            OpcionRapida(icono: tres ? "map" : "cube", nombre: tres ? "Planta" : "3D") { m.modoVista = tres ? .plano : .tres },
            OpcionRapida(icono: "globe.americas", nombre: "Satélite", puesta: m.satelite) { m.alternarSatelite() },
            OpcionRapida(icono: "magnifyingglass", nombre: "Buscar") {
                buscador.abrir()
            },
            .noche,
        ]
        return MapaDeSatelite.sePuede() ? todas : todas.filter { $0.icono != "globe.americas" }
    }

    /// Lo que ocupa abajo el perfil, si se ve. (La tarjeta del elegido no
    /// cuenta: el plano no se mueve al tocar un punto.)
    private var altoDelPerfil: CGFloat { m.perfil == nil ? 0 : (clase == .compact ? 300 : 320) }

    /// Los botones del plano, la tarjeta del elegido, las medidas y el perfil.
    /// **La tarjeta se ve tambien a pantalla completa** (el usuario, 28-dic):
    /// alli solo el punto y sus coordenadas, y se va mientras se mueve.
    private var abajo: some View {
        VStack(spacing: 0) {
            mandosDelPlano
                .padding(.top, arribaMedido)
                .frame(maxHeight: .infinity)
                .modifier(SeQuedaMidiendo(quietud: quietud, midiendo: m.midiendo))
            VStack(spacing: 0) {
                tarjeta
                    .seVaAlMoverse(quietud.seMueve)
                Group {
                    if m.midiendo { PanelDeMedidas(m: m).background(.bar) }
                    if m.perfil != nil {
                        PanelDelPerfilIPad(m: m, umbrales: $umbrales).frame(height: altoDelPerfil).background(fondoDeFicha)
                    }
                }
                .modifier(SeQuedaMidiendo(quietud: quietud, midiendo: m.midiendo))
            }
            .onGeometryChange(for: CGFloat.self, of: { $0.size.height }) { tapadoAbajo = $0 }
        }
    }

    /// El punto o la linea elegidos, en una tarjeta pequeña.
    @ViewBuilder private var tarjeta: some View {
        Group {
            if let f = m.ficha {
                TarjetaPuntoIPad(m: m, f: f, breve: quietud.limpio)
            } else if let id = m.vista.lineaElegida, let l = m.vista.lineas.first(where: { $0.id == id }) {
                TarjetaLineaIPad(m: m, l: l, breve: quietud.limpio)
            }
        }
        .frame(maxWidth: 480)
        .shadow(color: .black.opacity(0.16), radius: 10, y: 3)
        .padding(.horizontal, 10).padding(.bottom, 8)
        .onGeometryChange(for: CGFloat.self, of: { $0.size.height }) { m.altoTarjeta = $0 }
        .transition(.move(edge: .bottom).combined(with: .opacity))
    }

    private var fondoDeFicha: some View {
        Color(uiColor: .systemBackground).ignoresSafeArea(edges: .bottom)
    }

    // MARK: El visor v2 (Windows 0.25.2): planta, 3D o perfil por seccion

    private var filaDeVistas: some View {
            HStack(spacing: 8) {
                Picker("", selection: Binding(get: { m.modoVista }, set: { v in
                    m.modoVista = v
                    if v == .perfil { m.refrescarSeccion() }
                })) {
                    Text(Lengua.t("puntos-vista-plano")).tag(VistaDePuntos.plano)
                    Text(Lengua.t("puntos-vista-3d")).tag(VistaDePuntos.tres)
                    Text(Lengua.t("puntos-vista-perfil")).tag(VistaDePuntos.perfil)
                }
                .pickerStyle(.segmented).labelsHidden().fixedSize()
                Toggle(isOn: $m.midiendo) { Image(systemName: "ruler") }
                    .toggleStyle(.button)
                    .accessibilityLabel(Lengua.t("puntos-medir"))
                if MapaDeSatelite.sePuede() {
                Toggle(isOn: Binding(get: { m.satelite }, set: { _ in m.alternarSatelite() })) {
                    Image(systemName: "globe.americas")
                }
                .toggleStyle(.button)
                .accessibilityLabel(Lengua.t("satelite-boton"))
                .contextMenu { Button(Lengua.t("civil-sistema")) { m.eligiendoSistema = true } }
                }
            }
            .padding(4)
            .cristal(RoundedRectangle(cornerRadius: 12))
            .frame(maxWidth: .infinity, alignment: .leading)
            .padding(.horizontal, 10).padding(.vertical, 6)
    }

    /// La leyenda: tocar muestra u oculta la categoria; mantener, solo esa
    /// (Windows 79a54c7d). Lo de fuera queda atenuado.
    @ViewBuilder private var leyenda: some View {
        if m.leyenda.count > 1 {
            ScrollView(.horizontal, showsIndicators: false) {
                HStack(spacing: 6) {
                    ForEach(m.leyenda, id: \.clave) { e in
                        HStack(spacing: 4) {
                            SimboloDeLeyenda(entrada: e)
                            Text("\(e.clave.isEmpty ? "—" : e.clave) \(e.cuantos)").font(.caption)
                        }
                        .padding(.horizontal, 9).padding(.vertical, 5)
                        .background(.thinMaterial, in: Capsule())
                        .opacity(e.seVe ? 1 : 0.35)
                        .contentShape(Capsule())
                        .onTapGesture { m.r.alternarCategoria(clave: e.clave); m.refrescar() }
                        .onLongPressGesture { m.r.soloCategoria(clave: e.clave); m.refrescar() }
                    }
                    if m.r.filtroActivo() {
                        Button(Lengua.t("replanteo-todos", ["n": m.puntos.count])) { m.r.quitarFiltro(); m.refrescar() }
                            .font(.caption)
                    }
                }
                .padding(.horizontal, 14)
            }
        }
    }

    // MARK: Arriba

    /// La barra de todos los visores; compartir (exportar) siempre lo ultimo.
    private var barra: some View {
        BarraVisorIPad(tipo: contador, icono: "scope", titulo: m.nombre, archivo: m.url.lastPathComponent) {
            Button { m.hacer { $0.cambiarEjes() } } label: {
                Text(m.vista.ejes).font(.system(size: 14, weight: .bold)).frame(minWidth: 38, minHeight: 38)
            }
            .accessibilityLabel(Lengua.t("replanteo-ejes"))
            Button { buscador.abrir() } label: { IconoDeBarra("magnifyingglass") }
                .keyboardShortcut("f", modifiers: .command)
                .accessibilityLabel(Lengua.t("replanteo-buscar"))
            menuExportar
        } mas: {
            contenidoMas
        }
        .conBuscador(buscador)
        .padding(.bottom, 4)
    }

    private var menuExportar: some View {
        Menu {
            Button(Lengua.t("replanteo-exportar")) { m.exportarCsv() }
            Button(Lengua.t("levantamiento-exportar-pnezd")) { m.exportarPnezd() }
            Button(Lengua.t("levantamiento-exportar-dxf")) { m.exportarDxf() }
            Button("PDENZ") { m.exportarPdenz() }
        } label: {
            IconoDeBarra("square.and.arrow.up")
        }
        .accessibilityLabel(Lengua.t("replanteo-exportar"))
    }

    private var contador: String {
        var t = Lengua.t("replanteo-contador", ["hechos": m.vista.hechos, "total": m.vista.total])
        if m.vista.tomados > 0 { t += " · " + Lengua.t("levantamiento-tomados", ["n": m.vista.tomados]) }
        if m.vista.omitidas > 0 { t += " · " + Lengua.t("replanteo-omitidas", ["n": m.vista.omitidas]) }
        if let s = m.vista.sistema { t += " · " + s }
        return t
    }

    @ViewBuilder private var contenidoMas: some View {
        // En el iPhone la barra solo lleva el nombre: la cuenta, aqui.
        Section(contador) {
            Button { eligiendo = .estacion } label: { Label(Lengua.t("replanteo-estacion"), systemImage: "scope") }
            Button { eligiendo = .atras } label: { Label(Lengua.t("replanteo-atras"), systemImage: "arrow.uturn.backward.circle") }
            Button { eligiendo = .malla } label: { Label(Lengua.t("replanteo-malla"), systemImage: "grid") }
            Button { eligiendo = .union } label: { Label(Lengua.t("replanteo-unir"), systemImage: "point.3.connected.trianglepath.dotted") }
            Button { porCodigo = true } label: { Label(Lengua.t("levantamiento-por-codigo"), systemImage: "link") }
        }
        Section {
            Button {
                m.hacer { $0.empezarAElegir() }
                m.avisar(Lengua.t("perfil-toca-puntos"))
            } label: { Label(Lengua.t("perfil-elegir"), systemImage: "chart.xyaxis.line") }
            Button {
                if !m.r.verPerfilDeLaUnion() { m.avisar(Lengua.t("perfil-sin-puntos")) }
                m.refrescar()
            } label: { Label(Lengua.t("perfil-de-la-union"), systemImage: "chart.line.uptrend.xyaxis") }
            Button { m.empezarSeccion() } label: { Label(Lengua.t("puntos-trazar-seccion"), systemImage: "line.diagonal") }
            Button { m.eligiendoSistema = true } label: { Label(Lengua.t("civil-sistema"), systemImage: "globe") }
            Toggle(isOn: $m.colorPorCota) { Label(Lengua.t("puntos-color-por-cota"), systemImage: "paintpalette") }
            Picker(selection: $m.exageracion) {
                ForEach([1.0, 2.0, 5.0, 10.0, 20.0], id: \.self) { e in Text("×\(Int(e))").tag(e) }
            } label: { Label(Lengua.t("puntos-exageracion"), systemImage: "arrow.up.and.down") }
        }
        Section {
            Button { importando = true } label: { Label(Lengua.t("levantamiento-importar"), systemImage: "square.and.arrow.down") }
            Button { m.deshacer() } label: { Label(Lengua.t("levantamiento-deshacer"), systemImage: "arrow.uturn.backward") }
        }
        Section {
            Button { nav.abrir(.modelo3d(url: m.url, titulo: m.nombre)) } label: { Label(Lengua.t("replanteo-en-3d"), systemImage: "cube") }
            Button { nav.abrir(.vistaRapida(url: m.url)) } label: { Label(Lengua.t("replanteo-como-tabla"), systemImage: "tablecells") }
        }
    }

    private var vacio: some View {
        VStack(spacing: 18) {
            Spacer()
            Text(Lengua.t("levantamiento-vacio")).font(.title3).multilineTextAlignment(.center).padding(.horizontal, 30)
            Button { m.nuevoPunto() } label: { Text(Lengua.t("levantamiento-punto")).font(.headline).padding(.horizontal, 16) }
                .buttonStyle(.borderedProminent)
            Spacer()
        }
        .frame(maxWidth: .infinity)
    }

    // MARK: Elegir (estacion, atras, malla, union)

    private var tituloDeEleccion: String {
        switch eligiendo {
        case .estacion: Lengua.t("replanteo-estacion")
        case .atras: Lengua.t("replanteo-atras")
        case .malla: Lengua.t("replanteo-malla")
        case .union: Lengua.t("replanteo-unir")
        case nil: ""
        }
    }

    @ViewBuilder private var opcionesDeEleccion: some View {
        switch eligiendo {
        case .estacion:
            Button(Lengua.t("replanteo-automatica")) { m.hacer { $0.ponerEstacion(nombre: nil) } }
            if let e = m.vista.elegido {
                Button("\(e) (\(Lengua.t("replanteo-estacion")))") { m.hacer { $0.ponerEstacion(nombre: e) } }
            }
        case .atras:
            Button(Lengua.t("replanteo-automatica")) { m.hacer { $0.ponerAtrasAutomatico() } }
            Button(Lengua.t("replanteo-ninguno")) { m.hacer { $0.ponerAtras(nombre: nil) } }
            if let e = m.vista.elegido {
                Button("\(e) (\(Lengua.t("replanteo-atras")))") { m.hacer { $0.ponerAtras(nombre: e) } }
            }
        case .malla:
            Button(Lengua.t("replanteo-sin-malla")) { m.hacer { $0.ponerMalla(paso: nil) } }
            Button(Lengua.t("replanteo-malla-auto")) { m.hacer { $0.ponerMalla(paso: 0) } }
            ForEach([1.0, 5, 10, 20, 50, 100], id: \.self) { v in
                Button("\(Int(v)) m") { m.hacer { $0.ponerMalla(paso: v) } }
            }
        case .union:
            Button(Lengua.t("replanteo-unir-no")) { m.hacer { $0.ponerUnion(modo: "no") } }
            Button(Lengua.t("replanteo-unir-archivo")) { m.hacer { $0.ponerUnion(modo: "archivo") } }
            Button(Lengua.t("replanteo-unir-toques")) {
                m.hacer { $0.ponerUnion(modo: "toques") }
                m.avisar(Lengua.t("replanteo-toca-para-unir"))
            }
            if m.vista.union == "toques" && !m.vista.unidosEste.isEmpty {
                Button(Lengua.t("replanteo-borrar-trazo"), role: .destructive) { m.hacer { $0.borrarTrazo() } }
            }
        case nil:
            EmptyView()
        }
    }

    // MARK: El plano

    /// Los botones de encima del plano (en el 3D y el perfil, los suyos).
    @ViewBuilder private var mandosDelPlano: some View {
        if m.modoVista == .plano { mandosDeLaPlanta } else { Color.clear.allowsHitTesting(false) }
    }

    private var mandosDeLaPlanta: some View {
        ZStack(alignment: .topTrailing) {
            Color.clear.allowsHitTesting(false)
            VStack(spacing: 10) {
                redondo(m.vista.malla != nil ? "grid" : "grid.circle", Lengua.t("replanteo-malla"), m.vista.malla != nil) {
                    m.hacer { $0.ponerMalla(paso: m.vista.malla == nil ? 0 : nil) }
                }
                redondo("point.3.connected.trianglepath.dotted", Lengua.t("replanteo-unir"), m.vista.union != "no") {
                    eligiendo = .union
                }
                redondo("scribble", Lengua.t("levantamiento-linea"), m.vista.trazando != nil) {
                    if m.vista.trazando == nil {
                        m.hacer { $0.empezarLinea() }
                    } else {
                        m.hacer { $0.terminarLinea(cerrar: false) }
                    }
                }
                redondo("arrow.up.left.and.arrow.down.right", Lengua.t("replanteo-encuadrar"), false) {
                    NotificationCenter.default.post(name: PlanoReplanteoIPad.encuadrar, object: nil)
                }
            }
            .padding(12)
        }
        .overlay(alignment: .bottom) {
            VStack(spacing: 8) {
                if m.vista.trazando != nil { barraDeLinea }
                if let e = m.vista.eligiendo { barraDeElegir(e) }
                HStack(spacing: 10) {
                    if m.vista.faltan > 0 {
                        Button { m.siguiente() } label: {
                            Text(Lengua.t("replanteo-siguiente")).font(.subheadline.weight(.semibold))
                                .padding(.horizontal, 14).frame(height: 38).contentShape(Capsule())
                        }
                        .buttonStyle(.plain)
                        .cristal(Capsule(), interactivo: true)
                    }
                    Button { m.nuevoPunto() } label: {
                        Text(Lengua.t("levantamiento-punto")).font(.subheadline.weight(.semibold))
                            .padding(.horizontal, 14).frame(height: 38).contentShape(Capsule())
                    }
                    .buttonStyle(.plain)
                    .cristal(Capsule(), interactivo: true)
                }
            }
            .padding(12)
            // El canto es de la columna de abajo (la ✕).
            .padding(izquierda ? .leading : .trailing, clase == .compact ? 48 : 0)
        }
    }

    private func redondo(_ simbolo: String, _ texto: String, _ activo: Bool, _ accion: @escaping () -> Void) -> some View {
        Button(action: accion) {
            Image(systemName: simbolo).font(.system(size: 17, weight: .semibold))
                .frame(width: 44, height: 44)
                .foregroundStyle(activo ? Color.white : Color.primary)
                .background(activo ? Color.accentColor : Color(uiColor: .secondarySystemBackground), in: Circle())
                .shadow(color: .black.opacity(0.15), radius: 3, y: 1)
        }
        .accessibilityLabel(texto)
    }

    private var barraDeLinea: some View {
        let l = m.vista.lineas.first { $0.id == m.vista.trazando }
        let n = l?.nombres.count ?? 0
        return HStack(spacing: 8) {
            Text(n == 0 ? Lengua.t("levantamiento-toca-puntos")
                 : Lengua.t("levantamiento-linea-en-curso", ["n": n, "largo": String(format: "%.2f", l?.largo ?? 0)]))
                .font(.callout).lineLimit(2)
            Spacer()
            Button(Lengua.t("levantamiento-deshacer")) { m.hacer { $0.deshacerEnLinea() } }.disabled(n == 0)
            Button(Lengua.t("levantamiento-cerrar")) { m.hacer { $0.terminarLinea(cerrar: true) } }.disabled(n < 3)
            Button(Lengua.t("levantamiento-terminar")) { m.hacer { $0.terminarLinea(cerrar: false) } }
                .buttonStyle(.borderedProminent)
        }
        .padding(10)
        .background(.regularMaterial, in: RoundedRectangle(cornerRadius: 14))
    }

    private func barraDeElegir(_ n: [String]) -> some View {
        HStack(spacing: 8) {
            Text(n.isEmpty ? Lengua.t("perfil-toca-puntos") : Lengua.t("perfil-elegidos", ["n": n.count]) + " · " + n.joined(separator: " – "))
                .font(.callout).lineLimit(2)
            Spacer()
            Button(Lengua.t("levantamiento-deshacer")) { m.hacer { $0.deshacerElegido() } }.disabled(n.isEmpty)
            Button(Lengua.t("levantamiento-cancelar")) { m.hacer { $0.cancelarElegir() } }
            Button(Lengua.t("perfil-de-puntos")) {
                if !m.r.perfilDeLosElegidos() { m.avisar(Lengua.t("perfil-sin-puntos")) }
                m.cambio()
            }
            .buttonStyle(.borderedProminent)
            .disabled(n.count < 2)
        }
        .padding(10)
        .background(.regularMaterial, in: RoundedRectangle(cornerRadius: 14))
    }

    // MARK: La lista y el buscador (la lupa)

    private var panel: some View {
        VStack(spacing: 10) {
            Picker("", selection: $m.filtro) {
                Text(Lengua.t("replanteo-todos", ["n": m.vista.puntos.count])).tag("todos")
                Text(Lengua.t("replanteo-faltan", ["n": m.vista.faltan])).tag("faltan")
                Text(Lengua.t("replanteo-hechos", ["n": m.vista.hechos])).tag("hechos")
                Text(Lengua.t("levantamiento-tomados", ["n": m.vista.tomados])).tag("tomados")
            }
            .pickerStyle(.segmented)
            .padding(.horizontal, 14)
            leyenda
            List(m.vista.lista, id: \.self) { n in
                filaDeLista(n)
            }
            .listStyle(.plain)
            .scrollContentBackground(.hidden)
            .scrollDismissesKeyboard(.immediately)
        }
        .padding(.vertical, 12)
        .frame(height: 340)
        .frame(maxWidth: 560)
        .cristal(RoundedRectangle(cornerRadius: 24, style: .continuous))
        .padding(.horizontal, 10)
    }

    /// Se cierra la lista y se ve donde esta.
    private func ver(_ n: String) {
        buscador.cerrar()
        m.elegir(n)
        m.mostrar(n)
    }

    @ViewBuilder private func filaDeLista(_ n: String) -> some View {
        let p = m.vista.puntos.first { $0.nombre == n }
        Button { ver(n) } label: {
            HStack(spacing: 10) {
                Image(systemName: p?.hecho == true ? "checkmark.circle.fill" : (p?.tomado == true ? "plus.diamond" : "circle"))
                    .foregroundStyle(p?.hecho == true ? Color.green : (p?.tomado == true ? Color.blue : Color.secondary))
                VStack(alignment: .leading, spacing: 1) {
                    Text(n).font(.body.weight(m.vista.elegido == n ? .bold : .regular))
                    if let d = p?.descripcion, !d.isEmpty { Text(d).font(.caption).foregroundStyle(.secondary) }
                }
                Spacer()
                if let p { Text("\(p.textoNorte)  \(p.textoEste)").font(.caption.monospacedDigit()).foregroundStyle(.secondary) }
            }
            .contentShape(Rectangle())
        }
        .buttonStyle(.plain)
        .swipeActions {
            if p?.cuenta == true {
                Button(p?.hecho == true ? Lengua.t("replanteo-estado-falta") : Lengua.t("replanteo-marcar-hecho")) { m.alternar(n) }
                    .tint(.green)
            }
        }
    }
}

/// El formulario, para `sheet(item:)`.
private struct CajaFormulario: Identifiable {
    let f: FormularioReplanteo
    var id: String { f.id ?? "nuevo" }
}

/// Un aro que late tres veces alrededor del punto pedido.
struct AroQueLate: View {
    @State private var abierto = false

    var body: some View {
        ZStack {
            Circle().stroke(Color.accentColor, lineWidth: 4).frame(width: 34, height: 34)
            Circle().stroke(Color.accentColor, lineWidth: 3).frame(width: 34, height: 34)
                .scaleEffect(abierto ? 3.2 : 1).opacity(abierto ? 0 : 0.9)
        }
        .allowsHitTesting(false)
        .accessibilityHidden(true)
        .onAppear { withAnimation(.easeOut(duration: 1).repeatCount(3, autoreverses: false)) { abierto = true } }
    }
}

// MARK: - El plano

/// **El plano a escala**: la malla, la escala, el norte, lo unido, las
/// lineas y los puntos con sus nombres; arrastrar mueve, pellizcar acerca y
/// un toque elige.
struct PlanoReplanteoIPad: View {
    @ObservedObject var m: ModeloReplanteo
    @ObservedObject private var fondo: FondoSatelite

    init(m: ModeloReplanteo) {
        self.m = m
        _fondo = ObservedObject(wrappedValue: m.fondo)
    }
    static let encuadrar = Notification.Name("pindesk.replanteo.encuadrar")
    @Environment(\.colorScheme) private var esquema

    var body: some View {
        GeometryReader { geo in
            let t = geo.size
            Canvas { ctx, tam in
                pintar(&ctx, tam)
            }
            .background(Color(uiColor: TonoDelVisor.puntos))
            .contentShape(Rectangle())
            .moverYAcercar { d, _ in
                m.moverElPlano(d)
            } acercar: { f, q in
                m.quietud.acercado()
                m.acercarElPlano(f, en: q, t)
            }
            .onTapGesture(coordinateSpace: .local) { q in m.tocar(en: q, t) }
            .overlay(alignment: .topLeading) {
                if let s = m.senalado, let p = m.puntos.first(where: { $0.nombre == s.nombre }) {
                    AroQueLate().position(m.aPantalla(p.este, p.norte, t)).id(s.id)
                }
            }
            .overlay(alignment: .bottomTrailing) {
                if m.satelite {
                    Text(MapaDeSatelite.atribucion).font(.system(size: 9)).foregroundStyle(.secondary)
                        .padding(4).background(.thinMaterial, in: RoundedRectangle(cornerRadius: 4)).padding(6)
                        .padding(.bottom, m.hueco.bottom).padding(.trailing, m.hueco.trailing)
                }
            }
            .overlay(alignment: .top) {
                if m.satelite, fondo.llegadas >= 0, fondo.capa.sinRed() {
                    Text(Lengua.t("satelite-sin-red")).font(.caption)
                        .padding(6).background(.thinMaterial, in: RoundedRectangle(cornerRadius: 6)).padding(6)
                        .padding(.top, m.hueco.top)
                }
            }
            .onAppear { m.encuadrarSiHaceFalta(t) }
            .onChange(of: t) { _, nuevo in m.ponerTamano(nuevo) }
            .onReceive(NotificationCenter.default.publisher(for: Self.encuadrar)) { _ in m.encuadrar(t) }
        }
    }

    private func pintar(_ c: inout GraphicsContext, _ t: CGSize) {
        let v = m.vista
        // El satelite, debajo de todo, encajado al metro: el este y el norte
        // del pixel (0, 0) y los metros de un pixel.
        if m.satelite, let s = m.sistema, m.escala > 0, fondo.llegadas >= 0 {
            let vs = VistaDeSatelite(
                ancho: UInt32(max(t.width, 1)), alto: UInt32(max(t.height, 1)),
                este0: m.centroE - Double(m.medio(t).x) / m.escala,
                norte0: m.centroN + Double(m.medio(t).y) / m.escala,
                metrosPorPixel: 1 / m.escala, sistema: s)
            fondo.pintar(c, vista: vs, tam: t, velo: Color(uiColor: TonoDelVisor.puntos))
        }
        if let paso = v.malla { malla(&c, t, paso: paso) }
        // Lo unido.
        if v.unidosEste.count >= 2 {
            var p = Path()
            for (i, (e, n)) in zip(v.unidosEste, v.unidosNorte).enumerated() {
                let q = m.aPantalla(e, n, t)
                if i == 0 { p.move(to: q) } else { p.addLine(to: q) }
            }
            c.stroke(p, with: .color(.orange.opacity(0.8)), style: StrokeStyle(lineWidth: 2, dash: [6, 4]))
        }
        // Las lineas del levantamiento.
        for l in v.lineas {
            var p = Path()
            for (i, (e, n)) in zip(l.este, l.norte).enumerated() {
                let q = m.aPantalla(e, n, t)
                if i == 0 { p.move(to: q) } else { p.addLine(to: q) }
            }
            if l.cerrada { p.closeSubpath() }
            let elegida = l.id == v.lineaElegida || l.id == v.trazando
            c.stroke(p, with: .color(elegida ? .accentColor : .blue.opacity(0.75)), lineWidth: elegida ? 3.5 : 2)
        }
        // Los elegidos para un perfil, en orden.
        if let el = v.eligiendo, el.count >= 2 {
            var p = Path()
            for (i, n) in el.enumerated() {
                guard let x = v.puntos.first(where: { $0.nombre == n }) else { continue }
                let q = m.aPantalla(x.este, x.norte, t)
                if i == 0 { p.move(to: q) } else { p.addLine(to: q) }
            }
            c.stroke(p, with: .color(.purple), lineWidth: 3)
        }
        // Los puntos: lo que el filtro deja fuera, debajo y sin etiqueta.
        let oscuro = esquema == .dark
        let halo = Color(uiColor: TonoDelVisor.puntos)
        var aLaVista: [(p: PuntoDeReplanteo, q: CGPoint)] = []
        for p in m.puntos {
            let q = m.aPantalla(p.este, p.norte, t)
            guard q.x > -30, q.y > -30, q.x < t.width + 30, q.y < t.height + 30 else { continue }
            if p.seVe {
                aLaVista.append((p, q))
            } else {
                PintorDePuntos.pintar(c, p.simbolo, en: q, color: .primary.opacity(0.22), halo: .clear)
            }
        }
        for (p, q) in aLaVista {
            if p.nombre == v.elegido {
                let aro = Path(ellipseIn: CGRect(x: q.x - 13, y: q.y - 13, width: 26, height: 26))
                c.fill(aro, with: .color(.accentColor.opacity(0.22)))
                c.stroke(aro, with: .color(.accentColor), lineWidth: 2)
            }
            if p.nombre == v.estacion {
                PintorDePuntos.pintar(c, .triangulo, en: q, color: .primary, halo: halo)
            } else if p.nombre == v.atras {
                PintorDePuntos.pintar(c, .rombo, en: q, color: .gray, halo: halo)
            } else {
                let color: Color = p.tomado ? .blue : p.hecho ? .green : PintorDePuntos.color(p.color, oscuro: oscuro)
                PintorDePuntos.pintar(c, p, en: q, color: color, halo: halo)
            }
        }
        nombres(c, aLaVista, t)
        // La seccion (o su inicio mientras se traza) y lo medido.
        if let s = m.seccion, !m.trazandoSeccion {
            var l = Path()
            l.move(to: m.aPantalla(s.e0, s.n0, t))
            l.addLine(to: m.aPantalla(s.e1, s.n1, t))
            c.stroke(l, with: .color(.pink.opacity(0.8)), style: StrokeStyle(lineWidth: 1.5, dash: [8, 4]))
        }
        if let ini = m.inicioDeSeccion {
            let q = m.aPantalla(ini.0, ini.1, t)
            c.stroke(Path(ellipseIn: CGRect(x: q.x - 6, y: q.y - 6, width: 12, height: 12)), with: .color(.pink), lineWidth: 2)
        }
        if m.midiendo, !m.medidas.isEmpty {
            var l = Path()
            for (i, d) in m.medidas.enumerated() {
                guard let a = m.puntos.first(where: { $0.nombre == d.desde }),
                      let b = m.puntos.first(where: { $0.nombre == d.hasta }) else { continue }
                if i == 0 { l.move(to: m.aPantalla(a.este, a.norte, t)) }
                l.addLine(to: m.aPantalla(b.este, b.norte, t))
            }
            c.stroke(l, with: .color(.red), lineWidth: 2)
        }
        norte(&c, t)
        escalaGrafica(&c, t)
    }

    /// Los nombres, sin pisarse: el que no cabe sale al acercar.
    private func nombres(_ c: GraphicsContext, _ puntos: [(p: PuntoDeReplanteo, q: CGPoint)], _ t: CGSize) {
        // Android mide como mucho estas; con el elegido el primero.
        let ps = puntos.count <= 1500 ? puntos : puntos.sorted { a, _ in a.p.nombre == m.vista.elegido }
        let escritos = ps.prefix(1500)
        var tramos: [CajaDelPlano] = []
        for l in m.vista.lineas {
            let qs = zip(l.este, l.norte).map { m.aPantalla($0, $1, t) }
            for (a, b) in zip(qs, qs.dropFirst()) {
                tramos.append(CajaDelPlano(x0: Float(a.x), y0: Float(a.y), x1: Float(b.x), y1: Float(b.y)))
            }
        }
        // El norte y la escala.
        let tapado = [CajaDelPlano(x0: 8, y0: Float(m.hueco.top), x1: 48, y1: Float(m.hueco.top) + 48),
                      CajaDelPlano(x0: 8, y0: Float(t.height - m.hueco.bottom) - 104, x1: 150,
                                   y1: Float(t.height - m.hueco.bottom) - 78)]
        let sitios = colocarEtiquetasDePuntos(
            etiquetas: escritos.map { x in
                EtiquetaPorPoner(x: Float(x.q.x), y: Float(x.q.y), ancho: Float(x.p.nombre.count) * 6.6 + 3, alto: 13,
                                 prioridad: x.p.nombre == m.vista.elegido ? 3 : 0)
            },
            radio: 6, hueco: 2, obstaculos: tapado, lineas: tramos)
        for (x, sitio) in zip(escritos, sitios) {
            guard let sitio else { continue }
            c.draw(Text(x.p.nombre).font(.system(size: 11, weight: .medium)).foregroundColor(.primary),
                   at: CGPoint(x: CGFloat(sitio.x), y: CGFloat(sitio.y)), anchor: .topLeading)
        }
    }

    /// La malla: cada `paso` metros (0: segun el zoom, unos 90 pt).
    private func malla(_ c: inout GraphicsContext, _ t: CGSize, paso: Double) {
        var s = paso
        if s <= 0 { s = Self.pasoBonito(90 / m.escala) }
        guard s > 0, s * m.escala >= 8 else { return }
        let (e0, n1) = m.aTerreno(.zero, t)
        let (e1, n0) = m.aTerreno(CGPoint(x: t.width, y: t.height), t)
        var p = Path()
        var e = (e0 / s).rounded(.down) * s
        while e <= e1 {
            let x = m.aPantalla(e, 0, t).x
            p.move(to: CGPoint(x: x, y: 0))
            p.addLine(to: CGPoint(x: x, y: t.height))
            e += s
        }
        var n = (n0 / s).rounded(.down) * s
        while n <= n1 {
            let y = m.aPantalla(0, n, t).y
            p.move(to: CGPoint(x: 0, y: y))
            p.addLine(to: CGPoint(x: t.width, y: y))
            n += s
        }
        c.stroke(p, with: .color(.secondary.opacity(0.22)), lineWidth: 0.6)
    }

    /// 1, 2 o 5 por una potencia de diez, lo mas cerca de `m`.
    static func pasoBonito(_ m: Double) -> Double {
        guard m > 0, m.isFinite else { return 1 }
        let p = pow(10, floor(log10(m)))
        for k in [1.0, 2, 5, 10] where k * p >= m { return k * p }
        return 10 * p
    }

    private func norte(_ c: inout GraphicsContext, _ t: CGSize) {
        let o = CGPoint(x: 28, y: m.hueco.top + 36)
        var f = Path()
        f.move(to: CGPoint(x: o.x, y: o.y - 14))
        f.addLine(to: CGPoint(x: o.x + 7, y: o.y + 6))
        f.addLine(to: CGPoint(x: o.x, y: o.y + 2))
        f.addLine(to: CGPoint(x: o.x - 7, y: o.y + 6))
        f.closeSubpath()
        c.fill(f, with: .color(.primary))
        c.draw(Text("N").font(.caption.bold()), at: CGPoint(x: o.x, y: o.y - 24))
    }

    private func escalaGrafica(_ c: inout GraphicsContext, _ t: CGSize) {
        let metros = Self.pasoBonito(110 / m.escala)
        let largo = metros * m.escala
        let y = t.height - m.hueco.bottom - 86, x0: CGFloat = 16
        var p = Path()
        p.move(to: CGPoint(x: x0, y: y))
        p.addLine(to: CGPoint(x: x0 + largo, y: y))
        p.move(to: CGPoint(x: x0, y: y - 5))
        p.addLine(to: CGPoint(x: x0, y: y + 5))
        p.move(to: CGPoint(x: x0 + largo, y: y - 5))
        p.addLine(to: CGPoint(x: x0 + largo, y: y + 5))
        c.stroke(p, with: .color(.primary), lineWidth: 1.5)
        let texto = metros >= 1 ? "\(Int(metros)) m" : String(format: "%g m", metros)
        c.draw(Text(texto).font(.caption2), at: CGPoint(x: x0 + largo / 2, y: y - 10))
    }
}

// MARK: - La ficha de un punto

struct TarjetaPuntoIPad: View {
    @ObservedObject var m: ModeloReplanteo
    let f: FichaReplanteo
    /// A pantalla completa: el nombre, las coordenadas, copiar y cerrar.
    var breve = false
    /// Lo de la estacion (azimut, distancia...): a la vista, como siempre; se
    /// puede plegar si tapa.
    @AppStorage("pixpin.replanteo.detalle") private var detalle = true

    var body: some View {
        let p = f.punto
        VStack(alignment: .leading, spacing: 6) {
            HStack {
                Text(p.nombre).font(.title3.bold())
                if !p.descripcion.isEmpty { Text(p.descripcion).foregroundStyle(.secondary).lineLimit(1) }
                Spacer()
                if !breve {
                    Button { m.mostrar(p.nombre) } label: { Image(systemName: "scope").frame(width: 32, height: 32) }
                        .accessibilityLabel("Ver dónde está")
                }
                if !breve, (f.desde != nil || !f.separaciones.isEmpty) {
                    Button { withAnimation(.easeOut(duration: 0.2)) { detalle.toggle() } } label: {
                        Image(systemName: detalle ? "chevron.down" : "chevron.up").frame(width: 32, height: 32)
                    }
                    .accessibilityLabel(detalle ? "Menos datos" : "Más datos")
                }
                Button { m.copiar(p) } label: { Image(systemName: "doc.on.doc").frame(width: 32, height: 32) }
                    .accessibilityLabel(Lengua.t("replanteo-copiar"))
                Button {
                    m.r.tocar(nombre: nil)
                    m.refrescar()
                } label: { Image(systemName: "xmark").frame(width: 32, height: 32) }
                    .accessibilityLabel(Lengua.t("replanteo-cerrar"))
            }
            Text("N \(p.textoNorte)   E \(p.textoEste)" + (p.textoCota.map { "   Z \($0)" } ?? ""))
                .font(.callout.monospacedDigit())
                .textSelection(.enabled)
            if !breve, detalle, let d = f.desde, let est = m.vista.estacion {
                VStack(alignment: .leading, spacing: 2) {
                    Text(Lengua.t("replanteo-desde", ["punto": est])).font(.caption.bold()).foregroundStyle(.secondary)
                    fila(Lengua.t("replanteo-azimut"), "\(d.azimut)  (\(d.rumbo))")
                    if let a = d.angulo { fila(Lengua.t("replanteo-angulo"), a) }
                    fila(Lengua.t("replanteo-distancia"), "\(d.distancia) m")
                    if let z = d.desnivel { fila(Lengua.t("replanteo-desnivel"), "\(z) m") }
                }
            }
            if !breve, detalle { ForEach(f.separaciones, id: \.nombre) { s in
                Text(Lengua.t("levantamiento-tomado-de", ["tomado": s.nombre, "diseno": p.nombre])
                     + ": ΔN \(s.dNorte) · ΔE \(s.dEste)" + (s.dCota.map { " · ΔZ \($0)" } ?? "") + " · \(s.horizontal) m")
                    .font(.caption).foregroundStyle(.secondary)
            } }
            if !breve {
                HStack(spacing: 8) {
                    if p.cuenta {
                        Button { m.alternar(p.nombre) } label: {
                            Label(p.hecho ? Lengua.t("replanteo-estado-hecho") : Lengua.t("replanteo-marcar-hecho"),
                                  systemImage: p.hecho ? "checkmark.circle.fill" : "checkmark.circle")
                        }
                        .buttonStyle(.borderedProminent)
                        .tint(p.hecho ? .green : .accentColor)
                    }
                    if p.tomado {
                        Button(Lengua.t("levantamiento-editar-corto")) { m.editar(p.nombre) }.buttonStyle(.bordered)
                        Button(Lengua.t("levantamiento-borrar"), role: .destructive) { m.hacer { $0.borrarTomado(nombre: p.nombre) } }
                            .buttonStyle(.bordered)
                    }
                }
            }
        }
        .padding(12)
        .frame(maxWidth: .infinity, alignment: .leading)
        .background(Color(uiColor: .secondarySystemBackground), in: RoundedRectangle(cornerRadius: 14))
    }

    private func fila(_ a: String, _ b: String) -> some View {
        HStack {
            Text(a).font(.caption).foregroundStyle(.secondary)
            Spacer()
            Text(b).font(.callout.monospacedDigit())
        }
    }
}

// MARK: - La ficha de una linea

struct TarjetaLineaIPad: View {
    @ObservedObject var m: ModeloReplanteo
    let l: LineaReplanteo
    /// A pantalla completa: solo lo que mide.
    var breve = false

    var body: some View {
        VStack(alignment: .leading, spacing: 6) {
            HStack {
                Text(l.codigo ?? l.nombres.prefix(4).joined(separator: " – ")).font(.headline).lineLimit(1)
                Spacer()
                Button { m.hacer { $0.elegirLinea(id: nil) } } label: { Image(systemName: "xmark") }
            }
            Text(l.cerrada
                 ? Lengua.t("levantamiento-largo-area", ["largo": String(format: "%.2f", l.largo), "area": String(format: "%.2f", l.area ?? 0)])
                 : Lengua.t("levantamiento-largo", ["largo": String(format: "%.2f", l.largo)]))
                .font(.callout.monospacedDigit())
            if !breve { HStack {
                Button(Lengua.t("perfil-ver")) { m.hacer { $0.verPerfilDeLinea(id: l.id) } }
                    .buttonStyle(.borderedProminent)
                Button(Lengua.t("levantamiento-borrar-linea"), role: .destructive) { m.hacer { $0.borrarLinea(id: l.id) } }
                    .buttonStyle(.bordered)
            } }
        }
        .padding(12)
        .frame(maxWidth: .infinity, alignment: .leading)
        .background(Color(uiColor: .secondarySystemBackground), in: RoundedRectangle(cornerRadius: 14))
    }
}

// MARK: - Meter un punto tomado

/// **«+ Punto»** (Android `MeterPunto.kt`): el nombre, el este, el norte, la
/// cota y la categoria; «Guardar y otro» deja el siguiente listo.
struct FormularioPuntoIPad: View {
    @ObservedObject var m: ModeloReplanteo
    @State var f: FormularioReplanteo
    @Environment(\.dismiss) private var cerrar

    var body: some View {
        NavigationStack {
            Form {
                Section {
                    TextField(Lengua.t("levantamiento-nombre"), text: $f.nombre)
                    if let d = f.de { Text(Lengua.t("levantamiento-replanteo-de", ["punto": d])).foregroundStyle(.secondary) }
                }
                // Cinco campos (el dueño, 29-nov-2026): el nombre, el este, el
                // norte, la cota y la categoria. Lo de la estacion total se
                // importa de su archivo (menu «Importar»).
                Section {
                    cifra("E", $f.este)
                    cifra("N", $f.norte)
                    cifra("Z", $f.cota)
                }
                Section {
                    TextField(Lengua.t("levantamiento-codigo"), text: $f.codigo)
                        .textInputAutocapitalization(.characters)
                    let recientes = m.r.codigosSugeridos(codigo: f.codigo)
                    if !recientes.isEmpty {
                        ScrollView(.horizontal, showsIndicators: false) {
                            HStack {
                                ForEach(recientes, id: \.self) { c in
                                    Button(c) { f.codigo = c }.buttonStyle(.bordered)
                                }
                            }
                        }
                    }
                }
            }
            .navigationTitle(f.id == nil ? Lengua.t("levantamiento-nuevo-punto") : Lengua.t("levantamiento-editar"))
            .navigationBarTitleDisplayMode(.inline)
            .toolbar {
                ToolbarItem(placement: .cancellationAction) {
                    Button(Lengua.t("levantamiento-cancelar")) { m.formulario = nil }
                }
                ToolbarItemGroup(placement: .confirmationAction) {
                    if f.id == nil {
                        Button(Lengua.t("levantamiento-guardar-y-otro")) {
                            if m.guardarFormulario(f, otro: true), let otro = m.formulario { f = otro }
                        }
                    }
                    Button(Lengua.t("levantamiento-guardar")) { _ = m.guardarFormulario(f, otro: false) }
                        .bold()
                }
            }
        }
    }

    private func cifra(_ t: String, _ v: Binding<String>) -> some View {
        TextField(t, text: v)
            .keyboardType(.numbersAndPunctuation)
            .autocorrectionDisabled()
            .font(.body.monospacedDigit())
    }
}

// MARK: - Unir por codigo

struct PorCodigoIPad: View {
    @ObservedObject var m: ModeloReplanteo
    @Environment(\.dismiss) private var cerrar
    @State private var cerradas: Set<String> = []

    var body: some View {
        NavigationStack {
            List {
                let codigos = m.r.codigos()
                if codigos.isEmpty { Text(Lengua.t("levantamiento-sin-codigos")).foregroundStyle(.secondary) }
                ForEach(codigos, id: \.self) { c in
                    HStack {
                        Text(c)
                        Spacer()
                        Toggle(Lengua.t("levantamiento-cerrada"), isOn: Binding(
                            get: { cerradas.contains(c) },
                            set: { if $0 { cerradas.insert(c) } else { cerradas.remove(c) } }))
                            .fixedSize()
                        Button(Lengua.t("replanteo-unir")) {
                            m.hacer { $0.ponerPorCodigo(codigo: c, unir: true, cerrada: cerradas.contains(c)) }
                        }
                        .buttonStyle(.bordered)
                    }
                }
            }
            .navigationTitle(Lengua.t("levantamiento-por-codigo"))
            .navigationBarTitleDisplayMode(.inline)
            .toolbar { ToolbarItem(placement: .confirmationAction) { Button(Lengua.t("replanteo-cerrar")) { cerrar() } } }
        }
    }
}
