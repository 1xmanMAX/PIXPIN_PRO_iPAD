// **Las capturas de la guia** (`-PixPinGuia <que>`, `herramientas/app.sh guia`):
// deja puesto a la vista lo que solo sale con un gesto (el arco de la hora) o
// con datos (videos cortos, stickers), en un chat de ejemplo. Los ficheros son
// las muestras que el guion deja en `Documents`.

import PixPinCore
import SwiftUI
import UIKit

@MainActor
enum ParaLaGuia {
    static func preparar() {
        guard let que = UserDefaults.standard.string(forKey: "PixPinGuia"), !que.isEmpty else { return }
        Arranque.apuntar { entorno in
            guard let almacen = entorno.almacen else { return }
            _ = Task<Void, Never> {
                try? await Task.sleep(for: .milliseconds(1200))
                await poner(que, almacen: almacen)
            }
        }
    }

    private static func muestra(_ nombre: String) -> URL {
        let d = FileManager.default.urls(for: .documentDirectory, in: .userDomainMask)[0].appendingPathComponent(nombre)
        // Una copia: lo pendiente se lleva el fichero.
        let c = FileManager.default.temporaryDirectory.appendingPathComponent(UUID().uuidString + "-" + nombre)
        try? FileManager.default.copyItem(at: d, to: c)
        return c
    }

    private static func chatNuevo(_ nombre: String, _ almacen: Almacen) async -> String? {
        await almacen.cargarChats()
        if !almacen.chats.contains(where: { $0.nombre == nombre }) { await almacen.crearChat(nombre: nombre) }
        guard let id = almacen.chats.first(where: { $0.nombre == nombre })?.id else { return nil }
        Navegacion.compartida.irAlChat(id)
        await almacen.abrir(chat: id)
        return id
    }

    /// Un emoji sin fondo, que hace de recorte.
    private static func recorte(_ emoji: String) -> Data? {
        let f = UIGraphicsImageRendererFormat()
        f.opaque = false
        f.scale = 1
        return UIGraphicsImageRenderer(size: CGSize(width: 320, height: 320), format: f).image { _ in
            (emoji as NSString).draw(at: CGPoint(x: 20, y: 10), withAttributes: [.font: UIFont.systemFont(ofSize: 240)])
        }.pngData()
    }

    private static func picos() -> [Int32] {
        var v: [Int32] = []
        for i in 0 ..< 90 {
            let x = Double(i)
            let y: Double = sin(x / 3) * cos(x / 11)
            v.append(Int32(200 + 180 * y))
        }
        return v
    }

    /// Un chat para cada captura (y otro de noche), con nombre de obra.
    private static func nombre(_ que: String) -> String {
        let todos = ["avisos", "proximos", "hora", "hora-llamada", "arco", "arco-llamada", "pendientes", "video-corto", "video-corto-2",
                     "grabar-video", "stickers", "stickers-panel", "karaoke", "barra-letra", "llamada-texto", "llamada-video", "abiertos"]
        let obras = ["Casa Rosales", "Casa Ramos", "Edificio Sol", "Colegio Norte", "Puente Sur", "Almacén 3", "Casa Vega", "Residencial Lima",
                     "Oficina Centro", "Casa Prado", "Taller Este", "Parque Río", "Casa Luna", "Torre Mar", "Vía 12", "Planta Baja"]
        guard let i = todos.firstIndex(of: que) else { return que }
        return UITraitCollection.current.userInterfaceStyle == .dark ? obras[(i + 5) % obras.count] + " II" : obras[i]
    }

    private static func enviarLoPendiente(_ chat: String, _ almacen: Almacen) async {
        for p in PendientesDelChat.compartido.tomar(chat) { _ = await almacen.enviar(p, en: chat) }
    }

    private static func avisos(_ chat: String, _ almacen: Almacen) async {
        let todos: [(String, Double, ComoAvisa)] = [
            ("Llamar al ingeniero Ramos", 25, .llamada), ("Revisar el encofrado", 80, .notificacion),
            ("Enviar el presupuesto", 200, .notificacion), ("Recoger los planos", 26 * 60, .llamada),
        ]
        for (texto, minutos, forma) in todos {
            guard let m = await almacen.escribir(nota: texto, en: chat) else { continue }
            _ = await AvisosDelChat.poner(AvisoElegido(cuando: Date().addingTimeInterval(minutos * 60), forma: forma),
                                          a: m, chat: chat, almacen: almacen)
        }
    }

