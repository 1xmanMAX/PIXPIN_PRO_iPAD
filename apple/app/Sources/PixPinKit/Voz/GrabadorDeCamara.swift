// **Escribe lo que da la camara mientras se graba** (los mensajes de video
// cortos): cada fotograma, recortado al cuadrado, y el sonido, en un solo MP4.
// Al cambiar de camara a media grabacion no se corta nada: siguen llegando
// fotogramas, ahora de la otra, y el sonido no para.
//
// H.264 de 1080 x 1080 y 4,5 Mbit/s: unos 34 MB el minuto entero, y se ve en
// Windows y en Android.

import AVFoundation
import CoreImage

final class GrabadorDeCamara: NSObject, @unchecked Sendable, AVCaptureVideoDataOutputSampleBufferDelegate,
    AVCaptureAudioDataOutputSampleBufferDelegate {
    /// Donde llegan los fotogramas y el sonido; todo lo de aqui va en ella.
    let cola = DispatchQueue(label: "pindesk.videocorto.muestras", qos: .userInitiated)
    let video = AVCaptureVideoDataOutput()
    /// La de detras, cuando van las dos camaras a la vez.
    let detras = AVCaptureVideoDataOutput()
    /// De cual se graba; de la otra llega la imagen y no se usa.
    private var deDetras = false
    let audio = AVCaptureAudioDataOutput()
    /// Se llego al minuto.
    var alTope: (@Sendable () -> Void)?

    private let pintor = CIContext(options: [.cacheIntermediates: false])
    private let salidaDeColor = CGColorSpace(name: CGColorSpace.itur_709)
    private var escritor: AVAssetWriter?
    private var aVideo: AVAssetWriterInput?
    private var aAudio: AVAssetWriterInput?
    private var adaptador: AVAssetWriterInputPixelBufferAdaptor?
    private var inicio: CMTime?
    private var ultimo = CMTime.zero
    /// Cambiando de camara: los fotogramas de en medio saldrian girados.
    private var saltando = false

    override init() {
        super.init()
        for v in [video, detras] {
            v.videoSettings = [kCVPixelBufferPixelFormatTypeKey as String: kCVPixelFormatType_420YpCbCr8BiPlanarFullRange]
            v.alwaysDiscardsLateVideoFrames = true
            v.setSampleBufferDelegate(self, queue: cola)
        }
        audio.setSampleBufferDelegate(self, queue: cola)
    }

    /// Con las dos en marcha, de cual se graba desde el siguiente fotograma.
    func usar(deDetras si: Bool) { cola.async { self.deDetras = si } }

    func saltar(_ si: Bool) { cola.async { self.saltando = si } }

    /// Empieza a escribir en `url`; `false` si no se puede.
    func empezar(en url: URL, _ hecho: @escaping @Sendable (Bool) -> Void) {
        cola.async { hecho(self.preparar(url)) }
    }

    private func preparar(_ url: URL) -> Bool {
        guard escritor == nil, let e = try? AVAssetWriter(outputURL: url, fileType: .mp4) else { return false }
        e.shouldOptimizeForNetworkUse = true
        let lado = VideoCorto.lado
        let v = AVAssetWriterInput(mediaType: .video, outputSettings: [
            AVVideoCodecKey: AVVideoCodecType.h264, AVVideoWidthKey: lado, AVVideoHeightKey: lado,
            AVVideoColorPropertiesKey: [AVVideoColorPrimariesKey: AVVideoColorPrimaries_ITU_R_709_2,
                                        AVVideoTransferFunctionKey: AVVideoTransferFunction_ITU_R_709_2,
                                        AVVideoYCbCrMatrixKey: AVVideoYCbCrMatrix_ITU_R_709_2],
            AVVideoCompressionPropertiesKey: [AVVideoAverageBitRateKey: 4_500_000, AVVideoMaxKeyFrameIntervalKey: 60,
                                              AVVideoExpectedSourceFrameRateKey: 30,
                                              AVVideoProfileLevelKey: AVVideoProfileLevelH264HighAutoLevel],
        ])
        v.expectsMediaDataInRealTime = true
        let a = AVAssetWriterInput(mediaType: .audio, outputSettings: [
            AVFormatIDKey: kAudioFormatMPEG4AAC, AVNumberOfChannelsKey: 1, AVSampleRateKey: 44_100, AVEncoderBitRateKey: 96_000,
        ])
        a.expectsMediaDataInRealTime = true
        guard e.canAdd(v) else { return false }
        e.add(v)
        if e.canAdd(a) {
            e.add(a)
            aAudio = a
        }
        adaptador = AVAssetWriterInputPixelBufferAdaptor(assetWriterInput: v, sourcePixelBufferAttributes: [
            kCVPixelBufferPixelFormatTypeKey as String: kCVPixelFormatType_32BGRA,
            kCVPixelBufferWidthKey as String: lado, kCVPixelBufferHeightKey as String: lado,
            kCVPixelBufferIOSurfacePropertiesKey as String: [String: Any](),
        ])
        guard e.startWriting() else {
            limpiar()
            return false
        }
        aVideo = v
        escritor = e
        inicio = nil
        saltando = false
        return true
    }

    /// Acaba y dice lo que dura (`nil` si no salio nada).
    func terminar(_ hecho: @escaping @Sendable (Int64?) -> Void) {
        cola.async {
            guard let e = self.escritor, let desde = self.inicio else {
                self.escritor?.cancelWriting()
                self.limpiar()
                return hecho(nil)
            }
            let ms = Int64((CMTimeSubtract(self.ultimo, desde).seconds * 1000).rounded())
            self.aVideo?.markAsFinished()
            self.aAudio?.markAsFinished()
            self.limpiar()
            e.finishWriting { hecho(e.status == .completed ? ms : nil) }
        }
    }

    private func limpiar() {
        escritor = nil
        aVideo = nil
        aAudio = nil
        adaptador = nil
        inicio = nil
    }

    func captureOutput(_ output: AVCaptureOutput, didOutput b: CMSampleBuffer, from connection: AVCaptureConnection) {
        guard let e = escritor, e.status == .writing else { return }
        let t = CMSampleBufferGetPresentationTimeStamp(b)
        if output === audio {
            // El sonido, desde el primer fotograma.
            guard let desde = inicio, CMTimeCompare(t, desde) >= 0, let a = aAudio, a.isReadyForMoreMediaData else { return }
            a.append(b)
            return
        }
        guard !saltando, output === (deDetras ? detras : video), let foto = CMSampleBufferGetImageBuffer(b), let v = aVideo else { return }
        if inicio == nil {
            e.startSession(atSourceTime: t)
            inicio = t
            ultimo = CMTime.zero
        }
        guard v.isReadyForMoreMediaData, CMTimeCompare(t, ultimo) > 0, let hecha = cuadrada(foto) else { return }
        adaptador?.append(hecha, withPresentationTime: t)
        ultimo = t
        if let desde = inicio, CMTimeSubtract(t, desde).seconds >= VideoCorto.maximo { alTope?() }
    }

    /// El centro del fotograma, a su tamano y con los colores un punto mas vivos.
    private func cuadrada(_ foto: CVPixelBuffer) -> CVPixelBuffer? {
        guard let pila = adaptador?.pixelBufferPool else { return nil }
        var sale: CVPixelBuffer?
        CVPixelBufferPoolCreatePixelBuffer(nil, pila, &sale)
        guard let sale else { return nil }
        let entera = CIImage(cvPixelBuffer: foto), lado = CGFloat(VideoCorto.lado)
        let imagen = entera
            .transformed(by: VideoCorto.encuadre(entera.extent.size, .identity, lado: lado), highQualityDownsample: true)
            .applyingFilter("CIVibrance", parameters: ["inputAmount": 0.22])
        let caja = CGRect(x: 0, y: 0, width: lado, height: lado)
        pintor.render(imagen, to: sale, bounds: caja, colorSpace: salidaDeColor)
        return sale
    }
}
