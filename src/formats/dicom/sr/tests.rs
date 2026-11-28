use super::super::part10::{FileObject, Syntax, Value as Raw};
use super::super::{match_slide, parse_for};
use super::*;
use crate::model::SlideRecord;
use std::sync::Arc;

const STUDY: &str = "1.2.826.0.1.3680043.10.1";
const SERIES: &str = "1.2.826.0.1.3680043.10.2";
const INSTANCE: &str = "1.2.826.0.1.3680043.10.3";
const FRAME: &str = "1.2.826.0.1.3680043.10.4";
const WSI: &str = "1.2.840.10008.5.1.4.1.1.77.1.6";

/// What OpenSlide publishes of a DICOM slide's level-0 instance: the rows
/// run along the slide's −y and the columns along its −x axis (a usual
/// orientation), the top-left pixel is centred at (40, 20) mm and pixels
/// are 0.25 µm wide and 0.5 µm high.
fn slide_props() -> PropertyMap {
    props_with(&["0", "-1", "0", "-1", "0", "0"])
}

fn props_with(orientation: &[&str; 6]) -> PropertyMap {
    let mut map: PropertyMap = [
        ("openslide.vendor", "dicom"),
        ("openslide.mpp-x", "0.25"),
        ("openslide.mpp-y", "0.5"),
        ("dicom.StudyInstanceUID", STUDY),
        ("dicom.SeriesInstanceUID", SERIES),
        ("dicom.SOPInstanceUID", INSTANCE),
        ("dicom.SOPClassUID", WSI),
        ("dicom.FrameOfReferenceUID", FRAME),
        ("dicom.PositionReferenceIndicator", "SLIDE_CORNER"),
        ("dicom.PatientName", "Doe^Jane"),
        ("dicom.PatientID", "P-0001"),
        ("dicom.PatientBirthDate", "19700101"),
        ("dicom.PatientSex", "F"),
        ("dicom.StudyDate", "20260101"),
        ("dicom.StudyTime", "120000.5"),
        ("dicom.AccessionNumber", "A-7"),
        ("dicom.StudyID", "S-1"),
        ("dicom.ReferringPhysicianName", ""),
        ("dicom.ContainerIdentifier", "SLIDE-1"),
        (
            "dicom.SpecimenDescriptionSequence[0].SpecimenUID",
            "1.2.826.0.1.3680043.10.6",
        ),
        (
            "dicom.SpecimenDescriptionSequence[0].SpecimenIdentifier",
            "BLOCK-1",
        ),
        (
            "dicom.TotalPixelMatrixOriginSequence[0].XOffsetInSlideCoordinateSystem",
            "40",
        ),
        (
            "dicom.TotalPixelMatrixOriginSequence[0].YOffsetInSlideCoordinateSystem",
            "20",
        ),
        // Row spacing (0.5 µm), then column spacing (0.25 µm).
        (
            "dicom.SharedFunctionalGroupsSequence[0].PixelMeasuresSequence[0].PixelSpacing[0]",
            "0.0005",
        ),
        (
            "dicom.SharedFunctionalGroupsSequence[0].PixelMeasuresSequence[0].PixelSpacing[1]",
            "0.00025",
        ),
    ]
    .into_iter()
    .map(|(k, v)| (k.to_string(), v.to_string()))
    .collect();
    for (i, value) in orientation.iter().enumerate() {
        map.insert(
            format!("dicom.ImageOrientationSlide[{i}]"),
            value.to_string(),
        );
    }
    map
}

fn geometry() -> SlideGeometry {
    SlideGeometry::of_slide(&slide_props()).unwrap()
}

// -- a slide with annotations -------------------------------------------------

fn class(id: &str, name: &str, color: Color) -> Class {
    Class {
        id: id.into(),
        name: name.into(),
        color,
        hotkey: None,
        visible: true,
        opacity: 1.0,
        sort_order: 0,
        created_at: 0,
        updated_at: 0,
    }
}

fn layer(id: &str, name: &str, color: Color) -> Layer {
    Layer {
        id: id.into(),
        slide_id: 1,
        name: name.into(),
        notes: format!("notes of {name}"),
        color,
        visible: true,
        opacity: 1.0,
        locked: false,
        role: LayerRole::Normal,
        sort_order: 0,
        created_at: 0,
        updated_at: 0,
    }
}

fn annotation(layer: &str, class: Option<&str>, name: &str, geometry: Geometry) -> Arc<Annotation> {
    Arc::new(Annotation {
        id: uuid::Uuid::new_v4().to_string(),
        layer_id: layer.into(),
        class_id: class.map(str::to_string),
        geometry,
        name: name.into(),
        description: if class.is_some() {
            format!("about {name}")
        } else {
            String::new()
        },
        status: if name.ends_with('!') {
            Status::Verified
        } else {
            Status::Draft
        },
        author: "Dr. A".into(),
        locked: false,
        properties: vec![("grade".into(), "3".into())],
        comments: vec![],
        created_at: 0,
        updated_at: 0,
    })
}

const LONG_CLASS: &str =
    "A class with a name much longer than the sixty-four characters of LO \\ and a backslash";

fn sample() -> (ExportSlide, Vec<Class>) {
    let classes = vec![
        class("c1", "Tumour", Color(0xD5, 0x5E, 0x00)),
        class("c2", "Stroma", Color(0x56, 0xB4, 0xE9)),
        class("c3", LONG_CLASS, Color(1, 2, 3)),
    ];
    let regions = vec![
        annotation(
            "A",
            Some("c1"),
            "Region one!",
            Geometry::Polygon {
                exterior: vec![[0.5, 0.25], [1000.0, 0.0], [1000.0, 800.0], [0.0, 800.0]],
                holes: vec![vec![
                    [100.0, 100.0],
                    [200.0, 100.0],
                    [200.0, 200.0],
                    [100.0, 200.0],
                ]],
            },
        ),
        annotation(
            "A",
            Some("c2"),
            "Box",
            Geometry::Rectangle {
                x: 10.1,
                y: 20.2,
                width: 30.3,
                height: 40.4,
            },
        ),
        annotation(
            "A",
            None,
            "Wide",
            Geometry::Ellipse {
                cx: 500.0,
                cy: 400.0,
                rx: 120.5,
                ry: 60.25,
            },
        ),
        annotation(
            "A",
            None,
            "Tall",
            Geometry::Ellipse {
                cx: 300.0,
                cy: 300.0,
                rx: 10.0,
                ry: 25.5,
            },
        ),
    ];
    let marks = vec![
        annotation(
            "B",
            Some("c1"),
            "Mitosis 1",
            Geometry::Point { x: 12.5, y: 13.75 },
        ),
        annotation("B", None, "Margin", Geometry::Text { x: 50.0, y: 60.0 }),
        annotation(
            "B",
            None,
            "Path",
            Geometry::Polyline {
                points: vec![[0.0, 0.0], [10.0, 5.0], [20.0, 0.0]],
            },
        ),
        annotation(
            "B",
            Some("c2"),
            "Here!",
            Geometry::Arrow {
                points: vec![[300.0, 300.0], [350.0, 280.0]],
            },
        ),
        annotation("B", Some("c3"), "", Geometry::Point { x: 7.0, y: 8.0 }),
    ];
    let slide = ExportSlide {
        record: SlideRecord {
            id: 1,
            identity: Some("eov-slide-1:abc".into()),
            filename: "/secret/MRN-12345/case.dcm".into(),
            width: 2000,
            height: 1000,
            mpp_x: Some(0.25),
            mpp_y: Some(0.5),
            ..Default::default()
        },
        quickhash1: Some("qh".into()),
        bounds: None,
        layers: vec![
            (layer("A", "Regions", Color(0x12, 0x34, 0x56)), regions),
            (layer("B", "Marks", Color(0xAB, 0xCD, 0xEF)), marks),
        ],
    };
    (slide, classes)
}

fn options() -> ExportOptions {
    ExportOptions {
        author: "Reader^Ann".into(),
        organization: "Department of Pathology".into(),
        generator: "eov annotations plugin (test)".into(),
        // 2026-10-15T09:30:00Z
        exported_at: 1_792_056_600_000,
        ..Default::default()
    }
}

fn exported() -> Export {
    let (slide, classes) = sample();
    export(&slide, &classes, &options(), &slide_props()).unwrap()
}

fn read(bytes: &[u8]) -> FileObject {
    part10::read(bytes).unwrap()
}

/// Within a tenth of a pixel: 32-bit floats of millimetres.
fn near(a: f64, b: f64) -> bool {
    (a - b).abs() <= 0.1
}

fn near_points(p: &[[f64; 2]], q: &[[f64; 2]]) -> bool {
    p.len() == q.len()
        && p.iter()
            .zip(q)
            .all(|(a, b)| near(a[0], b[0]) && near(a[1], b[1]))
}

fn same_shape(a: &Geometry, b: &Geometry) -> bool {
    match (a, b) {
        (Geometry::Point { x, y }, Geometry::Point { x: u, y: v })
        | (Geometry::Text { x, y }, Geometry::Text { x: u, y: v }) => near(*x, *u) && near(*y, *v),
        (Geometry::Polyline { points: p }, Geometry::Polyline { points: q })
        | (Geometry::Arrow { points: p }, Geometry::Arrow { points: q }) => near_points(p, q),
        (
            Geometry::Polygon {
                exterior: e,
                holes: h,
            },
            Geometry::Polygon {
                exterior: f,
                holes: k,
            },
        ) => {
            near_points(e, f)
                && h.len() == k.len()
                && h.iter().zip(k).all(|(h, k)| near_points(h, k))
        }
        (
            Geometry::Rectangle {
                x,
                y,
                width,
                height,
            },
            Geometry::Rectangle {
                x: u,
                y: v,
                width: w,
                height: z,
            },
        ) => near(*x, *u) && near(*y, *v) && near(*width, *w) && near(*height, *z),
        (
            Geometry::Ellipse { cx, cy, rx, ry },
            Geometry::Ellipse {
                cx: u,
                cy: v,
                rx: w,
                ry: z,
            },
        ) => near(*cx, *u) && near(*cy, *v) && near(*rx, *w) && near(*ry, *z),
        _ => false,
    }
}

/// The file without eov's private attributes: what other programs read.
fn without_private(bytes: &[u8]) -> Vec<u8> {
    fn strip(ds: &DataSet) -> DataSet {
        let mut out = DataSet::new();
        for (tag, element) in ds.iter() {
            if tag.0 == 0x0077 {
                continue;
            }
            let value = match &element.value {
                Raw::Items(items) => Raw::Items(items.iter().map(strip).collect()),
                other => other.clone(),
            };
            out.insert(*tag, element.vr, value);
        }
        out
    }
    let file = read(bytes);
    write(
        &strip(&file.dataset),
        &file.meta.text(part10::MEDIA_STORAGE_SOP_CLASS_UID).unwrap(),
    )
}

fn write(ds: &DataSet, sop_class: &str) -> Vec<u8> {
    let sop_instance = ds.text(tag::SOP_INSTANCE_UID).unwrap_or("1.2.3".into());
    let meta = part10::FileMeta {
        sop_class_uid: sop_class,
        sop_instance_uid: &sop_instance,
        implementation_class_uid: IMPLEMENTATION_CLASS_UID,
        implementation_version_name: "TEST",
    };
    if part10::fits_explicit(ds) {
        part10::write(&meta, ds).unwrap()
    } else {
        part10::write_implicit(&meta, ds).unwrap()
    }
}

