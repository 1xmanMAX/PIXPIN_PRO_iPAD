// **El visor de nubes de puntos** (el usuario, 27-dic-2026): lo que sale de un
// escaner laser, de un dron o del LiDAR del iPhone. Los dedos hacen lo mismo que
// en los modelos 3D; un toque dice las coordenadas de un punto y, midiendo, dos
// dan la distancia y el desnivel.

import PixPinCore
import SwiftUI
import UIKit

@MainActor
final class VisorNube: ObservableObject, VisorConMarcas3D {
    let url: URL
    let titulo: String
    let nucleo: Nucleo?
    var ruta: String { url.path }
    private(set) lazy var marcadores = MarcadoresDeVista(documento: url, nucleo: nucleo)
    private(set) lazy var marcos3d = Marcos3D(documento: url, nucleo: nucleo)
    @Published var modeloAnotar: ModeloEditorLienzo?
    @Published var preparando = false
    @Published var eligiendoMarcador = false {
        didSet {
            guard eligiendoMarcador, !oldValue else { return }
            if modeloAnotar != nil { terminarAnotar() }
            if marcos3d.activo { alternarMarcos3D() }
            midiendo = false
            ajustando = false
        }
    }
    var hayModelo: Bool { datos != nil }
    var vistaDeMarcas: (any VistaConMarcas3D)? { vista }
    /// El fondo de una nube es siempre oscuro: el negro no se veria.
    var colorDeAnotar: ColorEstilo? { ColorEstilo(r: 1, g: 0.83, b: 0.16, a: 1) }
    @Published private(set) var datos: NubeEnTarjeta?
    @Published private(set) var error: String?
    @Published var color = ColorDeNube.altura { didSet { vista?.repintar() } }
    /// El de los puntos (1, el que los junta).
    @Published var tamano = 1.0 { didSet { vista?.repintar() } }
    @Published var relieve = true { didSet { vista?.repintar() } }
    /// Entre que alturas se ve, de 0 a 1: quitar un techo, mirar una planta.
    @Published var corte: ClosedRange<Double> = 0 ... 1 { didSet { vista?.repintar() } }
    @Published var ajustando = false {
        didSet { if ajustando, eligiendoMarcador { eligiendoMarcador = false } }
    }
    @Published var midiendo = false {
        didSet {
            medida = []
            tocado = nil
            if midiendo, eligiendoMarcador { eligiendoMarcador = false }
        }
    }
    /// Los puntos de la medida (respecto al origen).
    @Published private(set) var medida: [Punto3d] = [] { didSet { vista?.encima.setNeedsDisplay() } }
    @Published private(set) var tocado: Punto3d?
    let quietud = QuietudDelVisor()
    weak var vista: VistaNubeMetal?

    init(url: URL, titulo: String, nucleo: Nucleo?) {
        self.url = url
        self.titulo = titulo
        self.nucleo = nucleo
    }

    // MARK: Su vista, para los marcadores y los marcos

    func dejarLoDemas() {
        eligiendoMarcador = false
        midiendo = false
        ajustando = false
    }

    /// Como el `Estado3d` de Windows, con lo de la nube aparte.
    func estado3d() -> [String: Any]? {
        guard let c = vista?.camara, datos != nil else { return nil }
        return ["objetivo": [c.objetivo.x, c.objetivo.y, c.objetivo.z], "rumbo": c.rumbo, "altura": c.altura, "dist": c.dist,
                "claro": false, "aristas": false, "seccion": NSNull(), "aislado": NSNull(), "ocultos": [String](),
                "nube": ["color": Int(color.rawValue), "tamano": tamano, "desde": corte.lowerBound, "hasta": corte.upperBound]]
    }

    func aplicar(estado e: [String: Any]) {
        if let n = e["nube"] as? [String: Any], let d = datos {
            func v(_ k: String) -> Double? { (n[k] as? NSNumber)?.doubleValue }
            if let c = ColorDeNube.de(d.resumen).first(where: { Double($0.rawValue) == v("color") }) { color = c }
            tamano = min(max(v("tamano") ?? 1, 0.4), 4)
            let desde = min(max(v("desde") ?? 0, 0), 0.99)
            corte = desde ... min(max(v("hasta") ?? 1, desde + 0.01), 1)
        }
        if let c = camaraDeEstado3d(e) { vista?.ponerCamara(c) }
    }

