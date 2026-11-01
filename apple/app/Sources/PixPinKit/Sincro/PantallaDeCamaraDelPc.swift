// **La camara para la reunion del PC** (1-nov-2026, `CamaraDelPcActivity`
// de Android, §7 de `docs/movil-como-camara.md` de Windows): la camara a
// pantalla completa (AVFoundation), arriba el titulo de la reunion y su
// minuto en vivo («● 12:34 grabando en el PC», el reloj de `CamaraDelPc`),
// y abajo un disparador grande. Cada foto lleva el minuto **del disparo** y
// se apunta en la cola (`ColaDeLaCamara`), que la sube al PC en segundo
// plano con reintentos: el visor queda libre para la siguiente. Una
// miniatura con ✓ cuando el PC dice que entro.
//
// Sencilla y en cristal (`Raiz/Cristal.swift`). La camara siempre se ve
// sobre negro (como la Camara de Apple), en claro y en oscuro.

import AVFoundation
import Foundation
import ImageIO
import PixPinCore
import SwiftUI
import UIKit
import UniformTypeIdentifiers

/// **Una foto en JPEG para el PC**: tal cual si ya lo es; una HEIC se pasa a
/// JPEG copiando sus metadatos (el EXIF), como pide la guia (§5).
public func jpegParaElPc(_ datos: Data, calidad: Double = 0.92) -> Data? {
    if esJpeg(datos) { return datos }
    guard let fuente = CGImageSourceCreateWithData(datos as CFData, nil),
          CGImageSourceGetCount(fuente) > 0 else { return nil }
    let salida = NSMutableData()
    guard let destino = CGImageDestinationCreateWithData(salida as CFMutableData, UTType.jpeg.identifier as CFString,
                                                         1, nil) else { return nil }
    var props = (CGImageSourceCopyPropertiesAtIndex(fuente, 0, nil) as? [CFString: Any]) ?? [:]
    props[kCGImageDestinationLossyCompressionQuality] = calidad
    CGImageDestinationAddImageFromSource(destino, fuente, 0, props as CFDictionary)
    guard CGImageDestinationFinalize(destino) else { return nil }
    return salida as Data
}

/// El giro de la imagen para la orientacion de la pantalla (grados).
func giroDeCamara(_ o: UIInterfaceOrientation) -> CGFloat {
    switch o {
    case .landscapeLeft: return 180
    case .landscapeRight: return 0
    case .portraitUpsideDown: return 270
    default: return 90
    }
}

/// **La camara de atras**: la sesion de AVFoundation y las fotos, en su
/// propia cola (nada de esto toca el hilo principal).
final class CamaraDeFotos: NSObject, AVCapturePhotoCaptureDelegate, @unchecked Sendable {
    let sesion = AVCaptureSession()
    private let salida = AVCapturePhotoOutput()
    private let cola = DispatchQueue(label: "pixpin.camara-del-pc")
    private var montada = false
    private var esperando: [Int64: (Data?) -> Void] = [:]

    /// Monta la sesion (una vez) y la enciende. `listo` dice si hay camara.
    func encender(_ listo: @escaping @Sendable (Bool) -> Void) {
        cola.async {
            if !self.montada { self.montada = self.montar() }
            if self.montada, !self.sesion.isRunning { self.sesion.startRunning() }
            listo(self.montada)
        }
    }

    func apagar() {
        cola.async { if self.sesion.isRunning { self.sesion.stopRunning() } }
    }

    private func montar() -> Bool {
        guard let dispositivo = AVCaptureDevice.default(.builtInWideAngleCamera, for: .video, position: .back)
            ?? AVCaptureDevice.default(for: .video),
            let entrada = try? AVCaptureDeviceInput(device: dispositivo) else { return false }
        sesion.beginConfiguration()
        defer { sesion.commitConfiguration() }
        sesion.sessionPreset = .photo
        guard sesion.canAddInput(entrada), sesion.canAddOutput(salida) else { return false }
        sesion.addInput(entrada)
        sesion.addOutput(salida)
        salida.maxPhotoQualityPrioritization = .quality
        return true
    }

    /// Hace una foto; `alAcabar` recibe sus bytes (o nada) en la cola de la
    /// camara.
    func disparar(giro: CGFloat, _ alAcabar: @escaping (Data?) -> Void) {
        cola.async {
            guard self.montada else { return alAcabar(nil) }
            if let c = self.salida.connection(with: .video), c.isVideoRotationAngleSupported(giro) {
                c.videoRotationAngle = giro
            }
            let ajustes = self.salida.availablePhotoCodecTypes.contains(.jpeg)
                ? AVCapturePhotoSettings(format: [AVVideoCodecKey: AVVideoCodecType.jpeg])
                : AVCapturePhotoSettings()
            ajustes.photoQualityPrioritization = .quality
            self.esperando[ajustes.uniqueID] = alAcabar
            self.salida.capturePhoto(with: ajustes, delegate: self)
        }
    }

