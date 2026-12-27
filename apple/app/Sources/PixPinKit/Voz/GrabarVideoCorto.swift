// **Grabar un mensaje de video corto**: la camara (la de delante o la de
// detras) dentro de la forma elegida, con el aro que se llena en un minuto. Al
// parar se ve lo grabado: repetirlo o dejarlo en la caja de escribir, para
// enviarlo o ponerle hora.

import AVFoundation
import SwiftUI
import UIKit

@MainActor
final class CamaraDeVideoCorto: NSObject, ObservableObject {
    enum Estado: Equatable { case preparando, lista, grabando(Date), procesando, hecha(URL, Int64), fallo(String) }

    @Published private(set) var estado = Estado.preparando
    @Published private(set) var delante = true
    /// Cambiando de una camara a otra.
    @Published private(set) var girando = false
    /// Si la camara tiene los efectos del iPhone (retrato, luz de estudio).
    @Published private(set) var conEfectos = false
    /// El aumento puesto y los que se ofrecen, en lo de la camara («0,5×», «1×»).
    @Published private(set) var zoom: CGFloat = 1
    @Published private(set) var zooms: [CGFloat] = []
    /// De lo que se dice a lo que se le pide a la camara.
    private var porUno: CGFloat = 1
    let sesion = AVCaptureSession()
    private let grabador = GrabadorDeCamara()
    private let cola = DispatchQueue(label: "pindesk.videocorto.camara")
    private var cerrada = false
    private var destino: URL?

    /// Lo que se ve; con ella se sabe como hay que girar la imagen.
    weak var previa: AVCaptureVideoPreviewLayer? {
        didSet { if previa !== oldValue { enderezar() } }
    }
    private var aparato: AVCaptureDevice?
    /// **Cuanto hay que girar, segun la camara y como se sujeta el telefono.** No
    /// es siempre 90: el sensor cuadrado de delante de los iPhone nuevos va
    /// montado de otra forma, y con 90 el video salia echado.
    private var giro: AVCaptureDevice.RotationCoordinator?
    private var ojos: [NSKeyValueObservation] = []

    override init() {
        super.init()
        grabador.alTope = { [weak self] in Task { @MainActor in self?.parar() } }
    }

    func preparar() async {
        // La guia: sin camara en el simulador, y sin que se pida permiso.
        if UserDefaults.standard.string(forKey: "PixPinGuia") != nil {
            estado = .lista
            return
        }
        guard await AVCaptureDevice.requestAccess(for: .video), await GrabadoraVoz.permisoMicrofono() else {
            estado = .fallo("PinDesk necesita la cámara y el micrófono (Ajustes > Privacidad y seguridad).")
            return
        }
        ReproductorVoz.compartido.parar()
        let bien = await poner(delante: true, primera: true)
        guard !cerrada else { return apagar() }
        estado = bien ? .lista : .fallo("No hay ninguna cámara.")
    }

    private func poner(delante: Bool, primera: Bool) async -> Bool {
        let (sesion, grabador, cola) = (self.sesion, self.grabador, self.cola)
        grabador.saltar(true)
        let d: AVCaptureDevice? = await withCheckedContinuation { c in
            cola.async {
                let puesto = Self.configurar(sesion, grabador, delante: delante, primera: primera)
                if !sesion.isRunning { sesion.startRunning() }
                c.resume(returning: puesto)
            }
        }
        if let d {
            aparato = d
            self.delante = d.position != .back
            conEfectos = d.activeFormat.isPortraitEffectSupported || d.activeFormat.isStudioLightSupported
            enderezar()
            mirarElZoom(d)
        }
        // Los que ya venian con el giro de antes, fuera.
        cola.async { grabador.saltar(false) }
        return d != nil
    }

