// **Elegir el papel al crear un cuaderno** (Windows de727cc9, Android
// `ElegirLienzoOCuaderno`, el Mac ef1f8e35): antes de crear el cuaderno, la
// pauta (las 28), el tamano (A4, A5, Carta), vertical u horizontal y el
// color del papel. Cancelado, no se crea nada. Lo hace el nucleo
// (`crear_cuaderno_con_papel`, `cuaderno_nuevo_con` del motor). En el iPad
// es una hoja en medio; en el iPhone, la hoja de abajo.

import PixPinCore
import SwiftUI
import UIKit

/// Lo elegido.
struct PapelElegido {
    var pauta = "cuadros"
    var tamano = "a4"
    var horizontal = false
    var color: UInt32?
}

enum ElegirPapel {
    /// Los colores del papel (`COLORES_DEL_PAPEL` del motor).
    static let colores: [(String, UInt32)] = [
        ("blanco", 0xFFFFFF), ("crema", 0xFDF6E3), ("gris", 0xECEEF1), ("oscuro", 0x121212),
    ]

    /// Pregunta el papel; `nil` si se cancela.
    @MainActor
    static func preguntar() async -> PapelElegido? {
        let espera = EsperaDelPapel()
        let hoja = ArribaUIKit.presentar(tamano: CGSize(width: 420, height: 420)) { cerrar in
            VistaElegirPapel { p in
                espera.acabar(p)
                cerrar()
            }
        }
        guard let hoja else { return nil }
        // Sin cerrar con el dedo: siempre se responde (Crear o Cancelar).
        hoja.isModalInPresentation = true
        if let s = hoja.sheetPresentationController {
            s.detents = [.medium(), .large()]
            s.prefersGrabberVisible = true
        }
        return await espera.respuesta()
    }
}

/// Espera a que se elija (o se cancele) en la hoja.
@MainActor
private final class EsperaDelPapel {
    private var continuacion: CheckedContinuation<PapelElegido?, Never>?
    private var resultado: PapelElegido??

    func respuesta() async -> PapelElegido? {
        if let resultado { return resultado }
        return await withCheckedContinuation { continuacion = $0 }
    }

    func acabar(_ p: PapelElegido?) {
        guard resultado == nil else { return }
        resultado = .some(p)
        continuacion?.resume(returning: p)
        continuacion = nil
    }
}

private struct VistaElegirPapel: View {
    let alAcabar: (PapelElegido?) -> Void
    @State private var papel = PapelElegido()
    private let pautas = pautasDeHoja()

    var body: some View {
        NavigationStack {
            Form {
                Picker(Lengua.t("lienzo-hoja-papel").replacingOccurrences(of: "…", with: ""), selection: $papel.pauta) {
                    ForEach(pautas, id: \.clave) { p in
                        Text(Lengua.t(p.nombre)).tag(p.clave)
                    }
                }
                Section {
                    Picker(Lengua.t("cuaderno-papel-tamano"), selection: $papel.tamano) {
                        Text("A4").tag("a4")
                        Text("A5").tag("a5")
                        Text(Lengua.t("cuaderno-papel-carta")).tag("carta")
                    }
                    .pickerStyle(.segmented)
                    Picker("", selection: $papel.horizontal) {
                        Text(Lengua.t("cuaderno-papel-vertical")).tag(false)
                        Text(Lengua.t("cuaderno-papel-horizontal")).tag(true)
                    }
                    .pickerStyle(.segmented)
                    .labelsHidden()
                }
                LabeledContent(Lengua.t("cuaderno-papel-color")) {
                    HStack(spacing: 10) {
                        ForEach(ElegirPapel.colores, id: \.0) { nombre, rgb in
                            let elegido = (papel.color ?? 0xFFFFFF) == rgb
                            Button { papel.color = rgb == 0xFFFFFF ? nil : rgb } label: {
                                Circle()
                                    .fill(Color(hex: rgb))
                                    .overlay(Circle().strokeBorder(elegido ? Color.accentColor : Color.secondary.opacity(0.4),
                                                                   lineWidth: elegido ? 3 : 1))
                                    .frame(width: 28, height: 28)
                            }
                            .buttonStyle(.plain)
                            .accessibilityLabel(Lengua.t("cuaderno-papel-color-\(nombre)"))
                        }
                    }
                }
            }
            .navigationTitle(Lengua.t("cuaderno-papel-titulo"))
            .navigationBarTitleDisplayMode(.inline)
            .toolbar {
                ToolbarItem(placement: .cancellationAction) {
                    Button(Lengua.t("confirmar-cancelar")) { alAcabar(nil) }
                }
                ToolbarItem(placement: .confirmationAction) {
                    Button(Lengua.t("cuaderno-papel-crear")) { alAcabar(papel) }
                }
            }
        }
        .onAppear {
            if !pautas.contains(where: { $0.clave == papel.pauta }), let p = pautas.first { papel.pauta = p.clave }
        }
    }
}