    func cargar() {
        guard datos == nil, error == nil else { return }
        guard let motor = MotorMetal.compartido else {
            error = "Este \(esteAparato) no tiene una tarjeta gráfica con Metal."
            return
        }
        let ruta = url.path, tope = NubeEnTarjeta.tope
        Task {
            let r = await Task.detached(priority: .userInitiated) { () -> Result<NubeEnTarjeta?, Error> in
                Result { NubeEnTarjeta(try NubeApple.abrir(ruta: ruta, tope: tope), motor: motor) }
            }.value
            switch r {
            case let .success(d?):
                color = ColorDeNube.de(d.resumen).first ?? .altura
                datos = d
                // Las capturas.
                if UserDefaults.standard.string(forKey: "PixPinModo") == "nube-altura" {
                    color = .altura
                    ajustando = true
                }
                if let modo = UserDefaults.standard.string(forKey: "PixPinModo"), modo.hasPrefix("nube-"), modo != "nube-altura" {
                    try? await Task.sleep(for: .seconds(2))
                    switch modo {
                    case "nube-anotar": alternarAnotar()
                    case "nube-marcos": alternarMarcos3D()
                    case "nube-marcadores":
                        ponerMarcador("⭐️")
                        eligiendoMarcador = true
                    default: break
                    }
                }
            case .success(nil): error = "Esta nube de puntos no cabe en la memoria."
            case let .failure(e):
                if case let ErrorNucleo.Argumento(detalle) = e {
                    error = "No se pudo abrir la nube de puntos: \(detalle)."
                } else {
                    error = "No se pudo abrir la nube de puntos: \(e.localizedDescription)"
                }
            }
        }
    }

    /// Las alturas del corte, respecto al origen.
    var cotas: (Float, Float) {
        guard let c = datos?.resumen.caja else { return (0, 0) }
        let h = c.z1 - c.z0
        return (c.z0 + h * Float(corte.lowerBound), c.z0 + h * Float(corte.upperBound))
    }

    func tocar(_ p: Punto3d?) {
        guard let p else {
            tocado = nil
            return
        }
        UISelectionFeedbackGenerator().selectionChanged()
        if midiendo {
            medida = medida.count == 1 ? medida + [p] : [p]
        } else {
            tocado = p
            medida = []
        }
    }

    /// La distancia, en planta y el desnivel (pura).
    nonisolated static func medir(_ a: Punto3d, _ b: Punto3d) -> (largo: Double, planta: Double, sube: Double) {
        let (x, y, z) = (b.x - a.x, b.y - a.y, b.z - a.z)
        return ((x * x + y * y + z * z).squareRoot(), (x * x + y * y).squareRoot(), z)
    }

    /// Lo que se dice abajo.
    var dicho: (titulo: String, detalle: String)? {
        func n(_ v: Double, _ d: Int) -> String { String(format: "%.\(d)f", locale: Locale(identifier: "en_US_POSIX"), v) }
        if midiendo {
            guard medida.count == 2 else { return (medida.isEmpty ? "Toca el primer punto" : "Toca el segundo punto", "") }
            let m = Self.medir(medida[0], medida[1])
            return (n(m.largo, 2) + " m", "En planta \(n(m.planta, 2)) m · desnivel \(n(m.sube, 2)) m")
        }
        guard let p = tocado, let o = datos?.resumen.origen else { return nil }
        return ("Z \(n(p.z + o.z, 3))", "X \(n(p.x + o.x, 3)) · Y \(n(p.y + o.y, 3))")
    }

    func compartir() {
        guard let v = vista, datos != nil else { return }
        let p = PreparadoCompartir(titulo: ExportarPlanoIPad.base(titulo))
        v.foto { [url] img in
            if let img = img.map({ v.tinta.conTinta($0) }) { p.anadir(PiezasCompartir.foto(img, clave: "vista", nombre: "Lo que se ve")) }
            PrepararCompartir.anadirOriginales(p, [url])
            HojaCompartir.abrir(p)
        }
    }
}

private struct LienzoDeNube: UIViewRepresentable {
    let visor: VisorNube
    let motor: MotorMetal
    /// Para repintar al cambiar el modo noche.
    let tono: Int

    func makeUIView(context: Context) -> VistaNubeMetal { VistaNubeMetal(visor: visor, motor: motor) }
    func updateUIView(_ v: VistaNubeMetal, context: Context) { v.repintar() }
}

struct VisorNubeIPad: View {
    let url: URL
    let titulo: String
    @StateObject private var visor: VisorNube