    /// Pone la camara pedida (si no se puede, se queda la que habia).
    private nonisolated static func configurar(_ sesion: AVCaptureSession, _ grabador: GrabadorDeCamara, delante: Bool,
                                               primera: Bool) -> AVCaptureDevice? {
        sesion.beginConfiguration()
        defer { sesion.commitConfiguration() }
        if primera {
            if let m = AVCaptureDevice.default(for: .audio), let e = try? AVCaptureDeviceInput(device: m), sesion.canAddInput(e) {
                sesion.addInput(e)
            }
            if sesion.canAddOutput(grabador.video) { sesion.addOutput(grabador.video) }
            if sesion.canAddOutput(grabador.audio) { sesion.addOutput(grabador.audio) }
        }
        let antes = sesion.inputs.compactMap { $0 as? AVCaptureDeviceInput }.first { $0.device.hasMediaType(.video) }
        if let antes { sesion.removeInput(antes) }
        sesion.sessionPreset = .high
        var puesto: AVCaptureDevice?
        let pedida = laMejor(delante: delante) ?? (primera ? AVCaptureDevice.default(for: .video) : nil)
        if let d = pedida, let e = try? AVCaptureDeviceInput(device: d), sesion.canAddInput(e) {
            sesion.addInput(e)
            puesto = d
        } else if let antes, sesion.canAddInput(antes) {
            sesion.addInput(antes)
            puesto = antes.device
        }
        if sesion.canSetSessionPreset(.hd1920x1080) { sesion.sessionPreset = .hd1920x1080 }
        if let d = puesto {
            afinar(d)
            if d.position == .front { aTodaSuAmplitud(d) }
            // Se empieza en 1×, la lente de siempre.
            if (try? d.lockForConfiguration()) != nil {
                d.videoZoomFactor = min(max(1 / d.displayVideoZoomFactorMultiplier, d.minAvailableVideoZoomFactor), d.maxAvailableVideoZoomFactor)
                d.unlockForConfiguration()
            }
        }
        if let x = grabador.video.connection(with: .video), let d = puesto {
            if x.isVideoRotationAngleSupported(90) { x.videoRotationAngle = 90 }
            // La de delante, como en el espejo.
            if x.isVideoMirroringSupported {
                x.automaticallyAdjustsVideoMirroring = false
                x.isVideoMirrored = d.position == .front
            }
            if x.isVideoStabilizationSupported { x.preferredVideoStabilizationMode = .auto }
        }
        return puesto
    }

    /// **La mejor de cada iPhone**: detras, la que junta todas las lentes (el
    /// sistema pasa de una a otra al acercar); delante, la cuadrada y amplia de
    /// los nuevos o, si no, la de siempre.
    private nonisolated static func laMejor(delante: Bool) -> AVCaptureDevice? {
        if delante {
            if let d = AVCaptureDevice.default(.builtInUltraWideCamera, for: .video, position: .front), formatoCuadrado(d) != nil { return d }
            return AVCaptureDevice.default(.builtInWideAngleCamera, for: .video, position: .front)
        }
        let tipos: [AVCaptureDevice.DeviceType] = [.builtInTripleCamera, .builtInDualWideCamera, .builtInDualCamera, .builtInWideAngleCamera]
        for t in tipos {
            if let d = AVCaptureDevice.default(t, for: .video, position: .back) { return d }
        }
        return nil
    }

    /// El formato que usa el sensor cuadrado entero: el mas pequeno que da 1080
    /// de lado a 30 por segundo.
    private nonisolated static func formatoCuadrado(_ d: AVCaptureDevice) -> AVCaptureDevice.Format? {
        guard #available(iOS 26.0, *) else { return nil }
        func menor(_ f: AVCaptureDevice.Format) -> Int32 {
            let m = CMVideoFormatDescriptionGetDimensions(f.formatDescription)
            return min(m.width, m.height)
        }
        return d.formats.filter { f in
            f.supportedDynamicAspectRatios.contains(.ratio1x1) && menor(f) >= 1080
                && f.videoSupportedFrameRateRanges.contains { $0.minFrameRate <= 30 && $0.maxFrameRate >= 30 }
        }.min { menor($0) < menor($1) }
    }

