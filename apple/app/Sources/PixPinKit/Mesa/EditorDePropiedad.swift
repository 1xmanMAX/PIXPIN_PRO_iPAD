// **El valor de una propiedad** en el documento de la fila (Windows
// 72ef7c31, Mac a0b84d49), con el editor de su tipo: un interruptor, un menu
// de opciones, el calendario de iOS, las filas de otra base o una linea de
// texto. Lo calculado y las personas solo se ven.

import PixPinCore
import SwiftUI

/// La fecha que se elige en su hoja.
struct FechaElegida: Identifiable {
    let id: String
    let nombre: String
    let fecha: Date
    let conHora: Bool
    /// Vacia aun: no hay nada que borrar.
    let nueva: Bool

    /// Lo que la coleccion escribe y entiende: «2026-12-22» o con «10:30».
    private static func formato(conHora: Bool) -> DateFormatter {
        let f = DateFormatter()
        f.locale = Locale(identifier: "en_US_POSIX")
        f.calendar = Calendar(identifier: .gregorian)
        f.dateFormat = conHora ? "yyyy-MM-dd HH:mm" : "yyyy-MM-dd"
        return f
    }

    static func texto(_ fecha: Date, conHora: Bool) -> String { formato(conHora: conHora).string(from: fecha) }

    /// Nada si no es una sola fecha (un rango se escribe a mano).
    init?(_ p: PropiedadDeFilaMac) {
        id = p.prop
        nombre = p.nombre
        nueva = p.paraEditar.isEmpty
        if nueva {
            // Con la hora de ahora; si la propiedad no lleva hora, se la quita.
            fecha = Date()
            conHora = true
        } else if let d = Self.formato(conHora: true).date(from: p.paraEditar) {
            fecha = d
            conHora = true
        } else if let d = Self.formato(conHora: false).date(from: p.paraEditar) {
            fecha = d
            conHora = false
        } else {
            return nil
        }
    }

    /// Como se lee en el aparato.
    var legible: String { fecha.formatted(date: .abbreviated, time: conHora ? .shortened : .omitted) }
}

struct EditorDePropiedad<Texto: View>: View {
    let p: PropiedadDeFilaMac
    let soloLectura: Bool
    let ponerCasilla: (Bool) -> Void
    let ponerOpciones: ([String]) -> Void
    let elegirFecha: (FechaElegida) -> Void
    /// «Elegir del Inbox» y «Pegar un enlace» en una de archivos (Windows
    /// eb5e36ec, Mac c578d9cb y 10412260).
    let elegirDelInbox: () -> Void
    let elegirDeArchivos: () -> Void
    let pegarEnlace: () -> Void
    /// Pulsa el boton, si la propiedad es uno.
    let pulsar: () -> Void
    /// Elige las filas de la otra base, si la propiedad es una relacion.
    let elegirRelacion: () -> Void
    /// El lugar con el punto de donde se esta.
    let ponerLugar: (String) -> Void
    /// La linea de texto, que comparte el teclado y lo pendiente con la hoja.
    @ViewBuilder let texto: () -> Texto

    private var valor: some View {
        Text(p.texto.isEmpty ? Lengua.t("col-fmt-vacio") : p.texto)
            .foregroundStyle(p.texto.isEmpty ? Paleta.v2.gris : Paleta.v2.cuerpo)
            .multilineTextAlignment(.leading)
    }

    var body: some View {
        if p.tipo == "archivos", !soloLectura {
            Menu {
                AdjuntarEnLaCelda(elegir: elegirDelInbox, deArchivos: elegirDeArchivos, pegar: pegarEnlace)
            } label: { valor.frame(minHeight: 28) }
        } else if p.tipo == "boton", !soloLectura {
            BotonDeFila(texto: p.texto, pulsar: pulsar)
        } else if p.tipo == "relacion", !soloLectura {
            Button(action: elegirRelacion) { valor.frame(minHeight: 28) }.buttonStyle(.plain)
        } else if p.soloVer || soloLectura {
            valor.textSelection(.enabled)
        } else if let puesta = p.casilla {
            Toggle(p.nombre, isOn: Binding(get: { puesta }, set: { ponerCasilla($0) }))
                .labelsHidden()
        } else if !p.opciones.isEmpty {
            Menu {
                ForEach(p.opciones, id: \.id) { o in
                    let puesta = p.elegidas.contains(o.id)
                    Button { tocar(o.id, puesta) } label: {
                        if puesta { Label(o.nombre, systemImage: "checkmark") } else { Text(o.nombre) }
                    }
                }
            } label: { valor.frame(minHeight: 28) }
        } else if p.tipo == "fecha", let f = FechaElegida(p) {
            Button { elegirFecha(f) } label: {
                Text(f.nueva ? Lengua.t("col-fmt-vacio") : f.legible)
                    .foregroundStyle(f.nueva ? Paleta.v2.gris : Paleta.v2.cuerpo)
                    .frame(minHeight: 28)
            }
            .buttonStyle(.plain)
        } else if p.tipo == "lugar" {
            HStack(spacing: 6) {
                texto()
                BotonDeMapa(guardado: p.paraEditar, poner: ponerLugar)
            }
        } else {
            texto().keyboardType(teclado)
        }
    }

    /// Tocar la que esta puesta la quita.
    private func tocar(_ opcion: String, _ puesta: Bool) {
        if p.tipo == "multi" {
            ponerOpciones(puesta ? p.elegidas.filter { $0 != opcion } : p.elegidas + [opcion])
        } else {
            ponerOpciones(puesta ? [] : [opcion])
        }
    }

    private var teclado: UIKeyboardType {
        switch p.tipo {
        case "numero": .numbersAndPunctuation
        case "url": .URL
        case "correo": .emailAddress
        case "telefono": .phonePad
        default: .default
        }
    }
}

struct HojaFechaDePropiedad: View {
    let elegida: FechaElegida
    /// Lo elegido, escrito; vacio la borra.
    let poner: (String) -> Void
    @State private var fecha: Date
    @Environment(\.dismiss) private var cerrar

    init(elegida: FechaElegida, poner: @escaping (String) -> Void) {
        self.elegida = elegida
        self.poner = poner
        _fecha = State(initialValue: elegida.fecha)
    }

    var body: some View {
        NavigationStack {
            ScrollView {
                DatePicker(elegida.nombre, selection: $fecha,
                           displayedComponents: elegida.conHora ? [.date, .hourAndMinute] : [.date])
                    .datePickerStyle(.graphical)
                    .padding(.horizontal, 16)
                if !elegida.nueva {
                    Button(Lengua.t("col-win-borrar"), role: .destructive) { poner(""); cerrar() }
                        .padding(.vertical, 8)
                }
            }
            .navigationTitle(elegida.nombre)
            .navigationBarTitleDisplayMode(.inline)
            .toolbar {
                ToolbarItem(placement: .cancellationAction) { Button(Lengua.t("col-win-cancelar")) { cerrar() } }
                ToolbarItem(placement: .confirmationAction) {
                    Button(Lengua.t("col-aplicar")) {
                        poner(FechaElegida.texto(fecha, conHora: elegida.conHora))
                        cerrar()
                    }
                }
            }
        }
        .presentationDetents([.fraction(0.75), .large])
    }
}
