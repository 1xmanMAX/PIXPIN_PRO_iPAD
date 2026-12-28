// **Las claves de la nube** (Ajustes → Asistente de Windows, en una hoja):
// quien contesta (Claude, DeepSeek o Apple Intelligence en el iPad) y la
// clave de cada proveedor. La clave va **cifrada al Llavero** del iPad
// (`LlaveroDelSistema`, por `iaGuardarClave` del nucleo): nunca se escribe
// en claro, no viaja a los otros aparatos y solo se ensena enmascarada
// (`sk-ant-…AbCd`). «Probar» hace una llamada minima (unos pocos tokens).

import PixPinCore
import SwiftUI

/// Un proveedor de la nube.
struct ProveedorNube: Identifiable, Hashable {
    let id: String
    let nombre: String
    let pista: String
    let dondeSacarla: URL

    static let todos: [ProveedorNube] = [
        ProveedorNube(id: "claude", nombre: "Claude (Anthropic)", pista: "sk-ant-…",
                      dondeSacarla: URL(string: "https://console.anthropic.com/settings/keys")!),
        ProveedorNube(id: "deepseek", nombre: "DeepSeek", pista: "sk-…",
                      dondeSacarla: URL(string: "https://platform.deepseek.com/api_keys")!),
    ]
}

struct HojaClaves: View {
    let almacen: Almacen
    var alAcabar: () -> Void = {}
    @Environment(\.dismiss) private var cerrar
    @State private var motor = ""
    @State private var escritas: [String: String] = [:]
    @State private var guardadas: [String: String] = [:]
    @State private var estado: [String: String] = [:]
    @State private var probando: String?
    @State private var hayApple = false
    @State private var brave = ""
    @State private var hayBrave = false

    var body: some View {
        NavigationStack {
            Form {
                Section {
                    Picker("Quién contesta", selection: Binding(get: { motor }, set: elegir)) {
                        if hayApple { Text("Apple (gratis, sin clave)").tag(QuienContesta.apple) }
                        Text("Claude Haiku (nube)").tag("claude")
                        Text("DeepSeek (nube)").tag("deepseek")
                        Text("Automático")
                            .tag("")
                    }
                } footer: {
                    Text("Automático: tu clave y, sin ella, la de Apple. La nube recibe lo que preguntas y lo que le adjuntas. La clave es tuya y se guarda cifrada en este \(esteAparato).")
                }
                ForEach(ProveedorNube.todos) { p in
                    seccion(p)
                }
                Section {
                    SecureField(hayBrave ? "Otra clave para sustituirla" : "Pega aquí la clave", text: $brave)
                        .textInputAutocapitalization(.never)
                        .autocorrectionDisabled()
                        .textContentType(.password)
                        .onSubmit { ponerBrave(brave) }
                    HStack {
                        Button(Lengua.t("chat-letra-guardar")) { ponerBrave(brave) }
                            .disabled(brave.trimmingCharacters(in: .whitespacesAndNewlines).isEmpty)
                        Spacer()
                        Button(Lengua.t("chat-borrar"), role: .destructive) { ponerBrave("") }.disabled(!hayBrave)
                    }
                    .buttonStyle(.borderless)
                    if let e = estado["brave"] { Text(e).font(.callout).foregroundStyle(.secondary) }
                } header: {
                    Text("Buscar en internet: Brave Search")
                } footer: {
                    VStack(alignment: .leading) {
                        Text(VersionDeLaApp.tienda ? "Con ella el asistente busca en internet." : "Opcional: sin ella busca en DuckDuckGo.")
                        Link("Sacar una clave de Brave", destination: URL(string: "https://brave.com/search/api/")!)
                    }
                }
            }
            .navigationTitle("Asistente: claves")
            .navigationBarTitleDisplayMode(.inline)
            .toolbar {
                ToolbarItem(placement: .confirmationAction) {
                    Button(Lengua.t("bandeja2-hecho")) {
                        alAcabar()
                        cerrar()
                    }
                }
            }
        }
        .onAppear(perform: releer)
    }