/// The parsed content of an export: the root's children, and the
/// measurement groups.
fn groups_of(ds: &DataSet) -> Vec<&DataSet> {
    let mut out = Vec::new();
    measurement_groups(ds, 0, &mut out);
    out
}

fn child<'a>(item: &'a DataSet, value: &str, meaning: &str) -> &'a DataSet {
    item.items(tag::CONTENT_SEQUENCE)
        .iter()
        .find(|c| value_type(c) == value && concept(c).is_some_and(|c| c.meaning == meaning))
        .unwrap_or_else(|| panic!("no {value} \"{meaning}\""))
}

fn code_of(item: &DataSet) -> Coded {
    Coded::of(&item.items(tag::CONCEPT_CODE_SEQUENCE)[0]).unwrap()
}

fn graphic(item: &DataSet) -> (String, Vec<f64>) {
    (
        item.text(tag::GRAPHIC_TYPE).unwrap(),
        graphic_data(item).unwrap(),
    )
}

// -- coordinates ----------------------------------------------------------------

#[test]
fn slide_coordinates_follow_the_standards_equation() {
    let g = geometry();
    assert_eq!(g.frame_of_reference, FRAME);
    // The centre of the top-left pixel is the origin.
    assert_eq!(g.to_slide([0.5, 0.5]), [40.0, 20.0, 0.0]);
    // One column right is 0.25 µm along the rows (−y of the slide), one
    // row down 0.5 µm along the columns (−x).
    let [x, y, z] = g.to_slide([100.5, 200.5]);
    assert!((x - (40.0 - 0.0005 * 200.0)).abs() < 1e-12, "{x}");
    assert!((y - (20.0 - 0.00025 * 100.0)).abs() < 1e-12, "{y}");
    assert_eq!(z, 0.0);
    // Image coordinates are the corners of pixels: (0, 0) is half a pixel
    // from the origin.
    let corner = g.to_slide([0.0, 0.0]);
    assert!((corner[0] - (40.0 + 0.5 * 0.0005)).abs() < 1e-12);
    assert!((corner[1] - (20.0 + 0.5 * 0.00025)).abs() < 1e-12);
    // The origin's z offset is in µm.
    let mut raised = slide_props();
    raised.insert(
        "dicom.TotalPixelMatrixOriginSequence[0].ZOffsetInSlideCoordinateSystem".into(),
        "5".into(),
    );
    let raised = SlideGeometry::of_slide(&raised).unwrap();
    assert_eq!(raised.to_slide([0.5, 0.5]), [40.0, 20.0, 0.005]);
    assert!(near_points(
        &[[12.0, 34.0]],
        &[raised.to_image(raised.to_slide([12.0, 34.0]))]
    ));
    // And back, for any point (z does not move it).
    for p in [[0.0, 0.0], [0.5, 0.5], [1234.25, 987.75], [-3.0, 1e5]] {
        let mut s = g.to_slide(p);
        let q = g.to_image(s);
        assert!(near_points(&[p], &[q]), "{p:?} {q:?}");
        s[2] = 12.0;
        assert!(near_points(&[p], &[g.to_image(s)]));
    }
    // Other orientations, rotated or tilted, round trip too.
    for orientation in [
        ["1", "0", "0", "0", "1", "0"],
        [
            "0.8660254037844386",
            "0.5",
            "0",
            "-0.5",
            "0.8660254037844386",
            "0",
        ],
        ["1", "0", "0", "0", "0.9999", "0.0141"],
    ] {
        let g = SlideGeometry::of_slide(&props_with(&orientation)).unwrap();
        for p in [[0.0, 0.0], [731.0, 12.5], [1e5, 2e5]] {
            let q = g.to_image(g.to_slide(p));
            assert!(near_points(&[p], &[q]), "{orientation:?} {p:?} {q:?}");
        }
    }
    let aligned = SlideGeometry::of_slide(&props_with(&["-1", "0", "0", "0", "1", "0"])).unwrap();
    assert!(aligned.axis_aligned() && geometry().axis_aligned());
    // Noise of floating-point arithmetic is taken as 0 and ±1.
    let noisy = SlideGeometry::of_slide(&props_with(&[
        "6.1e-17",
        "-1",
        "0",
        "-1.0000000001",
        "0",
        "0",
    ]))
    .unwrap();
    assert!(noisy.axis_aligned());
    let turned = SlideGeometry::of_slide(&props_with(&[
        "0.8660254037844386",
        "0.5",
        "0",
        "-0.5",
        "0.8660254037844386",
        "0",
    ]))
    .unwrap();
    assert!(!turned.axis_aligned());
}

#[test]
fn slides_that_cannot_place_millimetres_say_why() {
    let missing = |remove: &str| {
        let mut props = slide_props();
        props.retain(|k, _| !k.starts_with(remove));
        SlideGeometry::of_slide(&props).unwrap_err()
    };
    let mut plain = PropertyMap::new();
    plain.insert("openslide.vendor".into(), "aperio".into());
    assert_eq!(SlideGeometry::of_slide(&plain), Err(Unplaceable::NotDicom));
    assert_eq!(
        missing("dicom.FrameOfReferenceUID"),
        Unplaceable::Missing("Frame of Reference UID")
    );
    assert_eq!(
        missing("dicom.ImageOrientationSlide"),
        Unplaceable::Missing("Image Orientation (Slide)")
    );
    assert_eq!(
        missing("dicom.TotalPixelMatrixOriginSequence"),
        Unplaceable::Missing("Total Pixel Matrix Origin Sequence")
    );
    assert_eq!(
        missing("dicom.SharedFunctionalGroupsSequence"),
        Unplaceable::Missing("Pixel Spacing")
    );
    // A missing Pixel Spacing of the shared groups is taken from the first
    // frame's.
    let mut props = slide_props();
    props.retain(|k, _| !k.starts_with("dicom.SharedFunctionalGroupsSequence"));
    for (i, v) in ["0.0005", "0.00025"].iter().enumerate() {
        props.insert(
            format!("dicom.PerFrameFunctionalGroupsSequence[0].PixelMeasuresSequence[0].PixelSpacing[{i}]"),
            v.to_string(),
        );
    }
    assert_eq!(SlideGeometry::of_slide(&props).unwrap(), geometry());
    // Directions that are not perpendicular unit vectors are unusable.
    assert_eq!(
        SlideGeometry::of_slide(&props_with(&["1", "0", "0", "1", "0", "0"])),
        Err(Unplaceable::Missing("Image Orientation (Slide)"))
    );
    assert_eq!(
        SlideGeometry::of_slide(&props_with(&["1", "0", "0", "x", "1", "0"])),
        Err(Unplaceable::Missing("Image Orientation (Slide)"))
    );
    // One value with backslashes is read too (other readers).
    let mut props = slide_props();
    props.retain(|k, _| !k.starts_with("dicom.ImageOrientationSlide"));
    props.insert(
        "dicom.ImageOrientationSlide".into(),
        "0\\-1\\0\\-1\\0\\0".into(),
    );
    assert_eq!(SlideGeometry::of_slide(&props).unwrap(), geometry());
}

// -- export ---------------------------------------------------------------------