    private nonisolated static func aTodaSuAmplitud(_ d: AVCaptureDevice) {
        guard #available(iOS 26.0, *), let f = formatoCuadrado(d), (try? d.lockForConfiguration()) != nil else { return }
        defer { d.unlockForConfiguration() }
        d.activeFormat = f
        d.activeVideoMinFrameDuration = CMTime(value: 1, timescale: 30)
        d.activeVideoMaxFrameDuration = CMTime(value: 1, timescale: 30)
        if d.activeFormat.supportedDynamicAspectRatios.contains(.ratio1x1) { d.setDynamicAspectRatio(.ratio1x1, completionHandler: nil) }
    }

    /// Lo que se ofrece: la mas amplia, 1×, donde entra cada lente y el doble.
    nonisolated static func aumentos(desde: CGFloat, hasta: CGFloat, lentes: [CGFloat]) -> [CGFloat] {
        var v: [CGFloat] = []
        for x in ([desde, 1, 2] + lentes).sorted() where x >= desde - 0.01 && x <= hasta + 0.01 {
            if let u = v.last, x / u < 1.25 { continue }
            v.append(x)
        }
        return v.count > 1 ? Array(v.prefix(5)) : []
    }

    private func mirarElZoom(_ d: AVCaptureDevice) {
        porUno = max(d.displayVideoZoomFactorMultiplier, 0.01)
        let desde = d.minAvailableVideoZoomFactor * porUno, hasta = min(d.maxAvailableVideoZoomFactor * porUno, 15)
        zooms = Self.aumentos(desde: desde, hasta: hasta, lentes: d.virtualDeviceSwitchOverVideoZoomFactors.map { CGFloat(truncating: $0) * porUno })
        zoom = d.videoZoomFactor * porUno
    }

    /// Acerca o aleja; `suave`, de camino (un boton) y no de golpe (los dedos).
    func acercar(a x: CGFloat, suave: Bool) {
        guard let d = aparato, !girando else { return }
        let tope = min(d.maxAvailableVideoZoomFactor, 15 / porUno)
        let f = min(max(x / porUno, d.minAvailableVideoZoomFactor), tope)
        zoom = f * porUno
        cola.async {
            guard (try? d.lockForConfiguration()) != nil else { return }
            if suave { d.ramp(toVideoZoomFactor: f, withRate: 6) } else {
                if d.isRampingVideoZoom { d.cancelVideoZoomRamp() }
                d.videoZoomFactor = f
            }
            d.unlockForConfiguration()
        }
    }

    /// Enfoque, luz y color seguidos, y mas luz si hay poca.
    private nonisolated static func afinar(_ d: AVCaptureDevice) {
        guard (try? d.lockForConfiguration()) != nil else { return }
        defer { d.unlockForConfiguration() }
        if d.isFocusModeSupported(.continuousAutoFocus) { d.focusMode = .continuousAutoFocus }
        if d.isExposureModeSupported(.continuousAutoExposure) { d.exposureMode = .continuousAutoExposure }
        if d.isWhiteBalanceModeSupported(.continuousAutoWhiteBalance) { d.whiteBalanceMode = .continuousAutoWhiteBalance }
        if d.isLowLightBoostSupported { d.automaticallyEnablesLowLightBoostWhenAvailable = true }
        d.isSubjectAreaChangeMonitoringEnabled = true
    }

    /// La imagen derecha, en lo que se ve y en lo que se graba.
    private func enderezar() {
        ojos = []
        guard let d = aparato else { return }
        let g = AVCaptureDevice.RotationCoordinator(device: d, previewLayer: previa)
        giro = g
        girarPrevia(g.videoRotationAngleForHorizonLevelPreview)
        girarGrabacion(g.videoRotationAngleForHorizonLevelCapture)
        ojos = [
            g.observe(\.videoRotationAngleForHorizonLevelPreview, options: [.new]) { [weak self] g, _ in
                let a = g.videoRotationAngleForHorizonLevelPreview
                Task { @MainActor in self?.girarPrevia(a) }
            },
            g.observe(\.videoRotationAngleForHorizonLevelCapture, options: [.new]) { [weak self] g, _ in
                let a = g.videoRotationAngleForHorizonLevelCapture
                Task { @MainActor in
                    // Grabando, como se empezo.
                    guard let self, case .lista = self.estado else { return }
                    self.girarGrabacion(a)
                }
            },
        ]
    }

