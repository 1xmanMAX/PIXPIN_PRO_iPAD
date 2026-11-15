// **El informe de fallos** (Windows a135322f, Android 0.215–0.216, Mac
// 242219d): si la vez anterior PinDesk se cerro inesperadamente (un panico
// del nucleo o un cierre sin traza), al abrir sale «PinDesk se cerró
// inesperadamente» con lo primero del informe, «Copiar» (el informe entero,
// para mandarlo) y «Descartar». Visto una vez deja de estar pendiente. Las
// cuentas son del nucleo (`informe_al_arrancar`, `informe_al_salir`…).
//
// En iOS no hay «Salir»: el sistema cierra la app en el fondo sin avisar.
// Asi que irse al fondo cuenta como salir bien (se quita la marca) y volver
// al frente como arrancar (se vuelve a poner y se mira si hay informe).

import PixPinCore
import UIKit

@MainActor
enum InformeDeFallo {
    private static var vigilando = false

    /// Al arrancar (y al volver al frente).
    static func alArrancar() {
        if !vigilando {
            vigilando = true
            let centro = NotificationCenter.default
            centro.addObserver(forName: UIApplication.didEnterBackgroundNotification, object: nil, queue: .main) { _ in
                informeAlSalir()
            }
            centro.addObserver(forName: UIApplication.willEnterForegroundNotification, object: nil, queue: .main) { _ in
                MainActor.assumeIsolated { InformeDeFallo.mirar() }
            }
        }
        mirar()
    }

    private static func mirar() {
        let version = Bundle.main.object(forInfoDictionaryKey: "CFBundleShortVersionString") as? String ?? "0"
        let datos = carpetaDeDatos().path
        Task.detached(priority: .utility) {
            guard let informe = informeAlArrancar(datos: datos, version: version) else { return }
            let resumen = informeResumen(informe: informe)
            await MainActor.run { ensenar(informe, resumen: resumen) }
        }
    }

    /// La alerta, cuando ya hay pantalla (al arrancar puede no haberla aun).
    private static func ensenar(_ informe: String, resumen: String, intentos: Int = 0) {
        guard let arriba = CuadrosIPad.arriba(), !(arriba is UIAlertController) else {
            if intentos < 20 {
                DispatchQueue.main.asyncAfter(deadline: .now() + 0.5) {
                    ensenar(informe, resumen: resumen, intentos: intentos + 1)
                }
            }
            return
        }
        let a = UIAlertController(title: Lengua.t("fallo-titulo"),
                                  message: "\(Lengua.t("fallo-mensaje"))\n\n\(resumen)", preferredStyle: .alert)
        a.addAction(UIAlertAction(title: Lengua.t("fallo-copiar"), style: .default) { _ in
            UIPasteboard.general.string = informe
            informeDescartar()
        })
        a.addAction(UIAlertAction(title: Lengua.t("fallo-descartar"), style: .cancel) { _ in
            informeDescartar()
        })
        arriba.present(a, animated: true)
    }
}
