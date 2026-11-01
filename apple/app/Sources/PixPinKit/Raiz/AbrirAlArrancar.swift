// **`-PixPinAbrir <fichero>` al arrancar**: mete ese fichero en el chat
// «Pruebas de formatos» y lo abre con su visor, como si el usuario lo hubiera
// abierto desde Archivos («Abrir en PixPin»): cada tipo a su sitio
// (`AbrirFicheroDeFuera`): una foto en su lienzo, un PDF o un Office en el
// lector, una hoja en la hoja de calculo, un plano en el visor de planos, un
// `.excalidraw` como lienzo, un `.pixpin` a la lista de proyectos...
//
// Lo usa `herramientas/app.sh capturas` para fotografiar cada formato
// abierto en el simulador (`dist/capturas/formato-<ext>.png`). La ruta puede
// ser absoluta o relativa a `Documents` de la app (donde el script deja las
// muestras con `xcrun simctl get_app_container`).
//
// Lo engancha `Navegacion.compartida` (junto a `-PixPinSeccion`), y espera
// al entorno con `Arranque.apuntar`.

import Foundation
import PixPinCore

@MainActor
enum AbrirAlArrancar {
    /// El nombre del chat donde entran los ficheros de prueba.
    static let nombreDelChat = "Pruebas de formatos"

    private static var hecho = false

    /// El fichero pedido con `-PixPinAbrir` (o `nil`): absoluto, o relativo
    /// a `Documents`.
    nonisolated static func pedido(_ valor: String?, documentos: URL? = nil) -> URL? {
        guard let bruto = valor?.trimmingCharacters(in: .whitespacesAndNewlines), !bruto.isEmpty else { return nil }
        if bruto.hasPrefix("file://"), let u = URL(string: bruto), u.isFileURL { return u.standardizedFileURL }
        if bruto.hasPrefix("/") { return URL(fileURLWithPath: bruto).standardizedFileURL }
        guard let base = documentos ?? FileManager.default.urls(for: .documentDirectory, in: .userDomainMask).first
        else { return nil }
        return base.appendingPathComponent(bruto).standardizedFileURL
    }

    /// Lo prepara si se pidio al arrancar (una vez por proceso).
    static func preparar() {
        guard !hecho, let url = pedido(UserDefaults.standard.string(forKey: "PixPinAbrir")) else { return }
        hecho = true
        Arranque.apuntar { entorno in
            guard let almacen = entorno.almacen else { return }
            _ = Task<Void, Never> {
                // Que la pantalla principal este puesta antes de cubrirla.
                try? await Task.sleep(for: .milliseconds(1200))
                await abrir(url, almacen: almacen)
            }
        }
    }

    /// Mete `url` en el chat de pruebas (lo crea si no esta), va a el y abre
    /// el fichero con su visor.
    static func abrir(_ url: URL, almacen: Almacen) async {
        guard FileManager.default.fileExists(atPath: url.path) else {
            CuadrosIPad.avisar("No está el fichero «\(url.lastPathComponent)» que se pidió abrir.")
            return
        }
        guard let chat = await chatDePruebas(almacen) else { return }
        let nav = Navegacion.compartida
        nav.irAlChat(chat)
        await almacen.abrir(chat: chat)
        // `AbrirFicheroDeFuera` solo borra lo de `Documents/Inbox`: la
        // muestra sigue ahi para la siguiente vez.
        await AbrirFicheroDeFuera.abrir(url, en: chat, almacen: almacen)
    }

    /// El id del chat «Pruebas de formatos» (nuevo si no esta).
    static func chatDePruebas(_ almacen: Almacen) async -> String? {
        await almacen.cargarChats()
        if let c = almacen.chats.first(where: { $0.nombre == nombreDelChat }) { return c.id }
        await almacen.crearChat(nombre: nombreDelChat)
        return almacen.chats.first(where: { $0.nombre == nombreDelChat })?.id
    }
}