    private func girarPrevia(_ a: CGFloat) {
        guard let x = previa?.connection, x.isVideoRotationAngleSupported(a) else { return }
        x.videoRotationAngle = a
    }

    private func girarGrabacion(_ a: CGFloat) {
        let v = grabador.video
        cola.async {
            guard let x = v.connection(with: .video), x.isVideoRotationAngleSupported(a), x.videoRotationAngle != a else { return }
            x.videoRotationAngle = a
        }
    }

    /// La otra camara, tambien a media grabacion.
    func girar() {
        guard !girando, estado == .lista || grabando else { return }
        girando = true
        UIImpactFeedbackGenerator(style: .light).impactOccurred()
        Task {
            _ = await poner(delante: !delante, primera: false)
            girando = false
        }
    }

    var grabando: Bool { if case .grabando = estado { true } else { false } }

    /// Los efectos de la camara del iPhone: los pone y los quita el sistema.
    func efectos() { AVCaptureDevice.showSystemUserInterface(.videoEffects) }

    func grabar() {
        guard estado == .lista, !girando else { return }
        UIImpactFeedbackGenerator(style: .medium).impactOccurred()
        let url = FileManager.default.temporaryDirectory.appendingPathComponent("corto-\(UUID().uuidString).mp4")
        destino = url
        if let g = giro { girarGrabacion(g.videoRotationAngleForHorizonLevelCapture) }
        estado = .grabando(Date())
        grabador.empezar(en: url) { bien in
            if !bien { Task { @MainActor in self.estado = .fallo("No se pudo grabar el vídeo.") } }
        }
    }

    func parar() {
        guard grabando, let url = destino else { return }
        estado = .procesando
        grabador.terminar { ms in Task { @MainActor in self.acabo(url, ms) } }
    }

    func repetir() {
        if case let .hecha(url, _) = estado { try? FileManager.default.removeItem(at: url) }
        estado = .lista
    }

    /// Al salir: la camara y el microfono, sueltos.
    func apagar() {
        cerrada = true
        ojos = []
        if grabando, let url = destino { grabador.terminar { _ in try? FileManager.default.removeItem(at: url) } }
        let (sesion, cola) = (self.sesion, self.cola)
        cola.async {
            sesion.stopRunning()
            DispatchQueue.main.async { MainActor.assumeIsolated { GrabadoraVoz.soltarMicrofono() } }
        }
    }

    private func acabo(_ url: URL, _ ms: Int64?) {
        guard !cerrada else {
            try? FileManager.default.removeItem(at: url)
            return
        }
        // Un resbalon en el boton no es un mensaje.
        if let ms, ms >= FormatoVoz.minimoMs {
            estado = .hecha(url, ms)
            return
        }
        try? FileManager.default.removeItem(at: url)
        estado = ms == nil ? .fallo("No se pudo grabar el vídeo.") : .lista
    }
}

private struct VistaDeCamara: UIViewRepresentable {
    let camara: CamaraDeVideoCorto

    final class Vista: UIView {
        override class var layerClass: AnyClass { AVCaptureVideoPreviewLayer.self }
        var capa: AVCaptureVideoPreviewLayer { layer as! AVCaptureVideoPreviewLayer }
    }

    func makeUIView(context: Context) -> Vista {
        let v = Vista()
        v.capa.session = camara.sesion
        v.capa.videoGravity = .resizeAspectFill
        // Ya con ventana, que es cuando se sabe como esta la pantalla.
        DispatchQueue.main.async { [camara, weak v] in camara.previa = v?.capa }
        return v
    }

    func updateUIView(_ v: Vista, context: Context) {}
}

struct GrabarVideoCorto: View {
    let alListo: (URL, Int64, FormaDeVideo) -> Void
    let cerrar: () -> Void
    @StateObject private var camara = CamaraDeVideoCorto()
    @AppStorage("pindesk.videocorto.forma") private var elegida = FormaDeVideo.circulo
    /// El aumento al poner los dos dedos.
    @State private var alEmpezar: CGFloat?