#[test]
fn exports_are_comprehensive_3d_sr_measurement_reports() {
    let out = exported();
    let file = read(&out.bytes);
    assert_eq!(file.syntax, Syntax::ExplicitLittle);
    let ds = &file.dataset;
    let text = |tag: part10::Tag| ds.text(tag).unwrap_or_else(|| panic!("{tag} is missing"));
    assert_eq!(text(tag::SOP_CLASS_UID), SOP_CLASS_UID);
    assert_eq!(text(tag::MODALITY), "SR");
    assert_eq!(text(tag::SPECIFIC_CHARACTER_SET), "ISO_IR 192");
    assert_eq!(text(tag::STUDY_INSTANCE_UID), STUDY);
    assert_ne!(text(tag::SERIES_INSTANCE_UID), SERIES);
    for (tag, value) in [
        (tag::PATIENT_NAME, "Doe^Jane"),
        (tag::PATIENT_ID, "P-0001"),
        (tag::STUDY_DATE, "20260101"),
        (tag::STUDY_TIME, "120000.5"),
        (tag::ACCESSION_NUMBER, "A-7"),
        (tag::STUDY_ID, "S-1"),
        (tag::COMPLETION_FLAG, "PARTIAL"),
        (tag::VERIFICATION_FLAG, "UNVERIFIED"),
        (tag::CONTENT_DATE, "20261015"),
        (tag::CONTENT_TIME, "093000"),
        (tag::MANUFACTURER, "eov"),
    ] {
        assert_eq!(text(tag), value, "{tag}");
    }
    // Type 2 attributes are there, empty when nothing says otherwise.
    for tag in [
        tag::REFERRING_PHYSICIAN_NAME,
        tag::PERFORMED_PROCEDURE_CODE_SEQUENCE,
        tag::REFERENCED_PERFORMED_PROCEDURE_STEP_SEQUENCE,
    ] {
        assert!(ds.contains(tag), "{tag}");
    }
    assert!(ds.items(tag::PERFORMED_PROCEDURE_CODE_SEQUENCE).is_empty());
    // Nothing of the slide's path, and no frame of reference module.
    assert!(!String::from_utf8_lossy(&out.bytes).contains("MRN-12345"));
    assert!(!ds.contains(tag::FRAME_OF_REFERENCE_UID));
    // The slide's image is the evidence.
    let evidence = &ds.items(tag::CURRENT_REQUESTED_PROCEDURE_EVIDENCE_SEQUENCE)[0];
    assert_eq!(
        evidence.text(tag::STUDY_INSTANCE_UID).as_deref(),
        Some(STUDY)
    );
    let series = &evidence.items(tag::REFERENCED_SERIES_SEQUENCE)[0];
    assert_eq!(
        series.text(tag::SERIES_INSTANCE_UID).as_deref(),
        Some(SERIES)
    );
    let instance = &series.items(tag::REFERENCED_SOP_SEQUENCE)[0];
    assert_eq!(
        instance.text(tag::REFERENCED_SOP_CLASS_UID).as_deref(),
        Some(WSI)
    );
    assert_eq!(
        instance.text(tag::REFERENCED_SOP_INSTANCE_UID).as_deref(),
        Some(INSTANCE)
    );
    // The local coding scheme of class codes is identified.
    let scheme = &ds.items(tag::CODING_SCHEME_IDENTIFICATION_SEQUENCE)[0];
    assert_eq!(
        scheme.text(tag::CODING_SCHEME_DESIGNATOR).as_deref(),
        Some("99EOV")
    );
    // The root: an Imaging Measurement Report (TID 1500) with its
    // observation context.
    assert_eq!(value_type(ds), "CONTAINER");
    assert!(concept(ds).unwrap().is(&IMAGING_MEASUREMENT_REPORT));
    assert_eq!(
        ds.items(tag::CONTENT_TEMPLATE_SEQUENCE)[0]
            .text(tag::TEMPLATE_IDENTIFIER)
            .as_deref(),
        Some("1500")
    );
    assert!(!ds.contains(tag::RELATIONSHIP_TYPE));
    assert_eq!(
        code_of(child(ds, "CODE", "Procedure reported")),
        Coded {
            value: "112703".into(),
            scheme: "DCM".into(),
            meaning: "Whole Slide Imaging".into()
        }
    );
    let person = child(ds, "PNAME", "Person Observer Name");
    assert_eq!(person.text(tag::PERSON_NAME).as_deref(), Some("Reader^Ann"));
    assert_eq!(
        child(ds, "TEXT", "Person Observer's Organization Name")
            .text(tag::TEXT_VALUE)
            .as_deref(),
        Some("Department of Pathology")
    );
    let types: Vec<Coded> = ds
        .items(tag::CONTENT_SEQUENCE)
        .iter()
        .filter(|c| concept(c).is_some_and(|c| c.is(&OBSERVER_TYPE)))
        .map(code_of)
        .collect();
    assert_eq!(types.len(), 2);
    assert!(types[0].is(&PERSON) && types[1].is(&DEVICE));
    assert_eq!(
        child(ds, "UIDREF", "Device Observer UID")
            .text(tag::UID)
            .as_deref(),
        Some(IMPLEMENTATION_CLASS_UID)
    );
    // The one specimen the slide describes is the subject.
    assert_eq!(
        code_of(child(ds, "CODE", "Subject Class")),
        Coded {
            value: "121027".into(),
            scheme: "DCM".into(),
            meaning: "Specimen".into()
        }
    );
    assert_eq!(
        child(ds, "UIDREF", "Specimen UID")
            .text(tag::UID)
            .as_deref(),
        Some("1.2.826.0.1.3680043.10.6")
    );
    assert_eq!(
        child(ds, "TEXT", "Specimen Identifier")
            .text(tag::TEXT_VALUE)
            .as_deref(),
        Some("BLOCK-1")
    );
    assert_eq!(
        child(ds, "TEXT", "Specimen Container Identifier")
            .text(tag::TEXT_VALUE)
            .as_deref(),
        Some("SLIDE-1")
    );
    for item in ds.items(tag::CONTENT_SEQUENCE) {
        let relationship = item.text(tag::RELATIONSHIP_TYPE).unwrap();
        let expected = match concept(item).unwrap().meaning.as_str() {
            "Imaging Measurements" => "CONTAINS",
            "Procedure reported" => "HAS CONCEPT MOD",
            _ => "HAS OBS CONTEXT",
        };
        assert_eq!(relationship, expected);
    }
    let measurements = child(ds, "CONTAINER", "Imaging Measurements");
    let groups = groups_of(ds);
    assert_eq!(
        groups.len(),
        measurements.items(tag::CONTENT_SEQUENCE).len()
    );
    // Regions, points and text labels are groups; lines and arrows are not.
    assert_eq!(groups.len(), 7);
    assert_eq!(out.count, 9);
    let mut uids = Vec::new();
    for group in &groups {
        assert_eq!(value_type(group), "CONTAINER");
        assert_eq!(
            group.text(tag::CONTINUITY_OF_CONTENT).as_deref(),
            Some("SEPARATE")
        );
        assert_eq!(
            group.items(tag::CONTENT_TEMPLATE_SEQUENCE)[0]
                .text(tag::TEMPLATE_IDENTIFIER)
                .as_deref(),
            Some("1410")
        );
        let uid = child(group, "UIDREF", "Tracking Unique Identifier")
            .text(tag::UID)
            .unwrap();
        assert!(is_uid(&uid) && uid.starts_with("2.25.") && !uids.contains(&uid));
        uids.push(uid);
        let region = child(group, "SCOORD3D", "Image Region");
        assert_eq!(
            region
                .text(tag::REFERENCED_FRAME_OF_REFERENCE_UID)
                .as_deref(),
            Some(FRAME)
        );
        assert_eq!(region.get(tag::GRAPHIC_DATA).unwrap().vr, Vr::FL);
        // TID 1410: regions in 3D are POINT, POLYGON or ELLIPSE.
        assert!(matches!(
            region.text(tag::GRAPHIC_TYPE).as_deref(),
            Some("POINT" | "POLYGON" | "ELLIPSE")
        ));
        // Polygons are closed by repeating their first point.
        let (graphic_type, data) = graphic(region);
        if graphic_type == "POLYGON" {
            assert_eq!(data[..3], data[data.len() - 3..]);
        }
        // The relationships of TID 1410's items.
        for item in group.items(tag::CONTENT_SEQUENCE) {
            let relationship = item.text(tag::RELATIONSHIP_TYPE).unwrap();
            let expected = match concept(item).unwrap().meaning.as_str() {
                "Tracking Identifier" | "Tracking Unique Identifier" => "HAS OBS CONTEXT",
                _ => "CONTAINS",
            };
            assert_eq!(relationship, expected);
        }
    }
    // Names are tracking identifiers; classes are codes of the local
    // scheme whose meaning is their name.
    let region = groups
        .iter()
        .find(|g| {
            g.items(tag::CONTENT_SEQUENCE).iter().any(|c| {
                concept(c).is_some_and(|c| c.is(&TRACKING_IDENTIFIER))
                    && c.text(tag::TEXT_VALUE).as_deref() == Some("Region one!")
            })
        })
        .unwrap();
    let finding = code_of(child(region, "CODE", "Finding"));
    assert_eq!(finding.meaning, "Tumour");
    assert_eq!(finding.scheme, "99EOV");
    assert_eq!(finding.value.len(), 16);
    // Unclassified annotations have no finding, unnamed ones no tracking
    // identifier.
    let wide = groups
        .iter()
        .find(|g| {
            g.items(tag::CONTENT_SEQUENCE)
                .iter()
                .any(|c| c.text(tag::TEXT_VALUE).as_deref() == Some("Wide"))
        })
        .unwrap();
    assert!(
        !wide
            .items(tag::CONTENT_SEQUENCE)
            .iter()
            .any(|c| concept(c).is_some_and(|c| c.is(&FINDING)))
    );
    let unnamed = groups
        .iter()
        .find(|g| {
            !g.items(tag::CONTENT_SEQUENCE)
                .iter()
                .any(|c| concept(c).is_some_and(|c| c.is(&TRACKING_IDENTIFIER)))
        })
        .unwrap();
    assert_eq!(
        code_of(child(unnamed, "CODE", "Finding")).meaning,
        LONG_CLASS
            .replace('\\', "/")
            .chars()
            .take(64)
            .collect::<String>()
            .trim()
    );
    // The notice says what other viewers will not see.
    let notes = out.notes.join(" ");
    for expected in [
        "joins its study",
        "1 hole in 1 region",
        "2 lines and arrows",
        "the descriptions and statuses of 4 annotations",
        "reads them back from its private attributes",
        "measurement group",
        "Authors, comments, properties and times are not exported",
    ] {
        assert!(notes.contains(expected), "{expected}: {notes}");
    }
    assert!(!notes.contains("specimen"));
}

#[test]
fn exports_round_trip_on_the_slide_they_were_made_for() {
    let (slide, classes) = sample();
    let out = export(&slide, &classes, &options(), &slide_props()).unwrap();
    let doc = parse_for(&out.bytes, "case", &slide_props()).unwrap();
    assert_eq!(doc.format, "DICOM structured report");
    assert_eq!(doc.blocked, None);
    assert!(doc.skipped.is_empty(), "{:?}", doc.skipped);
    assert!(doc.warnings.is_empty(), "{:?}", doc.warnings);
    assert_eq!(
        doc.layers
            .iter()
            .map(|l| l.name.as_str())
            .collect::<Vec<_>>(),
        ["Regions", "Marks"]
    );
    for (layer, annotations) in &slide.layers {
        let imported = doc.layers.iter().find(|l| l.name == layer.name).unwrap();
        assert_eq!(imported.color, Some(layer.color), "{}", layer.name);
        assert_eq!(imported.notes, layer.notes);
        assert_eq!(imported.annotations.len(), annotations.len());
        for a in annotations {
            let b = imported
                .annotations
                .iter()
                .find(|b| b.name == a.name && same_shape(&a.geometry, &b.geometry))
                .unwrap_or_else(|| panic!("{} ({:?}) is missing", a.name, a.geometry));
            let class = a
                .class_id
                .as_deref()
                .and_then(|id| classes.iter().find(|c| c.id == id))
                .map(|c| c.name.clone());
            assert_eq!(b.class, class, "{}", a.name);
            assert_eq!(b.description, a.description);
            assert_eq!(b.status, a.status);
            // Not exported.
            assert!(b.author.is_empty() && b.properties.is_empty());
        }
    }
    // Text labels, rectangles, ellipses, holes, lines and arrows come back
    // as such.
    let kinds: Vec<GeometryKind> = doc
        .layers
        .iter()
        .flat_map(|l| &l.annotations)
        .map(|a| a.geometry.kind())
        .collect();
    for kind in [
        GeometryKind::Text,
        GeometryKind::Rectangle,
        GeometryKind::Ellipse,
        GeometryKind::Arrow,
        GeometryKind::Polyline,
        GeometryKind::Point,
    ] {
        assert!(kinds.contains(&kind), "{kind:?}");
    }
    assert!(kinds.contains(&GeometryKind::Polygon));
    // Classes come back with their full names and colours.
    for c in &classes {
        let imported = doc.classes.iter().find(|i| i.name == c.name).unwrap();
        assert_eq!(imported.color, Some(c.color), "{}", c.name);
    }
    // The slide is recognised by its eov identity.
    assert_eq!(doc.slide.identity.as_deref(), Some("eov-slide-1:abc"));
    assert_eq!(
        (doc.slide.width, doc.slide.height),
        (Some(2000), Some(1000))
    );
    let reference = doc.slide.dicom.unwrap();
    assert_eq!(reference.study.as_deref(), Some(STUDY));
    assert_eq!(reference.series, [SERIES]);
    assert!(reference.instances.is_empty());
    assert_eq!(reference.frame_of_reference.as_deref(), Some(FRAME));
    // The tracking identifier of an annotation is the same in every export.
    let again = export(&slide, &classes, &options(), &slide_props()).unwrap();
    let uid = |bytes: &[u8]| {
        let file = read(bytes);
        groups_of(&file.dataset)
            .iter()
            .map(|g| {
                child(g, "UIDREF", "Tracking Unique Identifier")
                    .text(tag::UID)
                    .unwrap()
            })
            .collect::<Vec<_>>()
    };
    assert_eq!(uid(&out.bytes), uid(&again.bytes));
    // Hidden layers stay hidden and roles are kept.
    let (mut slide, classes) = sample();
    slide.layers[0].0.role = LayerRole::Fields;
    slide.layers[1].0.visible = false;
    let again = parse_for(
        &export(&slide, &classes, &options(), &slide_props())
            .unwrap()
            .bytes,
        "x",
        &slide_props(),
    )
    .unwrap();
    assert_eq!(again.layers[0].role, LayerRole::Fields);
    assert_eq!(again.layers[1].visible, Some(false));
}

