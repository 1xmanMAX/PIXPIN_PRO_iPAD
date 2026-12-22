// **Las acciones de una fila** al mantenerla pulsada, las mismas en todas las
// vistas: su historial, guardarla como plantilla y borrarla. Y lo que abren:
//
// - **El historial** (Windows 8a8834e0, Mac 537b1e48): sus cambios por dia,
//   del mas nuevo al mas viejo, con «Recuperar este valor» (una edicion
//   nueva, que tambien se apunta y se deshace).
// - **Las plantillas de fila** (Windows 5d86cbbe, Mac f30b381a): el «+» crea
//   con la de por defecto y, manteniendolo, con otra o en blanco; se
//   crean, editan y borran en el menu «Ver».

import PixPinCore
import SwiftUI

/// La fila cuyo historial se ve.
struct FilaElegida: Identifiable {
    let id: String
    let titulo: String
}

struct AccionesDeFila: View {
    let fila: String
    let titulo: String
    let m: ModeloMesa

    var body: some View {
        Button { m.historialDe = FilaElegida(id: fila, titulo: titulo) } label: {
            Label(Lengua.t("col-fila-historial"), systemImage: "clock.arrow.circlepath")
        }
        Button { m.plantillaDesdeFila(fila) } label: {
            Label(Lengua.t("col-plc-guardar-como"), systemImage: "square.on.square")
        }
        Button(role: .destructive) { m.borrar(fila) } label: { Label(Lengua.t("col-win-borrar"), systemImage: "trash") }
    }
}

/// «En blanco» y las plantillas de fila: con cual crear.
struct ElegirPlantilla: View {
    let pls: PlantillasDeFilaMac
    let crear: (_ plantilla: String?) -> Void

    var body: some View {
        opcion(Lengua.t("col-pla-en-blanco"), nil)
        ForEach(pls.plantillas, id: \.id) { p in opcion(p.nombre, p.id) }
    }

    @ViewBuilder
    private func opcion(_ nombre: String, _ id: String?) -> some View {
        Button { crear(id) } label: {
            if pls.defecto == id { Label(nombre, systemImage: "checkmark") } else { Text(nombre) }
        }
    }
}

/// «Plantillas de …», dentro del menu «Ver».
struct GestionarPlantillas: View {
    let pls: PlantillasDeFilaMac
    let t: TablaMac
    let m: ModeloMesa

    var body: some View {
        Menu {
            Button { m.nuevaPlantilla() } label: { Label(Lengua.t("col-pla-nueva"), systemImage: "plus") }
            ForEach(pls.plantillas, id: \.id) { p in
                Menu {
                    Button(Lengua.t("col-pla-editar")) { m.editarPlantilla(p.id, p.nombre) }
                    if pls.defecto == p.id {
                        Button(Lengua.t("col-pla-quitar-defecto")) { m.plantillaPorDefecto(nil) }
                    } else {
                        let vista = t.vistas.first { $0.id == t.vistaPuesta }?.nombre ?? ""
                        Button(Lengua.t("col-pla-marcar-defecto", ["d1": vista])) { m.plantillaPorDefecto(p.id) }
                    }
                    Button(Lengua.t("col-pla-duplicar")) { m.duplicarOBorrarPlantilla(p.id, borrar: false) }
                    Button(Lengua.t("col-pla-borrar"), role: .destructive) { m.duplicarOBorrarPlantilla(p.id, borrar: true) }
                } label: {
                    if pls.defecto == p.id { Label(p.nombre, systemImage: "checkmark") } else { Text(p.nombre) }
                }
            }
        } label: {
            Label(Lengua.t("col-pla-gestionar", ["d1": t.nombre]), systemImage: "doc.badge.plus")
        }
    }
}

struct HojaDeHistorial: View {
    let fila: FilaElegida
    let m: ModeloMesa
    @State private var dias: [DiaDeHistorialMac] = []
    @Environment(\.dismiss) private var cerrar