    @ViewBuilder
    private func seccion(_ p: ProveedorNube) -> some View {
        Section {
            if let enmascarada = guardadas[p.id] {
                LabeledContent("Guardada", value: enmascarada)
            }
            SecureField(guardadas[p.id] == nil ? "Pega aquí la clave (\(p.pista))" : "Otra clave para sustituirla",
                        text: Binding(get: { escritas[p.id] ?? "" }, set: { escritas[p.id] = $0 }))
                .textInputAutocapitalization(.never)
                .autocorrectionDisabled()
                .textContentType(.password)
                .onSubmit { guardar(p) }
            HStack {
                Button(Lengua.t("chat-letra-guardar")) { guardar(p) }
                    .disabled((escritas[p.id] ?? "").trimmingCharacters(in: .whitespacesAndNewlines).isEmpty)
                Spacer()
                if probando == p.id {
                    ProgressView()
                } else {
                    Button(Lengua.t("sinc-probar")) { probar(p) }
                        .disabled(guardadas[p.id] == nil || probando != nil)
                }
                Spacer()
                Button(Lengua.t("chat-borrar"), role: .destructive) { borrar(p) }
                    .disabled(guardadas[p.id] == nil)
            }
            .buttonStyle(.borderless)
            if let e = estado[p.id] {
                Text(e).font(.callout).foregroundStyle(.secondary)
            }
        } header: {
            Text(p.nombre)
        } footer: {
            Link("Sacar una clave de \(p.nombre)", destination: p.dondeSacarla)
        }
    }

    private func ponerBrave(_ clave: String) {
        do {
            try ClaveDeBrave.poner(clave)
            brave = ""
            hayBrave = ClaveDeBrave.hay
            estado["brave"] = hayBrave ? "Guardada en el Llavero." : "Borrada."
        } catch {
            estado["brave"] = ModeloAsistente.texto(de: error)
        }
    }

    private func releer() {
        ModeloAsistente.instalarLaNube()
        hayBrave = ClaveDeBrave.hay
        motor = (try? almacen.nucleo.ajustes().asistenteMotor) ?? ""
        hayApple = EstadoDeLaIaDeApple.hay
        for p in ProveedorNube.todos {
            guardadas[p.id] = iaClaveEnmascarada(proveedorId: p.id)
        }
    }

    private func elegir(_ nuevo: String) {
        guard var a = try? almacen.nucleo.ajustes() else { return }
        a.asistenteMotor = nuevo
        do {
            try almacen.nucleo.guardarAjustes(nuevos: a)
            motor = nuevo
        } catch {
            estado[nuevo.isEmpty ? "claude" : nuevo] = ModeloAsistente.texto(de: error)
        }
    }

    private func guardar(_ p: ProveedorNube) {
        let clave = (escritas[p.id] ?? "").trimmingCharacters(in: .whitespacesAndNewlines)
        guard !clave.isEmpty else { return }
        ModeloAsistente.instalarLaNube()
        do {
            try iaGuardarClave(proveedorId: p.id, clave: clave)
            // El puntito de su IA: clave nueva, aun sin saber si vale.
            iaEstadoClaveCambiada(servicio: p.id)
            escritas[p.id] = ""
            guardadas[p.id] = iaClaveEnmascarada(proveedorId: p.id)
            estado[p.id] = "Guardada en el Llavero."
            // Sin motor en el iPad, la nube con clave pasa a contestar.
            if motor.isEmpty, !hayApple { elegir(p.id) }
            probar(p)
        } catch {
            estado[p.id] = ModeloAsistente.texto(de: error)
        }
    }

    private func probar(_ p: ProveedorNube) {
        probando = p.id
        estado[p.id] = "Probando…"
        let id = p.id
        Task {
            let r = await Task.detached(priority: .userInitiated) { Result { try iaProbarClave(proveedorId: id) } }.value
            probando = nil
            switch r {
            case let .success(t): estado[id] = t
            case let .failure(e): estado[id] = ModeloAsistente.texto(de: e)
            }
        }
    }

    private func borrar(_ p: ProveedorNube) {
        do {
            try iaBorrarClave(proveedorId: p.id)
            iaEstadoClaveCambiada(servicio: p.id)
            guardadas[p.id] = nil
            estado[p.id] = "Borrada."
        } catch {
            estado[p.id] = ModeloAsistente.texto(de: error)
        }
    }
}