#[test]
fn other_programs_see_regions_with_names_and_classes() {
    let doc = parse_for(&without_private(&exported().bytes), "case", &slide_props()).unwrap();
    assert!(doc.skipped.is_empty(), "{:?}", doc.skipped);
    // A layer per class, or the file's name for unclassified annotations.
    let mut names: Vec<&str> = doc.layers.iter().map(|l| l.name.as_str()).collect();
    names.sort_unstable();
    let long: String = LONG_CLASS.replace('\\', "/").chars().take(64).collect();
    let long = long.trim();
    let mut expected = vec!["Tumour", "Stroma", "case", long];
    expected.sort_unstable();
    assert_eq!(names, expected);
    let tumour = doc.layers.iter().find(|l| l.name == "Tumour").unwrap();
    assert!(
        tumour
            .annotations
            .iter()
            .all(|a| a.class.as_deref() == Some("Tumour"))
    );
    // The hole and the status are gone, the name is the tracking identifier.
    let region = tumour
        .annotations
        .iter()
        .find(|a| a.name == "Region one!")
        .unwrap();
    assert!(
        matches!(&region.geometry, Geometry::Polygon { exterior, holes } if exterior.len() == 4 && holes.is_empty())
    );
    assert_eq!(region.status, Status::Draft);
    // The text label is a point named with its text; the rectangle and
    // ellipses are polygons and ellipses; lines and arrows are gone.
    let plain = doc.layers.iter().find(|l| l.name == "case").unwrap();
    assert!(
        plain
            .annotations
            .iter()
            .any(|a| a.name == "Margin" && matches!(a.geometry, Geometry::Point { .. }))
    );
    let stroma = doc.layers.iter().find(|l| l.name == "Stroma").unwrap();
    assert!(
        stroma
            .annotations
            .iter()
            .all(|a| a.name == "Box" && matches!(&a.geometry, Geometry::Polygon { .. }))
    );
    let all: Vec<GeometryKind> = doc
        .layers
        .iter()
        .flat_map(|l| &l.annotations)
        .map(|a| a.geometry.kind())
        .collect();
    assert!(all.contains(&GeometryKind::Ellipse));
    assert!(!all.contains(&GeometryKind::Polyline) && !all.contains(&GeometryKind::Arrow));
    // Without the tracking identifier... the unnamed point is there too.
    assert!(
        doc.layers
            .iter()
            .flat_map(|l| &l.annotations)
            .any(|a| a.name.is_empty())
    );
    // Colours are not in a report.
    assert!(doc.classes.iter().all(|c| c.color.is_none()));
    // Without eov's identity, the frame of reference matches the slide.
    let reference = doc.slide.dicom.unwrap();
    let (text, mismatch) = match_slide(&reference, &slide_props());
    assert!(!mismatch && text.contains("frame of reference"), "{text}");
}

#[test]
fn regions_of_rotated_slides_come_back_as_they_were() {
    // A slide whose rows run at 30° to the slide's x axis: ellipses become
    // polygons (their axes would not stay perpendicular in 32-bit floats),
    // and eov reads them back as ellipses.
    let props = props_with(&[
        "0.8660254037844386",
        "0.5",
        "0",
        "-0.5",
        "0.8660254037844386",
        "0",
    ]);
    let (slide, classes) = sample();
    let out = export(&slide, &classes, &options(), &props).unwrap();
    let file = read(&out.bytes);
    for group in groups_of(&file.dataset) {
        assert_ne!(
            child(group, "SCOORD3D", "Image Region")
                .text(tag::GRAPHIC_TYPE)
                .as_deref(),
            Some("ELLIPSE")
        );
    }
    let doc = parse_for(&out.bytes, "case", &props).unwrap();
    for (layer, annotations) in &slide.layers {
        let imported = doc.layers.iter().find(|l| l.name == layer.name).unwrap();
        for a in annotations {
            assert!(
                imported
                    .annotations
                    .iter()
                    .any(|b| b.name == a.name && same_shape(&a.geometry, &b.geometry)),
                "{} ({:?})",
                a.name,
                a.geometry
            );
        }
    }
    // On another slide of the same frame of reference with another pixel
    // grid, shapes land where they are on the glass.
    let mut other = slide_props();
    other.insert(
        "dicom.SharedFunctionalGroupsSequence[0].PixelMeasuresSequence[0].PixelSpacing[0]".into(),
        "0.001".into(),
    );
    other.insert(
        "dicom.SharedFunctionalGroupsSequence[0].PixelMeasuresSequence[0].PixelSpacing[1]".into(),
        "0.0005".into(),
    );
    let out = export(&slide, &classes, &options(), &slide_props()).unwrap();
    let doc = parse_for(&out.bytes, "case", &other).unwrap();
    let box_ = doc
        .layers
        .iter()
        .flat_map(|l| &l.annotations)
        .find(|a| a.name == "Box")
        .unwrap();
    // Half the pixels, centred where the origin is.
    let Geometry::Rectangle {
        x,
        y,
        width,
        height,
    } = &box_.geometry
    else {
        panic!("{:?}", box_.geometry)
    };
    assert!(
        near(*width, 15.15) && near(*height, 20.2),
        "{width} {height}"
    );
    assert!(near(*x, 0.5 + (10.1 - 0.5) / 2.0) && near(*y, 0.5 + (20.2 - 0.5) / 2.0));
}

/// The report with the region of the group named `name` edited (its
/// coordinates in millimetres).
fn with_region(bytes: &[u8], name: &str, edit: &dyn Fn(&mut Vec<f32>)) -> Vec<u8> {
    fn walk(item: &DataSet, name: &str, edit: &dyn Fn(&mut Vec<f32>)) -> DataSet {
        let mut out = item.clone();
        let named = item.items(tag::CONTENT_SEQUENCE).iter().any(|c| {
            concept(c).is_some_and(|c| c.is(&TRACKING_IDENTIFIER))
                && c.text(tag::TEXT_VALUE).as_deref() == Some(name)
        });
        let content: Vec<DataSet> = item
            .items(tag::CONTENT_SEQUENCE)
            .iter()
            .map(|c| {
                if named && value_type(c) == "SCOORD3D" {
                    let mut region = c.clone();
                    let mut values = c.f32s(tag::GRAPHIC_DATA).unwrap().unwrap();
                    edit(&mut values);
                    region.put_f32s(tag::GRAPHIC_DATA, Vr::FL, &values);
                    region
                } else {
                    walk(c, name, edit)
                }
            })
            .collect();
        if !content.is_empty() {
            out.put_items(tag::CONTENT_SEQUENCE, content);
        }
        out
    }
    let file = read(bytes);
    write(&walk(&file.dataset, name, edit), SOP_CLASS_UID)
}

#[test]
fn shapes_edited_by_other_programs_stay_what_they_became() {
    // A rectangle whose corner was moved is a polygon now; its other
    // attributes are kept.
    let bytes = exported().bytes;
    let doc = parse_for(&bytes, "case", &slide_props()).unwrap();
    // A corner moved, in the first point and in the one that closes the ring.
    let edited = with_region(&bytes, "Box", &|v| {
        v[0] += 0.02;
        let last = v.len() - 3;
        v[last] += 0.02;
    });
    let doc2 = parse_for(&edited, "case", &slide_props()).unwrap();
    let box_of = |doc: &ImportDoc| {
        doc.layers
            .iter()
            .flat_map(|l| &l.annotations)
            .find(|a| a.name == "Box")
            .unwrap()
            .clone()
    };
    let (before, after) = (box_of(&doc), box_of(&doc2));
    assert!(matches!(before.geometry, Geometry::Rectangle { .. }));
    let Geometry::Polygon { exterior, holes } = &after.geometry else {
        panic!("{:?}", after.geometry)
    };
    assert!(exterior.len() == 4 && holes.is_empty());
    assert_eq!(before.class, after.class);
    assert_eq!(after.class.as_deref(), Some("Stroma"));
    // Rounding is not an edit.
    let nudged = with_region(&bytes, "Box", &|v| {
        for value in v.iter_mut() {
            *value += 1e-6;
        }
    });
    let doc3 = parse_for(&nudged, "case", &slide_props()).unwrap();
    assert!(matches!(box_of(&doc3).geometry, Geometry::Rectangle { .. }));
    // Polygons of ellipses (on a slide turned against its axes), likewise.
    let props = props_with(&[
        "0.8660254037844386",
        "0.5",
        "0",
        "-0.5",
        "0.8660254037844386",
        "0",
    ]);
    let (slide, classes) = sample();
    let bytes = export(&slide, &classes, &options(), &props).unwrap().bytes;
    let doc = parse_for(&bytes, "case", &props).unwrap();
    let kinds = |doc: &ImportDoc| {
        doc.layers
            .iter()
            .flat_map(|l| &l.annotations)
            .filter(|a| a.name == "Wide")
            .map(|a| a.geometry.kind())
            .collect::<Vec<_>>()
    };
    assert_eq!(kinds(&doc), [GeometryKind::Ellipse]);
    let edited = with_region(&bytes, "Wide", &|v| v[30] += 0.01);
    let doc2 = parse_for(&edited, "case", &props).unwrap();
    assert_eq!(kinds(&doc2), [GeometryKind::Polygon]);
}

#[test]
fn big_regions_are_written_in_implicit_vr() {
    // 8 000 vertices: 24 000 floats, more than explicit VR's FL holds.
    let vertices = 8_000;
    let (mut slide, classes) = sample();
    slide.layers.truncate(1);
    slide.layers[0].1 = vec![annotation(
        "A",
        None,
        "Outline",
        Geometry::Polygon {
            exterior: (0..vertices)
                .map(|i| {
                    let t = f64::from(i) / f64::from(vertices) * std::f64::consts::TAU;
                    [1000.0 + 900.0 * t.cos(), 500.0 + 400.0 * t.sin()]
                })
                .collect(),
            holes: vec![],
        },
    )];
    let out = export(&slide, &classes, &options(), &slide_props()).unwrap();
    let file = read(&out.bytes);
    assert_eq!(file.syntax, Syntax::ImplicitLittle);
    let doc = parse_for(&out.bytes, "case", &slide_props()).unwrap();
    let Geometry::Polygon { exterior, .. } = &doc.layers[0].annotations[0].geometry else {
        panic!()
    };
    assert_eq!(exterior.len(), vertices as usize);
    // Regions of ordinary size stay in explicit VR.
    assert_eq!(read(&exported().bytes).syntax, Syntax::ExplicitLittle);
}

