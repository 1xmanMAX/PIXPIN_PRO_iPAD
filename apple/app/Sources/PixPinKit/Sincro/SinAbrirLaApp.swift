// **«Sin abrir PinDesk»**, en Sincronizar: si iOS deja sincronizar en el
// fondo, cuando fue la ultima, y como hacer que se sincronice sola al entrar
// en una Wi-Fi (una automatizacion de Atajos: es lo unico que iOS despierta
// en ese momento).

import SwiftUI
import UIKit

struct SeccionSinAbrirLaApp: View {
    @AppStorage(SincroDeFondo.claveUltima) private var ultima = 0.0
    @AppStorage(SincroDeFondo.claveConQuien) private var conQuien = ""
    @State private var permitido = UIApplication.shared.backgroundRefreshStatus == .available
    @State private var guia = false
    @AppStorage(SeguirAlSalir.clave) private var minutos = SeguirAlSalir.deEntrada

    var body: some View {
        Section {
            if SeguirAlSalir.sePuede {
                Picker(selection: $minutos) {
                    ForEach(SeguirAlSalir.opciones, id: \.self) { m in
                        Text(m == 0 ? "No" : "\(m) min").tag(m)
                    }
                } label: {
                    VStack(alignment: .leading, spacing: 2) {
                        Text("Seguir al salir")
                        Text("Sale de la pantalla, pero sigue sincronizando. Si la quitas del selector de apps, se para.")
                            .font(.caption).foregroundStyle(.secondary)
                            .fixedSize(horizontal: false, vertical: true)
                    }
                }
                .pickerStyle(.menu)
            }
            if permitido {
                Label {
                    VStack(alignment: .leading, spacing: 2) {
                        Text("Se sincroniza de vez en cuando")
                        Group {
                            if ultima > 0 {
                                Text("Última: \(Date(timeIntervalSince1970: ultima), style: .relative) · \(conQuien)")
                            } else {
                                Text("Cuando el \(esteAparato) lo permite, y al salir de PinDesk.")
                            }
                        }
                        .font(.caption).foregroundStyle(.secondary)
                    }
                } icon: {
                    Image(systemName: "checkmark.circle.fill").foregroundStyle(.green)
                }
            } else {
                Button {
                    if let u = URL(string: UIApplication.openSettingsURLString) { UIApplication.shared.open(u) }
                } label: {
                    Label("Activa «Actualizar en segundo plano» en Ajustes", systemImage: "exclamationmark.triangle.fill")
                }
                .tint(.orange)
            }
            Button { guia = true } label: {
                HStack {
                    Label("Al entrar en mi Wi‑Fi…", systemImage: "wifi")
                    Spacer()
                    Image(systemName: "chevron.right").font(.footnote.weight(.semibold)).foregroundStyle(.tertiary)
                }
            }
        } header: {
            Text("Sin abrir PinDesk")
        }
        .onReceive(NotificationCenter.default.publisher(for: UIApplication.didBecomeActiveNotification)) { _ in
            permitido = UIApplication.shared.backgroundRefreshStatus == .available
        }
        .sheet(isPresented: $guia) { GuiaDeLaWifi().presentationDetents([.large]) }
    }
}

/// Los pasos de la automatizacion, una vez y para siempre.
private struct GuiaDeLaWifi: View {
    @Environment(\.dismiss) private var cerrar

    private let pasos: [(String, String)] = [
        ("wand.and.stars", "En Atajos, entra en **Automatización** y toca **+**."),
        ("wifi", "Elige **Wi‑Fi**, tu red, y **Ejecutar inmediatamente**."),
        ("arrow.triangle.2.circlepath", "Busca **PinDesk** y elige **Sincronizar ahora**."),
        ("clock", "Si tu red tarda en conectar, pon antes la acción **Esperar** con 60 segundos."),
    ]

    var body: some View {
        NavigationStack {
            VStack(alignment: .leading, spacing: 24) {
                Text("El \(esteAparato) no avisa a las apps cuando entras en una Wi‑Fi, pero Atajos sí puede hacerlo. Se configura una vez: después PinDesk buscará tus aparatos y se sincronizará sin que lo abras.")
                    .foregroundStyle(.secondary)
                ForEach(Array(pasos.enumerated()), id: \.offset) { _, p in
                    HStack(alignment: .firstTextBaseline, spacing: 14) {
                        Image(systemName: p.0).font(.title3).foregroundStyle(Paleta.v2.acento).frame(width: 30)
                        Text(LocalizedStringKey(p.1)).fixedSize(horizontal: false, vertical: true)
                    }
                }
                Spacer(minLength: 0)
                Button {
                    if let u = URL(string: "shortcuts://") { UIApplication.shared.open(u) }
                } label: {
                    Text("Abrir Atajos").font(.headline).frame(maxWidth: .infinity, minHeight: 32)
                }
                .buttonStyle(.borderedProminent).buttonBorderShape(.capsule).controlSize(.large)
            }
            .padding(20)
            .navigationTitle("Al entrar en mi Wi‑Fi")
            .navigationBarTitleDisplayMode(.inline)
            .toolbar { ToolbarItem(placement: .confirmationAction) { Button("Listo") { cerrar() } } }
        }
    }
}
