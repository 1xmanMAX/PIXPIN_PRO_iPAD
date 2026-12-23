// **El editor de propiedad** (Windows e2cdd250, Mac 1d4d3092): el nombre, el
// tipo y, si las lleva, sus opciones; duplicarla y borrarla. Cambiar de tipo
// convierte los valores y deja lo de antes en otra, «… (antes)».
//
// Se abre desde «Ver» > «Propiedades»: una de las que hay o una nueva.

import PixPinCore
import SwiftUI

/// Lo que abre la hoja: una propiedad que ya esta o (nada) una nueva.
struct PropiedadEnEdicion: Identifiable {
    let id = UUID()
    let p: PropiedadMac?
}

struct HojaDePropiedad: View {
    let p: PropiedadMac?
    let m: ModeloMesa
    @State private var nombre: String
    @State private var tipo: String
    @State private var nuevas: [String] = []
    @State private var quitar = Set<String>()
    @State private var opcion = ""
    @State private var borrando = false
    /// La formula que se escribe (Windows 5f723fa8, Mac 5ecd4166).
    @State private var formula: String
    /// La base de una relacion o el rollup que se va eligiendo (Windows
    /// 5f723fa8, Mac 3e81406a).
    @State private var enlace = EnlaceDePropiedadMac(destino: nil, relacion: nil, propiedad: nil, funcion: nil, formula: nil)
    @Environment(\.dismiss) private var cerrar

    init(p: PropiedadMac?, m: ModeloMesa) {
        self.p = p
        self.m = m
        _nombre = State(initialValue: p?.nombre ?? "")
        _tipo = State(initialValue: p?.tipo ?? "texto")
        let suya = p.flatMap { p in p.tipo == "formula" ? m.elegida.map { m.mesa.fuenteDeFormula(id: $0, prop: p.id) } : nil }
        _formula = State(initialValue: suya ?? "")
    }

    private var esTitulo: Bool { p?.tipo == "titulo" }
    private var conOpciones: Bool { ["seleccion", "multi", "estado"].contains(tipo) }
    private var sinNombre: Bool { nombre.trimmingCharacters(in: .whitespaces).isEmpty }

    var body: some View {
        NavigationStack {
            Form {
                Section {
                    TextField(Lengua.t("col-prop-nombre"), text: $nombre)
                    // El titulo es siempre el titulo.
                    if !esTitulo { tipos }
                }
                if let o = deRelacion { relacion(o) }
                if tipo == "formula" { campoDeFormula }
                if conOpciones { opciones }
                if let p, !esTitulo { acciones(p) }
            }
            .navigationTitle(Lengua.t(p == nil ? "col-propiedad-nueva" : "col-editar-propiedad"))
            .navigationBarTitleDisplayMode(.inline)
            .toolbar {
                ToolbarItem(placement: .cancellationAction) {
                    Button(Lengua.t("col-win-cancelar")) { cerrar() }
                }
                ToolbarItem(placement: .confirmationAction) {
                    Button(Lengua.t("col-win-guardar"), action: guardar).disabled(sinNombre)
                }
            }
        }
    }

    private var tipos: some View {
        NavigationLink {
            SelectorDeTipoIPad(m: m, tipo: $tipo, conBoton: p?.tipo == "boton")
        } label: {
            LabeledContent(Lengua.t("col-tipo"), value: SelectorDeTipoIPad.nombre(tipo))
        }
    }

    /// La formula y, debajo, por que no vale mientras no vale.
    private var campoDeFormula: some View {
        let error = m.elegida.flatMap {
            m.mesa.comprobarFormula(id: $0, prop: p?.id, fuente: formula, locale: Lengua.catalogo.etiqueta())
        }
        return Section {
            TextField("prop(\"Precio\") * 2", text: $formula, axis: .vertical)
                .font(.body.monospaced())
                .lineLimit(2 ... 6)
                .autocorrectionDisabled()
                .textInputAutocapitalization(.never)
        } header: {
            Text(Lengua.t("col-tipo-formula"))
        } footer: {
            if let error, !formula.isEmpty { Text(error).foregroundStyle(.red) }
        }
    }