    var body: some View {
        GeometryReader { g in
            let lado = min(g.size.width - 20, g.size.height * 0.52, 560)
            VStack(spacing: 14) {
                Spacer(minLength: 0)
                imagen(lado)
                Text(rotulo).font(.system(size: 15, weight: .medium)).multilineTextAlignment(.center).opacity(0.8)
                    .frame(minHeight: 40).padding(.horizontal, 24)
                aumentos.opacity(viendo ? 1 : 0).allowsHitTesting(viendo)
                formas.opacity(eligiendo ? 1 : 0).allowsHitTesting(eligiendo)
                mandos
            }
            .padding(.bottom, 18)
            .frame(maxWidth: .infinity, maxHeight: .infinity)
        }
        .foregroundStyle(.white)
        .background(Color.black.ignoresSafeArea())
        .environment(\.colorScheme, .dark)
        .overlay(alignment: .topTrailing) {
            if camara.conEfectos, eligiendo, !hecha {
                Button { camara.efectos() } label: {
                    Label("Efectos", systemImage: "camera.filters").font(.system(size: 15, weight: .semibold))
                        .padding(.horizontal, 14).frame(height: 40).background(.white.opacity(0.16), in: Capsule())
                }
                .buttonStyle(.plain)
                .padding(.trailing, 14).padding(.top, 8)
            }
        }
        .statusBarHidden()
        .task { await camara.preparar() }
        .onDisappear { camara.apagar() }
    }

    private var eligiendo: Bool {
        switch camara.estado {
        case .lista, .hecha: true
        default: false
        }
    }

    private var rotulo: String {
        switch camara.estado {
        case .preparando: "Abriendo la cámara…"
        case .lista: "Hasta un minuto"
        case .grabando: "Toca para parar"
        case .procesando: "Preparando el vídeo…"
        case .hecha: "¿Te vale?"
        case let .fallo(t): t
        }
    }

    @ViewBuilder private func imagen(_ lado: CGFloat) -> some View {
        if case let .hecha(url, _) = camara.estado {
            VideoRedondo(url: url, forma: elegida, lado: lado, empieza: true).id(url)
        } else {
            VistaDeCamara(camara: camara)
                .frame(width: lado, height: lado)
                .overlay { if camara.estado == .procesando { Color.black.opacity(0.4).overlay { ProgressView().controlSize(.large) } } }
                .clipShape(elegida.forma)
                .contentShape(Rectangle())
                .gesture(MagnifyGesture()
                    .onChanged { g in
                        let z = alEmpezar ?? camara.zoom
                        alEmpezar = z
                        camara.acercar(a: z * g.magnification, suave: false)
                    }
                    .onEnded { _ in alEmpezar = nil })
                .onTapGesture(count: 2) { camara.girar() }
                .overlay {
                    if case let .grabando(desde) = camara.estado {
                        TimelineView(.animation(minimumInterval: 1 / 20)) { c in
                            let s = c.date.timeIntervalSince(desde)
                            elegida.forma.trim(from: 0, to: min(max(s / VideoCorto.maximo, 0), 1))
                                .stroke(Color.red, style: StrokeStyle(lineWidth: 6, lineCap: .round))
                                .rotationEffect(elegida == .circulo ? .degrees(-90) : .zero)
                                .overlay(alignment: .bottom) {
                                    Text(FormatoVoz.marca(ms: Int64(max(s, 0) * 1000))).font(.headline.monospacedDigit())
                                        .padding(.horizontal, 12).padding(.vertical, 5)
                                        .background(.black.opacity(0.5), in: Capsule()).padding(.bottom, lado * 0.16)
                                }
                        }
                    } else {
                        elegida.forma.stroke(Color.white.opacity(0.25), lineWidth: 2)
                    }
                }
        }
    }

    private var viendo: Bool { camara.estado == .lista || grabando }

