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
    let sesion = AVCaptureSession()
    private let salida = AVCaptureMovieFileOutput()
    private let cola = DispatchQueue(label: "pindesk.videocorto.camara")
    private var cerrada = false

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
        await poner(delante: true, primera: true)
    }

    private func poner(delante: Bool, primera: Bool) async {
        let (sesion, salida, cola) = (self.sesion, self.salida, self.cola)
        let bien: Bool = await withCheckedContinuation { c in
            cola.async {
                sesion.beginConfiguration()
                for e in sesion.inputs where (e as? AVCaptureDeviceInput)?.device.hasMediaType(.video) == true { sesion.removeInput(e) }
                if primera {
                    if sesion.canSetSessionPreset(.hd1280x720) { sesion.sessionPreset = .hd1280x720 }
                    if let m = AVCaptureDevice.default(for: .audio), let e = try? AVCaptureDeviceInput(device: m), sesion.canAddInput(e) {
                        sesion.addInput(e)
                    }
                    if sesion.canAddOutput(salida) { sesion.addOutput(salida) }
                    salida.maxRecordedDuration = CMTime(seconds: VideoCorto.maximo, preferredTimescale: 600)
                }
                var bien = false
                if let d = AVCaptureDevice.default(.builtInWideAngleCamera, for: .video, position: delante ? .front : .back)
                    ?? AVCaptureDevice.default(for: .video), let e = try? AVCaptureDeviceInput(device: d), sesion.canAddInput(e) {
                    sesion.addInput(e)
                    bien = true
                }
                if let x = salida.connection(with: .video) {
                    // De pie, y la de delante como en el espejo.
                    if x.isVideoRotationAngleSupported(90) { x.videoRotationAngle = 90 }
                    if x.isVideoMirroringSupported {
                        x.automaticallyAdjustsVideoMirroring = false
                        x.isVideoMirrored = delante
                    }
                }
                sesion.commitConfiguration()
                if !sesion.isRunning { sesion.startRunning() }
                c.resume(returning: bien)
            }
        }
        guard !cerrada else { return apagar() }
        self.delante = delante
        estado = bien ? .lista : .fallo("No hay ninguna cámara.")
    }

    func girar() {
        guard estado == .lista else { return }
        Task { await poner(delante: !delante, primera: false) }
    }

    func grabar() {
        guard estado == .lista else { return }
        UIImpactFeedbackGenerator(style: .medium).impactOccurred()
        let url = FileManager.default.temporaryDirectory.appendingPathComponent("camara-\(UUID().uuidString).mov")
        let (salida, cola) = (self.salida, self.cola)
        estado = .grabando(Date())
        cola.async { salida.startRecording(to: url, recordingDelegate: self) }
    }

    func parar() {
        guard case .grabando = estado else { return }
        estado = .procesando
        let (salida, cola) = (self.salida, self.cola)
        cola.async { salida.stopRecording() }
    }

    func repetir() {
        if case let .hecha(url, _) = estado { try? FileManager.default.removeItem(at: url) }
        estado = .lista
    }

    /// Al salir: la camara y el microfono, sueltos.
    func apagar() {
        cerrada = true
        let (sesion, salida, cola) = (self.sesion, self.salida, self.cola)
        cola.async {
            if salida.isRecording { salida.stopRecording() }
            sesion.stopRunning()
            DispatchQueue.main.async { MainActor.assumeIsolated { GrabadoraVoz.soltarMicrofono() } }
        }
    }

    private func acabo(_ cruda: URL, bien: Bool) {
        defer { if cerrada || !bien { try? FileManager.default.removeItem(at: cruda) } }
        guard !cerrada else { return }
        guard bien else { return estado = .fallo("No se pudo grabar el vídeo.") }
        estado = .procesando
        Task {
            let hecho = FileManager.default.temporaryDirectory.appendingPathComponent("corto-\(UUID().uuidString).mp4")
            do {
                let ms = try await Task.detached(priority: .userInitiated) { try await VideoCorto.comprimir(cruda, a: hecho) }.value
                // Un resbalon en el boton no es un mensaje.
                estado = ms < FormatoVoz.minimoMs ? .lista : .hecha(hecho, ms)
            } catch {
                estado = .fallo("No se pudo guardar el vídeo: \(error.localizedDescription)")
            }
            try? FileManager.default.removeItem(at: cruda)
        }
    }
}

extension CamaraDeVideoCorto: AVCaptureFileOutputRecordingDelegate {
    nonisolated func fileOutput(_ output: AVCaptureFileOutput, didFinishRecordingTo url: URL, from connections: [AVCaptureConnection],
                                error: Error?) {
        // Llegar al minuto tambien viene como «error», con el fichero bien.
        let bien = error == nil || ((error as NSError?)?.userInfo[AVErrorRecordingSuccessfullyFinishedKey] as? Bool) == true
        Task { @MainActor in self.acabo(url, bien: bien) }
    }
}

private struct VistaDeCamara: UIViewRepresentable {
    let sesion: AVCaptureSession

    final class Vista: UIView {
        override class var layerClass: AnyClass { AVCaptureVideoPreviewLayer.self }
        var capa: AVCaptureVideoPreviewLayer { layer as! AVCaptureVideoPreviewLayer }
    }

    func makeUIView(context: Context) -> Vista {
        let v = Vista()
        v.capa.session = sesion
        v.capa.videoGravity = .resizeAspectFill
        return v
    }

    func updateUIView(_ v: Vista, context: Context) {}
}

struct GrabarVideoCorto: View {
    let alListo: (URL, Int64, FormaDeVideo) -> Void
    let cerrar: () -> Void
    @StateObject private var camara = CamaraDeVideoCorto()
    @AppStorage("pindesk.videocorto.forma") private var elegida = FormaDeVideo.circulo

    var body: some View {
        GeometryReader { g in
            let lado = min(g.size.width - 40, g.size.height * 0.5, 380)
            VStack(spacing: 22) {
                Spacer(minLength: 0)
                imagen(lado)
                Text(rotulo).font(.system(size: 15, weight: .medium)).multilineTextAlignment(.center).opacity(0.8)
                    .frame(minHeight: 40).padding(.horizontal, 24)
                formas.opacity(eligiendo ? 1 : 0).allowsHitTesting(eligiendo)
                mandos
            }
            .padding(.bottom, 18)
            .frame(maxWidth: .infinity, maxHeight: .infinity)
        }
        .foregroundStyle(.white)
        .background(Color.black.ignoresSafeArea())
        .environment(\.colorScheme, .dark)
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
            VistaDeCamara(sesion: camara.sesion)
                .frame(width: lado, height: lado)
                .overlay { if camara.estado == .procesando { Color.black.opacity(0.4).overlay { ProgressView().controlSize(.large) } } }
                .clipShape(elegida.forma)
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
                    .opacity(camara.estado == .lista ? 1 : 0.3).disabled(camara.estado != .lista)
            }
            .padding(.horizontal, 36)
            .frame(height: 84)
        }
    }

    private var grabando: Bool { if case .grabando = camara.estado { true } else { false } }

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