#[test]
fn exports_are_refused_where_no_valid_report_can_be_written() {
    let (slide, classes) = sample();
    let options = options();
    let refused = |props: &PropertyMap| {
        let error = export(&slide, &classes, &options, props).unwrap_err();
        assert_eq!(check(props).unwrap_err(), error);
        assert!(error.contains("bulk annotations"), "{error}");
        error
    };
    let error = refused(&PropertyMap::new());
    assert!(error.contains("not a DICOM image"), "{error}");
    for (remove, name) in [
        ("dicom.FrameOfReferenceUID", "Frame of Reference UID"),
        ("dicom.ImageOrientationSlide", "Image Orientation (Slide)"),
        (
            "dicom.TotalPixelMatrixOriginSequence",
            "Total Pixel Matrix Origin Sequence",
        ),
        ("dicom.SharedFunctionalGroupsSequence", "Pixel Spacing"),
        ("dicom.SOPInstanceUID", "SOP Instance UID"),
        ("dicom.StudyInstanceUID", "Study Instance UID"),
    ] {
        let mut props = slide_props();
        props.retain(|k, _| !k.starts_with(remove));
        let error = refused(&props);
        assert!(error.contains(name), "{name}: {error}");
    }
    assert_eq!(check(&slide_props()), Ok(()));
    // Lines alone are no regions.
    let (mut slide, classes) = sample();
    slide.layers[1].1.clear();
    slide.layers[0].1 = vec![annotation(
        "A",
        None,
        "Path",
        Geometry::Polyline {
            points: vec![[0.0, 0.0], [10.0, 5.0]],
        },
    )];
    let error = export(&slide, &classes, &options, &slide_props()).unwrap_err();
    assert!(error.contains("lines and arrows"), "{error}");
    // Nor is an empty slide.
    slide.layers[0].1.clear();
    let error = export(&slide, &classes, &options, &slide_props()).unwrap_err();
    assert!(error.contains("no annotations"), "{error}");
    // Shapes with coordinates that are not finite are left out, counted.
    let (mut slide, classes) = sample();
    slide.layers[0].1.push(annotation(
        "A",
        None,
        "Bad",
        Geometry::Point {
            x: f64::NAN,
            y: 1.0,
        },
    ));
    let out = export(&slide, &classes, &options, &slide_props()).unwrap();
    assert_eq!(
        read(&out.bytes)
            .dataset
            .text(tag::COMPLETION_FLAG)
            .as_deref(),
        Some("PARTIAL")
    );
    assert!(
        out.notes
            .join(" ")
            .contains("1 annotation with too few points")
    );
}

#[test]
fn reports_about_several_specimens_are_about_the_patient() {
    let mut props = slide_props();
    props.insert(
        "dicom.SpecimenDescriptionSequence[1].SpecimenUID".into(),
        "1.2.826.0.1.3680043.10.7".into(),
    );
    let (slide, classes) = sample();
    let out = export(&slide, &classes, &options(), &props).unwrap();
    let ds = read(&out.bytes).dataset;
    let subject = ds
        .items(tag::CONTENT_SEQUENCE)
        .iter()
        .any(|c| concept(c).is_some_and(|c| c.meaning == "Subject Class"));
    assert!(!subject);
    assert!(out.notes.join(" ").contains("Slim"), "{:?}", out.notes);
    // Without a usable Specimen UID, none either; nor without one of the
    // identifiers that Slim reads from each.
    for (key, value) in [
        (
            "dicom.SpecimenDescriptionSequence[0].SpecimenUID",
            Some("not a uid"),
        ),
        (
            "dicom.SpecimenDescriptionSequence[0].SpecimenIdentifier",
            None,
        ),
        ("dicom.ContainerIdentifier", None),
    ] {
        let mut props = slide_props();
        props.remove(key);
        if let Some(value) = value {
            props.insert(key.to_string(), value.to_string());
        }
        assert_eq!(Specimen::of_slide(&props), None, "{key}");
    }
    assert_eq!(
        Specimen::of_slide(&slide_props()),
        Some(Specimen {
            uid: "1.2.826.0.1.3680043.10.6".into(),
            identifier: "BLOCK-1".into(),
            container: "SLIDE-1".into(),
        })
    );
    // And without an author, the device observer alone.
    let mut anonymous = options();
    anonymous.author.clear();
    let out = export(&slide, &classes, &anonymous, &slide_props()).unwrap();
    let ds = read(&out.bytes).dataset;
    let types: Vec<Coded> = ds
        .items(tag::CONTENT_SEQUENCE)
        .iter()
        .filter(|c| concept(c).is_some_and(|c| c.is(&OBSERVER_TYPE)))
        .map(code_of)
        .collect();
    assert_eq!(types.len(), 1);
    assert!(types[0].is(&DEVICE));
}

// -- other producers -------------------------------------------------------------

fn item(relationship: &str, value_type: &str, meaning: (&str, &str, &str)) -> DataSet {
    let mut ds = DataSet::new();
    if !relationship.is_empty() {
        ds.put_text(tag::RELATIONSHIP_TYPE, Vr::CS, relationship);
    }
    ds.put_text(tag::VALUE_TYPE, Vr::CS, value_type);
    let (value, scheme, meaning) = meaning;
    if !meaning.is_empty() {
        ds.put_items(
            tag::CONCEPT_NAME_CODE_SEQUENCE,
            vec![coded(value, scheme, meaning)],
        );
    }
    ds
}

const REGION: (&str, &str, &str) = ("111030", "DCM", "Image Region");
const NO_NAME: (&str, &str, &str) = ("", "", "");

fn scoord3d(graphic: &str, points: &[f32], frame: &str) -> DataSet {
    let mut ds = item("CONTAINS", "SCOORD3D", REGION);
    ds.put_text(tag::GRAPHIC_TYPE, Vr::CS, graphic);
    ds.put_f32s(tag::GRAPHIC_DATA, Vr::FL, points);
    ds.put_text(tag::REFERENCED_FRAME_OF_REFERENCE_UID, Vr::UI, frame);
    ds
}

/// An SCOORD selected from the slide's image (`interpretation`: its Pixel
/// Origin Interpretation, none if empty; `frame`: a frame number).
fn scoord(
    graphic: &str,
    points: &[f32],
    instance: &str,
    interpretation: &str,
    frame: Option<&str>,
) -> DataSet {
    let mut reference = DataSet::new();
    reference.put_text(tag::REFERENCED_SOP_CLASS_UID, Vr::UI, WSI);
    reference.put_text(tag::REFERENCED_SOP_INSTANCE_UID, Vr::UI, instance);
    if let Some(frame) = frame {
        reference.put_text(tag::REFERENCED_FRAME_NUMBER, Vr::IS, frame);
    }
    let mut image = item("SELECTED FROM", "IMAGE", NO_NAME);
    image.put_items(tag::REFERENCED_SOP_SEQUENCE, vec![reference]);
    let mut ds = item("CONTAINS", "SCOORD", REGION);
    ds.put_text(tag::GRAPHIC_TYPE, Vr::CS, graphic);
    ds.put_f32s(tag::GRAPHIC_DATA, Vr::FL, points);
    if !interpretation.is_empty() {
        ds.put_text(tag::PIXEL_ORIGIN_INTERPRETATION, Vr::CS, interpretation);
    }
    ds.put_items(tag::CONTENT_SEQUENCE, vec![image]);
    ds
}

fn tracking(name: &str, uid: &str) -> Vec<DataSet> {
    let mut items = Vec::new();
    if !name.is_empty() {
        let mut t = item(
            "HAS OBS CONTEXT",
            "TEXT",
            ("112039", "DCM", "Tracking Identifier"),
        );
        t.put_text(tag::TEXT_VALUE, Vr::UT, name);
        items.push(t);
    }
    let mut u = item(
        "HAS OBS CONTEXT",
        "UIDREF",
        ("112040", "DCM", "Tracking Unique Identifier"),
    );
    u.put_text(tag::UID, Vr::UI, uid);
    items.push(u);
    items
}

fn code_item_of(
    relationship: &str,
    concept: (&str, &str, &str),
    value: (&str, &str, &str),
) -> DataSet {
    let mut ds = item(relationship, "CODE", concept);
    ds.put_items(
        tag::CONCEPT_CODE_SEQUENCE,
        vec![coded(value.0, value.1, value.2)],
    );
    ds
}

fn finding(meaning: &str) -> DataSet {
    code_item_of(
        "CONTAINS",
        ("121071", "DCM", "Finding"),
        ("108369006", "SCT", meaning),
    )
}

/// A NUM measurement, `unit` a UCUM code.
fn num(meaning: &str, value: &str, unit: &str, children: Vec<DataSet>) -> DataSet {
    let mut measured = DataSet::new();
    measured.put_text(tag::NUMERIC_VALUE, Vr::DS, value);
    measured.put_items(
        tag::MEASUREMENT_UNITS_CODE_SEQUENCE,
        vec![coded(unit, "UCUM", unit)],
    );
    let mut ds = item("CONTAINS", "NUM", ("42798000", "SCT", meaning));
    ds.put_items(tag::MEASURED_VALUE_SEQUENCE, vec![measured]);
    if !children.is_empty() {
        ds.put_items(tag::CONTENT_SEQUENCE, children);
    }
    ds
}

fn group(children: Vec<DataSet>) -> DataSet {
    let mut ds = item(
        "CONTAINS",
        "CONTAINER",
        ("125007", "DCM", "Measurement Group"),
    );
    ds.put_text(tag::CONTINUITY_OF_CONTENT, Vr::CS, "SEPARATE");
    ds.put_items(tag::CONTENT_SEQUENCE, children);
    ds
}

/// A report with measurement groups, in the shape highdicom and Slim
/// write (SOP class `sop_class`).
fn report(sop_class: &str, groups: Vec<DataSet>, edit: impl FnOnce(&mut DataSet)) -> DataSet {
    let mut measurements = item(
        "CONTAINS",
        "CONTAINER",
        ("126010", "DCM", "Imaging Measurements"),
    );
    measurements.put_text(tag::CONTINUITY_OF_CONTENT, Vr::CS, "SEPARATE");
    measurements.put_items(tag::CONTENT_SEQUENCE, groups);
    let mut observer = item(
        "HAS OBS CONTEXT",
        "PNAME",
        ("121008", "DCM", "Person Observer Name"),
    );
    observer.put_text(tag::PERSON_NAME, Vr::PN, "Roe^Richard");
    let mut instance = DataSet::new();
    instance.put_text(tag::REFERENCED_SOP_CLASS_UID, Vr::UI, WSI);
    instance.put_text(tag::REFERENCED_SOP_INSTANCE_UID, Vr::UI, INSTANCE);
    let mut series = DataSet::new();
    series.put_text(tag::SERIES_INSTANCE_UID, Vr::UI, SERIES);
    series.put_items(tag::REFERENCED_SOP_SEQUENCE, vec![instance]);
    let mut evidence = DataSet::new();
    evidence.put_text(tag::STUDY_INSTANCE_UID, Vr::UI, STUDY);
    evidence.put_items(tag::REFERENCED_SERIES_SEQUENCE, vec![series]);
    let mut root = item(
        "",
        "CONTAINER",
        ("126000", "DCM", "Imaging Measurement Report"),
    );
    root.put_text(tag::SOP_CLASS_UID, Vr::UI, sop_class);
    root.put_text(tag::SOP_INSTANCE_UID, Vr::UI, "1.2.3.4.5");
    root.put_text(tag::STUDY_INSTANCE_UID, Vr::UI, STUDY);
    root.put_text(tag::MODALITY, Vr::CS, "SR");
    root.put_items(
        tag::CURRENT_REQUESTED_PROCEDURE_EVIDENCE_SEQUENCE,
        vec![evidence],
    );
    root.put_text(tag::CONTINUITY_OF_CONTENT, Vr::CS, "SEPARATE");
    root.put_items(tag::CONTENT_SEQUENCE, vec![observer, measurements]);
    edit(&mut root);
    root
}

fn mm(g: &SlideGeometry, points: &[[f64; 2]]) -> Vec<f32> {
    points
        .iter()
        .flat_map(|p| g.to_slide(*p))
        .map(|v| v as f32)
        .collect()
}

