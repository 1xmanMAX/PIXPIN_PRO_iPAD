// **Ajustes › Asistente › Conectores** (Windows 8e7bdec3, Android
// `751dab1a`): los servidores MCP cuyas herramientas puede usar el agente.
// Se añaden con su dirección (`https://…` o «Nombre https://…»), entran sin
// nada, con OAuth (el navegador y la vuelta a este Mac) o con un token en
// una cabecera, y cada herramienta se enciende o se apaga. En el iPad y el
// iPhone (Mac 7e64eeb) sin OAuth: el nucleo abre el navegador del Mac. Los tokens van al
// Llavero; lo demás lo hace el núcleo (`conectores.rs`).

import PixPinCore
import SwiftUI

struct SeccionConectores: View {
    @State private var lista: [ConectorDelMac] = []
    @State private var escrito = ""
    @State private var aviso: String?
    @State private var visto: UInt64 = 0
    @State private var tokens: [String: String] = [:]
    private let reloj = Timer.publish(every: 0.7, on: .main, in: .common).autoconnect()

    private func leer() {
        visto = conectoresNovedades()
        lista = conectoresLista(textos: Lengua.catalogo)
    }

    var body: some View {
        VStack(alignment: .leading, spacing: 10) {
            HStack {
                TextField(Lengua.t("conectores-url"), text: $escrito)
                    .textFieldStyle(.roundedBorder)
                    .onSubmit(anadir)
                Button(Lengua.t("conectores-guardar"), action: anadir)
                    .disabled(escrito.trimmingCharacters(in: .whitespaces).isEmpty)
            }
            Text(aviso.map { Lengua.t($0) } ?? Lengua.t("conectores-nombre-ayuda"))
                .font(.caption).foregroundStyle(aviso == nil ? Color.secondary : Color.red)
            if lista.isEmpty {
                Text(Lengua.t("conectores-vacio")).font(.callout).foregroundStyle(.secondary)
            }
            ForEach(lista, id: \.id) { c in fila(c) }
            Text(Lengua.t("conectores-seguridad").replacingOccurrences(of: "PC", with: esteAparato))
                .font(.caption2).foregroundStyle(.secondary)
        }
        .frame(maxWidth: 520, alignment: .leading)
        .onAppear { leer() }
        .onReceive(reloj) { _ in if conectoresNovedades() != visto { leer() } }
    }

    private func anadir() {
        let t = escrito
        aviso = conectoresAnadir(escrito: t)
        if aviso == nil { escrito = "" }
        leer()
    }

    @ViewBuilder private func fila(_ c: ConectorDelMac) -> some View {
        GroupBox {
            VStack(alignment: .leading, spacing: 6) {
                HStack {
                    Text(c.nombre).font(.headline)
                    if c.ocupado { ProgressView().controlSize(.small) }
                    Spacer()
                    Button(Lengua.t("conectores-probar")) { conectoresProbar(id: c.id) }.disabled(c.ocupado)
                    Button(role: .destructive) { quitar(c) } label: { Image(systemName: "trash") }
                        .buttonStyle(.borderless)
                }
                Text(c.estado).font(.caption).foregroundStyle(.secondary).lineLimit(2)
                Picker(Lengua.t("conectores-auth"), selection: Binding(get: { c.auth }, set: { conectoresPonerAuth(id: c.id, auth: $0); leer() })) {
                    Text(Lengua.t("conectores-auth-ninguna")).tag("ninguna")
                    // OAuth abre el navegador del Mac y vuelve a el
                    // (`conectores.rs`): en iOS no se puede; uno ya
                    // conectado con OAuth en otro aparato se ve igual.
                    if c.auth == "oauth" { Text(Lengua.t("conectores-auth-oauth")).tag("oauth") }
                    Text(Lengua.t("conectores-auth-cabecera")).tag("cabecera")
                }
                .pickerStyle(.segmented)
                if c.auth == "oauth" {
                    HStack {
                        if c.pideSesion, false {
                            Button(Lengua.t("conectores-iniciar-sesion")) { conectoresIniciarSesion(id: c.id) }
                                .disabled(c.ocupado)
                        }
                        TextField(Lengua.t("conectores-client-id"), text: Binding(
                            get: { c.clientId ?? "" }, set: { conectoresGuardarClientId(id: c.id, escrito: $0) }))
                            .textFieldStyle(.roundedBorder)
                            .help(Lengua.t("conectores-client-id-ayuda"))
                    }
                }
                if c.auth == "cabecera" {
                    if let t = c.tokenTapado {
                        Text(Lengua.t("conectores-token-guardado", ["token": t]).replacingOccurrences(of: "PC", with: esteAparato))
                            .font(.caption)
                    }
                    HStack {
                        SecureField(Lengua.t("conectores-token"), text: Binding(
                            get: { tokens[c.id] ?? "" }, set: { tokens[c.id] = $0 }))
                            .textFieldStyle(.roundedBorder)
                        Button(Lengua.t("conectores-probar")) {
                            conectoresGuardarToken(id: c.id, escrito: tokens[c.id] ?? "")
                            tokens[c.id] = nil
                        }
                    }
                    Text(Lengua.t("conectores-token-ayuda")).font(.caption2).foregroundStyle(.secondary)
                }
                ForEach(c.herramientas, id: \.nombre) { h in
                    Toggle(isOn: Binding(get: { h.encendida }, set: { conectoresEncender(id: c.id, herramienta: h.nombre, si: $0); leer() })) {
                        VStack(alignment: .leading, spacing: 1) {
                            Text(h.nombre).font(.callout.monospaced())
                            Text(Lengua.t(h.tipo)).font(.caption2)
                                .foregroundStyle(h.tipo == "conectores-destructiva" ? Color.orange : Color.secondary)
                        }
                    }
                    .help(h.descripcion)
                }
            }
            .padding(4)
        }
    }

    private func quitar(_ c: ConectorDelMac) {
        let pregunta = Lengua.t("conectores-quitar-pregunta", ["nombre": c.nombre]).replacingOccurrences(of: "PC", with: esteAparato)
        CuadrosIPad.confirmar(pregunta, si: Lengua.t("chat-borrar"), peligro: true) { si in
            guard si else { return }
            conectoresQuitar(id: c.id)
            leer()
        }
    }
}
