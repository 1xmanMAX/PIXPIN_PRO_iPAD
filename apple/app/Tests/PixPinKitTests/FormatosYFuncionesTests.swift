// **Pruebas de integracion: cada formato que acepta PixPin y las funciones
// de uso diario**, por los mismos caminos que la app (el usuario: «prueba en
// la app abrir todos los formatos que acepta PixPin, haciendo notas y cosas
// variadas para probar que todas las funciones funcionen normal»).
//
// - Los formatos: los que declara la app (`CFBundleDocumentTypes` de
//   `xcode/Soporte/App-Info.plist`, «Abrir en PixPin» desde Archivos), los que
//   entran por el «+» del chat (`Almacen.adjuntar`, todo `.item`) y el visor
//   que les toca (`TipoDeFichero`, `VisorDeDocumento`, `AbrirFicheroDeFuera`).
//   Cada muestra (`Muestras/`, las hace `herramientas/muestras-formatos.py`)
//   entra en un chat y se abre con el codigo del visor: el lector (PDFKit,
//   `DocumentoOffice` + `PintorOffice`), la lectura seguida
//   (`DocumentoReflujo`), la hoja (`abrirHojaDeCalculo`), los planos
//   (`abrirPlano`), el 3D (`abrirModelo`, `MallasIPad`), el reproductor
//   (AVFoundation), el lienzo (la foto en `EditorLienzo`, el `.excalidraw`).
// - Tambien ficheros hechos aqui mismo (un PDF de `UIGraphicsPDFRenderer`,
//   fotos de ImageIO, audio de `AVAudioFile`, un video de `AVAssetWriter`).
// - Las funciones: chat, mensajes, nota con formato, tarea con fecha, lienzo
//   con trazos guardado y reabierto, timeline, leccion, carpeta de paginas,
//   buscar en todos los chats, compartir (pagina web, PDF, texto, Markdown,
//   `.pixpin`) y exportar/importar un proyecto.
//
// Fallos que encontraron (y se arreglaron en la app):
// - un `.obj` o un `.stl` iba al visor 3D del nucleo, que solo lee BIM y
//   civil: «no hay puntos en el fichero». Ahora `MallasIPad` (Model I/O).
// - un `.excalidraw` metido por el «+» del chat quedaba como archivo (solo
//   Vista Rapida); ahora entra como lienzo, como al abrirlo desde Archivos.
// - una foto HEIC (la de la camara) metida por el «+» quedaba como archivo
//   (el nucleo solo tiene por foto lo que entienden Windows y Android);
//   ahora entra en PNG, como desde Fotos.
// - un `.txt` (y los TSV y los modelos 3D) no salian en «Abrir en PixPin».

import AVFoundation
import Foundation
import ImageIO
import PDFKit
import PixPinCore
@testable import PixPinKit
import SceneKit
import UIKit
import UniformTypeIdentifiers
import XCTest

// MARK: - Ayudas

/// Una carpeta temporal nueva.
private func carpetaTemporalFormatos(_ nombre: String) throws -> URL {
    let url = FileManager.default.temporaryDirectory
        .appendingPathComponent("pixpin-formatos-\(nombre)-\(UUID().uuidString)", isDirectory: true)
    try FileManager.default.createDirectory(at: url, withIntermediateDirectories: true)
    return url
}