/// A Slim- or highdicom-like report: regions in 3D with tracking
/// identifiers, findings, finding sites and measurements.
fn slim_report() -> DataSet {
    let g = geometry();
    let mut polygon = vec![
        [100.0, 100.0],
        [300.0, 100.0],
        [300.0, 250.0],
        [100.0, 250.0],
    ];
    polygon.push(polygon[0]);
    let mut region = scoord3d("POLYGON", &mm(&g, &polygon), FRAME);
    region.put_text(tag::REFERENCED_FRAME_OF_REFERENCE_UID, Vr::UI, FRAME);
    let site = code_item_of(
        "CONTAINS",
        ("363698007", "SCT", "Finding Site"),
        ("39607008", "SCT", "Lung"),
    );
    let mut site_mod = item(
        "HAS CONCEPT MOD",
        "CODE",
        ("370129005", "SCT", "Measurement Method"),
    );
    site_mod.put_items(
        tag::CONCEPT_CODE_SEQUENCE,
        vec![coded("123", "99TEST", "Modifier")],
    );
    let mut tumor = tracking("ROI #1", "1.2.826.0.1.3680043.10.100");
    tumor.push(finding("Tumor"));
    tumor.push(site);
    tumor.push(code_item_of(
        "CONTAINS",
        ("261665006", "SCT", "Grade"),
        ("1155720004", "SCT", "Grade 2"),
    ));
    tumor.push(region);
    let mut derived = code_item_of(
        "HAS CONCEPT MOD",
        ("121401", "DCM", "Derivation"),
        ("373098007", "SCT", "Mean"),
    );
    derived.put_text(tag::RELATIONSHIP_TYPE, Vr::CS, "HAS CONCEPT MOD");
    tumor.push(num("Intensity", "128.5", "[hnsf'U]", vec![derived]));
    tumor.push(num("Area", "12.5", "mm2", vec![]));
    tumor.push(num("Cells", "40", "1", vec![]));
    let mut note = item("CONTAINS", "TEXT", ("121106", "DCM", "Comment"));
    note.put_text(tag::TEXT_VALUE, Vr::UT, "Checked");
    tumor.push(note);
    let mut point = tracking("ROI #2", "1.2.826.0.1.3680043.10.101");
    point.push(finding("Mitosis"));
    point.push(scoord3d("POINT", &mm(&g, &[[500.25, 600.75]]), FRAME));
    let mut ellipse = tracking("", "1.2.826.0.1.3680043.10.102");
    // Axes along the image's, in a slide whose orientation is not aligned
    // with the slide's axes: the writer used the slide's axes as they are.
    let ellipse_points = [
        [700.0, 400.0],
        [900.0, 400.0],
        [800.0, 350.0],
        [800.0, 450.0],
    ];
    ellipse.push(scoord3d("ELLIPSE", &mm(&g, &ellipse_points), FRAME));
    let mut points3d = tracking("Cells", "1.2.826.0.1.3680043.10.103");
    points3d.push(finding("Lymphocyte"));
    points3d.push(scoord3d(
        "MULTIPOINT",
        &mm(&g, &[[10.0, 10.0], [20.0, 20.0], [30.0, 30.0]]),
        FRAME,
    ));
    let mut line = tracking("Invasive front", "1.2.826.0.1.3680043.10.104");
    line.push(scoord3d(
        "POLYLINE",
        &mm(&g, &[[0.0, 0.0], [50.0, 60.0]]),
        FRAME,
    ));
    let mut ellipsoid = tracking("Blob", "1.2.826.0.1.3680043.10.105");
    ellipsoid.push(scoord3d("ELLIPSOID", &[0.0; 18], FRAME));
    let groups = vec![
        group(tumor),
        group(point),
        group(ellipse),
        group(points3d),
        group(line),
        group(ellipsoid),
    ];
    report(SOP_CLASS_UID, groups, |_| {})
}

#[test]
fn a_report_of_slim_or_highdicom_is_placed_by_its_frame_of_reference() {
    let bytes = write(&slim_report(), SOP_CLASS_UID);
    let doc = parse_for(&bytes, "case", &slide_props()).unwrap();
    assert_eq!(doc.blocked, None);
    let annotations: Vec<(&str, &ImportAnnotation)> = doc
        .layers
        .iter()
        .flat_map(|l| l.annotations.iter().map(move |a| (l.name.as_str(), a)))
        .collect();
    let of = |name: &str| {
        annotations
            .iter()
            .filter(|(_, a)| a.name == name)
            .copied()
            .collect::<Vec<_>>()
    };
    // Tracking identifiers are names, findings classes and layers.
    let (layer, tumor) = of("ROI #1")[0];
    assert_eq!(layer, "Tumor");
    assert_eq!(tumor.class.as_deref(), Some("Tumor"));
    let Geometry::Polygon { exterior, holes } = &tumor.geometry else {
        panic!("{:?}", tumor.geometry)
    };
    assert!(holes.is_empty());
    // The closing point is not a vertex.
    assert_eq!(exterior.len(), 4);
    assert!(near_points(
        exterior,
        &[
            [100.0, 100.0],
            [300.0, 100.0],
            [300.0, 250.0],
            [100.0, 250.0]
        ]
    ));
    // Measurements and evaluations become properties, the comment too.
    let property = |a: &ImportAnnotation, key: &str| {
        a.properties
            .iter()
            .find(|(k, _)| k == key)
            .map(|(_, v)| v.clone())
    };
    assert_eq!(property(tumor, "Area [mm2]").as_deref(), Some("12.5"));
    assert_eq!(
        property(tumor, "Intensity (Mean) [[hnsf'U]]").as_deref(),
        Some("128.5")
    );
    assert_eq!(property(tumor, "Cells").as_deref(), Some("40"));
    assert_eq!(property(tumor, "Finding Site").as_deref(), Some("Lung"));
    assert_eq!(property(tumor, "Grade").as_deref(), Some("Grade 2"));
    assert_eq!(property(tumor, "Comment").as_deref(), Some("Checked"));
    assert_eq!(
        property(tumor, "Tracking Unique Identifier").as_deref(),
        Some("1.2.826.0.1.3680043.10.100")
    );
    // Points, an unnamed ellipse, a multipoint's points, a line.
    let (layer, point) = of("ROI #2")[0];
    assert_eq!(layer, "Mitosis");
    assert!(same_shape(
        &point.geometry,
        &Geometry::Point {
            x: 500.25,
            y: 600.75
        }
    ));
    let (layer, ellipse) = of("")[0];
    assert_eq!(layer, "case");
    assert!(
        same_shape(
            &ellipse.geometry,
            &Geometry::Ellipse {
                cx: 800.0,
                cy: 400.0,
                rx: 100.0,
                ry: 50.0
            }
        ),
        "{:?}",
        ellipse.geometry
    );
    let cells = of("Cells");
    assert_eq!(cells.len(), 3);
    assert!(
        cells
            .iter()
            .all(|(l, a)| *l == "Lymphocyte" && matches!(a.geometry, Geometry::Point { .. }))
    );
    let (_, line) = of("Invasive front")[0];
    assert!(same_shape(
        &line.geometry,
        &Geometry::Polyline {
            points: vec![[0.0, 0.0], [50.0, 60.0]]
        }
    ));
    // Ellipsoids are no planar shapes.
    assert!(
        doc.skipped.keys().any(|k| k.contains("ELLIPSOID")),
        "{:?}",
        doc.skipped
    );
    // It belongs to the slide by its frame of reference.
    let reference = doc.slide.dicom.clone().unwrap();
    let (text, mismatch) = match_slide(&reference, &slide_props());
    assert!(!mismatch && text.contains("frame of reference"), "{text}");
    // As highdicom writes it in implicit VR too.
    let meta = part10::FileMeta {
        sop_class_uid: SOP_CLASS_UID,
        sop_instance_uid: "1.2.3.4.5",
        implementation_class_uid: IMPLEMENTATION_CLASS_UID,
        implementation_version_name: "TEST",
    };
    let implicit = part10::write_implicit(&meta, &slim_report()).unwrap();
    assert_eq!(read(&implicit).syntax, Syntax::ImplicitLittle);
    let again = parse_for(&implicit, "case", &slide_props()).unwrap();
    assert_eq!(again.annotation_count(), doc.annotation_count());
    assert_eq!(again.layers, doc.layers);
}

/// An annotation with 2D regions, and the kinds of references they have.
fn two_d_report(interpretation: &str, frame: Option<&str>, instance: &str) -> DataSet {
    let shapes: Vec<(&str, Vec<f32>)> = vec![
        ("POINT", vec![10.5, 20.5]),
        ("MULTIPOINT", vec![1.0, 2.0, 3.0, 4.0]),
        // A closed polyline is a polygon; an open one a line.
        (
            "POLYLINE",
            vec![100.0, 100.0, 200.0, 100.0, 200.0, 200.0, 100.0, 100.0],
        ),
        ("POLYLINE", vec![0.0, 0.0, 50.0, 10.0]),
        ("CIRCLE", vec![400.0, 300.0, 410.0, 300.0]),
        (
            "ELLIPSE",
            vec![50.0, 50.0, 150.0, 50.0, 100.0, 30.0, 100.0, 70.0],
        ),
        // Rotated 45°: a polygon.
        (
            "ELLIPSE",
            vec![500.0, 500.0, 540.0, 540.0, 530.0, 510.0, 510.0, 530.0],
        ),
        ("POLYGON", vec![600.0, 600.0, 700.0, 600.0, 650.0, 650.0]),
        ("SPHERE", vec![1.0, 2.0]),
        ("POINT", vec![1.0, 2.0, 3.0]),
    ];
    let groups = shapes
        .into_iter()
        .enumerate()
        .map(|(i, (graphic, data))| {
            let mut items = tracking(&format!("Shape {i}"), &format!("1.2.3.{i}"));
            items.push(scoord(graphic, &data, instance, interpretation, frame));
            group(items)
        })
        .collect();
    report("1.2.840.10008.5.1.4.1.1.88.33", groups, |_| {})
}