    private static func poner(_ que: String, almacen: Almacen) async {
        guard let chat = await chatNuevo(nombre(que), almacen) else { return }
        let pendientes = PendientesDelChat.compartido
        switch que {
        case "avisos":
            await avisos(chat, almacen)
        case "proximos":
            await avisos(chat, almacen)
            ProximosAvisos.abrir()
        case "hora", "hora-llamada":
            AvisosDelChat.pedir("Llamar al ingeniero Ramos", forma: que == "hora" ? .notificacion : .llamada) { _ in }
        case "arco", "arco-llamada":
            _ = await almacen.escribir(nota: "Mañana llega el acero a las ocho.", en: chat)
            arco(que == "arco" ? .en(.notificacion, 2) : .en(.llamada, 1))
        case "pendientes":
            pendientes.poner(muestra("muestra.m4a"), como: "voz.m4a", .voz, duracionMs: 8400, picos: picos(), en: chat)
            pendientes.poner(muestra("muestra.jpg"), como: "muestra.jpg", .archivo, en: chat)
            pendientes.poner(muestra("muestra.pdf"), como: "muestra.pdf", .archivo, en: chat)
            if let d = recorte("👷") { _ = pendientes.poner(datos: d, como: Stickers.nombre(d), .sticker, en: chat) }
        case "video-corto", "video-corto-2":
            for f in que == "video-corto" ? [FormaDeVideo.circulo, .cuadrado] : [.corazon, .hexagono] {
                pendientes.poner(muestra("muestra.mp4"), como: VideoCorto.nombre(f), .video, duracionMs: 2000, en: chat)
            }
            await enviarLoPendiente(chat, almacen)
        case "grabar-video":
            ArribaUIKit.presentar(estilo: .fullScreen) { cerrar in GrabarVideoCorto(alListo: { _, _, _ in }, cerrar: cerrar) }
        case "stickers", "stickers-panel":
            for e in que == "stickers" ? ["👷", "🏗️"] : ["👷", "🏗️", "🦺", "🚧", "📐", "🎉"] {
                if let d = recorte(e) { _ = pendientes.poner(datos: d, como: Stickers.nombre(d), .sticker, en: chat) }
            }
            await enviarLoPendiente(chat, almacen)
            if que == "stickers-panel" {
                let h = ArribaUIKit.presentar(estilo: .formSheet) { _ in PanelDeStickers(chat: chat, almacen: almacen) { _ in } }
                h?.sheetPresentationController?.detents = [.medium(), .large()]
            }
        case "karaoke":
            let u = muestra("muestra.m4a")
            ReproductorVoz.compartido.cargar(Pista(id: "guia", url: u, titulo: "Mi canción"), arrancar: false)
            let letra = "[0:00] La línea que ya se cantó\n\n[0:00] La línea que se canta ahora\n\n[0:40] La que viene después\n\n[0:50] Y otra más\n\n[1:00] Tocar una línea lleva la canción ahí"
            ArribaUIKit.presentar(estilo: .fullScreen) { cerrar in
                VistaKaraoke(id: "guia", letraEscrita: letra, tituloDeReserva: "Mi canción", url: u, tarjeta: TarjetaMusica(titulo: "Mi canción", artista: "Artista"),
                             cerrar: cerrar)
            }
        case "barra-letra", "ventanita-letra":
            ReproductorVoz.compartido.cargar(Pista(id: "guia", url: muestra("muestra.m4a"), titulo: "Mi canción"), arrancar: false)
            LetraEnVivo.compartida.ensenar("[0:00] La línea que se canta ahora\n\n[0:40] La que viene después")
            if que == "ventanita-letra" { VentanitaDeLetra.compartida.abrir() }
        case "llamada-texto", "llamada-video":
            let deVideo = que == "llamada-video"
            let audio = deVideo ? muestra("muestra.mp4") : muestra("muestra.m4a")
            var ruta = audio
            if deVideo {
                ruta = audio.deletingLastPathComponent().appendingPathComponent(VideoCorto.nombre(.corazon))
                try? FileManager.default.moveItem(at: audio, to: ruta)
            }
            Llamada.sonar(LlamadaSecreta(audio: ruta.path, nombre: "Llamar al ingeniero Ramos", chat: chat, mensaje: "guia",
                                         texto: "Acuérdate de preguntar por el acero de la zapata y de confirmar la hora del vaciado."),
                          nucleo: almacen.nucleo, detalle: "En Casa Rosales", contestada: true)
            if !deVideo {
                try? await Task.sleep(for: .seconds(1))
                Llamada.ensenarElTexto()
            }
        case "abiertos":
            for n in ["muestra.pdf", "muestra.dxf"] {
                await AbrirAlArrancar.abrir(FileManager.default.urls(for: .documentDirectory, in: .userDomainMask)[0].appendingPathComponent(n),
                                            almacen: almacen)
                try? await Task.sleep(for: .seconds(3))
                if n == "muestra.pdf" { Navegacion.compartida.esconderVisor() }
                try? await Task.sleep(for: .seconds(1))
            }
        default:
            break
        }
    }

    /// El arco como si el dedo estuviera en esa parada.
    private static func arco(_ dedo: ArcoDeAviso.Dedo) {
        guard let v = ArribaUIKit.controladorDeArriba()?.view.window else { return }
        let e = EstadoDelArco()
        e.paradas = ArcoDeAviso.paradas(ahora: Date())
        e.centro = CGPoint(x: v.bounds.width - 34, y: v.bounds.height - v.safeAreaInsets.bottom - 28)
        e.arribaSeguro = v.safeAreaInsets.top
        e.texto = "Llamar al ingeniero Ramos"
        e.dedo = dedo
        let h = UIHostingController(rootView: VistaDelArco(e: e).ignoresSafeArea())
        h.view.backgroundColor = .clear
        h.view.frame = v.bounds
        v.addSubview(h.view)
        sujeto = h
    }

    private static var sujeto: UIViewController?
}