    func photoOutput(_ output: AVCapturePhotoOutput, didFinishProcessingPhoto photo: AVCapturePhoto,
                     error: Error?) {
        let datos = error == nil ? photo.fileDataRepresentation() : nil
        let id = photo.resolvedSettings.uniqueID
        cola.async { self.esperando.removeValue(forKey: id)?(datos) }
    }
}

/// La vista previa de la camara (una capa de AVFoundation).
struct VistaPreviaDeCamara: UIViewRepresentable {
    let sesion: AVCaptureSession
    let giro: CGFloat

    final class Vista: UIView {
        override class var layerClass: AnyClass { AVCaptureVideoPreviewLayer.self }
        var capa: AVCaptureVideoPreviewLayer { layer as! AVCaptureVideoPreviewLayer }
    }

    func makeUIView(context: Context) -> Vista {
        let v = Vista()
        v.backgroundColor = .black
        v.capa.session = sesion
        v.capa.videoGravity = .resizeAspectFill
        return v
    }

    func updateUIView(_ v: Vista, context: Context) {
        if let c = v.capa.connection, c.isVideoRotationAngleSupported(giro) {
            c.videoRotationAngle = giro
        }
    }
}

public struct PantallaDeCamaraDelPc: View {
    let cerrar: () -> Void

    @ObservedObject private var camara = CamaraDelPc.compartida
    @ObservedObject private var cola = ColaDeLaCamara.compartida
    @State private var fotos = CamaraDeFotos()
    /// nil: aun no se sabe; false: sin permiso o sin camara.
    @State private var hayCamara: Bool?
    @State private var giro: CGFloat = 90
    @State private var destello = false

    public init(cerrar: @escaping () -> Void) {
        self.cerrar = cerrar
    }

    public var body: some View {
        ZStack {
            Color.black.ignoresSafeArea()
            if hayCamara == true {
                VistaPreviaDeCamara(sesion: fotos.sesion, giro: giro)
                    .ignoresSafeArea()
            } else if hayCamara == false {
                sinCamara
            }
            if destello {
                Color.black.opacity(0.55).ignoresSafeArea().allowsHitTesting(false)
            }
            VStack(spacing: 0) {
                arriba
                Spacer(minLength: 0)
                abajo
            }
            .padding(.horizontal, 16)
            .padding(.vertical, 12)
        }
        .environment(\.colorScheme, .dark)
        .statusBarHidden()
        .onAppear {
            camara.pantallaDeCamara(abierta: true)
            mirarGiro()
            encender()
        }
        .onDisappear {
            camara.pantallaDeCamara(abierta: false)
            fotos.apagar()
        }
        .onReceive(NotificationCenter.default.publisher(for: UIDevice.orientationDidChangeNotification)) { _ in
            mirarGiro()
        }
    }

    // MARK: Arriba: cerrar, el titulo y el minuto

    private var arriba: some View {
        HStack(alignment: .top, spacing: 12) {
            BotonDeCristal("xmark", ayuda: "Cerrar", tamano: 44) { cerrar() }
            VStack(alignment: .leading, spacing: 2) {
                TimelineView(.periodic(from: .now, by: 1)) { _ in
                    Text(rotulo)
                        .font(.headline.monospacedDigit())
                        .foregroundStyle(colorDelRotulo)
                }
                Text(subtitulo)
                    .font(.footnote)
                    .foregroundStyle(.secondary)
                    .lineLimit(2)
            }
            .padding(.horizontal, 14)
            .padding(.vertical, 8)
            .cristal(RoundedRectangle(cornerRadius: 20, style: .continuous))
            Spacer(minLength: 0)
        }
    }

    private var rotulo: String {
        guard let v = camara.visto else {
            return camara.preguntado ? "Ningún PC está grabando ahora" : "Buscando la grabación del PC…"
        }
        let r = v.reloj
        return camaraRotulo(ms: r.ms(ahora: relojQueAvanzaMs()), enPausa: r.enPausa(), acabado: r.acabado())
    }

    private var colorDelRotulo: Color {
        guard let v = camara.visto, v.grabando, !v.reloj.enPausa() else { return .primary }
        return .red
    }

    private var subtitulo: String {
        guard let v = camara.visto else {
            return "Abre «Grabar clase» en el PC: las fotos entran en su minuto."
        }
        if v.grabando { return "«\(v.titulo)» · \(v.nombreDelPc)" }
        return "«\(v.titulo)» terminó. Lo pendiente sigue subiendo y entra en su minuto."
    }

    // MARK: Abajo: las miniaturas y el disparador

    private var puedeDisparar: Bool { hayCamara == true && camara.visto?.grabando == true }

    private var abajo: some View {
        VStack(spacing: 10) {
            if cola.pendientes > 0 {
                Label(textoSubiendo, systemImage: "arrow.up.circle")
                    .font(.footnote)
                    .padding(.horizontal, 12)
                    .padding(.vertical, 6)
                    .cristal(Capsule())
            }
            ZStack {
                HStack {
                    miniaturas
                    Spacer(minLength: 0)
                }
                Button(action: disparar) {
                    Circle()
                        .fill(Color.white)
                        .frame(width: 66, height: 66)
                        .padding(5)
                        .overlay(Circle().stroke(Color.white, lineWidth: 4))
                        .opacity(puedeDisparar ? 1 : 0.4)
                }
                .buttonStyle(.plain)
                .disabled(!puedeDisparar)
                .accessibilityLabel("Hacer foto para la reunión")
            }
        }
    }