/// Las muestras: en el paquete de las pruebas (`project.yml` copia la carpeta
/// `Muestras`) o, si no, junto a este fichero (el simulador ve el disco del
/// Mac).
private func carpetaDeMuestras() throws -> URL {
    let fm = FileManager.default
    if let enPaquete = Bundle(for: FormatosYFuncionesTests.self).url(forResource: "Muestras", withExtension: nil),
       fm.fileExists(atPath: enPaquete.appendingPathComponent("muestra.docx").path) {
        return enPaquete
    }
    let junto = URL(fileURLWithPath: #filePath).deletingLastPathComponent().appendingPathComponent("Muestras")
    guard fm.fileExists(atPath: junto.appendingPathComponent("muestra.docx").path) else {
        throw NSError(domain: "FormatosYFuncionesTests", code: 1,
                      userInfo: [NSLocalizedDescriptionKey: "No estan las muestras (Muestras/)"])
    }
    return junto
}

/// Un trazo a mano en el editor del lienzo.
private func trazoFormatos(_ ed: EditorLienzo, x: Float, y: Float, pasos: Int = 20) {
    _ = ed.puntero(fase: .pulsar, x: x, y: y, presion: 0.5, modificadores: 0, zoom: 1)
    for i in 1...pasos {
        let t = Float(i)
        _ = ed.puntero(fase: .mover, x: x + t * 6, y: y + sin(t * 0.5) * 18, presion: 0.6, modificadores: 0, zoom: 1)
    }
    _ = ed.puntero(fase: .soltar, x: x + Float(pasos) * 6, y: y, presion: nil, modificadores: 0, zoom: 1)
}

/// Una imagen de prueba en un `CGImage`.
private func imagenDePrueba(ancho: Int = 120, alto: Int = 90) -> CGImage? {
    let formato = UIGraphicsImageRendererFormat()
    formato.scale = 1
    let img = UIGraphicsImageRenderer(size: CGSize(width: ancho, height: alto), format: formato).image { c in
        UIColor.systemOrange.setFill()
        c.fill(CGRect(x: 0, y: 0, width: ancho, height: alto))
        UIColor.systemBlue.setFill()
        c.fill(CGRect(x: 10, y: 10, width: ancho / 2, height: alto / 2))
    }
    return img.cgImage
}

/// Escribe `imagen` con ImageIO en el formato `tipo`. `false` si este
/// aparato no sabe escribirlo (el HEIC en algunos simuladores).
private func escribirImagen(_ imagen: CGImage, tipo: UTType, en url: URL) -> Bool {
    guard let destino = CGImageDestinationCreateWithURL(url as CFURL, tipo.identifier as CFString, 1, nil) else {
        return false
    }
    CGImageDestinationAddImage(destino, imagen, nil)
    return CGImageDestinationFinalize(destino)
}

/// Un segundo de un tono, en el formato de `ajustes` (PCM en `.wav`, AAC en
/// `.m4a`).
private func escribirAudio(_ url: URL, ajustes: [String: Any]) throws {
    let muestreo = 22_050.0
    guard let formato = AVAudioFormat(standardFormatWithSampleRate: muestreo, channels: 1),
          let bufer = AVAudioPCMBuffer(pcmFormat: formato, frameCapacity: AVAudioFrameCount(muestreo)) else {
        throw NSError(domain: "audio", code: 1)
    }
    bufer.frameLength = bufer.frameCapacity
    let datos = bufer.floatChannelData![0]
    for i in 0 ..< Int(bufer.frameLength) {
        datos[i] = 0.3 * sin(2 * .pi * 440 * Float(i) / Float(muestreo))
    }
    let fichero = try AVAudioFile(forWriting: url, settings: ajustes)
    try fichero.write(from: bufer)
}

/// Un video H.264 de `fotogramas` fotogramas de 160 x 120. `false` si este
/// aparato no sabe codificarlo.
private func escribirVideo(_ url: URL, fotogramas: Int = 10) async -> Bool {
    guard let escritor = try? AVAssetWriter(outputURL: url, fileType: .mp4) else { return false }
    let entrada = AVAssetWriterInput(mediaType: .video, outputSettings: [
        AVVideoCodecKey: AVVideoCodecType.h264, AVVideoWidthKey: 160, AVVideoHeightKey: 120,
    ])
    let adaptador = AVAssetWriterInputPixelBufferAdaptor(assetWriterInput: entrada, sourcePixelBufferAttributes: [
        kCVPixelBufferPixelFormatTypeKey as String: kCVPixelFormatType_32BGRA,
        kCVPixelBufferWidthKey as String: 160, kCVPixelBufferHeightKey as String: 120,
    ])
    guard escritor.canAdd(entrada) else { return false }
    escritor.add(entrada)
    guard escritor.startWriting() else { return false }
    escritor.startSession(atSourceTime: .zero)
    for i in 0 ..< fotogramas {
        while !entrada.isReadyForMoreMediaData { try? await Task.sleep(for: .milliseconds(5)) }
        var px: CVPixelBuffer?
        guard let pool = adaptador.pixelBufferPool,
              CVPixelBufferPoolCreatePixelBuffer(nil, pool, &px) == kCVReturnSuccess, let px else { return false }
        CVPixelBufferLockBaseAddress(px, [])
        if let base = CVPixelBufferGetBaseAddress(px) {
            memset(base, Int32(20 * i), CVPixelBufferGetDataSize(px))
        }
        CVPixelBufferUnlockBaseAddress(px, [])
        guard adaptador.append(px, withPresentationTime: CMTime(value: CMTimeValue(i), timescale: 10)) else {
            return false
        }
    }
    entrada.markAsFinished()
    await escritor.finishWriting()
    return escritor.status == .completed
}

/// Lee el texto de los documentos de los chats como `LectorTextoDocumentos`
/// (los PDF con PDFKit) hasta que no quede ninguno.
///
/// Antes de leer un PDF se espera a que acabe de aligerarse (`ColaAligerar`,
/// que lo reescribe en segundo plano al entrar): si se leyera antes, lo
/// apuntado seria del fichero de antes (la cache va por fecha y tamano) y
/// la busqueda no lo encontraria. En la app se relee en la vuelta siguiente.
@MainActor
private func leerTextosDeDocumentos(_ nucleo: Nucleo) async throws {
    var intentados: Set<String> = []
    for _ in 0 ..< 40 {
        let p = try nucleo.documentosSinTexto(cuantos: 8)
        let pdfs = p.pdfs.filter { !intentados.contains($0.ruta) }
        if pdfs.isEmpty, p.leidos == 0 { return }
        for d in pdfs {
            let url = URL(fileURLWithPath: d.ruta)
            for _ in 0 ..< 300 where ColaAligerar.compartida.pendiente(url) {
                try await Task.sleep(for: .milliseconds(100))
            }
            if ColaAligerar.compartida.pendiente(url) { continue }
            intentados.insert(d.ruta)
            let texto = LectorTextoDocumentos.leer(URL(fileURLWithPath: d.ruta))
            try nucleo.ponerTextoDeDocumento(ruta: d.ruta, texto: texto ?? "")
        }
    }
}

// MARK: - Las pruebas

@MainActor
final class FormatosYFuncionesTests: XCTestCase {
    /// Todas las muestras, por extension.
    static let extensiones = ["png", "jpg", "gif", "webp", "tiff", "pdf", "docx", "xlsx", "csv", "pptx", "epub",
                              "html", "md", "txt", "m4a", "mp3", "wav", "mp4", "mov", "dxf", "ifc", "landxml",
                              "obj", "stl", "usdz", "pixpin", "pixpin2d", "excalidraw", "zip"]

    // MARK: Lo que declara la app

    /// **«Abrir en PixPin» desde Archivos**: cada formato que la app sabe
    /// abrir esta en `CFBundleDocumentTypes` (o lo declara ella misma). Lo
    /// que no tiene visor propio (zip, usdz) entra por el «+» del chat.
    func testLaAppDeclaraLosFormatosQueSabeAbrir() throws {
        let info = try XCTUnwrap(Bundle.main.infoDictionary, "las pruebas corren dentro de PixPin.app")
        let documentos = try XCTUnwrap(info["CFBundleDocumentTypes"] as? [[String: Any]])
        let aceptados = Set(documentos.flatMap { $0["LSItemContentTypes"] as? [String] ?? [] })
        // Las extensiones que declara la propia app (sus tipos y los que importa).
        var declarados: [String: String] = [:]
        for clave in ["UTExportedTypeDeclarations", "UTImportedTypeDeclarations"] {
            for t in info[clave] as? [[String: Any]] ?? [] {
                guard let id = t["UTTypeIdentifier"] as? String,
                      let etiquetas = t["UTTypeTagSpecification"] as? [String: Any] else { continue }
                let exts = etiquetas["public.filename-extension"] as? [String] ?? []
                for e in exts { declarados[e.lowercased()] = id }
            }
        }
        func aceptado(_ ext: String) -> Bool {
            if let id = declarados[ext] { return aceptados.contains(id) }
            guard let tipo = UTType(filenameExtension: ext) else { return false }
            if aceptados.contains(tipo.identifier) { return true }
            return aceptados.contains { UTType($0).map { tipo.conforms(to: $0) } ?? false }
        }
        let abiertosDesdeArchivos = ["png", "jpg", "gif", "webp", "tiff", "heic", "pdf", "docx", "xlsx", "csv", "pptx",
                                     "epub", "html", "md", "txt", "m4a", "mp3", "wav", "mp4", "mov", "dxf", "dwg",
                                     "ifc", "rvt", "landxml", "obj", "stl", "pindesk", "pixpin", "pixpin2d", "excalidraw"]
        for ext in abiertosDesdeArchivos {
            XCTAssertTrue(aceptado(ext), "«Abrir en PixPin» no ofrece los .\(ext)")
        }
        // Los propios de PinDesk, con su dueno: el `.pindesk` es suyo y el
        // `.pixpin` de antes se sigue abriendo (importado).
        XCTAssertEqual(declarados["pindesk"], "io.github.1xmanmax.pindesk.proyecto")
        XCTAssertEqual(declarados["pixpin"], "io.github.1xmanmax.pixpin.proyecto")
        let exportados = (info["UTExportedTypeDeclarations"] as? [[String: Any]] ?? []).compactMap { $0["UTTypeIdentifier"] as? String }
        XCTAssertTrue(exportados.contains("io.github.1xmanmax.pindesk.proyecto"))
        XCTAssertFalse(exportados.contains("io.github.1xmanmax.pixpin.proyecto"))
        XCTAssertEqual(declarados["pixpin2d"], "io.github.1xmanmax.pixpin.dibujo")
        XCTAssertEqual(declarados["excalidraw"], "com.excalidraw.excalidraw")
        // Caso negativo: lo que no se abre no se ofrece.
        XCTAssertFalse(aceptado("exe"))
    }

    /// **Que visor le toca a cada formato** (como el toque en el chat): la
    /// misma decision que toma `Navegacion.abrirFichero`.
    func testCadaFormatoVaAlVisorQueLeToca() {
        func tipo(_ e: String) -> TipoDeFichero { TipoDeFichero(extension: e) }
        for e in ["png", "jpg", "jpeg", "gif", "webp", "tiff", "heic"] { XCTAssertEqual(tipo(e), .imagen, e) }
        for e in ["pdf", "docx", "xlsx", "csv", "pptx", "epub", "html", "md", "txt"] { XCTAssertEqual(tipo(e), .documento, e) }
        for e in ["m4a", "mp3", "wav", "mp4", "mov"] { XCTAssertEqual(tipo(e), .medio, e) }
        for e in ["dxf", "dwg"] { XCTAssertEqual(tipo(e), .plano, e) }
        for e in ["ifc", "rvt", "landxml", "obj", "stl"] { XCTAssertEqual(tipo(e), .modelo3d, e) }
        for e in ["usdz", "zip", "pindesk", "pixpin", "pixpin2d", "excalidraw"] { XCTAssertEqual(tipo(e), .otro, e) }

        func lector(_ n: String) -> VisorDeDocumento {
            VisorDeDocumento.para(URL(fileURLWithPath: "/tmp/" + n), deUnChat: true)
        }
        XCTAssertEqual(lector("a.pdf"), .lector)
        XCTAssertEqual(lector("a.pptx"), .lector)
        XCTAssertEqual(lector("a.docx"), .reflujo)
        XCTAssertEqual(lector("a.epub"), .reflujo)
        XCTAssertEqual(lector("a.xlsx"), .hoja)
        XCTAssertEqual(lector("a.csv"), .hoja)
        XCTAssertEqual(lector("a.html"), .html)
        XCTAssertEqual(lector("a.md"), .texto)
        XCTAssertEqual(lector("a.txt"), .texto)

        // Los modelos de mallas no los lee el nucleo: Model I/O.
        XCTAssertTrue(MallasIPad.esMalla(URL(fileURLWithPath: "/tmp/pieza.STL")))
        XCTAssertTrue(MallasIPad.esMalla(URL(fileURLWithPath: "/tmp/pieza.obj")))
        XCTAssertFalse(MallasIPad.esMalla(URL(fileURLWithPath: "/tmp/obra.ifc")))

        // Lo que llega de otra app (Archivos, «Abrir en…»).
        func destino(_ n: String) -> AbrirFicheroDeFuera.Destino {
            AbrirFicheroDeFuera.destino(de: URL(fileURLWithPath: "/tmp/" + n), cabeza: Data())
        }
        XCTAssertEqual(destino("a.excalidraw"), .lienzo)
        XCTAssertEqual(destino("a.pindesk"), .proyecto)
        XCTAssertEqual(destino("a.PIXPIN"), .proyecto)
        XCTAssertEqual(destino("a.pixpin2d"), .dibujoAntiguo)
        XCTAssertEqual(destino("a.landxml"), .terreno)
        XCTAssertEqual(AbrirFicheroDeFuera.destino(de: URL(fileURLWithPath: "/tmp/t.xml"),
                                                   cabeza: Data("<?xml?><LandXML>".utf8)), .terreno)
        XCTAssertEqual(destino("a.pdf"), .visor)
        XCTAssertEqual(destino("a.xml"), .visor)

        // `-PixPinAbrir`: absoluta, o relativa a Documents.
        let docs = URL(fileURLWithPath: "/datos/Documents")
        XCTAssertEqual(AbrirAlArrancar.pedido("muestra.pdf", documentos: docs)?.path, "/datos/Documents/muestra.pdf")
        XCTAssertEqual(AbrirAlArrancar.pedido("/tmp/x.docx", documentos: docs)?.path, "/tmp/x.docx")
        XCTAssertNil(AbrirAlArrancar.pedido("  ", documentos: docs))
        XCTAssertNil(AbrirAlArrancar.pedido(nil, documentos: docs))
    }

    // MARK: Cada muestra, al chat y a su visor

    /// **Cada formato entra en un chat y se abre** con el codigo de su
    /// visor, comprobando que hay contenido (paginas, texto, celdas,
    /// geometria, duracion, miniatura...).
    func testCadaMuestraEntraEnElChatYSeAbreConSuVisor() async throws {
        let muestras = try carpetaDeMuestras()
        let raiz = try carpetaTemporalFormatos("muestras")
        defer { try? FileManager.default.removeItem(at: raiz) }
        let almacen = try Almacen(raiz: raiz.appendingPathComponent("datos"), nombreDelAparato: "iPad de prueba")
        await almacen.crearChat(nombre: "Formatos")
        let chat = try XCTUnwrap(almacen.chats.first { $0.nombre == "Formatos" }).id
        await almacen.abrir(chat: chat)

        var abiertos: [String] = []
        for ext in Self.extensiones {
            let origen = muestras.appendingPathComponent("muestra.\(ext)")
            guard FileManager.default.fileExists(atPath: origen.path) else {
                XCTFail("falta la muestra .\(ext)")
                continue
            }
            // Como el «+» del chat (`VistaChat.adjuntarDeArchivos`).
            let hechos = await almacen.adjuntar(urls: [origen], en: chat)
            XCTAssertNil(almacen.error, ".\(ext): \(almacen.error ?? "")")
            guard let m = hechos.first else {
                XCTFail(".\(ext) no entro en el chat")
                continue
            }
            let ruta = try XCTUnwrap(m.ruta, ".\(ext) sin fichero")
            let urlResuelta = await almacen.url(deRuta: ruta, en: chat)
            let url = try XCTUnwrap(urlResuelta, ".\(ext): ruta sin resolver")
            XCTAssertTrue(FileManager.default.fileExists(atPath: url.path), ".\(ext): no se copio al proyecto")
            XCTAssertTrue(almacen.mensajes[chat]?.contains { $0.id == m.id } ?? false, ".\(ext): no se ve en el chat")
            try await abrirComoLaApp(ext, url: url, mensaje: m, chat: chat, almacen: almacen)
            abiertos.append(ext)
        }
        XCTAssertEqual(abiertos, Self.extensiones)
        // Caso negativo: un fichero que no existe no entra ni se lleva los demas.
        let roto = raiz.appendingPathComponent("no-esta.pdf")
        let nada = await almacen.adjuntar(urls: [roto], en: chat)
        XCTAssertTrue(nada.isEmpty)
        XCTAssertNotNil(almacen.error)
    }

    /// Lo que hace el visor de cada formato al abrirlo, sin pantalla.
    private func abrirComoLaApp(_ ext: String, url: URL, mensaje m: MensajeChat, chat: String,
                                almacen: Almacen) async throws {
        let nucleo = almacen.nucleo
        let tipo = TipoDeFichero(url)
        switch ext {
        case "png", "jpg", "gif", "webp", "tiff", "heic":
            // La burbuja (miniatura) y el lienzo que nace con la foto.
            XCTAssertEqual(m.clase, "IMAGEN", ext)
            XCTAssertEqual(tipo, .imagen, ext)
            let mini = try XCTUnwrap(Miniaturas.leer(url, lado: 64), "\(ext): sin miniatura")
            XCTAssertLessThanOrEqual(max(mini.width, mini.height), 64)
            let carpeta = try carpetaTemporalFormatos("foto-\(ext)")
            defer { try? FileManager.default.removeItem(at: carpeta) }
            let ed = try EditorLienzo.deFichero(ruta: carpeta.appendingPathComponent("f.excalidraw").path, crear: true)
            let puesta = try XCTUnwrap(CargaLienzoIPad.ponerFoto(url, en: ed), ext)
            XCTAssertNotNil(Miniaturas.leer(URL(fileURLWithPath: puesta.ruta), lado: 64),
                            "\(ext): la recien puesta se tiene que ver")
            XCTAssertEqual(ed.cuantosElementos(), 1, "\(ext): la foto no entro en su lienzo")
            let caja = try XCTUnwrap(ed.caja())
            XCTAssertGreaterThan(caja.x1 - caja.x0, 10, ext)

        case "pdf":
            XCTAssertEqual(VisorDeDocumento.para(url, deUnChat: true), .lector)
            let doc = try XCTUnwrap(ControladorLectorIPad.documento(url: url))
            XCTAssertEqual(doc.pageCount, 2)
            XCTAssertTrue(LectorTextoDocumentos.leer(url)?.contains("girasolpdf") ?? false)
            XCTAssertNotNil(doc.page(at: 0)?.thumbnail(of: CGSize(width: 80, height: 110), for: .mediaBox).cgImage)

        case "docx", "pptx":
            // El lector paginado: `pixpin-office` maqueta y `PintorOffice`
            // pinta cada hoja como PDF (`ControladorLectorIPad.abrirOffice`).
            let office = try DocumentoOffice.abrir(ruta: url.path, medidor: MedidorCoreText())
            XCTAssertEqual(office.esPresentacion(), ext == "pptx")
            let pagina = try XCTUnwrap(office.pagina(n: 0), "\(ext): sin primera hoja")
            XCTAssertGreaterThan(pagina.ancho, 100)
            let textos = pagina.textos.joined(separator: " ")
            XCTAssertTrue(textos.contains(ext == "docx" ? "girasolword" : "girasolpower"), "\(ext): \(textos)")
            let pdf = try XCTUnwrap(try PintorOffice(pagina: pagina, imagen: { office.imagen(id: $0) }).pdf())
            XCTAssertEqual(PDFDocument(data: pdf)?.pageCount, 1, "\(ext): la hoja no se pinta")
            XCTAssertNil(office.pagina(n: 50), "\(ext): una hoja que no hay")
            if ext == "docx" {
                // Y la lectura seguida (`VisorReflujoIPad`), la de por omision.
                XCTAssertEqual(VisorDeDocumento.para(url, deUnChat: true), .reflujo)
                let seguido = try DocumentoReflujo.abrir(ruta: url.path)
                XCTAssertGreaterThan(seguido.palabras(), 10)
                XCTAssertFalse(seguido.esLibro())
            }

        case "epub":
            XCTAssertEqual(VisorDeDocumento.para(url, deUnChat: true), .reflujo)
            let libro = try DocumentoReflujo.abrir(ruta: url.path)
            XCTAssertTrue(libro.esLibro())
            XCTAssertEqual(libro.titulo(), "Libro de muestra")
            XCTAssertGreaterThan(libro.palabras(), 10)
            XCTAssertFalse(libro.indice().isEmpty)

        case "xlsx", "csv":
            // La hoja del chat (`HojaCalculoIPad`) y la suelta (`LibroSueltoIPad`).
            XCTAssertEqual(VisorDeDocumento.para(url, deUnChat: true), .hoja)
            let hoja = try nucleo.abrirHojaDeCalculo(chat: chat, mensaje: m.id)
            XCTAssertEqual(hoja.contenido(fila: 1, columna: 0), ext == "xlsx" ? "girasolexcel cemento" : "girasolcsv yeso")
            XCTAssertGreaterThanOrEqual(hoja.tamano().reduce(1, *), 8)
            _ = ModeloHojaIPad(hoja: hoja)
            if ext == "xlsx" {
                let suelta = try nucleo.abrirLibro(ruta: url.path)
                XCTAssertEqual(suelta.contenido(fila: 0, columna: 1), "Importe")
                XCTAssertFalse(try suelta.comoXlsx().isEmpty, "exportar la hoja a Excel")
            }

        case "html":
            XCTAssertEqual(VisorDeDocumento.para(url, deUnChat: true), .html)
            XCTAssertTrue(try String(contentsOf: url, encoding: .utf8).contains("girasolweb"))

        case "md", "txt":
            XCTAssertEqual(VisorDeDocumento.para(url, deUnChat: true), .texto)
            let texto = try String(contentsOf: url, encoding: .utf8)
            XCTAssertTrue(texto.contains(ext == "md" ? "girasolmarkdown" : "girasoltexto"))

        case "m4a", "mp3", "wav":
            // Una nota de voz del chat; su visor, el reproductor.
            XCTAssertEqual(m.clase, "VOZ", ext)
            XCTAssertEqual(tipo, .medio, ext)
            let asset = AVURLAsset(url: url)
            let duracion = try await asset.load(.duration)
            XCTAssertGreaterThan(duracion.seconds, 0.5, ext)
            let pistas = try await asset.loadTracks(withMediaType: .audio)
            XCTAssertFalse(pistas.isEmpty, ext)

        case "mp4", "mov":
            XCTAssertEqual(tipo, .medio, ext)
            let asset = AVURLAsset(url: url)
            let pistas = try await asset.loadTracks(withMediaType: .video)
            XCTAssertFalse(pistas.isEmpty, ext)
            let generador = AVAssetImageGenerator(asset: asset)
            generador.appliesPreferredTrackTransform = true
            let (fotograma, _) = try await generador.image(at: .zero)
            XCTAssertGreaterThan(fotograma.width, 0, "\(ext): sin miniatura")
            let jugable = try await asset.load(.isPlayable)
            XCTAssertTrue(jugable, ext)

        case "dxf":
            // El visor de planos (`PlanoEnTarjeta.cargar`).
            XCTAssertEqual(tipo, .plano)
            let plano = try nucleo.abrirPlano(ruta: url.path)
            XCTAssertFalse(plano.grupos().isEmpty)
            XCTAssertGreaterThan(plano.resumen().grupos, 0)
            if let motor = MotorMetal.compartido {
                let enTarjeta = try PlanoEnTarjeta.cargar(ruta: url.path, nucleo: nucleo, motor: motor)
                XCTAssertFalse(enTarjeta.grupos.isEmpty)
            }

        case "ifc", "landxml":
            // El visor 3D de Metal (`VisorModelo3D.cargar`).
            XCTAssertEqual(tipo, .modelo3d, ext)
            XCTAssertFalse(MallasIPad.esMalla(url))
            let modelo = try nucleo.abrirModelo(ruta: url.path)
            XCTAssertFalse(modelo.resumen().vacio, ext)
            XCTAssertGreaterThan(modelo.resumen().vertices, 0, ext)
            if let motor = MotorMetal.compartido {
                let enTarjeta = try ModeloEnTarjeta.cargar({ try nucleo.abrirModelo(ruta: url.path) }, motor: motor)
                XCTAssertFalse(enTarjeta.modelo.resumen().vacio)
            }

        case "obj", "stl":
            // `Visor3DIPad` pasa los de mallas a Model I/O + SceneKit.
            XCTAssertEqual(tipo, .modelo3d, ext)
            XCTAssertTrue(MallasIPad.esMalla(url), ext)
            let escena = try MallasIPad.escena(url)
            XCTAssertEqual(MallasIPad.triangulos(escena), 12, "\(ext): el cubo de muestra")
            XCTAssertNotNil(escena.rootNode.childNode(withName: "camara", recursively: false))

        case "excalidraw":
            // Entra como lienzo del chat, no como un archivo suelto.
            XCTAssertEqual(m.clase, "DIBUJO")
            let referencia = try XCTUnwrap(m.referencia)
            XCTAssertEqual(try nucleo.abrirLienzo(chat: chat, dibujo: referencia).cuantosElementos(), 3)
            let dibujo = await almacen.dibujo(referencia, en: chat)
            XCTAssertNotNil(dibujo, "el editor no lo abre")

        case "pixpin":
            // Por el «+» queda como archivo; desde Archivos va a la lista
            // (`testUnProyectoPixpinEntraEnLaListaYSaleOtraVez`).
            XCTAssertEqual(m.clase, "ARCHIVO")
            XCTAssertEqual(AbrirFicheroDeFuera.destino(de: url), .proyecto)

        case "pixpin2d", "usdz", "zip":
            // Sin visor propio: Vista Rapida (`QLPreviewController`).
            XCTAssertEqual(m.clase, "ARCHIVO", ext)
            XCTAssertEqual(tipo, .otro, ext)
            XCTAssertGreaterThan((try FileManager.default.attributesOfItem(atPath: url.path)[.size] as? Int) ?? 0, 0)

        default:
            XCTFail("sin comprobar: .\(ext)")
        }
    }

    // MARK: Buscar dentro de los documentos

    /// **«Buscar en todo» encuentra lo que pone dentro** de cada documento
    /// (como `LectorTextoDocumentos`: el nucleo lee Office, EPUB, HTML,
    /// Markdown y texto; PDFKit los PDF).
    func testElTextoDeCadaDocumentoSeEncuentraAlBuscar() async throws {
        let muestras = try carpetaDeMuestras()
        let raiz = try carpetaTemporalFormatos("buscar")
        defer { try? FileManager.default.removeItem(at: raiz) }
        let almacen = try Almacen(raiz: raiz.appendingPathComponent("datos"), nombreDelAparato: "iPad de prueba")
        await almacen.crearChat(nombre: "Documentos")
        let chat = try XCTUnwrap(almacen.chats.first { $0.nombre == "Documentos" }).id
        let palabras = ["pdf": "girasolpdf", "docx": "girasolword", "xlsx": "girasolexcel", "pptx": "girasolpower",
                        "epub": "girasollibro", "html": "girasolweb", "md": "girasolmarkdown", "txt": "girasoltexto",
                        "csv": "girasolcsv"]
        let hechos = await almacen.adjuntar(urls: palabras.keys.sorted().map { muestras.appendingPathComponent("muestra.\($0)") },
                                            en: chat)
        XCTAssertEqual(hechos.count, palabras.count)
        // PDFKit lee la palabra de la muestra (si no, el fallo es de PDFKit,
        // no de buscar).
        let delPdf = LectorTextoDocumentos.leer(muestras.appendingPathComponent("muestra.pdf"))
        XCTAssertTrue(delPdf?.lowercased().contains("girasolpdf") == true,
                      "PDFKit no lee la muestra: \(delPdf.map { String($0.prefix(80)) } ?? "nil")")
        try await leerTextosDeDocumentos(almacen.nucleo)
        // Lo que quedo apuntado del PDF adjuntado (el texto de su cache).
        XCTAssertEqual(try almacen.nucleo.documentosSinTexto(cuantos: 8).pdfs.count, 0, "queda un PDF sin leer")

        let modelo = ModeloBuscar(almacen: almacen)
        for (ext, palabra) in palabras.sorted(by: { $0.key < $1.key }) {
            await modelo.buscarAhora(palabra)
            let r = modelo.resultados.first { $0.clase == .fichero }
            XCTAssertEqual(r?.titulo, "muestra.\(ext)", "no se encuentra «\(palabra)» dentro del .\(ext)")
            XCTAssertEqual(r?.chat, chat)
        }
        // Caso negativo: lo que no pone en ningun sitio.
        await modelo.buscarAhora("girasolinexistente")
        XCTAssertFalse(modelo.resultados.contains { $0.clase == .fichero })
    }

    // MARK: Ficheros hechos en el aparato

    /// **Lo que hace el propio iPad** (un PDF dibujado, fotos de la camara en
    /// HEIC/JPEG, audio grabado, un video) tambien entra y se abre.
    func testLosFicherosHechosEnElAparatoSeAbren() async throws {
        let raiz = try carpetaTemporalFormatos("hechos")
        defer { try? FileManager.default.removeItem(at: raiz) }
        let almacen = try Almacen(raiz: raiz.appendingPathComponent("datos"), nombreDelAparato: "iPad de prueba")
        await almacen.crearChat(nombre: "Hechos aqui")
        let chat = try XCTUnwrap(almacen.chats.first { $0.nombre == "Hechos aqui" }).id
        var ficheros: [URL] = []

        // Un PDF de tres hojas con texto.
        let pdf = raiz.appendingPathComponent("informe.pdf")
        let a4 = CGRect(x: 0, y: 0, width: 595, height: 842)
        try UIGraphicsPDFRenderer(bounds: a4).writePDF(to: pdf) { c in
            for i in 1...3 {
                c.beginPage()
                ("Hoja \(i) del informe girasolrender" as NSString).draw(
                    at: CGPoint(x: 72, y: 72), withAttributes: [.font: UIFont.systemFont(ofSize: 18)])
            }
        }
        ficheros.append(pdf)

        // Fotos: PNG y JPEG siempre; HEIC si este aparato sabe escribirlo.
        let foto = try XCTUnwrap(imagenDePrueba())
        for (nombre, tipo) in [("foto.png", UTType.png), ("foto.jpg", UTType.jpeg)] {
            let u = raiz.appendingPathComponent(nombre)
            XCTAssertTrue(escribirImagen(foto, tipo: tipo, en: u), nombre)
            ficheros.append(u)
        }
        let heic = raiz.appendingPathComponent("camara.heic")
        let hayHeic = escribirImagen(foto, tipo: .heic, en: heic)
        if hayHeic { ficheros.append(heic) }

        // Audio: PCM en WAV y AAC en M4A (como la grabadora).
        let wav = raiz.appendingPathComponent("tono.wav")
        try escribirAudio(wav, ajustes: [AVFormatIDKey: kAudioFormatLinearPCM, AVSampleRateKey: 22_050,
                                         AVNumberOfChannelsKey: 1, AVLinearPCMBitDepthKey: 16,
                                         AVLinearPCMIsFloatKey: false])
        ficheros.append(wav)
        let m4a = raiz.appendingPathComponent("tono.m4a")
        try escribirAudio(m4a, ajustes: [AVFormatIDKey: kAudioFormatMPEG4AAC, AVSampleRateKey: 22_050,
                                         AVNumberOfChannelsKey: 1, AVEncoderBitRateKey: 32_000])
        ficheros.append(m4a)

        // Un video, si este aparato codifica H.264.
        let mp4 = raiz.appendingPathComponent("clip.mp4")
        let hayVideo = await escribirVideo(mp4)
        if hayVideo { ficheros.append(mp4) }

        let hechos = await almacen.adjuntar(urls: ficheros, en: chat)
        XCTAssertNil(almacen.error)
        XCTAssertEqual(hechos.count, ficheros.count)
        if hayHeic {
            // La HEIC entra como foto (en PNG), con su burbuja.
            let m = hechos.first { $0.nombre.hasPrefix("camara") }
            XCTAssertEqual(m?.clase, "IMAGEN")
            XCTAssertEqual(m?.nombre, "camara.png")
        }
        for (m, origen) in zip(hechos, ficheros) {
            let ext = origen.pathExtension
            let rutaDelMensaje = try XCTUnwrap(m.ruta)
            let urlResuelta = await almacen.url(deRuta: rutaDelMensaje, en: chat)
            let url = try XCTUnwrap(urlResuelta)
            try await abrirComoLaApp(ext == "pdf" ? "pdf-hecho" : ext, url: url, mensaje: m, chat: chat,
                                     almacen: almacen, hecho: true)
        }
        // Y el PDF dibujado se busca por dentro.
        try await leerTextosDeDocumentos(almacen.nucleo)
        let modelo = ModeloBuscar(almacen: almacen)
        await modelo.buscarAhora("girasolrender")
        XCTAssertEqual(modelo.resultados.first { $0.clase == .fichero }?.titulo, "informe.pdf")
    }

    /// Lo hecho aqui: lo mismo que las muestras, con lo que cambia.
    private func abrirComoLaApp(_ ext: String, url: URL, mensaje m: MensajeChat, chat: String,
                                almacen: Almacen, hecho: Bool) async throws {
        if ext == "pdf-hecho" {
            let doc = try XCTUnwrap(ControladorLectorIPad.documento(url: url))
            XCTAssertEqual(doc.pageCount, 3)
            XCTAssertTrue(LectorTextoDocumentos.leer(url)?.contains("girasolrender") ?? false)
            return
        }
        try await abrirComoLaApp(ext, url: url, mensaje: m, chat: chat, almacen: almacen)
    }

    // MARK: Proyectos de PixPin

    /// **Un `.pixpin` de antes entra en la lista de proyectos** (como al
    /// abrirlo desde Archivos) y un proyecto sale como `.pindesk` («Editable»
    /// de Compartir) y vuelve a entrar como nuevo.
    func testUnProyectoPixpinEntraEnLaListaYSaleOtraVez() async throws {
        let muestras = try carpetaDeMuestras()
        let raiz = try carpetaTemporalFormatos("pixpin")
        defer { try? FileManager.default.removeItem(at: raiz) }
        let almacen = try Almacen(raiz: raiz.appendingPathComponent("datos"), nombreDelAparato: "iPad de prueba")
        let nucleo = almacen.nucleo
        let paquete = muestras.appendingPathComponent("muestra.pixpin")

        XCTAssertNil(try nucleo.proyectoQueYaEsta(ruta: paquete.path), "es nuevo")
        let ficha = try nucleo.importarProyecto(ruta: paquete.path, comoNuevo: false)
        XCTAssertEqual(ficha.nombre, "Proyecto de muestra")
        await almacen.cargarChats()
        XCTAssertTrue(almacen.chats.contains { $0.id == ficha.id })
        await almacen.abrir(chat: ficha.id)
        let mensajes = almacen.mensajes[ficha.id] ?? []
        XCTAssertTrue(mensajes.contains { $0.clase == "NOTA" && $0.texto.contains("girasolproyecto") })
        XCTAssertTrue(mensajes.contains { $0.clase == "DIBUJO" })
        // Otra vez: ya esta (se preguntaria «Actualizar» o «Crear como nuevo»).
        XCTAssertEqual(try nucleo.proyectoQueYaEsta(ruta: paquete.path), "Proyecto de muestra")

        // Sale como `.pindesk` y vuelve a entrar como nuevo.
        _ = await almacen.escribir(nota: "Otra nota antes de exportar", en: ficha.id)
        await almacen.cargarChats()
        let actual = try XCTUnwrap(almacen.chats.first { $0.id == ficha.id })
        let p = await PrepararCompartir.deProyectos([actual], almacen: almacen)
        XCTAssertTrue(p.compartible().formatos.contains { $0.id == IdFormato.editable })
        let salida = raiz.appendingPathComponent("salida", isDirectory: true)
        let exportado = try await p.generar(IdFormato.editable, claves: [], en: salida)
        XCTAssertEqual(exportado.map(\.pathExtension), ["pindesk"])
        let antes = almacen.chats.count
        let copia = try nucleo.importarProyecto(ruta: exportado[0].path, comoNuevo: true)
        XCTAssertNotEqual(copia.id, ficha.id)
        await almacen.cargarChats()
        XCTAssertEqual(almacen.chats.count, antes + 1)
        await almacen.abrir(chat: copia.id)
        XCTAssertTrue(almacen.mensajes[copia.id]?.contains { $0.texto == "Otra nota antes de exportar" } ?? false)

        // Caso negativo: lo que no es un proyecto no entra.
        let falso = raiz.appendingPathComponent("falso.pixpin")
        try Data("no soy un zip".utf8).write(to: falso)
        XCTAssertThrowsError(try nucleo.importarProyecto(ruta: falso.path, comoNuevo: true))
    }

    // MARK: Funciones variadas

    /// **Un dia de uso**: chat nuevo, mensajes, una nota con formato que se
    /// edita, una tarea con fecha que se marca, un lienzo con trazos que se
    /// guarda y se reabre, el timeline, una leccion, una carpeta de paginas
    /// (y su PDF), buscar en todos los chats, compartir y borrar un chat.
    func testUnDiaDeUsoConLasFuncionesDeSiempre() async throws {
        let raiz = try carpetaTemporalFormatos("funciones")
        defer { try? FileManager.default.removeItem(at: raiz) }
        let almacen = try Almacen(raiz: raiz.appendingPathComponent("datos"), nombreDelAparato: "iPad de prueba")
        let nucleo = almacen.nucleo

        // Chats y mensajes.
        await almacen.crearChat(nombre: "Reforma cocina")
        await almacen.crearChat(nombre: "Física")
        let cocina = try XCTUnwrap(almacen.chats.first { $0.nombre == "Reforma cocina" }).id
        let fisica = try XCTUnwrap(almacen.chats.first { $0.nombre == "Física" }).id
        await almacen.abrir(chat: cocina)
        let hola = await almacen.escribir(nota: "Hola, empezamos la obra el lunes girasolnota", en: cocina)
        XCTAssertNotNil(hola)
        _ = await almacen.escribir(nota: "Comprar azulejos girasolnota", en: fisica)
        let vacio = await almacen.escribir(nota: "   ", en: cocina)
        XCTAssertNil(vacio, "un mensaje vacio no se manda")
        await almacen.cargarChats()
        XCTAssertTrue(almacen.chats.first { $0.id == cocina }?.resumen.contains("girasolnota") ?? false)

        // Una nota con formato (los botones del editor) y editada despues.
        let (conNegrita, _) = EstiloDeNotaIPad.marcar("Lista de la compra", elegido: NSRange(location: 6, length: 2),
                                                      marca: .negrita)
        let (conLista, _) = EstiloDeNotaIPad.marcar(conNegrita + "\nyeso", elegido: NSRange(location: conNegrita.count + 2, length: 0),
                                                    marca: .lista)
        XCTAssertEqual(conLista, "Lista **de** la compra\n- yeso")
        let notaEscrita = await almacen.escribir(nota: conLista, en: cocina)
        let nota = try XCTUnwrap(notaEscrita)
        XCTAssertEqual(nota.clase, "NOTA")
        let editada = try nucleo.editarNota(chat: cocina, mensaje: nota.id, texto: conLista + "\n- cemento *gris*")
        almacen.sustituir(editada, en: cocina)
        XCTAssertEqual(almacen.mensajes[cocina]?.first { $0.id == nota.id }?.texto, "Lista **de** la compra\n- yeso\n- cemento *gris*")

        // Una tarea con fecha, marcada hecha.
        let tareas = ModeloTareas(nucleo: nucleo)
        await tareas.cargar()
        await tareas.apuntar("Llamar al fontanero 🔼 #casa")
        let inbox = try XCTUnwrap(tareas.listas.first)
        let tarea = TareaConLista(lista: inbox, tarea: try XCTUnwrap(inbox.tareas.first))
        let manana = Date().addingTimeInterval(86_400)
        await tareas.recordar(tarea, en: manana)
        XCTAssertNotNil(tareas.listas.first?.tareas.first?.recuerda, "la tarea tiene su fecha")
        let conFecha = TareaConLista(lista: try XCTUnwrap(tareas.listas.first), tarea: try XCTUnwrap(tareas.listas.first?.tareas.first))
        await tareas.marcar(conFecha, hecha: true)
        XCTAssertEqual(tareas.hechas.count, 1)
        XCTAssertNil(tareas.error)

        // Un lienzo con trazos, guardado y reabierto.
        let lienzoCreado = await almacen.crearLienzo(en: cocina)
        let lienzo = try XCTUnwrap(lienzoCreado)
        XCTAssertEqual(lienzo.clase, "DIBUJO")
        let referencia = try XCTUnwrap(lienzo.referencia)
        let ed = try nucleo.editarLienzo(chat: cocina, dibujo: referencia)
        trazoFormatos(ed, x: 0, y: 0)
        trazoFormatos(ed, x: 0, y: 80)
        XCTAssertTrue(try ed.guardar())
        XCTAssertEqual(try nucleo.abrirLienzo(chat: cocina, dibujo: referencia).cuantosElementos(), 2)
        let dibujo = await almacen.dibujo(referencia, en: cocina)
        let leido = try XCTUnwrap(dibujo).lienzo
        XCTAssertNotNil(MapaLienzo.imagen(leido, ancho: 200, alto: 140, margen: 8) { _ in nil }, "su miniatura")

        // Una foto en el chat, para la carpeta.
        let fotoURL = raiz.appendingPathComponent("azulejo.png")
        XCTAssertTrue(escribirImagen(try XCTUnwrap(imagenDePrueba()), tipo: .png, en: fotoURL))
        let fotos = await almacen.adjuntar(urls: [fotoURL], en: cocina)
        let foto = try XCTUnwrap(fotos.first)

        // Una carpeta de paginas con el lienzo y la foto, y su PDF.
        XCTAssertTrue(nucleo.sePuedeAnadirACarpeta(chat: cocina, id: lienzo.id))
        let carpetaCreada = await AccionesCarpeta.crear(en: cocina, con: lienzo, almacen: almacen)
        let carpeta = try XCTUnwrap(carpetaCreada)
        XCTAssertTrue(CarpetasDelChat.esCarpeta(carpeta))
        let anadida = try XCTUnwrap(try nucleo.anadirACarpeta(chat: cocina, carpeta: carpeta.id, pagina: foto.id))
        XCTAssertFalse(anadida.yaEstaba)
        let carpetaLeida = await CarpetasDelChat.leer(carpeta.id, chat: cocina, almacen: almacen)
        let leida = try XCTUnwrap(carpetaLeida)
        XCTAssertEqual(leida.paginas.count, 2)
        let pdfExportado = await PdfDeCarpeta.exportar(leida, chat: cocina, almacen: almacen)
        let pdfCarpeta = try XCTUnwrap(pdfExportado)
        XCTAssertGreaterThanOrEqual(PDFDocument(url: pdfCarpeta)?.pageCount ?? 0, 2)

        // El timeline.
        let timeline = ModeloTimeline(nucleo: nucleo)
        await timeline.recargar()
        timeline.texto = "Llegaron los azulejos\nfaltan dos cajas"
        let apuntado = await timeline.enviar()
        XCTAssertTrue(apuntado)
        XCTAssertEqual(timeline.momentos.last?.titulo, "Llegaron los azulejos")

        // Una leccion aprendida.
        let lecciones = ModeloLecciones(nucleo: nucleo)
        await lecciones.recargar()
        var borrador = BorradorLeccion()
        borrador.titulo = "Pedir los azulejos con margen"
        borrador.quePaso = "Faltaron dos cajas"
        let ficha = await lecciones.guardar(borrador.editada)
        XCTAssertNotNil(ficha)
        await lecciones.recargar()
        XCTAssertEqual(lecciones.lecciones.first?.titulo, "Pedir los azulejos con margen")

        // Buscar en todos los chats (la lupa) y en todo.
        let buscador = nucleo.buscadorEnChats()
        let encontrado = buscador.buscar(aguja: "girasolnota", tope: 20)
        XCTAssertEqual(encontrado.total, 2, "un mensaje en cada chat")
        XCTAssertEqual(Set(encontrado.mensajes.map(\.chat)), [cocina, fisica])
        let todo = ModeloBuscar(almacen: almacen)
        await todo.buscarAhora("azulejos")
        XCTAssertTrue(todo.resultados.contains { $0.clase == .momento }, "el momento del timeline")
        XCTAssertTrue(todo.resultados.contains { $0.clase == .mensaje }, "el mensaje del chat")
        await todo.buscarAhora("fontanero")
        XCTAssertTrue(todo.resultados.contains { $0.clase == .tarea })

        // Compartir unos mensajes: pagina web, PDF y, la nota sola, texto.
        await almacen.abrir(chat: cocina)
        let elegidos = (almacen.mensajes[cocina] ?? []).filter { [nota.id, lienzo.id, foto.id].contains($0.id) }
        XCTAssertEqual(elegidos.count, 3)
        let p = await PrepararCompartir.deMensajes(chat: cocina, titulo: "Reforma cocina", elegidos, almacen: almacen)
        let c = p.compartible()
        XCTAssertTrue(c.formatos.contains { $0.id == IdFormato.web })
        XCTAssertTrue(c.formatos.contains { $0.id == IdFormato.pdf })
        let salida = raiz.appendingPathComponent("compartido", isDirectory: true)
        let claves = c.paginas.map(\.clave)
        let web = try await p.generar(IdFormato.web, claves: claves, en: salida)
        XCTAssertTrue(try String(contentsOf: web[0], encoding: .utf8).contains("svg"))
        let pdf = try await p.generar(IdFormato.pdf, claves: claves, en: salida)
        XCTAssertGreaterThanOrEqual(PDFDocument(url: pdf[0])?.pageCount ?? 0, 3)
        let sola = await PrepararCompartir.deMensajes(chat: cocina, titulo: "Reforma cocina", [editada], almacen: almacen)
        let texto = try await sola.generar(IdFormato.texto, claves: [], en: salida)
        XCTAssertTrue(try String(contentsOf: texto[0], encoding: .utf8).contains("cemento"))

        // Una nota de voz sola sale tambien en Markdown y en Word.
        let wav = raiz.appendingPathComponent("aviso.wav")
        try escribirAudio(wav, ajustes: [AVFormatIDKey: kAudioFormatLinearPCM, AVSampleRateKey: 22_050,
                                         AVNumberOfChannelsKey: 1, AVLinearPCMBitDepthKey: 16,
                                         AVLinearPCMIsFloatKey: false])
        let voces = await almacen.adjuntar(urls: [wav], en: cocina)
        let voz = try XCTUnwrap(voces.first)
        XCTAssertEqual(voz.clase, "VOZ")
        let deVoz = await PrepararCompartir.deMensajes(chat: cocina, titulo: "Reforma cocina", [voz], almacen: almacen)
        XCTAssertTrue(deVoz.compartible().formatos.contains { $0.id == IdFormato.md })
        let md = try await deVoz.generar(IdFormato.md, claves: [], en: salida)
        XCTAssertEqual(md.first?.pathExtension, "md")

        // Borrar un mensaje y un chat (a la papelera).
        let quitados = await almacen.borrar(mensajes: [hola?.id ?? ""], en: cocina)
        XCTAssertEqual(quitados, 1)
        await almacen.borrarProyecto(fisica)
        XCTAssertFalse(almacen.chats.contains { $0.id == fisica })
        XCTAssertNil(almacen.error)
    }
}
