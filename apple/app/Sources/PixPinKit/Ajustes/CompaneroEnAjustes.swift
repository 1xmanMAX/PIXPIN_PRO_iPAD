// **Tu compañero** (Ajustes › Asistente): como se llama y lo que recuerda de ti
// (el usuario, 2-ene-2027: «una memoria local… mi nombre, qué estábamos
// estudiando»). Son ficheros de texto de este aparato: se leen, se corrigen y se
// borran aqui.

import PixPinCore
import SwiftUI

struct CompaneroEnAjustes: View {
    private var nucleo: Nucleo? { HacerPedidos.compartidos.almacenDeLaApp?.nucleo }
    @State private var nombre = ""
    @State private var recuerdos: [RecuerdoDelAgente] = []
    @State private var abierto: RecuerdoDelAgente?
    @State private var olvidar = false
    @State private var fallo: String?
    @FocusState private var escribiendo: Bool

    var body: some View {
        VStack(alignment: .leading, spacing: 14) {
            HStack {
                Text("Se llama")
                Spacer(minLength: 12)
                TextField("Pepe", text: $nombre)
                    .multilineTextAlignment(.trailing)
                    .submitLabel(.done)
                    .focused($escribiendo)
                    .onSubmit(guardarNombre)
                    .onChange(of: escribiendo) { _, si in if !si { guardarNombre() } }
            }
            .frame(minHeight: 36)
            if recuerdos.isEmpty {
                Text("Aún no recuerda nada de ti. Dile cómo te llamas o qué estás estudiando.")
                    .font(.callout).foregroundStyle(.secondary).fixedSize(horizontal: false, vertical: true)
            }
            ForEach(recuerdos, id: \.fichero) { r in
                Button { abierto = r } label: {
                    HStack(spacing: 12) {
                        Image(systemName: r.fichero == "PERFIL.md" ? "person.crop.circle" : "book.closed").foregroundStyle(.tint).frame(width: 24)
                        VStack(alignment: .leading, spacing: 2) {
                            Text(Self.titulo(r)).lineLimit(1)
                            Text(Self.resumen(r)).font(.caption).foregroundStyle(.secondary).lineLimit(2).multilineTextAlignment(.leading)
                        }
                        Spacer(minLength: 0)
                        Image(systemName: "chevron.right").font(.caption.weight(.semibold)).foregroundStyle(.tertiary)
                    }
                    .frame(minHeight: 40)
                    .contentShape(Rectangle())
                }
                .foregroundStyle(.primary)
            }
            if !recuerdos.isEmpty {
                Button("Olvidar todo", role: .destructive) { olvidar = true }
                    .confirmationDialog("¿Olvidar todo lo que sabe de ti?", isPresented: $olvidar, titleVisibility: .visible) {
                        Button("Olvidar todo", role: .destructive) { recuerdos.forEach { cambiar($0.fichero, "") } }
                    }
            }
            if let fallo { Text(fallo).font(.caption).foregroundStyle(.red) }
            Text("Se guarda en este \(esteAparato) y va solo a tus otros aparatos. Al preguntarle, estas notas viajan con la pregunta a la IA que elegiste, para que te conozca.")
                .font(.caption).foregroundStyle(.secondary).fixedSize(horizontal: false, vertical: true)
        }
        .padding(.vertical, 4)
        .buttonStyle(.borderless)
        .onAppear(perform: leer)
        .sheet(item: $abierto) { r in
            RecuerdoAbierto(titulo: Self.titulo(r), texto: r.texto) { cambiar(r.fichero, $0) }
        }
    }

    static func titulo(_ r: RecuerdoDelAgente) -> String {
        if r.fichero == "PERFIL.md" { return "Sobre ti" }
        let n = (r.fichero as NSString).deletingPathExtension.replacingOccurrences(of: "_", with: " ").replacingOccurrences(of: "-", with: " ")
        return n.prefix(1).uppercased() + n.dropFirst()
    }

    static func resumen(_ r: RecuerdoDelAgente) -> String {
        r.texto.split(separator: "\n").map { $0.trimmingCharacters(in: CharacterSet(charactersIn: "#-* ")) }.filter { !$0.isEmpty }.prefix(2).joined(separator: " · ")
    }

    private func leer() {
        guard let nucleo else { return }
        nombre = nucleo.nombreDelAgente()
        recuerdos = nucleo.recuerdosDelAgente()
    }

    private func guardarNombre() {
        try? nucleo?.ponerNombreDelAgente(nombre: nombre)
        nombre = nucleo?.nombreDelAgente() ?? nombre
    }

    private func cambiar(_ fichero: String, _ texto: String) {
        fallo = nil
        do {
            try nucleo?.cambiarRecuerdoDelAgente(fichero: fichero, texto: texto, desfaseMs: desfaseLocalMs())
        } catch { fallo = "No se pudo guardar." }
        recuerdos = nucleo?.recuerdosDelAgente() ?? []
    }
}

extension RecuerdoDelAgente: @retroactive Identifiable {
    public var id: String { fichero }
}

/// Uno, entero, para corregirlo o borrarlo.
private struct RecuerdoAbierto: View {
    let titulo: String
    @State var texto: String
    let guardar: (String) -> Void
    @Environment(\.dismiss) private var cerrar

    var body: some View {
        NavigationStack {
            TextEditor(text: $texto)
                .padding(.horizontal, 12)
                .navigationTitle(titulo)
                .navigationBarTitleDisplayMode(.inline)
                .toolbar {
                    ToolbarItem(placement: .cancellationAction) { Button("Cancelar") { cerrar() } }
                    ToolbarItem(placement: .confirmationAction) { Button("Guardar") { guardar(texto); cerrar() } }
                    ToolbarItem(placement: .bottomBar) { Button("Olvidar esto", role: .destructive) { guardar(""); cerrar() } }
                }
        }
    }
}