    private var textoSubiendo: String {
        let n = cola.pendientes
        return n == 1 ? "Subiendo 1 foto al PC…" : "Subiendo \(n) fotos al PC…"
    }

    /// Las ultimas fotos de esta vez, con como van.
    private var miniaturas: some View {
        let ultimas = Array(cola.tomas.filter { cola.miniaturas[$0.clave] != nil }.suffix(4))
        return HStack(spacing: 6) {
            ForEach(ultimas) { t in
                ZStack(alignment: .bottomTrailing) {
                    if let img = cola.miniaturas[t.clave] {
                        Image(uiImage: img)
                            .resizable()
                            .scaledToFill()
                            .frame(width: 44, height: 44)
                            .clipShape(RoundedRectangle(cornerRadius: 8, style: .continuous))
                    }
                    estado(t)
                        .font(.caption2.bold())
                        .padding(3)
                }
                .accessibilityLabel(textoDeEstado(t))
            }
        }
    }

    @ViewBuilder
    private func estado(_ t: TomaDeCamara) -> some View {
        switch t.estado {
        case .lista:
            Image(systemName: "checkmark.circle.fill").foregroundStyle(.white, .green)
        case .negada:
            Image(systemName: "exclamationmark.circle.fill").foregroundStyle(.white, .red)
        case .pendiente:
            ProgressView().controlSize(.mini).tint(.white)
        }
    }

    private func textoDeEstado(_ t: TomaDeCamara) -> String {
        switch t.estado {
        case .lista: return "En el PC, en el minuto \(camaraMinuto(ms: t.msListo ?? t.ms))"
        case .negada: return "No entró: \(t.error ?? "")"
        case .pendiente: return "Subiendo"
        }
    }

    private var sinCamara: some View {
        VStack(spacing: 12) {
            Image(systemName: "camera.fill").font(.largeTitle)
            Text("PinDesk necesita la cámara para hacer las fotos de la reunión.")
                .multilineTextAlignment(.center)
            Button("Abrir Ajustes") {
                if let url = URL(string: UIApplication.openSettingsURLString) { UIApplication.shared.open(url) }
            }
            .buttonStyle(.borderedProminent)
        }
        .foregroundStyle(.white)
        .padding(32)
    }

    // MARK: Hacer

    private func encender() {
        let fotos = self.fotos
        let seguir: @Sendable (Bool) -> Void = { hay in
            if hay {
                fotos.encender { ok in _ = Task<Void, Never> { @MainActor in hayCamara = ok } }
            } else {
                _ = Task<Void, Never> { @MainActor in hayCamara = false }
            }
        }
        switch AVCaptureDevice.authorizationStatus(for: .video) {
        case .authorized: seguir(true)
        case .notDetermined: AVCaptureDevice.requestAccess(for: .video) { seguir($0) }
        default: seguir(false)
        }
    }

    private func mirarGiro() {
        let o = UIApplication.shared.connectedScenes.compactMap { $0 as? UIWindowScene }.first?.interfaceOrientation
        giro = giroDeCamara(o ?? .portrait)
    }

    private func disparar() {
        guard let v = camara.visto, v.grabando else { return }
        // El minuto **del disparo**, no del envio.
        let ms = v.reloj.ms(ahora: relojQueAvanzaMs())
        let cuando = horaDeParedMs()
        let (grabacion, pc, adelanto) = (v.anuncio.grabacion, v.pcId, v.adelanto)
        withAnimation(.easeOut(duration: 0.08)) { destello = true }
        _ = Task<Void, Never> { @MainActor in
            try? await Task.sleep(nanoseconds: 120_000_000)
            withAnimation(.easeIn(duration: 0.2)) { destello = false }
        }
        UIImpactFeedbackGenerator(style: .light).impactOccurred()
        fotos.disparar(giro: giro) { datos in
            let jpeg = datos.flatMap { jpegParaElPc($0) }
            let mini = jpeg.flatMap { UIImage(data: $0)?.preparingThumbnail(of: CGSize(width: 132, height: 132)) }
            _ = Task<Void, Never> { @MainActor in
                guard let jpeg else {
                    AvisoFlotante.compartido.mostrar("No se pudo hacer la foto.", titulo: "Cámara para el PC")
                    return
                }
                do {
                    try ColaDeLaCamara.compartida.apuntar(jpeg: jpeg, grabacion: grabacion, pc: pc, ms: ms,
                                                          tomadaEn: cuando, reloj: adelanto, miniatura: mini)
                } catch {
                    AvisoFlotante.compartido.mostrar("No se pudo guardar la foto: \(textoDeError(error))",
                                                     titulo: "Cámara para el PC")
                }
            }
        }
    }
}
