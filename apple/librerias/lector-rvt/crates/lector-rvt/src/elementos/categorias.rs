//! Las categorias integradas de Revit (`BuiltInCategory`): constantes
//! publicas de la API de Revit. El archivo no guarda sus nombres (solo los
//! de las subcategorias, en `CategoryElem`), asi que van en esta tabla.
//!
//! Solo estan las que se comprobaron: las que rvt-rs mide contra las
//! exportaciones IFC de Revit (`partition_element_records.rs`, RE-21, RE-33,
//! RE-36, RE-37, RE-39, RE-40) y las que lector-rvt comprueba en sus
//! muestras (la categoria de `PartAtom` de una familia, la clase IFC de un
//! elemento exportado, la clase del esquema que la lleva: `MaterialElem` en
//! `OST_Materials`, las `DBView*` en `OST_Views`, `ElementGroup` en
//! `OST_IOSModelGroups`, `RoomTag` en `OST_RoomTags`…). Una categoria que no esta aqui
//! sale con su numero y sin nombre: se agrega cuando se comprueba.

/// `(id, nombre OST, nombre en ingles, clase IFC4 por defecto)`.
pub const CATEGORIAS: &[(i64, &str, &str, &str)] = &[
    // Las que no son obra y por eso no se dibujan ni van al IFC (clase IFC
    // vacia): el modelo analitico, las masas conceptuales (Revit las
    // esconde), las piezas (repiten su elemento), los huecos y las rejillas
    // de guia. Comprobadas por la clase del esquema que las lleva
    // (`AnalyticalPanel`, `DPart`, `SWallRectOpening`, `GuideGrid`,
    // `BoundaryConditions`) en las muestras de Autodesk.
    (-2009664, "OST_AnalyticalPanel", "Analytical Panels", ""),
    (-2009662, "OST_AnalyticalMember", "Analytical Members", ""),
    (
        -2005301,
        "OST_BoundaryConditions",
        "Boundary Conditions",
        "",
    ),
    (-2003400, "OST_Mass", "Mass", ""),
    (-2000269, "OST_Parts", "Parts", ""),
    (
        -2000997,
        "OST_SWallRectOpening",
        "Rectangular Straight Wall Opening",
        "",
    ),
    (-2000107, "OST_GuideGrid", "Guide Grid", ""),
    (
        -2000127,
        "OST_StairsRailingBaluster",
        "Balusters",
        "IfcMember",
    ),
    (-2001260, "OST_Site", "Site", "IfcBuildingElementProxy"),
    (-2000011, "OST_Walls", "Walls", "IfcWall"),
    (-2000014, "OST_Windows", "Windows", "IfcWindow"),
    (-2000023, "OST_Doors", "Doors", "IfcDoor"),
    (-2000032, "OST_Floors", "Floors", "IfcSlab"),
    (-2000035, "OST_Roofs", "Roofs", "IfcRoof"),
    (-2000038, "OST_Ceilings", "Ceilings", "IfcCovering"),
    (-2000045, "OST_SketchLines", "Sketch Lines", ""),
    (-2000080, "OST_Furniture", "Furniture", "IfcFurniture"),
    (-2000100, "OST_Columns", "Columns", "IfcColumn"),
    (-2000120, "OST_Stairs", "Stairs", "IfcStair"),
    (
        -2000123,
        "OST_StairsStringerCarriage",
        "Stringers",
        "IfcMember",
    ),
    (-2000126, "OST_StairsRailing", "Railings", "IfcRailing"),
    (
        -2000151,
        "OST_GenericModel",
        "Generic Models",
        "IfcBuildingElementProxy",
    ),
    (-2000160, "OST_Rooms", "Rooms", "IfcSpace"),
    (
        -2000170,
        "OST_CurtainWallPanels",
        "Curtain Panels",
        "IfcPlate",
    ),
    (
        -2000171,
        "OST_CurtainWallMullions",
        "Curtain Wall Mullions",
        "IfcMember",
    ),
    (-2000180, "OST_Ramps", "Ramps", "IfcRamp"),
    (
        -2000181,
        "OST_Cornices",
        "Wall Sweeps",
        "IfcBuildingElementProxy",
    ),
    (-2000220, "OST_Grids", "Grids", "IfcGrid"),
    (-2000240, "OST_Levels", "Levels", "IfcBuildingStorey"),
    (-2000510, "OST_Viewports", "Viewports", ""),
    (-2000919, "OST_StairsRuns", "Runs", "IfcStairFlight"),
    (-2000920, "OST_StairsLandings", "Landings", "IfcSlab"),
    (
        -2000996,
        "OST_ShaftOpening",
        "Shaft Openings",
        "IfcOpeningElement",
    ),
    (-2001000, "OST_Casework", "Casework", "IfcFurniture"),
    (
        -2001036,
        "OST_Hardscape",
        "Hardscape",
        "IfcBuildingElementProxy",
    ),
    (
        -2001040,
        "OST_ElectricalEquipment",
        "Electrical Equipment",
        "IfcElectricDistributionBoard",
    ),
    (
        -2001043,
        "OST_FoodServiceEquipment",
        "Food Service Equipment",
        "IfcFurniture",
    ),
    (
        -2001052,
        "OST_VerticalCirculation",
        "Vertical Circulation",
        "IfcTransportElement",
    ),
    (
        -2001060,
        "OST_ElectricalFixtures",
        "Electrical Fixtures",
        "IfcOutlet",
    ),
    (
        -2001120,
        "OST_LightingFixtures",
        "Lighting Fixtures",
        "IfcLightFixture",
    ),
    (
        -2001140,
        "OST_MechanicalEquipment",
        "Mechanical Equipment",
        "IfcBuildingElementProxy",
    ),
    (
        -2001160,
        "OST_PlumbingFixtures",
        "Plumbing Fixtures",
        "IfcSanitaryTerminal",
    ),
    (
        -2001180,
        "OST_Parking",
        "Parking",
        "IfcBuildingElementProxy",
    ),
    (-2001263, "OST_BuildingPad", "Pads", "IfcSlab"),
    (
        -2001300,
        "OST_StructuralFoundation",
        "Structural Foundations",
        "IfcFooting",
    ),
    (
        -2001320,
        "OST_StructuralFraming",
        "Structural Framing",
        "IfcBeam",
    ),
    (
        -2001330,
        "OST_StructuralColumns",
        "Structural Columns",
        "IfcColumn",
    ),
    (
        -2001350,
        "OST_SpecialityEquipment",
        "Specialty Equipment",
        "IfcBuildingElementProxy",
    ),
    (-2001360, "OST_Planting", "Planting", "IfcGeographicElement"),
    (
        -2001370,
        "OST_Entourage",
        "Entourage",
        "IfcBuildingElementProxy",
    ),
    (
        -2001392,
        "OST_EdgeSlab",
        "Slab Edges",
        "IfcBuildingElementProxy",
    ),
    (-2000051, "OST_Lines", "Lines", ""),
    (-2000095, "OST_IOSModelGroups", "Model Groups", "IfcGroup"),
    (-2000150, "OST_GenericAnnotation", "Generic Annotations", ""),
    (-2000261, "OST_Dimensions", "Dimensions", ""),
    (-2000262, "OST_Constraints", "Constraints", ""),
    (-2000279, "OST_Views", "Views", ""),
    (-2000280, "OST_TitleBlocks", "Title Blocks", ""),
    (-2000300, "OST_TextNotes", "Text Notes", ""),
    (-2000301, "OST_SectionBox", "Scope Boxes", ""),
    (-2000321, "OST_CurtainGrids", "Curtain Grids", ""),
    (-2000450, "OST_WindowTags", "Window Tags", ""),
    (-2000460, "OST_DoorTags", "Door Tags", ""),
    (-2000480, "OST_RoomTags", "Room Tags", ""),
    (-2000500, "OST_Cameras", "Cameras", ""),
    (-2000530, "OST_CLines", "Reference Planes", ""),
    (-2000535, "OST_Elev", "Elevations", ""),
    (-2000560, "OST_RasterImages", "Raster Images", ""),
    (-2000570, "OST_ScheduleGraphics", "Schedule Graphics", ""),
    (-2000573, "OST_Schedules", "Schedules", ""),
    (-2000576, "OST_LegendComponents", "Legend Components", ""),
    (-2000700, "OST_Materials", "Materials", ""),
    (-2000938, "OST_StairsPaths", "Stair Paths", ""),
    (-2000946, "OST_RailingTopRail", "Top Rails", "IfcRailing"),
    (
        -2001100,
        "OST_FurnitureSystems",
        "Furniture Systems",
        "IfcFurniture",
    ),
    (
        -2001268,
        "OST_SitePropertyLineSegment",
        "Property Line Segments",
        "",
    ),
    (
        -2001340,
        "OST_Topography",
        "Topography",
        "IfcGeographicElement",
    ),
    (-2002000, "OST_DetailComponents", "Detail Items", ""),
    (-2003000, "OST_ProfileFamilies", "Profiles", ""),
    (-2003100, "OST_Sheets", "Sheets", ""),
    (-2006112, "OST_DesignOptionSets", "Design Option Sets", ""),
    (-2006114, "OST_DesignOptions", "Design Options", ""),
    (-2008000, "OST_DuctCurves", "Ducts", "IfcDuctSegment"),
    (
        -2008010,
        "OST_DuctFitting",
        "Duct Fittings",
        "IfcDuctFitting",
    ),
    (
        -2008013,
        "OST_DuctTerminal",
        "Air Terminals",
        "IfcAirTerminal",
    ),
    (-2008044, "OST_PipeCurves", "Pipes", "IfcPipeSegment"),
    (
        -2008049,
        "OST_PipeFitting",
        "Pipe Fittings",
        "IfcPipeFitting",
    ),
    (
        -2008083,
        "OST_DataDevices",
        "Data Devices",
        "IfcCommunicationsAppliance",
    ),
    (
        -2008085,
        "OST_FireAlarmDevices",
        "Fire Alarm Devices",
        "IfcAlarm",
    ),
    (
        -2008087,
        "OST_LightingDevices",
        "Lighting Devices",
        "IfcSwitchingDevice",
    ),
];

/// Una categoria integrada por su id.
pub fn integrada(id: i64) -> Option<&'static (i64, &'static str, &'static str, &'static str)> {
    CATEGORIAS.iter().find(|c| c.0 == id)
}

/// Si el id es de una categoria integrada (la banda de `BuiltInCategory`).
pub fn es_integrada(id: i64) -> bool {
    (-2_100_000..=-1_990_000).contains(&id)
}