#[test]
fn two_d_regions_are_read_relative_to_the_image_they_are_selected_from() {
    let bytes = write(
        &two_d_report("VOLUME", None, INSTANCE),
        "1.2.840.10008.5.1.4.1.1.88.33",
    );
    let doc = parse_for(&bytes, "case", &slide_props()).unwrap();
    assert_eq!(doc.blocked, None);
    let all: Vec<&ImportAnnotation> = doc.layers.iter().flat_map(|l| &l.annotations).collect();
    let shape = |i: usize| {
        all.iter()
            .filter(|a| a.name == format!("Shape {i}"))
            .map(|a| a.geometry.clone())
            .collect::<Vec<_>>()
    };
    assert_eq!(shape(0), [Geometry::Point { x: 10.5, y: 20.5 }]);
    assert_eq!(
        shape(1),
        [
            Geometry::Point { x: 1.0, y: 2.0 },
            Geometry::Point { x: 3.0, y: 4.0 }
        ]
    );
    assert_eq!(
        shape(2),
        [Geometry::Polygon {
            exterior: vec![[100.0, 100.0], [200.0, 100.0], [200.0, 200.0]],
            holes: vec![]
        }]
    );
    assert_eq!(
        shape(3),
        [Geometry::Polyline {
            points: vec![[0.0, 0.0], [50.0, 10.0]]
        }]
    );
    assert_eq!(
        shape(4),
        [Geometry::Ellipse {
            cx: 400.0,
            cy: 300.0,
            rx: 10.0,
            ry: 10.0
        }]
    );
    assert_eq!(
        shape(5),
        [Geometry::Ellipse {
            cx: 100.0,
            cy: 50.0,
            rx: 50.0,
            ry: 20.0
        }]
    );
    let Geometry::Polygon { exterior, .. } = &shape(6)[0] else {
        panic!("{:?}", shape(6))
    };
    assert_eq!(exterior.len(), 64);
    assert!(
        exterior
            .iter()
            .any(|p| near(p[0], 540.0) && near(p[1], 540.0))
    );
    assert_eq!(
        shape(7),
        [Geometry::Polygon {
            exterior: vec![[600.0, 600.0], [700.0, 600.0], [650.0, 650.0]],
            holes: vec![]
        }]
    );
    // An unknown type and a wrong number of points are skipped with
    // reasons; the rotated ellipse is told.
    assert!(shape(8).is_empty() && shape(9).is_empty());
    assert_eq!(doc.skipped.len(), 2, "{:?}", doc.skipped);
    assert!(doc.skipped.keys().any(|k| k.contains("SPHERE")));
    assert!(
        doc.skipped
            .keys()
            .any(|k| k.contains("unusable coordinates"))
    );
    assert!(
        doc.warnings
            .iter()
            .any(|w| w.contains("1 rectangle or ellipse"))
    );
    // The image it is drawn on, checked like for bulk annotations.
    let reference = doc.slide.dicom.unwrap();
    assert_eq!(reference.instances, [INSTANCE]);
    assert!(reference.frame_of_reference.is_none());
    let (text, mismatch) = match_slide(&reference, &slide_props());
    assert!(!mismatch && text.contains("its DICOM image"), "{text}");
    let other = two_d_report("VOLUME", None, "1.2.826.0.1.3680043.10.9");
    let doc = parse_for(
        &write(&other, "1.2.840.10008.5.1.4.1.1.88.33"),
        "x",
        &slide_props(),
    )
    .unwrap();
    let (text, mismatch) = match_slide(&doc.slide.dicom.unwrap(), &slide_props());
    assert!(mismatch && text.contains("another image"), "{text}");
    // Regions in frame coordinates are skipped with the reason: those of
    // "FRAME", and of no interpretation with frame numbers.
    for (interpretation, frame) in [("FRAME", None), ("", Some("5")), ("FRAME", Some("5"))] {
        let file = write(
            &two_d_report(interpretation, frame, INSTANCE),
            "1.2.840.10008.5.1.4.1.1.88.33",
        );
        let doc = parse_for(&file, "x", &slide_props()).unwrap();
        assert_eq!(doc.annotation_count(), 0, "{interpretation}");
        assert!(
            doc.skipped.keys().any(|k| k.contains("single frame")),
            "{:?}",
            doc.skipped
        );
    }
    // Without either, they are taken relative to the whole image, and the
    // user is told.
    let file = write(
        &two_d_report("", None, INSTANCE),
        "1.2.840.10008.5.1.4.1.1.88.33",
    );
    let doc = parse_for(&file, "x", &slide_props()).unwrap();
    assert!(doc.annotation_count() > 0);
    assert!(
        doc.warnings
            .iter()
            .any(|w| w.contains("Pixel Origin Interpretation")),
        "{:?}",
        doc.warnings
    );
    // An unknown interpretation is taken that way too, with a warning.
    let file = write(
        &two_d_report("MATRIX", None, INSTANCE),
        "1.2.840.10008.5.1.4.1.1.88.33",
    );
    let doc = parse_for(&file, "x", &slide_props()).unwrap();
    assert!(
        doc.warnings.iter().any(|w| w.contains("MATRIX")),
        "{:?}",
        doc.warnings
    );
}

#[test]
fn references_are_resolved_by_position() {
    // The image is in an Image Library (TID 1600) and referred to by its
    // position: the root (1), its second child (the library), its first.
    let mut image = item("CONTAINS", "IMAGE", NO_NAME);
    let mut reference = DataSet::new();
    reference.put_text(tag::REFERENCED_SOP_CLASS_UID, Vr::UI, WSI);
    reference.put_text(tag::REFERENCED_SOP_INSTANCE_UID, Vr::UI, INSTANCE);
    image.put_items(tag::REFERENCED_SOP_SEQUENCE, vec![reference]);
    let mut library = item("CONTAINS", "CONTAINER", ("111028", "DCM", "Image Library"));
    library.put_text(tag::CONTINUITY_OF_CONTENT, Vr::CS, "SEPARATE");
    library.put_items(tag::CONTENT_SEQUENCE, vec![image]);
    let mut selected = DataSet::new();
    selected.put_text(tag::RELATIONSHIP_TYPE, Vr::CS, "SELECTED FROM");
    selected.put_bytes(
        tag::REFERENCED_CONTENT_ITEM_IDENTIFIER,
        Vr::UL,
        [1u32, 2, 1].iter().flat_map(|v| v.to_le_bytes()).collect(),
    );
    let mut region = item("CONTAINS", "SCOORD", REGION);
    region.put_text(tag::GRAPHIC_TYPE, Vr::CS, "POINT");
    region.put_f32s(tag::GRAPHIC_DATA, Vr::FL, &[7.0, 9.0]);
    region.put_text(tag::PIXEL_ORIGIN_INTERPRETATION, Vr::CS, "VOLUME");
    region.put_items(tag::CONTENT_SEQUENCE, vec![selected]);
    let mut items = tracking("Point", "1.2.3.4");
    items.push(region);
    let root = report(SOP_CLASS_UID, vec![group(items)], |root| {
        let mut children = root.items(tag::CONTENT_SEQUENCE).to_vec();
        children.insert(1, library);
        root.put_items(tag::CONTENT_SEQUENCE, children);
    });
    let doc = parse_for(&write(&root, SOP_CLASS_UID), "x", &slide_props()).unwrap();
    assert_eq!(doc.annotation_count(), 1);
    assert_eq!(doc.slide.dicom.unwrap().instances, [INSTANCE]);
    // Positions that lead nowhere or to the root leave the region without
    // a reference, which is read (like bulk annotations without one).
    for path in [vec![1u32, 9], vec![2, 1], vec![1, 1]] {
        let mut root = root.clone();
        let mut groups = groups_of(&root)
            .into_iter()
            .cloned()
            .collect::<Vec<DataSet>>();
        let mut region = child(&groups[0], "SCOORD", "Image Region").clone();
        let mut selected = DataSet::new();
        selected.put_text(tag::RELATIONSHIP_TYPE, Vr::CS, "SELECTED FROM");
        selected.put_bytes(
            tag::REFERENCED_CONTENT_ITEM_IDENTIFIER,
            Vr::UL,
            path.iter().flat_map(|v| v.to_le_bytes()).collect(),
        );
        region.put_items(tag::CONTENT_SEQUENCE, vec![selected]);
        let mut items = groups[0].items(tag::CONTENT_SEQUENCE).to_vec();
        let last = items.len() - 1;
        items[last] = region;
        groups[0].put_items(tag::CONTENT_SEQUENCE, items);
        root = report(SOP_CLASS_UID, groups, |_| {});
        let doc = parse_for(&write(&root, SOP_CLASS_UID), "x", &slide_props()).unwrap();
        assert_eq!(doc.annotation_count(), 1, "{path:?}");
        assert!(doc.slide.dicom.unwrap().instances.is_empty(), "{path:?}");
    }
}

#[test]
fn measurements_on_coordinates_are_read_where_no_region_is_given() {
    let g = geometry();
    // A TID 1501 group whose length is inferred from a line (TID 300).
    let mut length = num("Length", "1.5", "mm", vec![]);
    let mut line = item("INFERRED FROM", "SCOORD3D", ("121055", "DCM", "Path"));
    line.put_text(tag::GRAPHIC_TYPE, Vr::CS, "POLYLINE");
    line.put_f32s(
        tag::GRAPHIC_DATA,
        Vr::FL,
        &mm(&g, &[[0.0, 0.0], [6000.0, 0.0]]),
    );
    line.put_text(tag::REFERENCED_FRAME_OF_REFERENCE_UID, Vr::UI, FRAME);
    length.put_items(tag::CONTENT_SEQUENCE, vec![line]);
    let mut items = tracking("RECIST", "1.2.826.0.1.3680043.10.200");
    items.push(finding("Lesion"));
    items.push(length);
    let mut no_geometry = tracking("Score", "1.2.826.0.1.3680043.10.201");
    no_geometry.push(num("Ki-67 index", "12", "%", vec![]));
    let root = report(
        "1.2.840.10008.5.1.4.1.1.88.35",
        vec![group(items), group(no_geometry)],
        |_| {},
    );
    let doc = parse_for(
        &write(&root, "1.2.840.10008.5.1.4.1.1.88.35"),
        "x",
        &slide_props(),
    )
    .unwrap();
    assert_eq!(doc.annotation_count(), 1);
    let a = &doc.layers[0].annotations[0];
    assert_eq!(a.name, "RECIST");
    assert_eq!(a.class.as_deref(), Some("Lesion"));
    assert!(same_shape(
        &a.geometry,
        &Geometry::Polyline {
            points: vec![[0.0, 0.0], [6000.0, 0.0]]
        }
    ));
    assert!(
        a.properties
            .contains(&("Length [mm]".to_string(), "1.5".to_string()))
    );
    // The group without any coordinates is told.
    assert!(
        doc.skipped
            .keys()
            .any(|k| k.contains("without spatial coordinates")),
        "{:?}",
        doc.skipped
    );
    // A finding category names the class where no finding does.
    let category = code_item_of(
        "CONTAINS",
        ("276214006", "SCT", "Finding category"),
        ("4147007", "SCT", "Mass"),
    );
    let mut items = tracking("A", "1.2.826.0.1.3680043.10.202");
    items.push(category);
    items.push(scoord3d("POINT", &mm(&g, &[[5.0, 5.0]]), FRAME));
    let root = report(SOP_CLASS_UID, vec![group(items)], |_| {});
    let doc = parse_for(&write(&root, SOP_CLASS_UID), "x", &slide_props()).unwrap();
    assert_eq!(doc.layers[0].name, "Mass");
    assert_eq!(doc.layers[0].annotations[0].class.as_deref(), Some("Mass"));
}

