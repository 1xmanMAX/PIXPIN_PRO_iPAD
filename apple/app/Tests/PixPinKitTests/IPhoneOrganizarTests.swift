// Lo puro de Tareas en el movil (iPhone, clase compacta): que dias del
// Horario se ven a la vez y cuanto mide una columna del Kanban de lado.

import Foundation
@testable import PixPinKit
import XCTest

@MainActor
final class IPhoneOrganizarTests: XCTestCase {
    // MARK: El Horario, de 1 o 3 dias

    func testConTresDiasHoyQuedaEnMedio() {
        // Miercoles (2): martes, miercoles y jueves.
        XCTAssertEqual(ReglasHorario.primeroALaVista(hoy: 2, cuantos: 6, visibles: 3), 1)
        // Lunes: no hay dia antes, empieza en el lunes.
        XCTAssertEqual(ReglasHorario.primeroALaVista(hoy: 0, cuantos: 6, visibles: 3), 0)
        // Sabado con 6 dias: los tres ultimos (jueves a sabado).
        XCTAssertEqual(ReglasHorario.primeroALaVista(hoy: 5, cuantos: 6, visibles: 3), 3)
        // Domingo sin domingo a la vista: se queda en los ultimos.
        XCTAssertEqual(ReglasHorario.primeroALaVista(hoy: 6, cuantos: 6, visibles: 3), 3)
        XCTAssertEqual(ReglasHorario.primeroALaVista(hoy: 6, cuantos: 7, visibles: 3), 4)
    }

    func testConUnDiaSeVeHoy() {
        XCTAssertEqual(ReglasHorario.primeroALaVista(hoy: 3, cuantos: 6, visibles: 1), 3)
        XCTAssertEqual(ReglasHorario.primeroALaVista(hoy: 6, cuantos: 7, visibles: 1), 6)
        // El domingo sin domingo: el sabado.
        XCTAssertEqual(ReglasHorario.primeroALaVista(hoy: 6, cuantos: 6, visibles: 1), 5)
    }

    func testPasarDiasNoSeSaleDeLaSemana() {
        XCTAssertEqual(ReglasHorario.mover(primero: 1, paso: -1, cuantos: 6, visibles: 3), 0)
        XCTAssertEqual(ReglasHorario.mover(primero: 0, paso: -3, cuantos: 6, visibles: 3), 0)
        XCTAssertEqual(ReglasHorario.mover(primero: 2, paso: 3, cuantos: 6, visibles: 3), 3)
        XCTAssertEqual(ReglasHorario.mover(primero: 5, paso: 1, cuantos: 6, visibles: 1), 5)
        XCTAssertEqual(ReglasHorario.mover(primero: 5, paso: 1, cuantos: 7, visibles: 1), 6)
        // Mas dias a la vista que en la semana: desde el lunes.
        XCTAssertEqual(ReglasHorario.mover(primero: 4, paso: 0, cuantos: 2, visibles: 3), 0)
    }

    // MARK: El Kanban de lado

    func testLaColumnaDelKanbanEsEl85PorCiento() {
        XCTAssertEqual(KanbanDeLado.anchoColumna(375), 319)
        XCTAssertEqual(KanbanDeLado.anchoColumna(390), 332)
        // Muy estrecho: no baja de 220.
        XCTAssertEqual(KanbanDeLado.anchoColumna(200), 220)
    }
}
