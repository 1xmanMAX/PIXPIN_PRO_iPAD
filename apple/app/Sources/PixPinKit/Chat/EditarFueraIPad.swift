// **«Editar en…»** (Windows «Editar en Word…», Android 0.223, Mac 6da35fb):
// un Word, Excel, PowerPoint, OpenDocument, RTF, Markdown, texto, CSV o
// HTML del chat se abre en la app que lo edita; se mira cada 2 s y lo
// guardado pone la marca «editado» {app, fecha, veces} en su mensaje (la
// misma del movil, viaja) con «Actualizado desde Pages». La chapa
// «Editado · 10:32» sale en la burbuja. Las cuentas son del nucleo
// (`editar_fuera_*`, `se_edita_fuera`).
//
// En el iPad y el iPhone se ofrece con «Abrir en…» del sistema (Word,
// Pages, Numbers…). **Ojo**: iOS les da una copia (la carpeta de datos de
// PinDesk no esta en Archivos: `UIFileSharingEnabled` y
// `LSSupportsOpeningDocumentsInPlace` van a `false`), asi que lo que se
// guarde alli no vuelve solo; se vigila igual por si un dia se abre en su
// sitio. La chapa «Editado» si sale para lo editado en el Mac, Windows o
// Android, porque la marca viaja con el mensaje.

import PixPinCore
import SwiftUI
import UIKit

@MainActor
enum EditarFuera {
    private static var reloj: Timer?
    /// La hoja «Abrir en…» abierta (se suelta al cerrarla).
    private static var abierta: UIDocumentInteractionController?
    private static let delegado = Delegado()

    static func editar(_ m: MensajeChat, chat: String, almacen: Almacen) {
        guard let ruta = m.ruta else { return }
        Task {
            guard let url = await almacen.url(deRuta: ruta, en: chat),
                  FileManager.default.fileExists(atPath: url.path),
                  let vista = ArribaUIKit.controladorDeArriba()?.view else {
                CuadrosIPad.avisar(Lengua.t("chat-editar-fuera-no-se-puede"))
                return
            }
            let d = UIDocumentInteractionController(url: url)
            d.delegate = delegado
            delegado.alElegir = { app in
                // El nombre que ve el usuario («Pages»), no el identificador.
                let nombre = app.flatMap { $0.split(separator: ".").last.map(String.init)?.capitalized } ?? "otra app"
                try? almacen.nucleo.editarFueraApuntar(chat: chat, mensaje: m.id, ruta: url.path, app: nombre)
                vigilar(almacen)
            }
            abierta = d
            let r = CGRect(x: vista.bounds.midX, y: vista.bounds.midY, width: 1, height: 1)
            if !d.presentOpenInMenu(from: r, in: vista, animated: true) {
                abierta = nil
                CuadrosIPad.avisar(Lengua.t("chat-editar-fuera-no-se-puede"))
            }
        }
    }

    /// Mira lo abierto fuera mientras quede algo (tambien al abrir la app,
    /// si quedo apuntado de antes).
    static func vigilar(_ almacen: Almacen) {
        guard reloj == nil else { return }
        let r = Timer(timeInterval: 2, repeats: true) { _ in
            MainActor.assumeIsolated { mirar(almacen) }
        }
        RunLoop.main.add(r, forMode: .common)
        reloj = r
    }

    private static func mirar(_ almacen: Almacen) {
        let nucleo = almacen.nucleo
        Task {
            let (vueltas, quedan) = await Task.detached(priority: .utility) {
                (nucleo.editarFueraRevisar(), nucleo.editarFueraPendiente())
            }.value
            for v in vueltas {
                await almacen.abrir(chat: v.chat)
                CuadrosIPad.avisar(Lengua.t("chat-editado-actualizado", ["app": v.app]))
            }
            if !vueltas.isEmpty { NotificationCenter.default.post(name: .pixpinCambioLocal, object: nil) }
            if !quedan {
                reloj?.invalidate()
                reloj = nil
            }
        }
    }

    /// Que app se eligio en «Abrir en…».
    private final class Delegado: NSObject, UIDocumentInteractionControllerDelegate {
        var alElegir: ((String?) -> Void)?

        func documentInteractionController(_ c: UIDocumentInteractionController,
                                           willBeginSendingToApplication app: String?) {
            let f = alElegir
            MainActor.assumeIsolated { f?(app) }
        }

        func documentInteractionControllerDidDismissOpenInMenu(_ c: UIDocumentInteractionController) {}
    }
}

/// La chapa «Editado · 10:32» de un mensaje editado en otra app (tambien la
/// que llega del movil).
struct ChapaEditado: View {
    let editado: EditadoFuera
    @Environment(\.escalaChat) private var escala

    var body: some View {
        let cuando = Date(timeIntervalSince1970: TimeInterval(editado.fecha) / 1000)
        Label(Lengua.t("chat-editado", ["cuando": cuando.formatted(date: .omitted, time: .shortened)]),
              systemImage: "pencil.and.outline")
            .font(.system(size: 11 * escala))
            .help(editado.app)
            .accessibilityHint(editado.app)
    }
}