    var body: some View {
        NavigationStack {
            List {
                ForEach(dias, id: \.dia) { d in
                    Section(d.titulo ?? Self.fecha(d.dia)) {
                        ForEach(d.entradas, id: \.indice) { e in entrada(e) }
                    }
                }
            }
            .overlay {
                if dias.isEmpty {
                    Text(Lengua.t("col-hist-vacio"))
                        .foregroundStyle(Paleta.v2.gris)
                        .multilineTextAlignment(.center)
                        .padding(32)
                }
            }
            .navigationTitle(fila.titulo.isEmpty ? Lengua.t("col-fmt-sin-titulo") : fila.titulo)
            .navigationBarTitleDisplayMode(.inline)
            .toolbar {
                ToolbarItem(placement: .confirmationAction) { Button("Listo") { cerrar() } }
            }
        }
        .onAppear { dias = m.historial(fila.id) }
        .presentationDetents([.medium, .large])
    }

    private func entrada(_ e: EntradaDeHistorialMac) -> some View {
        VStack(alignment: .leading, spacing: 4) {
            Text(e.texto).foregroundStyle(Paleta.v2.texto).lineLimit(3)
            Text(e.pie).font(.caption).foregroundStyle(e.choque ? Color.red : Paleta.v2.gris)
            if e.recuperable {
                Button(Lengua.t("col-hist-recuperar")) {
                    m.recuperar(fila.id, e.indice)
                    // Lo recuperado tambien es un cambio.
                    dias = m.historial(fila.id)
                }
                .font(.subheadline)
                .buttonStyle(.borderless)
                .padding(.top, 2)
            }
        }
        .padding(.vertical, 2)
    }

    /// El ordinal es un dia civil: se escribe en UTC para que no se corra.
    private static func fecha(_ ordinal: Int64) -> String {
        var f = Date.FormatStyle(date: .complete, time: .omitted)
        f.timeZone = .gmt
        return Date(timeIntervalSince1970: TimeInterval(ordinal) * 86_400).formatted(f)
    }
}

extension ModeloMesa {
    func historial(_ fila: String) -> [DiaDeHistorialMac] {
        guard let id = elegida else { return [] }
        return mesa.historial(id: id, fila: fila, locale: Lengua.catalogo.etiqueta(), desfaseMin: Self.desfase)
    }

    func recuperar(_ fila: String, _ indice: UInt32) {
        cambiar { mesa.recuperarDelHistorial(id: $0, fila: fila, indice: indice) }
    }

    /// Las plantillas de fila de la coleccion abierta.
    var plantillasDeFila: PlantillasDeFilaMac {
        elegida.map { mesa.plantillasDeFila(id: $0) } ?? PlantillasDeFilaMac(plantillas: [], defecto: nil)
    }

    /// Una fila con la plantilla (nada: en blanco) y el titulo escrito.
    func nuevaFilaCon(_ titulo: String, plantilla: String?) {
        cambiar { mesa.nuevaFilaCon(id: $0, titulo: titulo, plantilla: plantilla) != nil }
    }

    func plantillaDesdeFila(_ fila: String) {
        cambiar { mesa.plantillaDesdeFila(id: $0, fila: fila, nombre: Lengua.t("col-pla-nueva-nombre")) != nil }
    }

    func plantillaPorDefecto(_ plantilla: String?) {
        cambiar { mesa.plantillaDeFilaPorDefecto(id: $0, plantilla: plantilla) }
    }

    /// La abre como un documento, donde tambien se le cambia el nombre.
    func editarPlantilla(_ plantilla: String, _ nombre: String) {
        guard let id = elegida, let modo = mesa.modoPlantilla(id: id, plantilla: plantilla) else { return }
        plantillaAbierta = PlantillaAbierta(id: modo.id, fila: modo.fila, coleccion: id, plantilla: plantilla, nombre: nombre)
    }

    /// Vacia, y se abre para llenarla.
    func nuevaPlantilla() {
        let nombre = Lengua.t("col-pla-nueva-nombre")
        var creada: String?
        cambiar {
            creada = mesa.plantillaVacia(id: $0, nombre: nombre)
            return creada != nil
        }
        if let creada { editarPlantilla(creada, nombre) }
    }

    func duplicarOBorrarPlantilla(_ plantilla: String, borrar: Bool) {
        cambiar {
            mesa.duplicarOBorrarPlantillaDeFila(id: $0, plantilla: plantilla, borrar: borrar, locale: Lengua.catalogo.etiqueta())
        }
    }
}