    init(url: URL, titulo: String, nucleo: Nucleo?) {
        self.url = url
        self.titulo = titulo
        _visor = StateObject(wrappedValue: VisorNube(url: url, titulo: titulo, nucleo: nucleo))
    }

    var body: some View { CuerpoDeNube(visor: visor, quietud: visor.quietud) }
}

private struct CuerpoDeNube: View {
    @ObservedObject var visor: VisorNube
    @ObservedObject var quietud: QuietudDelVisor
    @ObservedObject private var noche = ModoNoche.compartido
    @Environment(\.horizontalSizeClass) private var clase

    var body: some View {
        ZStack(alignment: .top) {
            Color(white: 0.13).ignoresSafeArea()
            if visor.datos != nil, let motor = MotorMetal.compartido {
                LienzoDeNube(visor: visor, motor: motor, tono: noche.tono).ignoresSafeArea()
            } else if let e = visor.error {
                ContentUnavailableView("No se puede ver", systemImage: "aqi.medium", description: Text(e))
                    .environment(\.colorScheme, .dark)
            } else {
                ProgressView("Leyendo los puntos…").tint(.white).foregroundStyle(.white)
                    .frame(maxWidth: .infinity, maxHeight: .infinity)
            }
            if visor.datos != nil {
                CapaMarcos3DIPad(visor: visor, marcos: visor.marcos3d).ignoresSafeArea()
            }
            if let m = visor.modeloAnotar {
                BarrasLienzoEncima(modelo: m, arriba: AltoBarraVisor.bajo(clase)) { visor.vista?.tinta.setNeedsDisplay() }
                    .environment(\.colorScheme, .dark)
                    .seVaAlMoverse(quietud.moviendo)
                ImagenAlAnotar(modelo: m) { visor.vista?.tinta.meterImagen($0) }
            }
            BarraVisorIPad(tipo: "Nube de puntos", icono: "aqi.medium", titulo: visor.titulo, formato: visor.url.lastPathComponent) {
                botones.disabled(visor.datos == nil)
            } mas: {
                Button { visor.vista?.encuadrar() } label: { Label("Ver la nube entera", systemImage: "viewfinder") }
                Button { visor.vista?.encuadrar(planta: true) } label: { Label("Vista en planta", systemImage: "map") }
                Button { visor.imprimirMarcos3D() } label: { Label("Imprimir…", systemImage: "printer") }
                Toggle(isOn: $visor.relieve) { Label("Relieve", systemImage: "circle.righthalf.filled") }
                if let r = visor.datos?.resumen { Section(Self.cuenta(r)) {} }
            }
            .seVaAlMoverse(quietud.moviendo)
            if visor.datos != nil {
                RielDeMarcas3D(visor: visor, visible: !quietud.moviendo).environment(\.colorScheme, .dark)
                if visor.modeloAnotar == nil {
                    // El fondo es oscuro de dia y de noche: lo de encima, tambien.
                    abajo.environment(\.colorScheme, .dark)
                        .modifier(SeQuedaMidiendo(quietud: quietud, midiendo: visor.midiendo))
                }
            }
            if visor.preparando {
                ProgressView("Preparando…").padding(16).cristal(RoundedRectangle(cornerRadius: 12))
                    .frame(maxWidth: .infinity, maxHeight: .infinity)
            }
        }
        .overlay {
            BotonDeLimpio(quietud: quietud, puede: visor.datos != nil && !visor.ajustando && visor.modeloAnotar == nil
                && !visor.marcos3d.activo && !visor.eligiendoMarcador, opciones: [
                OpcionRapida(icono: "ruler", nombre: "Medir", puesta: visor.midiendo) { visor.midiendo.toggle() },
                OpcionRapida(icono: "viewfinder", nombre: "Entera") { visor.vista?.encuadrar() },
                OpcionRapida(icono: "map", nombre: "Planta") { visor.vista?.encuadrar(planta: true) },
                .noche,
            ], tapado: visor.ajustando && clase == .compact ? 224 : 0)
        }
        .pantallaCompleta(quietud.moviendo)
        .onAppear { visor.cargar() }
        .onDisappear { if visor.modeloAnotar != nil { visor.terminarAnotar() } }
    }

    /// «LAZ · 12.4 millones de puntos, se ven 9.0».
    static func cuenta(_ r: ResumenNube) -> String {
        func n(_ v: UInt64) -> String {
            v < 1_000_000 ? v.formatted(.number.grouping(.automatic))
                : String(format: "%.1f millones", locale: Locale(identifier: "en_US_POSIX"), Double(v) / 1_000_000)
        }
        let todos = "\(r.formato) · \(n(r.total)) \(r.total < 1_000_000 ? "puntos" : "de puntos")"
        return r.cuantos < r.total ? todos + ", se ven \(n(r.cuantos))" : todos
    }

