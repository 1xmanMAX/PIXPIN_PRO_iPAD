// **En que unidad se leen las medidas** de los planos y del 3D: metros de
// fabrica, y tambien centimetros, milimetros, pulgadas, pies, y pies y
// pulgadas. Se elige midiendo (el menu de la pastilla de abajo) o en Ajustes.
//
// Un plano dice sus unidades (`$INSUNITS`), pero muchos lo dicen mal (la
// plantilla en milimetros y dibujado en metros): el nucleo corrige las que
// no pueden ser (`unidades_creibles`) y, si fallara, en el mismo menu se puede
// decir en que esta dibujado este plano, y se recuerda para el.

import PixPinCore
import SwiftUI

enum UnidadDeMedida: String, CaseIterable, Identifiable, Sendable {
    case metros = "m", centimetros = "cm", milimetros = "mm", pulgadas = "in", pies = "ft", piesYPulgadas = "ft-in"

    var id: String { rawValue }

    var nombre: String {
        switch self {
        case .metros: "Metros (m)"
        case .centimetros: "Centímetros (cm)"
        case .milimetros: "Milímetros (mm)"
        case .pulgadas: "Pulgadas (in)"
        case .pies: "Pies (ft)"
        case .piesYPulgadas: "Pies y pulgadas (ft-in)"
        }
    }

    /// Lo que se lee en el boton de la pastilla.
    var corto: String { self == .piesYPulgadas ? "ft-in" : rawValue }

    /// Los milimetros de una.
    var milimetros: Double {
        switch self {
        case .metros: 1000
        case .centimetros: 10
        case .milimetros: 1
        case .pulgadas: 25.4
        case .pies, .piesYPulgadas: 304.8
        }
    }

    /// `mm` milimetros, escritos en esta unidad.
    func texto(mm: Double) -> String {
        if self == .piesYPulgadas { return Self.piesYPulgadas(mm: mm) }
        return "\(Self.numero(mm / milimetros)) \(rawValue)"
    }

    /// Siempre con dos decimales, y un punto delante de ellos.
    static func numero(_ d: Double) -> String { String(format: "%.2f", d) }

    /// La que dice `$INSUNITS` con ese numero (pies y pulgadas: pies).
    var insunits: UInt32 {
        switch self {
        case .metros: 6
        case .centimetros: 5
        case .milimetros: 4
        case .pulgadas: 1
        case .pies, .piesYPulgadas: 2
        }
    }

    /// Como se escribe en Norteamerica: `12'-3 1/2"`, al dieciseisavo.
    static func piesYPulgadas(mm: Double) -> String {
        let total = Int((abs(mm) / 25.4 * 16).rounded())
        let pies = total / 192, resto = total % 192
        let enteras = resto / 16
        var num = resto % 16, den = 16
        while num > 0, num % 2 == 0 { num /= 2; den /= 2 }
        let fraccion = num == 0 ? "" : (enteras > 0 ? " " : "") + "\(num)/\(den)"
        let pulgadas = (enteras > 0 || num == 0 ? "\(enteras)" : "") + fraccion + "\""
        let signo = mm < 0 && total > 0 ? "-" : ""
        return signo + (pies > 0 ? "\(pies)'-" : "") + pulgadas
    }
}

/// De unidades del dibujo al texto que se lee. Un plano que no dice en que
/// esta dibujado da el numero solo: inventarse la unidad seria mentir.
struct ConversorDeMedida: Equatable, Sendable {
    /// Milimetros por unidad del dibujo; nil, no se sabe.
    var mmPorUnidad: Double?
    var unidad: UnidadDeMedida = .metros

    func texto(_ d: Double) -> String {
        guard let mm = mmPorUnidad else { return UnidadDeMedida.numero(d) }
        return unidad.texto(mm: d * mm)
    }
}

/// Lo elegido: la unidad en que se lee todo y, por plano, en que esta
/// dibujado cuando se corrigio.
@MainActor
final class MedidasDePlanos: ObservableObject {
    static let compartidas = MedidasDePlanos()
    static let clave = "planos.unidadDeMedida"
    private static let clavePlanos = "planos.dibujadosEn"
    private let cajon: UserDefaults

    @Published var unidad: UnidadDeMedida {
        didSet { cajon.set(unidad.rawValue, forKey: Self.clave) }
    }
    @Published private(set) var dibujados: [String: String]

    init(cajon: UserDefaults = .standard) {
        self.cajon = cajon
        unidad = cajon.string(forKey: Self.clave).flatMap(UnidadDeMedida.init(rawValue:)) ?? .metros
        dibujados = cajon.dictionary(forKey: Self.clavePlanos) as? [String: String] ?? [:]
    }

    /// Por el nombre del fichero: la carpeta de la app cambia de ruta con
    /// cada instalacion.
    private func clave(_ ruta: String) -> String { (ruta as NSString).lastPathComponent }

    /// En que se dijo que esta dibujado el plano, si se corrigio.
    func dibujado(_ ruta: String) -> UnidadDeMedida? { dibujados[clave(ruta)].flatMap(UnidadDeMedida.init(rawValue:)) }

    func ponerDibujado(_ u: UnidadDeMedida?, ruta: String) {
        dibujados[clave(ruta)] = u?.rawValue
        cajon.set(dibujados, forKey: Self.clavePlanos)
    }

    func conversor(ruta: String, unidades: UInt32) -> ConversorDeMedida {
        ConversorDeMedida(mmPorUnidad: dibujado(ruta)?.milimetros ?? CuentasLamina.mmPorUnidad(unidades), unidad: unidad)
    }
}

/// **El menu de la unidad**, en la pastilla de medir: en que se lee y, en un
/// plano, en que esta dibujado.
struct MenuDeUnidad: View {
    @ObservedObject var medidas: MedidasDePlanos = .compartidas
    /// El plano y lo que dice de si mismo (nil: el 3D, siempre en metros).
    var plano: (ruta: String, unidades: UInt32)?

    var body: some View {
        Menu {
            Picker("Leer las medidas en", selection: $medidas.unidad) {
                ForEach(UnidadDeMedida.allCases) { u in Text(u.nombre).tag(u) }
            }
            .pickerStyle(.inline)
            if let plano {
                let dicho = CuentasLamina.unidad(plano.unidades)
                Picker(selection: Binding(get: { medidas.dibujado(plano.ruta) },
                                          set: { medidas.ponerDibujado($0, ruta: plano.ruta) })) {
                    Text(dicho.isEmpty ? "Automático" : "Automático (\(dicho))").tag(UnidadDeMedida?.none)
                    ForEach([UnidadDeMedida.metros, .centimetros, .milimetros, .pulgadas, .pies]) { u in
                        Text(u.nombre).tag(UnidadDeMedida?.some(u))
                    }
                } label: { Label("El plano está dibujado en…", systemImage: "square.grid.3x3") }
                .pickerStyle(.menu)
            }
        } label: {
            HStack(spacing: 3) {
                Text(medidas.unidad.corto).font(.footnote.weight(.semibold))
                Image(systemName: "chevron.up.chevron.down").font(.system(size: 9, weight: .semibold))
            }
            .foregroundStyle(Color.primary)
            .padding(.horizontal, 10)
            .frame(height: 30)
            .background(Capsule().fill(Color.primary.opacity(0.1)))
            .frame(height: 44)
            .contentShape(Rectangle())
        }
        .accessibilityLabel("Unidad: \(medidas.unidad.nombre)")
    }
}
