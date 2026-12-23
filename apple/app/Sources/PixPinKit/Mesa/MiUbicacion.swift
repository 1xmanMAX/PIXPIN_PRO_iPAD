// «Usar mi ubicación» en una celda de Lugar (Windows 045e1991), con
// CoreLocation: el Mac pide permiso la primera vez y da un solo punto.

import CoreLocation
import Foundation

@MainActor
final class MiUbicacion: NSObject, CLLocationManagerDelegate {
    static let compartida = MiUbicacion()

    private let gestor = CLLocationManager()
    private var esperando: [(CLLocationCoordinate2D?) -> Void] = []
    private var reloj: Timer?

    override init() {
        super.init()
        gestor.delegate = self
        gestor.desiredAccuracy = kCLLocationAccuracyHundredMeters
    }

    /// Un punto, o nada si no hay permiso o no llega en 20 s (como Windows).
    func pedir(_ listo: @escaping (CLLocationCoordinate2D?) -> Void) {
        esperando.append(listo)
        guard esperando.count == 1 else { return }
        reloj = Timer.scheduledTimer(withTimeInterval: 20, repeats: false) { [weak self] _ in
            MainActor.assumeIsolated { self?.acabar(nil) }
        }
        switch gestor.authorizationStatus {
        case .notDetermined: gestor.requestWhenInUseAuthorization()
        case .denied, .restricted: acabar(nil)
        default: gestor.requestLocation()
        }
    }

    private func acabar(_ c: CLLocationCoordinate2D?) {
        reloj?.invalidate()
        reloj = nil
        let l = esperando
        esperando = []
        l.forEach { $0(c) }
    }

    nonisolated func locationManagerDidChangeAuthorization(_ m: CLLocationManager) {
        let estado = m.authorizationStatus
        Task { @MainActor in
            guard !self.esperando.isEmpty else { return }
            switch estado {
            case .notDetermined: break
            case .denied, .restricted: self.acabar(nil)
            default: self.gestor.requestLocation()
            }
        }
    }

    nonisolated func locationManager(_ m: CLLocationManager, didUpdateLocations l: [CLLocation]) {
        let c = l.last?.coordinate
        Task { @MainActor in self.acabar(c) }
    }

    nonisolated func locationManager(_ m: CLLocationManager, didFailWithError e: Error) {
        Task { @MainActor in self.acabar(nil) }
    }
}