#[test]
fn reports_that_cannot_be_placed_say_why() {
    let bytes = write(&slim_report(), SOP_CLASS_UID);
    let blocked = |props: &PropertyMap| parse_for(&bytes, "case", props).unwrap().blocked;
    // Not a DICOM slide, or one without its geometry: the preview says so.
    let reason = blocked(&PropertyMap::new()).unwrap();
    assert!(reason.contains("not a DICOM image"), "{reason}");
    let mut props = slide_props();
    props.retain(|k, _| !k.starts_with("dicom.ImageOrientationSlide"));
    let reason = blocked(&props).unwrap();
    assert!(reason.contains("Image Orientation (Slide)"), "{reason}");
    let mut props = slide_props();
    props.retain(|k, _| !k.starts_with("dicom.TotalPixelMatrixOriginSequence"));
    let reason = blocked(&props).unwrap();
    assert!(
        reason.contains("Total Pixel Matrix Origin Sequence"),
        "{reason}"
    );
    // Another slide's frame of reference.
    let mut props = slide_props();
    props.insert("dicom.FrameOfReferenceUID".into(), "1.2.3.4.5".into());
    let reason = blocked(&props).unwrap();
    assert!(reason.contains("another frame of reference"), "{reason}");
    // eov's own report, of other annotations in private attributes, too.
    let out = exported();
    let reason = parse_for(&out.bytes, "case", &props)
        .unwrap()
        .blocked
        .unwrap();
    assert!(reason.contains("another frame of reference"), "{reason}");
    // A report of several slides gives the ones of this slide and skips
    // the rest.
    let mut items = tracking("Elsewhere", "1.2.826.0.1.3680043.10.300");
    items.push(scoord3d("POINT", &[1.0, 2.0, 0.0], "1.2.3.4.5"));
    let mut mine = tracking("Here", "1.2.826.0.1.3680043.10.301");
    mine.push(scoord3d("POINT", &mm(&geometry(), &[[5.0, 6.0]]), FRAME));
    let root = report(SOP_CLASS_UID, vec![group(items), group(mine)], |_| {});
    let doc = parse_for(&write(&root, SOP_CLASS_UID), "case", &slide_props()).unwrap();
    assert_eq!(doc.blocked, None);
    assert_eq!(doc.annotation_count(), 1);
    assert!(
        doc.skipped
            .keys()
            .any(|k| k.contains("another DICOM slide")),
        "{:?}",
        doc.skipped
    );
    // A report with 2D and 3D regions keeps the 2D ones where the 3D ones
    // cannot be placed.
    let mut items = tracking("2D", "1.2.826.0.1.3680043.10.302");
    items.push(scoord("POINT", &[5.0, 6.0], INSTANCE, "VOLUME", None));
    let mut other = tracking("3D", "1.2.826.0.1.3680043.10.303");
    other.push(scoord3d("POINT", &[1.0, 2.0, 0.0], FRAME));
    let root = report(SOP_CLASS_UID, vec![group(items), group(other)], |_| {});
    let mut no_geometry = slide_props();
    no_geometry.retain(|k, _| !k.starts_with("dicom.ImageOrientationSlide"));
    let doc = parse_for(&write(&root, SOP_CLASS_UID), "case", &no_geometry).unwrap();
    assert_eq!(doc.blocked, None);
    assert_eq!(doc.annotation_count(), 1);
    assert!(
        doc.skipped
            .keys()
            .any(|k| k.contains("cannot be placed on this slide")),
        "{:?}",
        doc.skipped
    );
    // Without properties (no slide), a 3D-only report cannot be placed.
    assert!(
        super::super::parse(&bytes, "case")
            .unwrap()
            .blocked
            .is_some()
    );
}

#[test]
fn unusable_reports_are_refused_with_a_reason() {
    let point = || {
        let mut items = tracking("A", "1.2.3.4");
        items.push(scoord3d("POINT", &[1.0, 2.0, 0.0], FRAME));
        group(items)
    };
    let cases: Vec<(DataSet, &str, &str)> = vec![
        // Basic Text SR has no coordinates.
        (
            report("1.2.840.10008.5.1.4.1.1.88.11", vec![point()], |_| {}),
            "1.2.840.10008.5.1.4.1.1.88.11",
            "eov does not read",
        ),
        // Key Object Selection, Radiation Dose SR: other kinds.
        (
            report("1.2.840.10008.5.1.4.1.1.88.59", vec![point()], |_| {}),
            "1.2.840.10008.5.1.4.1.1.88.59",
            "eov does not read",
        ),
        (
            report(SOP_CLASS_UID, vec![], |_| {}),
            SOP_CLASS_UID,
            "no measurement groups",
        ),
        // Findings that are not measurement groups.
        (
            report(SOP_CLASS_UID, vec![], |root| {
                let mut finding = item("CONTAINS", "CODE", ("121071", "DCM", "Finding"));
                finding.put_items(
                    tag::CONCEPT_CODE_SEQUENCE,
                    vec![coded("108369006", "SCT", "Tumor")],
                );
                let mut children = root.items(tag::CONTENT_SEQUENCE).to_vec();
                children.push(finding);
                root.put_items(tag::CONTENT_SEQUENCE, children);
            }),
            SOP_CLASS_UID,
            "no measurement groups",
        ),
        (
            report(
                SOP_CLASS_UID,
                vec![{
                    let mut items = tracking("A", "1.2.3.4");
                    items.push(num("Score", "1", "1", vec![]));
                    group(items)
                }],
                |_| {},
            ),
            SOP_CLASS_UID,
            "no image regions",
        ),
    ];
    for (root, sop_class, expected) in cases {
        let error = parse_for(&write(&root, sop_class), "x", &slide_props()).unwrap_err();
        assert!(error.contains(expected), "{expected}: {error}");
    }
    // Through the format detection: a structured report of this plugin's
    // kind is read, the refusals of other DICOM objects name both kinds.
    let error = super::super::parse_for(
        &{
            let mut ds = DataSet::new();
            ds.put_text(tag::SOP_CLASS_UID, Vr::UI, "1.2.840.10008.5.1.4.1.1.2");
            write(&ds, "1.2.840.10008.5.1.4.1.1.2")
        },
        "x",
        &slide_props(),
    )
    .unwrap_err();
    assert!(error.contains("structured reports"), "{error}");
    let doc = crate::formats::parse(
        &write(&slim_report(), SOP_CLASS_UID),
        "case.dcm",
        &slide_props(),
    )
    .unwrap();
    assert_eq!(doc.format, "DICOM structured report");
}

#[test]
fn malformed_reports_never_panic_and_say_what_is_wrong() {
    let g = geometry();
    // Coordinates that are not whole points, not finite, or empty.
    let bad: Vec<DataSet> = vec![
        scoord3d("POINT", &[1.0, 2.0], FRAME),
        scoord3d("POLYGON", &[1.0, 2.0, 0.0, 3.0], FRAME),
        scoord3d("POINT", &[f32::NAN, 1.0, 0.0], FRAME),
        scoord3d("ELLIPSE", &mm(&g, &[[1.0, 1.0]]), FRAME),
        scoord3d("", &mm(&g, &[[1.0, 1.0]]), FRAME),
        {
            let mut region = scoord3d("POINT", &[], FRAME);
            region.remove(tag::GRAPHIC_DATA);
            region
        },
        {
            let mut region = scoord3d("POINT", &mm(&g, &[[1.0, 1.0]]), FRAME);
            region.put_bytes(tag::GRAPHIC_DATA, Vr::FL, vec![1, 2, 3]);
            region
        },
    ];
    let mut items: Vec<DataSet> = bad
        .into_iter()
        .enumerate()
        .map(|(i, region)| {
            let mut t = tracking("", &format!("1.2.3.{i}"));
            t.push(region);
            group(t)
        })
        .collect();
    let mut fine = tracking("", "1.2.3.99");
    fine.push(scoord3d("POINT", &mm(&g, &[[1.0, 1.0]]), FRAME));
    items.push(group(fine));
    // A group whose children have no relationship types, and a container
    // that is not a group.
    let mut bare = item("", "CONTAINER", ("125007", "DCM", "Measurement Group"));
    bare.put_items(
        tag::CONTENT_SEQUENCE,
        vec![scoord3d("POINT", &mm(&g, &[[9.0, 9.0]]), FRAME)],
    );
    items.push(bare);
    items.push(item(
        "CONTAINS",
        "CONTAINER",
        ("126011", "DCM", "Derived Imaging Measurements"),
    ));
    let root = report(SOP_CLASS_UID, items, |_| {});
    let doc = parse_for(&write(&root, SOP_CLASS_UID), "x", &slide_props()).unwrap();
    assert_eq!(doc.annotation_count(), 2, "{:?}", doc.layers);
    assert_eq!(doc.skipped.values().sum::<usize>(), 7, "{:?}", doc.skipped);
    // Cycles of references, broken content and truncated files never panic.
    let bytes = write(&slim_report(), SOP_CLASS_UID);
    for end in (0..bytes.len()).step_by(7) {
        let _ = parse_for(&bytes[..end], "x", &slide_props());
    }
    let mut seed: u64 = 0x2545_F491_4F6C_DD1D;
    let mut next = || {
        seed ^= seed << 13;
        seed ^= seed >> 7;
        seed ^= seed << 17;
        seed
    };
    let exported = exported().bytes;
    let implicit = {
        let meta = part10::FileMeta {
            sop_class_uid: SOP_CLASS_UID,
            sop_instance_uid: "1.2.3.4.5",
            implementation_class_uid: IMPLEMENTATION_CLASS_UID,
            implementation_version_name: "TEST",
        };
        part10::write_implicit(&meta, &slim_report()).unwrap()
    };
    for source in [&bytes, &exported, &implicit] {
        for _ in 0..3_000 {
            let mut damaged = source.clone();
            for _ in 0..(next() % 8 + 1) {
                let at = 132 + (next() as usize) % (damaged.len() - 132);
                damaged[at] = next() as u8;
            }
            let _ = parse_for(&damaged, "x", &slide_props());
        }
    }
}

#[test]
fn private_attributes_are_optional_and_checked() {
    // Damaged private attributes are told and the content alone is read.
    let file = read(&exported().bytes);
    let mut ds = file.dataset.clone();
    put_private(&mut ds, PRIVATE_REPORT, "{\"format\": \"something else\"}");
    let doc = parse_for(&write(&ds, SOP_CLASS_UID), "case", &slide_props()).unwrap();
    assert!(
        doc.warnings
            .iter()
            .any(|w| w.contains("private attributes")),
        "{:?}",
        doc.warnings
    );
    assert!(doc.layers.iter().any(|l| l.name == "Tumour"));
    assert!(doc.annotation_count() >= 6);
    // An annotation edited by another program keeps its other attributes:
    // the layer of its Tracking Unique Identifier is found again.
    let uid = {
        let groups = groups_of(&file.dataset);
        child(groups[0], "UIDREF", "Tracking Unique Identifier")
            .text(tag::UID)
            .unwrap()
    };
    let report: PrivateReport =
        serde_json::from_str(&private_text(&file.dataset, PRIVATE_REPORT).unwrap()).unwrap();
    assert!(report.annotations.iter().any(|a| a.uid == uid));
    assert_eq!(report.frame_of_reference, FRAME);
    assert_eq!(report.extra.len(), 2);
    assert_eq!(report.layers.len(), 2);
    // Class codes are stable (as eov matches class names, whatever their
    // case) and specific to the class; their meaning is the class name.
    let code = |name: &str| Coded::of(&class_code(name)).unwrap();
    assert_eq!(code("Tumour").value, code("tumour").value);
    assert_ne!(code("Tumour").value, code("Stroma").value);
    assert_eq!(code("Tumour").value.len(), 16);
    assert_eq!(code(" Tumour ").meaning, "Tumour");
    // The tracking identifier of an id that is no UUID is a UID too.
    let uid = tracking_uid("not a uuid");
    assert!(is_uid(&uid) && uid.starts_with("2.25."));
    assert_eq!(uid, tracking_uid("not a uuid"));
    assert_ne!(uid, tracking_uid("other"));
    let id = "0a1b2c3d-4e5f-4a7b-8c9d-0e1f2a3b4c5d";
    assert_eq!(
        tracking_uid(id),
        format!("2.25.{}", uuid::Uuid::parse_str(id).unwrap().as_u128())
    );
}