    /// «0,5 · 1× · 2 · 5»: como en la camara del iPhone.
    private var aumentos: some View {
        let cual = camara.zooms.last { $0 <= camara.zoom + 0.05 } ?? camara.zooms.first
        return HStack(spacing: 6) {
            ForEach(camara.zooms, id: \.self) { z in
                Button { camara.acercar(a: z, suave: true) } label: {
                    Text(z == cual ? n(camara.zoom) + "×" : n(z))
                        .font(.system(size: 14, weight: .semibold).monospacedDigit())
                        .foregroundStyle(z == cual ? Color.yellow : Color.white)
                        .frame(width: 44, height: 40)
                        .background(.white.opacity(z == cual ? 0.22 : 0.1), in: Circle())
                }
                .buttonStyle(.plain)
                .accessibilityLabel("Aumento \(n(z))")
            }
        }
        .frame(height: 40)
    }

    private func n(_ z: CGFloat) -> String { Double(z).formatted(.number.precision(.fractionLength(0 ... 1))) }

    private var formas: some View {
        HStack(spacing: 10) {
            ForEach(FormaDeVideo.allCases) { f in
                Button { withAnimation(.easeOut(duration: 0.18)) { elegida = f } } label: {
                    Image(systemName: f.simbolo).font(.system(size: 20))
                        .foregroundStyle(f == elegida ? Color.black : Color.white)
                        .frame(width: 46, height: 46)
                        .background(f == elegida ? Color.white : Color.white.opacity(0.16), in: Circle())
                }
                .buttonStyle(.plain)
                .accessibilityLabel(f.nombre)
                .accessibilityAddTraits(f == elegida ? .isSelected : [])
            }
        }
    }

    @ViewBuilder private var mandos: some View {
        if case let .hecha(url, ms) = camara.estado {
            HStack(spacing: 14) {
                boton("Repetir", "arrow.counterclockwise", .white.opacity(0.18)) { camara.repetir() }
                boton("Usar", "checkmark", .green) {
                    alListo(url, ms, elegida)
                    cerrar()
                }
            }
            .padding(.horizontal, 24)
            .frame(height: 84)
        } else {
            HStack {
                redondo("xmark", "Cerrar", cerrar)
                Spacer()
                Button {
                    if case .grabando = camara.estado { camara.parar() } else { camara.grabar() }
                } label: {
                    ZStack {
                        Circle().stroke(.white, lineWidth: 4).frame(width: 78, height: 78)
                        RoundedRectangle(cornerRadius: grabando ? 8 : 32).fill(.red)
                            .frame(width: grabando ? 32 : 64, height: grabando ? 32 : 64)
                    }
                    .animation(.easeOut(duration: 0.18), value: grabando)
                }
                .buttonStyle(.plain)
                .disabled(camara.estado != .lista && !grabando)
                .accessibilityLabel(grabando ? "Parar" : "Grabar")
                Spacer()
                redondo("arrow.triangle.2.circlepath.camera", "Cambiar de cámara") { camara.girar() }
                    .opacity(puedeGirar ? 1 : 0.3).disabled(!puedeGirar)
            }
            .padding(.horizontal, 36)
            .frame(height: 84)
        }
    }

    private var grabando: Bool { camara.grabando }
    private var puedeGirar: Bool { !camara.girando && (camara.estado == .lista || grabando) }
    private var hecha: Bool { if case .hecha = camara.estado { true } else { false } }

    private func redondo(_ s: String, _ nombre: String, _ hacer: @escaping () -> Void) -> some View {
        Button(action: hacer) {
            Image(systemName: s).font(.system(size: 20, weight: .medium)).frame(width: 54, height: 54)
                .background(.white.opacity(0.16), in: Circle())
        }
        .buttonStyle(.plain)
        .accessibilityLabel(nombre)
    }

    private func boton(_ t: String, _ s: String, _ fondo: Color, _ hacer: @escaping () -> Void) -> some View {
        Button(action: hacer) {
            Label(t, systemImage: s).font(.system(size: 17, weight: .semibold))
                .frame(maxWidth: .infinity, minHeight: 54).background(fondo, in: Capsule())
        }
        .buttonStyle(.plain)
    }
}