    @ViewBuilder private var botones: some View {
        Button { visor.midiendo.toggle() } label: { IconoDeBarra("ruler", puesto: visor.midiendo) }
            .accessibilityLabel(visor.midiendo ? "Dejar de medir" : "Medir")
        Button { withAnimation(.easeOut(duration: 0.18)) { visor.ajustando.toggle() } } label: {
            IconoDeBarra("slider.horizontal.3", puesto: visor.ajustando)
        }
        .accessibilityLabel("Cómo se ve")
        Button { visor.compartir() } label: { IconoDeBarra("square.and.arrow.up") }
            .accessibilityLabel("Compartir")
    }

    @ViewBuilder private var abajo: some View {
        if visor.eligiendoMarcador {
            MarcadoresDelVisor(marcadores: visor.marcadores, del3d: true, ir: { visor.irAMarcador($0) },
                               quitar: { visor.quitarMarcador(en: $0) }, poner: { visor.ponerMarcador($0) })
        } else if visor.marcos3d.activo {
            MarcosDelModelo(marcos: visor.marcos3d, ir: { visor.aplicar(estado: $0) }, imprimir: { visor.imprimirMarcos3D() })
        } else {
            dichoYAjustes
        }
    }

    private var dichoYAjustes: some View {
        VStack(spacing: 10) {
            Spacer(minLength: 0)
            if let d = visor.dicho {
                VStack(spacing: 2) {
                    Text(d.titulo).font(.system(size: 19, weight: .semibold).monospacedDigit())
                    if !d.detalle.isEmpty {
                        Text(d.detalle).font(.system(size: 13).monospacedDigit()).foregroundStyle(.secondary)
                            .lineLimit(1).minimumScaleFactor(0.7)
                    }
                }
                .padding(.horizontal, 18).padding(.vertical, 10)
                .cristal(RoundedRectangle(cornerRadius: 18, style: .continuous))
                .textSelection(.enabled)
            }
            if visor.ajustando { ajustes.transition(.move(edge: .bottom).combined(with: .opacity)) }
        }
        .padding(.horizontal, 12)
        .padding(.bottom, 10)
    }

    private var ajustes: some View {
        VStack(spacing: 14) {
            HStack(spacing: 8) {
                ForEach(visor.datos.map { ColorDeNube.de($0.resumen) } ?? []) { c in
                    Button { visor.color = c } label: {
                        VStack(spacing: 4) {
                            Image(systemName: c.icono).font(.system(size: 18)).frame(height: 22)
                            Text(c.nombre).font(.system(size: 12, weight: .medium)).lineLimit(1).minimumScaleFactor(0.8)
                        }
                        .foregroundStyle(visor.color == c ? Color.white : Color.primary)
                        .frame(maxWidth: .infinity, minHeight: 54)
                        .background(visor.color == c ? Color.accentColor : Color.primary.opacity(0.08),
                                    in: RoundedRectangle(cornerRadius: 12, style: .continuous))
                    }
                    .buttonStyle(.plain)
                    .accessibilityAddTraits(visor.color == c ? .isSelected : [])
                }
            }
            regla("Tamaño", "circle.fill", $visor.tamano, 0.4 ... 4)
            regla("Desde abajo", "arrow.up.to.line", Binding(get: { visor.corte.lowerBound }, set: { v in
                visor.corte = min(v, visor.corte.upperBound - 0.01) ... visor.corte.upperBound
            }), 0 ... 0.99)
            regla("Desde arriba", "arrow.down.to.line", Binding(get: { 1 - visor.corte.upperBound }, set: { v in
                visor.corte = visor.corte.lowerBound ... max(1 - v, visor.corte.lowerBound + 0.01)
            }), 0 ... 0.99)
        }
        .padding(16)
        .frame(maxWidth: 440)
        .cristal(RoundedRectangle(cornerRadius: 24, style: .continuous))
    }

    private func regla(_ nombre: String, _ icono: String, _ v: Binding<Double>, _ entre: ClosedRange<Double>) -> some View {
        HStack(spacing: 10) {
            Label(nombre, systemImage: icono).font(.system(size: 13)).frame(width: 128, alignment: .leading).lineLimit(1)
            Slider(value: v, in: entre).accessibilityLabel(nombre)
        }
    }
}