    // MARK: Relacion y rollup

    /// Lo que se ofrece, segun lo ya elegido.
    private var deRelacion: OpcionesDeRelacionMac? {
        guard tipo == "relacion" || tipo == "resumen", let id = m.elegida else { return nil }
        return m.mesa.opcionesDeRelacion(id: id, prop: p?.tipo == tipo ? p?.id : nil, elegido: enlace,
                                         locale: Lengua.catalogo.etiqueta())
    }

    /// Lo que se guarda: lo elegido y lo que ya venia puesto.
    private var enlacePuesto: EnlaceDePropiedadMac? {
        if tipo == "formula" {
            return EnlaceDePropiedadMac(destino: nil, relacion: nil, propiedad: nil, funcion: nil, formula: formula)
        }
        guard let o = deRelacion else { return nil }
        return EnlaceDePropiedadMac(destino: o.seEligeLaBase ? (enlace.destino ?? o.destino ?? m.elegida) : nil,
                                    relacion: o.relacion, propiedad: o.propiedad, funcion: o.funcion, formula: nil)
    }

    @ViewBuilder private func relacion(_ o: OpcionesDeRelacionMac) -> some View {
        if tipo == "relacion" {
            Section {
                elegir("col-rel-con", o.bases, enlace.destino ?? o.destino ?? m.elegida ?? "") { enlace.destino = $0 }
                    .disabled(!o.seEligeLaBase)
            } footer: {
                if !o.seEligeLaBase { Text(Lengua.t("col-rel-fija")) }
            }
        } else if o.relaciones.isEmpty {
            // Sin una relacion en esta base no hay nada que resumir.
            Section { LabeledContent(Lengua.t("col-tipo-relacion"), value: "—") }
        } else {
            Section {
                elegir("col-tipo-relacion", o.relaciones, o.relacion ?? "") {
                    enlace = EnlaceDePropiedadMac(destino: nil, relacion: $0, propiedad: nil, funcion: nil, formula: nil)
                }
                elegir("col-rollup-propiedad", o.propiedades, o.propiedad ?? "", nada: Lengua.t("col-rollup-filas")) {
                    enlace = EnlaceDePropiedadMac(destino: nil, relacion: o.relacion, propiedad: $0.isEmpty ? nil : $0,
                                                  funcion: nil, formula: nil)
                }
                elegir("col-rollup-calculo", o.funciones, o.funcion ?? "") {
                    enlace = EnlaceDePropiedadMac(destino: nil, relacion: o.relacion, propiedad: o.propiedad, funcion: $0, formula: nil)
                }
            }
        }
    }

    private func elegir(_ clave: String, _ cosas: [OpcionMac], _ puesta: String, nada: String? = nil,
                        _ poner: @escaping (String) -> Void) -> some View {
        Picker(Lengua.t(clave), selection: Binding(get: { puesta }, set: { poner($0) })) {
            if let nada { Text(nada).tag("") }
            ForEach(cosas, id: \.id) { c in Text(c.nombre).tag(c.id) }
        }
    }

    private var opciones: some View {
        Section(Lengua.t("col-opciones")) {
            // Las de antes, solo si no cambia de tipo (si no, las crea la conversion).
            if let p, p.tipo == tipo {
                ForEach(p.opciones, id: \.id) { o in
                    let fuera = quitar.contains(o.id)
                    fila(o.nombre, tachada: fuera, icono: fuera ? "arrow.uturn.backward" : "minus.circle") {
                        if fuera { quitar.remove(o.id) } else { quitar.insert(o.id) }
                    }
                }
            }
            ForEach(Array(nuevas.enumerated()), id: \.offset) { i, n in
                fila(n, tachada: false, icono: "minus.circle") {
                    if nuevas.indices.contains(i) { nuevas.remove(at: i) }
                }
            }
            HStack {
                TextField(Lengua.t("col-opcion-nueva"), text: $opcion)
                    .submitLabel(.done)
                    .onSubmit(anadir)
                Button(action: anadir) { Image(systemName: "plus.circle.fill") }
                    .buttonStyle(.borderless)
                    .disabled(opcion.trimmingCharacters(in: .whitespaces).isEmpty)
                    .accessibilityLabel(Lengua.t("col-anadir-opcion"))
            }
        }
    }

    private func fila(_ nombre: String, tachada: Bool, icono: String, _ hacer: @escaping () -> Void) -> some View {
        HStack {
            Text(nombre).strikethrough(tachada).foregroundStyle(tachada ? .secondary : .primary)
            Spacer()
            Button(action: hacer) { Image(systemName: icono) }
                .buttonStyle(.borderless)
                .accessibilityLabel(Lengua.t(tachada ? "bandeja2-deshacer" : "col-quitar"))
        }
    }

    private func acciones(_ p: PropiedadMac) -> some View {
        Section {
            Button(Lengua.t("col-win-duplicar")) {
                m.duplicarPropiedad(p)
                cerrar()
            }
            Button(Lengua.t("col-win-borrar"), role: .destructive) { borrando = true }
                .confirmationDialog(Lengua.t("col-borrar-nombre", ["d1": p.nombre]), isPresented: $borrando,
                                    titleVisibility: .visible) {
                    Button(Lengua.t("col-win-borrar"), role: .destructive) {
                        m.borrarPropiedad(p)
                        cerrar()
                    }
                }
        }
    }

    private func anadir() {
        let n = opcion.trimmingCharacters(in: .whitespaces)
        guard !n.isEmpty else { return }
        nuevas.append(n)
        opcion = ""
    }

    private func guardar() {
        // Lo escrito sin tocar «+» tambien cuenta.
        if conOpciones { anadir() }
        let puestas = conOpciones ? nuevas : []
        if m.guardarPropiedad(p, nombre: nombre, tipo: tipo, nuevas: puestas, quitar: Array(quitar), enlace: enlacePuesto) {
            cerrar()
        }
    }
}

/// **«Selecciona el tipo»** (Windows 045e1991, Mac 7713c833): el buscador y los
/// tipos en sus tres grupos; Intro elige el primero que se ve.
struct SelectorDeTipoIPad: View {
    let m: ModeloMesa
    @Binding var tipo: String
    /// «Botón» se pulsa, pero aun no tiene aqui (ni en el Mac) su editor de
    /// acciones: no se ofrece; el que ya lo sea, con su nombre.
    let conBoton: Bool
    @State private var busca = ""
    @Environment(\.dismiss) private var volver

    static func nombre(_ t: String) -> String { Lengua.t("col-tipo-" + t.replacingOccurrences(of: "_", with: "-")) }

    private var grupos: [[String]] {
        m.mesa.tiposVisibles(busca: busca, locale: Lengua.catalogo.etiqueta())
            .map { $0.filter { $0 != "boton" || conBoton } }
            .filter { !$0.isEmpty }
    }

    var body: some View {
        List {
            ForEach(grupos, id: \.self) { g in
                Section {
                    ForEach(g, id: \.self) { t in
                        Button { elegir(t) } label: {
                            HStack {
                                Text(Self.nombre(t)).foregroundStyle(.primary)
                                Spacer()
                                if t == tipo { Image(systemName: "checkmark").foregroundStyle(Paleta.v2.acento) }
                            }
                            .contentShape(Rectangle())
                        }
                        .buttonStyle(.plain)
                        .accessibilityAddTraits(t == tipo ? .isSelected : [])
                    }
                }
            }
        }
        .searchable(text: $busca, placement: .navigationBarDrawer(displayMode: .always), prompt: Lengua.t("col-tipo-buscar"))
        .onSubmit(of: .search) { if let t = grupos.first?.first { elegir(t) } }
        .navigationTitle(Lengua.t("col-tipo-elige"))
        .navigationBarTitleDisplayMode(.inline)
    }

    private func elegir(_ t: String) {
        tipo = t
        volver()
    }
}
