//! DICOM Structured Reports (SR) with image annotations: measurement
//! reports (TID 1500 of PS3.16) whose measurement groups locate their
//! findings with spatial coordinates, import and export.
//!
//! # Export
//!
//! eov writes a Comprehensive 3D SR (SOP class
//! 1.2.840.10008.5.1.4.1.1.88.34, modality SR) in the shape Slim writes and
//! reads, which highdicom reads too:
//!
//! - The root is an Imaging Measurement Report (TID 1500). Its observation
//!   context (TID 1001) names the person observer (the *Author* setting,
//!   with the *Organization*) when there is one, and eov as device observer
//!   (TID 1002–1004); when the slide describes exactly one specimen, the
//!   specimen is the subject (TID 1006 and 1009: Specimen UID, Specimen
//!   Identifier, Specimen Container Identifier), else the subject is the
//!   patient (Slim shows only reports about a specimen). The procedure
//!   reported is (112703, DCM, "Whole Slide Imaging").
//! - Its Imaging Measurements container holds one Planar ROI measurement
//!   group (TID 1410) per annotation: the annotation's name as Tracking
//!   Identifier, a Tracking Unique Identifier made from the annotation's
//!   id (the same in every export), its class as Finding — a code of eov's
//!   local coding scheme `99EOV` whose meaning is the class name (cut to
//!   the 64 characters of LO), since eov classes are names, not codes — and
//!   its shape as Image Region, an SCOORD3D in the slide's frame of
//!   reference: points and the anchors of text labels as POINTs, polygons
//!   (their outer ring) and rectangles as POLYGONs (the first point
//!   repeated at the end, as PS3.3 C.18.9 requires), ellipses as ELLIPSEs
//!   (the ends of the major axis, then of the minor axis).
//! - TID 1410 allows no MULTIPOINT, POLYLINE or ELLIPSOID region in 3D, and
//!   regions in 2D (SCOORD, on one image) in the same report would break
//!   viewers that read only 3D ones (Slim), so lines and arrows are not in
//!   the report's content; nor are holes, descriptions and statuses. They
//!   are kept in eov's private attributes (below) and the export's notice
//!   says what other viewers will not see.
//! - Coordinates are (x, y, z) in millimetres, 32-bit floats (finer than
//!   0.01 µm anywhere on a 76 mm slide), converted from level-0 pixels as
//!   [`slide`] describes. When the slide's image is rotated against its
//!   slide coordinate system (direction cosines other than 0 and ±1),
//!   ellipses are written as polygons of 64 vertices, because their axes
//!   would not stay perpendicular in 32-bit floats, which
//!   dicom-microscopy-viewer refuses; eov reads them back as ellipses.
//! - The report joins the slide's study (its patient and study attributes
//!   copied, as the objects of one study must) and lists the slide's image
//!   in the Current Requested Procedure Evidence Sequence.
//! - eov's private attributes (creator "EOV ANNOTATIONS", group 0077): the
//!   slide at (0077,xx01), as for bulk annotations, and at (0077,xx03) the
//!   layers (name, colour, notes, role, visibility), the classes (full name
//!   and colour), for each annotation in the content (by its Tracking
//!   Unique Identifier) its layer, class, kind of shape (text, rectangle,
//!   ellipse), description, status and holes, and the lines and arrows,
//!   all in the report's millimetres, as JSON. Authors, comments,
//!   properties and times are not exported.
//!
//! The data set is written in explicit VR little endian, or in implicit VR
//! little endian when a region has more points than explicit VR's 16-bit
//! lengths allow (5461), which every DICOM reader reads too.
//!
//! A report needs a DICOM slide: SCOORD3D needs its frame of reference and
//! the attributes that place its pixels in it, and SCOORD needs an image to
//! be selected from. Without them no valid report can be written, and the
//! export is refused with the reason, pointing to bulk annotations.
//!
//! # Import
//!
//! Enhanced, Comprehensive, Comprehensive 3D and Extensible SR documents
//! are read. Their measurement groups (125007, DCM), wherever they are in
//! the content tree (TID 1500 has them in its Imaging Measurements
//! container: TID 1410, 1411 and 1501 groups alike), each give annotations:
//!
//! - the regions the group contains directly (SCOORD and SCOORD3D, as TID
//!   1410 and 1411 have them), else those its measurements are inferred
//!   from (TID 1501 with TID 300 measurements on coordinates);
//! - 2D coordinates (SCOORD) are (column, row) pixels of the image they
//!   are SELECTED FROM (Pixel Origin Interpretation VOLUME: the total pixel
//!   matrix), checked against the open slide like bulk annotations;
//!   coordinates relative to single frames are skipped;
//! - 3D coordinates (SCOORD3D) are millimetres in a frame of reference: in
//!   the slide's, they are placed with its geometry; in another, they are
//!   skipped (the whole file is refused when nothing else is left), and a
//!   slide that is not a DICOM image, or lacks the geometry, cannot place
//!   them (the preview says why);
//! - POINT becomes a point, MULTIPOINT one point per location, POLYLINE a
//!   line (in 2D, a polygon when its last point repeats its first, as
//!   PS3.3 C.18.6 defines), POLYGON a polygon, CIRCLE and ELLIPSE an
//!   ellipse (a polygon when not aligned with the image axes); ELLIPSOID
//!   and unknown graphic types are skipped with the reason;
//! - the Tracking Identifier is the annotation's name, the Finding (else
//!   the Finding category) its class, and the group's measurements, coded
//!   and text evaluations (Finding Site among them) and Tracking Unique
//!   Identifier become annotation properties; annotations go to a layer
//!   per class (the file's name for unclassified ones), as bulk annotation
//!   groups do. Reports eov wrote get their layers, classes and
//!   everything else back from the private attributes.

pub mod slide;

use super::part10::{self, DataSet, Vr};
use super::{
    Code, Export, IMPLEMENTATION_CLASS_UID, IMPLEMENTATION_VERSION_NAME, MAX_ANNOTATIONS,
    PRIVATE_SLIDE, Reference, Source, WSI_SOP_CLASS_UID, code_item, date_time, is_uid, join_and,
    new_uid, private_slide_hint, private_text, put_private, short_text, tag,
};
use crate::formats::eov::{ExportOptions, ExportSlide, coordinates, slide_json};
use crate::formats::{ImportAnnotation, ImportDoc, ImportLayer};
use crate::model::{
    Annotation, Bounds, Class, Color, Geometry, GeometryKind, Layer, LayerRole, Status,
};
use eov_plugin_api::i18n::{isolate, tr};
use eov_plugin_api::protocol::PropertyMap;
use serde::{Deserialize, Serialize};
use serde_json::json;
use sha2::{Digest, Sha256};
use slide::{SlideGeometry, Specimen, Unplaceable};
use std::collections::BTreeMap;

/// Comprehensive 3D SR Storage, the SOP class of exports.
pub const SOP_CLASS_UID: &str = "1.2.840.10008.5.1.4.1.1.88.34";
/// The structured reports that can hold image regions (SCOORD; SCOORD3D in
/// the 3D and Extensible ones).
const READ_SOP_CLASSES: [&str; 4] = [
    "1.2.840.10008.5.1.4.1.1.88.22", // Enhanced SR
    "1.2.840.10008.5.1.4.1.1.88.33", // Comprehensive SR
    SOP_CLASS_UID,                   // Comprehensive 3D SR
    "1.2.840.10008.5.1.4.1.1.88.35", // Extensible SR
];

/// eov's private description of a report's annotations, (0077,xx03).
const PRIVATE_REPORT: u16 = 0x03;
const REPORT_FORMAT: &str = "eov-annotations-dicom-sr";
/// eov's local coding scheme, for classes (PS3.16 8.2: local schemes'
/// designators begin with "99").
const LOCAL_SCHEME: &str = "99EOV";
/// Most properties an imported annotation gets from its group.
const MAX_GROUP_PROPERTIES: usize = 16;
/// Vertices of the polygon an ellipse becomes.
const ELLIPSE_VERTICES: usize = 64;

const fn dcm(value: &'static str, meaning: &'static str) -> Code {
    Code {
        value,
        scheme: "DCM",
        meaning,
    }
}

const IMAGING_MEASUREMENT_REPORT: Code = dcm("126000", "Imaging Measurement Report");
const IMAGING_MEASUREMENTS: Code = dcm("126010", "Imaging Measurements");
const MEASUREMENT_GROUP: Code = dcm("125007", "Measurement Group");
const TRACKING_IDENTIFIER: Code = dcm("112039", "Tracking Identifier");
const TRACKING_UID: Code = dcm("112040", "Tracking Unique Identifier");
const FINDING: Code = dcm("121071", "Finding");
const FINDING_CATEGORY: Code = Code {
    value: "276214006",
    scheme: "SCT",
    meaning: "Finding category",
};
const IMAGE_REGION: Code = dcm("111030", "Image Region");
const OBSERVER_TYPE: Code = dcm("121005", "Observer Type");
const PERSON: Code = dcm("121006", "Person");
const DEVICE: Code = dcm("121007", "Device");
const PERSON_OBSERVER_NAME: Code = dcm("121008", "Person Observer Name");
const PERSON_OBSERVER_ORGANIZATION: Code = dcm("121009", "Person Observer's Organization Name");
const DEVICE_OBSERVER_UID: Code = dcm("121012", "Device Observer UID");
const DEVICE_OBSERVER_NAME: Code = dcm("121013", "Device Observer Name");
const DEVICE_OBSERVER_MANUFACTURER: Code = dcm("121014", "Device Observer Manufacturer");
const DEVICE_OBSERVER_MODEL_NAME: Code = dcm("121015", "Device Observer Model Name");
const SUBJECT_CLASS: Code = dcm("121024", "Subject Class");
const SPECIMEN: Code = dcm("121027", "Specimen");
const SPECIMEN_UID: Code = dcm("121039", "Specimen UID");
const SPECIMEN_IDENTIFIER: Code = dcm("121041", "Specimen Identifier");
const SPECIMEN_CONTAINER_IDENTIFIER: Code = dcm("111700", "Specimen Container Identifier");
const PROCEDURE_REPORTED: Code = dcm("121058", "Procedure reported");
const WHOLE_SLIDE_IMAGING: Code = dcm("112703", "Whole Slide Imaging");

// ---------------------------------------------------------------------------
// eov's private attributes
// ---------------------------------------------------------------------------

/// What a report cannot hold of eov's annotations, kept for eov (and read
/// back). Coordinates are the report's: millimetres (x, y, z) in
/// `frame_of_reference`.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
struct PrivateReport {
    #[serde(default)]
    format: String,
    #[serde(default)]
    format_version: u32,
    #[serde(default)]
    frame_of_reference: String,
    #[serde(default)]
    layers: Vec<PrivateLayer>,
    #[serde(default)]
    classes: Vec<PrivateClass>,
    /// The annotations in the content, by Tracking Unique Identifier.
    #[serde(default)]
    annotations: Vec<PrivateEntry>,
    /// The annotations the content cannot hold (lines and arrows).
    #[serde(default)]
    extra: Vec<PrivateExtra>,
}

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
struct PrivateLayer {
    #[serde(default)]
    name: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    color: Option<String>,
    #[serde(default, skip_serializing_if = "String::is_empty")]
    notes: String,
    /// What the layer is for (`counts`, `fields`; empty for others).
    #[serde(default, skip_serializing_if = "String::is_empty")]
    role: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    visible: Option<bool>,
}

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
struct PrivateClass {
    #[serde(default)]
    name: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    color: Option<String>,
}

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
struct PrivateEntry {
    #[serde(default)]
    uid: String,
    #[serde(default)]
    layer: usize,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    class: Option<usize>,
    /// The eov shape kind, where the graphic type does not say it (`text`,
    /// `rectangle`, `ellipse`).
    #[serde(default, skip_serializing_if = "String::is_empty")]
    kind: String,
    #[serde(default, skip_serializing_if = "String::is_empty")]
    description: String,
    #[serde(default, skip_serializing_if = "String::is_empty")]
    status: String,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    holes: Vec<Vec<[f64; 3]>>,
}

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
struct PrivateExtra {
    #[serde(default)]
    layer: usize,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    class: Option<usize>,
    /// `polyline` or `arrow`.
    #[serde(default)]
    kind: String,
    #[serde(default, skip_serializing_if = "String::is_empty")]
    name: String,
    #[serde(default, skip_serializing_if = "String::is_empty")]
    description: String,
    #[serde(default, skip_serializing_if = "String::is_empty")]
    status: String,
    #[serde(default)]
    points: Vec<[f64; 3]>,
}

// ---------------------------------------------------------------------------
// Content items
// ---------------------------------------------------------------------------

fn coded(value: &str, scheme: &str, meaning: &str) -> DataSet {
    let mut item = DataSet::new();
    item.put_text(tag::CODE_VALUE, Vr::SH, value);
    item.put_text(tag::CODING_SCHEME_DESIGNATOR, Vr::SH, scheme);
    item.put_text(tag::CODE_MEANING, Vr::LO, meaning);
    item
}

/// A content item without its value.
fn content_item(relationship: Option<&str>, value_type: &str, concept: &Code) -> DataSet {
    let mut item = DataSet::new();
    if let Some(relationship) = relationship {
        item.put_text(tag::RELATIONSHIP_TYPE, Vr::CS, relationship);
    }
    item.put_text(tag::VALUE_TYPE, Vr::CS, value_type);
    item.put_items(tag::CONCEPT_NAME_CODE_SEQUENCE, vec![code_item(concept)]);
    item
}

/// Text for a TEXT content item: no control characters (PS3.3 C.17.3.3
/// allows only CR LF between lines).
fn text_value(text: &str) -> String {
    text.chars()
        .map(|c| if c.is_control() { ' ' } else { c })
        .collect::<String>()
        .trim()
        .to_string()
}

fn text_item(relationship: &str, concept: &Code, text: &str) -> DataSet {
    let mut item = content_item(Some(relationship), "TEXT", concept);
    item.put_text(tag::TEXT_VALUE, Vr::UT, &text_value(text));
    item
}

fn uid_item(relationship: &str, concept: &Code, uid: &str) -> DataSet {
    let mut item = content_item(Some(relationship), "UIDREF", concept);
    item.put_text(tag::UID, Vr::UI, uid);
    item
}

fn code_value_item(relationship: &str, concept: &Code, value: DataSet) -> DataSet {
    let mut item = content_item(Some(relationship), "CODE", concept);
    item.put_items(tag::CONCEPT_CODE_SEQUENCE, vec![value]);
    item
}

/// A CONTAINER content item of separate items, with the template it
/// follows.
fn container(
    relationship: Option<&str>,
    concept: &Code,
    template: Option<&str>,
    children: Vec<DataSet>,
) -> DataSet {
    let mut item = content_item(relationship, "CONTAINER", concept);
    item.put_text(tag::CONTINUITY_OF_CONTENT, Vr::CS, "SEPARATE");
    if let Some(template) = template {
        let mut id = DataSet::new();
        id.put_text(tag::MAPPING_RESOURCE, Vr::CS, "DCMR");
        id.put_text(tag::TEMPLATE_IDENTIFIER, Vr::CS, template);
        item.put_items(tag::CONTENT_TEMPLATE_SEQUENCE, vec![id]);
    }
    if !children.is_empty() {
        item.put_items(tag::CONTENT_SEQUENCE, children);
    }
    item
}

// ---------------------------------------------------------------------------
// Export
// ---------------------------------------------------------------------------

/// Why no report can be written for a slide.
fn refusal(why: Unplaceable) -> String {
    match why {
        Unplaceable::NotDicom => tr!(
            "A DICOM structured report places annotations in the slide coordinates (millimetres) of a DICOM slide, and this slide is not a DICOM image. Export DICOM bulk annotations or eov JSON instead."
        ),
        Unplaceable::Missing(name) => tr!(
            // Translators: {} is the name of a DICOM attribute, in English
            // ("Image Orientation (Slide)").
            "A DICOM structured report places annotations in the slide coordinates (millimetres) of a DICOM slide, and this slide does not give a usable {}. Export DICOM bulk annotations instead.",
            isolate(name)
        ),
    }
}

/// The DICOM identity of a slide (to join its study and list its image),
/// or the name of what is missing.
fn identity(props: &PropertyMap) -> Result<Source, Unplaceable> {
    if !slide::is_dicom(props) {
        return Err(Unplaceable::NotDicom);
    }
    Source::of_slide(props).ok_or_else(|| {
        let has = |key: &str| {
            props
                .get(&format!("dicom.{key}"))
                .is_some_and(|v| is_uid(v.trim_matches(['\0', ' '])))
        };
        Unplaceable::Missing(
            [
                ("StudyInstanceUID", "Study Instance UID"),
                ("SeriesInstanceUID", "Series Instance UID"),
                ("SOPClassUID", "SOP Class UID"),
            ]
            .into_iter()
            .find(|(key, _)| !has(key))
            .map_or("SOP Instance UID", |(_, name)| name),
        )
    })
}

/// Whether a report can be written for a slide (with its properties), or
/// why not: checked before the file dialog.
pub fn check(props: &PropertyMap) -> Result<(), String> {
    identity(props)
        .and(SlideGeometry::of_slide(props).map(|_| ()))
        .map_err(refusal)
}

/// The Tracking Unique Identifier of an annotation: its id (a UUID) as a
/// `2.25` UID, the same in every export; an id that is no UUID is hashed
/// into one (version 8, RFC 9562).
fn tracking_uid(id: &str) -> String {
    let value = match uuid::Uuid::parse_str(id) {
        Ok(uuid) => uuid.as_u128(),
        Err(_) => {
            let digest = Sha256::digest(format!("eov annotation {id}").as_bytes());
            let mut bytes = [0u8; 16];
            bytes.copy_from_slice(&digest[..16]);
            bytes[6] = (bytes[6] & 0x0F) | 0x80;
            bytes[8] = (bytes[8] & 0x3F) | 0x80;
            u128::from_be_bytes(bytes)
        }
    };
    format!("2.25.{value}")
}

/// A class as a code of eov's local scheme: 16 hexadecimal digits of the
/// SHA-256 of its name (in lower case, as eov matches class names), so a
/// class has the same code in every export, and its name as meaning.
fn class_code(name: &str) -> DataSet {
    let digest = Sha256::digest(name.trim().to_ascii_lowercase().as_bytes());
    let value: String = digest[..8].iter().map(|b| format!("{b:02X}")).collect();
    let meaning = Some(short_text(name, 64))
        .filter(|m| !m.is_empty())
        .unwrap_or_else(|| "Class".to_string());
    coded(&value, LOCAL_SCHEME, &meaning)
}

/// The Image Region of an annotation: its graphic type and points in
/// slide coordinates; `None` for lines and arrows, which a TID 1410 region
/// in 3D cannot be.
fn region(geometry: &Geometry, slide: &SlideGeometry) -> Option<(&'static str, Vec<[f64; 3]>)> {
    // Polygons are closed by repeating their first point (C.18.9).
    let closed = |ring: &[[f64; 2]]| -> Vec<[f64; 3]> {
        let mut points: Vec<[f64; 3]> = ring.iter().map(|p| slide.to_slide(*p)).collect();
        if let Some(first) = points.first().copied() {
            points.push(first);
        }
        points
    };
    Some(match geometry {
        Geometry::Point { x, y } | Geometry::Text { x, y } => {
            ("POINT", vec![slide.to_slide([*x, *y])])
        }
        Geometry::Polyline { .. } | Geometry::Arrow { .. } => return None,
        Geometry::Polygon { exterior, .. } => {
            let mut ring = exterior.clone();
            if ring.len() > 1 && ring.first() == ring.last() {
                ring.pop();
            }
            ("POLYGON", closed(&ring))
        }
        Geometry::Rectangle {
            x,
            y,
            width,
            height,
        } => (
            "POLYGON",
            closed(&[
                [*x, *y],
                [x + width, *y],
                [x + width, y + height],
                [*x, y + height],
            ]),
        ),
        Geometry::Ellipse { cx, cy, rx, ry } if slide.axis_aligned() => {
            let along_x = [[cx - rx, *cy], [cx + rx, *cy]];
            let along_y = [[*cx, cy - ry], [*cx, cy + ry]];
            let [mm_x, mm_y] = slide.millimetres([*rx, *ry]);
            let (major, minor) = if mm_x >= mm_y {
                (along_x, along_y)
            } else {
                (along_y, along_x)
            };
            (
                "ELLIPSE",
                major
                    .iter()
                    .chain(&minor)
                    .map(|p| slide.to_slide(*p))
                    .collect(),
            )
        }
        Geometry::Ellipse { cx, cy, rx, ry } => {
            let ring: Vec<[f64; 2]> = (0..ELLIPSE_VERTICES)
                .map(|i| {
                    let t = i as f64 / ELLIPSE_VERTICES as f64 * std::f64::consts::TAU;
                    [cx + rx * t.cos(), cy + ry * t.sin()]
                })
                .collect();
            ("POLYGON", closed(&ring))
        }
    })
}

/// Whether points fit their graphic type and 32-bit floats.
fn usable(graphic: &str, points: &[[f64; 3]]) -> bool {
    let enough = match graphic {
        "POINT" => points.len() == 1,
        "ELLIPSE" => points.len() == 4,
        // Three corners and the first again.
        _ => points.len() >= 4,
    };
    let fits = |v: f64| v.is_finite() && (v as f32).is_finite();
    enough && points.iter().flatten().all(|v| fits(*v))
}

fn floats(points: &[[f64; 3]]) -> Vec<f32> {
    points.iter().flatten().map(|v| *v as f32).collect()
}

/// What an export could not put into the report's content.
#[derive(Default)]
struct Losses {
    holes: usize,
    holed_regions: usize,
    lines: usize,
    described: usize,
    skipped: usize,
}

/// The index of an item in a list of the private description, added when
/// missing.
fn index_of<'a, T>(list: &mut Vec<&'a T>, item: &'a T, same: impl Fn(&T, &T) -> bool) -> usize {
    match list.iter().position(|i| same(i, item)) {
        Some(index) => index,
        None => {
            list.push(item);
            list.len() - 1
        }
    }
}

/// A Comprehensive 3D SR measurement report of a DICOM slide (see the
/// module documentation), or why none can be written. `props` are the
/// slide's properties.
pub fn export(
    slide: &ExportSlide,
    classes: &[Class],
    options: &ExportOptions,
    props: &PropertyMap,
) -> Result<Export, String> {
    if slide.layers.iter().all(|(_, a)| a.is_empty()) {
        return Err(tr!("The slide has no annotations to export."));
    }
    let source = identity(props).map_err(refusal)?;
    let geometry = SlideGeometry::of_slide(props).map_err(refusal)?;
    let class_of = |a: &Annotation| {
        a.class_id
            .as_deref()
            .and_then(|id| classes.iter().find(|c| c.id == id))
    };
    let status = |a: &Annotation| {
        if a.status == Status::Draft {
            String::new()
        } else {
            a.status.as_str().to_string()
        }
    };
    let mut losses = Losses::default();
    let mut layers: Vec<&Layer> = Vec::new();
    let mut used_classes: Vec<&Class> = Vec::new();
    let mut entries = Vec::new();
    let mut extra = Vec::new();
    let mut groups = Vec::new();
    for (layer, annotations) in &slide.layers {
        for a in annotations {
            let class = class_of(a);
            let kind = a.geometry.kind();
            if kind.is_line() {
                let (Geometry::Polyline { points } | Geometry::Arrow { points }) = &a.geometry
                else {
                    continue;
                };
                let points: Vec<[f64; 3]> = points.iter().map(|p| geometry.to_slide(*p)).collect();
                if points.len() < 2 || !points.iter().flatten().all(|v| v.is_finite()) {
                    losses.skipped += 1;
                    continue;
                }
                losses.lines += 1;
                extra.push(PrivateExtra {
                    layer: index_of(&mut layers, layer, |a, b| a.id == b.id),
                    class: class.map(|c| index_of(&mut used_classes, c, |a, b| a.id == b.id)),
                    kind: kind.as_str().to_string(),
                    name: a.name.clone(),
                    description: a.description.clone(),
                    status: status(a),
                    points,
                });
                continue;
            }
            let Some((graphic, points)) =
                region(&a.geometry, &geometry).filter(|(graphic, points)| usable(graphic, points))
            else {
                losses.skipped += 1;
                continue;
            };
            let uid = tracking_uid(&a.id);
            let mut entry = PrivateEntry {
                uid: uid.clone(),
                layer: index_of(&mut layers, layer, |a, b| a.id == b.id),
                class: class.map(|c| index_of(&mut used_classes, c, |a, b| a.id == b.id)),
                kind: match kind {
                    GeometryKind::Text | GeometryKind::Rectangle | GeometryKind::Ellipse => {
                        kind.as_str().to_string()
                    }
                    _ => String::new(),
                },
                description: a.description.clone(),
                status: status(a),
                holes: Vec::new(),
            };
            if let Geometry::Polygon { holes, .. } = &a.geometry
                && !holes.is_empty()
            {
                losses.holes += holes.len();
                losses.holed_regions += 1;
                entry.holes = holes
                    .iter()
                    .map(|h| h.iter().map(|p| geometry.to_slide(*p)).collect())
                    .collect();
            }
            losses.described +=
                usize::from(!entry.description.is_empty() || !entry.status.is_empty());
            let mut children = Vec::new();
            let name = text_value(&a.name);
            if !name.is_empty() {
                children.push(text_item("HAS OBS CONTEXT", &TRACKING_IDENTIFIER, &name));
            }
            children.push(uid_item("HAS OBS CONTEXT", &TRACKING_UID, &uid));
            if let Some(class) = class {
                children.push(code_value_item(
                    "CONTAINS",
                    &FINDING,
                    class_code(&class.name),
                ));
            }
            let mut region = content_item(Some("CONTAINS"), "SCOORD3D", &IMAGE_REGION);
            region.put_f32s(tag::GRAPHIC_DATA, Vr::FL, &floats(&points));
            region.put_text(tag::GRAPHIC_TYPE, Vr::CS, graphic);
            region.put_text(
                tag::REFERENCED_FRAME_OF_REFERENCE_UID,
                Vr::UI,
                &geometry.frame_of_reference,
            );
            children.push(region);
            groups.push(container(
                Some("CONTAINS"),
                &MEASUREMENT_GROUP,
                Some("1410"),
                children,
            ));
            entries.push(entry);
        }
    }
    if groups.is_empty() {
        return Err(tr!(
            "None of the slide's annotations can be a region of a DICOM structured report (lines and arrows cannot). Export DICOM bulk annotations instead."
        ));
    }
    let count = groups.len() + extra.len();
    let specimen = Specimen::of_slide(props);
    let content = root_content(options, specimen.as_ref(), groups);
    let (date, time) = date_time(options.exported_at);
    let sop_instance_uid = new_uid();
    let mut ds = DataSet::new();
    // SOP Common.
    ds.put_text(tag::SPECIFIC_CHARACTER_SET, Vr::CS, "ISO_IR 192");
    ds.put_text(tag::INSTANCE_CREATION_DATE, Vr::DA, &date);
    ds.put_text(tag::INSTANCE_CREATION_TIME, Vr::TM, &time);
    ds.put_text(tag::SOP_CLASS_UID, Vr::UI, SOP_CLASS_UID);
    ds.put_text(tag::SOP_INSTANCE_UID, Vr::UI, &sop_instance_uid);
    ds.put_text(tag::TIMEZONE_OFFSET_FROM_UTC, Vr::SH, "+0000");
    let mut scheme = DataSet::new();
    scheme.put_text(tag::CODING_SCHEME_DESIGNATOR, Vr::SH, LOCAL_SCHEME);
    scheme.put_text(tag::CODING_SCHEME_NAME, Vr::LO, "eov annotation classes");
    scheme.put_text(tag::CODING_SCHEME_RESPONSIBLE_ORGANIZATION, Vr::ST, "eov");
    ds.put_items(tag::CODING_SCHEME_IDENTIFICATION_SEQUENCE, vec![scheme]);
    // Patient and General Study: the slide's (one study, one patient).
    ds.put_text(tag::PATIENT_NAME, Vr::PN, &source.patient_name);
    ds.put_text(tag::PATIENT_ID, Vr::LO, &source.patient_id);
    ds.put_text(tag::PATIENT_BIRTH_DATE, Vr::DA, &source.patient_birth_date);
    ds.put_text(tag::PATIENT_SEX, Vr::CS, &source.patient_sex);
    ds.put_text(tag::STUDY_INSTANCE_UID, Vr::UI, &source.study_instance_uid);
    ds.put_text(tag::STUDY_DATE, Vr::DA, &source.study_date);
    ds.put_text(tag::STUDY_TIME, Vr::TM, &source.study_time);
    ds.put_text(
        tag::REFERRING_PHYSICIAN_NAME,
        Vr::PN,
        &source.referring_physician_name,
    );
    ds.put_text(tag::STUDY_ID, Vr::SH, &source.study_id);
    ds.put_text(tag::ACCESSION_NUMBER, Vr::SH, &source.accession_number);
    if !source.study_description.is_empty() {
        ds.put_text(tag::STUDY_DESCRIPTION, Vr::LO, &source.study_description);
    }
    // SR Document Series.
    ds.put_text(tag::MODALITY, Vr::CS, "SR");
    ds.put_text(tag::SERIES_INSTANCE_UID, Vr::UI, &new_uid());
    ds.put_text(tag::SERIES_NUMBER, Vr::IS, "1");
    ds.put_text(tag::SERIES_DESCRIPTION, Vr::LO, "eov annotations");
    ds.put_items(tag::REFERENCED_PERFORMED_PROCEDURE_STEP_SEQUENCE, vec![]);
    // General Equipment.
    ds.put_text(tag::MANUFACTURER, Vr::LO, "eov");
    ds.put_text(
        tag::MANUFACTURER_MODEL_NAME,
        Vr::LO,
        "eov annotations plugin",
    );
    ds.put_text(tag::SOFTWARE_VERSIONS, Vr::LO, env!("CARGO_PKG_VERSION"));
    let organization = short_text(&options.organization, 64);
    if !organization.is_empty() {
        ds.put_text(tag::INSTITUTION_NAME, Vr::LO, &organization);
    }
    // SR Document General.
    ds.put_text(tag::INSTANCE_NUMBER, Vr::IS, "1");
    let left_out = match (losses.lines > 0, losses.skipped > 0) {
        (false, false) => None,
        (true, false) => Some("Lines and arrows are only in private attributes"),
        (false, true) => Some("Annotations with unusable coordinates are left out"),
        (true, true) => Some("Lines, arrows and unusable shapes are left out"),
    };
    ds.put_text(
        tag::COMPLETION_FLAG,
        Vr::CS,
        if left_out.is_some() {
            "PARTIAL"
        } else {
            "COMPLETE"
        },
    );
    if let Some(description) = left_out {
        ds.put_text(tag::COMPLETION_FLAG_DESCRIPTION, Vr::LO, description);
    }
    ds.put_text(tag::VERIFICATION_FLAG, Vr::CS, "UNVERIFIED");
    ds.put_text(tag::CONTENT_DATE, Vr::DA, &date);
    ds.put_text(tag::CONTENT_TIME, Vr::TM, &time);
    ds.put_items(tag::PERFORMED_PROCEDURE_CODE_SEQUENCE, vec![]);
    ds.put_items(
        tag::CURRENT_REQUESTED_PROCEDURE_EVIDENCE_SEQUENCE,
        vec![evidence(&source)],
    );
    // SR Document Content: the root content item.
    for (tag, element) in content.iter() {
        ds.insert(*tag, element.vr, element.value.clone());
    }
    // eov's private attributes.
    let slide_private = json!({
        "format": "eov-annotations-dicom",
        "format_version": 1,
        "generator": options.generator,
        "coordinates": coordinates(),
        "slide": slide_json(slide, options),
    });
    put_private(&mut ds, PRIVATE_SLIDE, &slide_private.to_string());
    let report = PrivateReport {
        format: REPORT_FORMAT.to_string(),
        format_version: 1,
        frame_of_reference: geometry.frame_of_reference.clone(),
        layers: layers
            .iter()
            .map(|l| PrivateLayer {
                name: l.name.clone(),
                color: Some(l.color.to_hex()),
                notes: l.notes.clone(),
                role: l.role.as_str().to_string(),
                visible: (!l.visible).then_some(false),
            })
            .collect(),
        classes: used_classes
            .iter()
            .map(|c| PrivateClass {
                name: c.name.clone(),
                color: Some(c.color.to_hex()),
            })
            .collect(),
        annotations: entries,
        extra,
    };
    let report = serde_json::to_string(&report).map_err(|e| e.to_string())?;
    put_private(&mut ds, PRIVATE_REPORT, &report);
    // A group per annotation makes many elements: a report that could not
    // be read back is not written (bulk annotations hold millions).
    if part10::element_count(&ds) > part10::MAX_ELEMENTS {
        return Err(tr!(
            "There are too many annotations for one DICOM structured report, which holds a measurement group for each. Export DICOM bulk annotations instead."
        ));
    }
    let meta = part10::FileMeta {
        sop_class_uid: SOP_CLASS_UID,
        sop_instance_uid: &sop_instance_uid,
        implementation_class_uid: IMPLEMENTATION_CLASS_UID,
        implementation_version_name: IMPLEMENTATION_VERSION_NAME,
    };
    let bytes = if part10::fits_explicit(&ds) {
        part10::write(&meta, &ds)?
    } else {
        part10::write_implicit(&meta, &ds)?
    };
    Ok(Export {
        bytes,
        count,
        notes: notes(&losses, &source, specimen.is_some()),
    })
}

/// The root content item: an Imaging Measurement Report with its
/// observation context, the procedure reported and the measurement groups.
fn root_content(
    options: &ExportOptions,
    specimen: Option<&Specimen>,
    groups: Vec<DataSet>,
) -> DataSet {
    let mut items = Vec::new();
    let context = "HAS OBS CONTEXT";
    // Observer context (TID 1002): the person, then the device.
    let author = short_text(&options.author, 64);
    if !author.is_empty() {
        items.push(code_value_item(context, &OBSERVER_TYPE, code_item(&PERSON)));
        let mut name = content_item(Some(context), "PNAME", &PERSON_OBSERVER_NAME);
        name.put_text(tag::PERSON_NAME, Vr::PN, &author);
        items.push(name);
        let organization = text_value(&options.organization);
        if !organization.is_empty() {
            items.push(text_item(
                context,
                &PERSON_OBSERVER_ORGANIZATION,
                &organization,
            ));
        }
    }
    items.push(code_value_item(context, &OBSERVER_TYPE, code_item(&DEVICE)));
    items.push(uid_item(
        context,
        &DEVICE_OBSERVER_UID,
        IMPLEMENTATION_CLASS_UID,
    ));
    items.push(text_item(context, &DEVICE_OBSERVER_NAME, "eov"));
    items.push(text_item(context, &DEVICE_OBSERVER_MANUFACTURER, "eov"));
    items.push(text_item(
        context,
        &DEVICE_OBSERVER_MODEL_NAME,
        "eov annotations plugin",
    ));
    // Subject context (TID 1006, 1009): the specimen, when there is one.
    if let Some(specimen) = specimen {
        items.push(code_value_item(
            context,
            &SUBJECT_CLASS,
            code_item(&SPECIMEN),
        ));
        items.push(uid_item(context, &SPECIMEN_UID, &specimen.uid));
        if let Some(identifier) = &specimen.identifier {
            items.push(text_item(context, &SPECIMEN_IDENTIFIER, identifier));
        }
        if let Some(container) = &specimen.container {
            items.push(text_item(
                context,
                &SPECIMEN_CONTAINER_IDENTIFIER,
                container,
            ));
        }
    }
    items.push(code_value_item(
        "HAS CONCEPT MOD",
        &PROCEDURE_REPORTED,
        code_item(&WHOLE_SLIDE_IMAGING),
    ));
    items.push(container(
        Some("CONTAINS"),
        &IMAGING_MEASUREMENTS,
        None,
        groups,
    ));
    container(None, &IMAGING_MEASUREMENT_REPORT, Some("1500"), items)
}

/// The slide's image as evidence (Hierarchical SOP Instance Reference).
fn evidence(source: &Source) -> DataSet {
    let mut instance = DataSet::new();
    instance.put_text(tag::REFERENCED_SOP_CLASS_UID, Vr::UI, &source.sop_class_uid);
    instance.put_text(
        tag::REFERENCED_SOP_INSTANCE_UID,
        Vr::UI,
        &source.sop_instance_uid,
    );
    let mut series = DataSet::new();
    series.put_text(
        tag::SERIES_INSTANCE_UID,
        Vr::UI,
        &source.series_instance_uid,
    );
    series.put_items(tag::REFERENCED_SOP_SEQUENCE, vec![instance]);
    let mut study = DataSet::new();
    study.put_text(tag::STUDY_INSTANCE_UID, Vr::UI, &source.study_instance_uid);
    study.put_items(tag::REFERENCED_SERIES_SEQUENCE, vec![series]);
    study
}

/// The export notice: what the file refers to and what other viewers will
/// not see (in the language of the interface: eov shows it).
fn notes(losses: &Losses, source: &Source, specimen: bool) -> Vec<String> {
    let mut notes = vec![tr!(
        "It refers to this slide's DICOM image (series {}) and joins its study; the patient and study attributes are the slide's.",
        isolate(&source.series_instance_uid)
    )];
    let mut lost = Vec::new();
    if losses.holes > 0 {
        lost.push(tr!(
            // Translators: an item of the list in "DICOM bulk annotations cannot
            // hold {}: …"; {regions} is "in 1 region" or "in 2 regions"; "drawn
            // without it/them": other viewers draw these regions without their holes.
            "{n} hole {regions} (drawn without it)"
                | "{n} holes {regions} (drawn without them)" % losses.holes,
            regions = tr!(
                // Translators: in "{n} holes {regions} (drawn without them)".
                "in {n} region" | "in {n} regions" % losses.holed_regions
            )
        ));
    }
    if losses.lines > 0 {
        lost.push(tr!(
            // Translators: an item of the list in "A DICOM structured report cannot
            // hold {}: …" (lines and arrows are annotations drawn on the slide).
            "{n} line or arrow" | "{n} lines and arrows" % losses.lines
        ));
    }
    if losses.described > 0 {
        lost.push(tr!(
            // Translators: an item of the list in "A DICOM structured report cannot
            // hold {}: …"; statuses are review statuses (draft, verified, rejected).
            "the descriptions and statuses of {n} annotation"
                | "the descriptions and statuses of {n} annotations" % losses.described
        ));
    }
    if !lost.is_empty() {
        notes.push(tr!(
            // Translators: {} lists what is lost, such as "2 holes in 1 region (drawn
            // without them) and 1 line or arrow".
            "A DICOM structured report cannot hold {}: other viewers do not see them, but eov reads them back from its private attributes.",
            join_and(&lost)
        ));
    }
    notes.push(tr!(
        // Translators: "measurement group", "tracking identifier" and "finding" are
        // the names DICOM gives these parts of a structured report.
        "Each annotation is a measurement group in the slide's coordinates, with its name as tracking identifier and its class as finding. Authors, comments, properties and times are not exported (eov JSON keeps everything)."
    ));
    if !specimen {
        notes.push(tr!(
            "The slide does not describe exactly one specimen, so the report is about the patient; viewers that show only reports about a specimen (such as Slim) do not show it."
        ));
    }
    if losses.skipped > 0 {
        notes.push(tr!(
            "{n} annotation with too few points or unusable coordinates was left out."
                | "{n} annotations with too few points or unusable coordinates were left out."
                    % losses.skipped
        ));
    }
    notes
}

// ---------------------------------------------------------------------------
// Import
// ---------------------------------------------------------------------------

/// A code read from a file.
#[derive(Debug, Clone, Default, PartialEq)]
struct Coded {
    value: String,
    scheme: String,
    meaning: String,
}

impl Coded {
    fn of(item: &DataSet) -> Option<Coded> {
        let value = [tag::CODE_VALUE, tag::LONG_CODE_VALUE, tag::URN_CODE_VALUE]
            .into_iter()
            .find_map(|t| item.text(t).filter(|v| !v.is_empty()))
            .unwrap_or_default();
        let meaning = item
            .text(tag::CODE_MEANING)
            .unwrap_or_default()
            .trim()
            .to_string();
        if value.is_empty() && meaning.is_empty() {
            return None;
        }
        Some(Coded {
            value,
            scheme: item.text(tag::CODING_SCHEME_DESIGNATOR).unwrap_or_default(),
            meaning,
        })
    }

    fn is(&self, code: &Code) -> bool {
        self.value == code.value && self.scheme.eq_ignore_ascii_case(code.scheme)
    }

    /// Its meaning, or its value without one.
    fn label(&self) -> String {
        if self.meaning.is_empty() {
            self.value.clone()
        } else {
            self.meaning.clone()
        }
    }
}

fn concept(item: &DataSet) -> Option<Coded> {
    item.items(tag::CONCEPT_NAME_CODE_SEQUENCE)
        .first()
        .and_then(Coded::of)
}

fn value_type(item: &DataSet) -> String {
    item.text(tag::VALUE_TYPE)
        .unwrap_or_default()
        .to_ascii_uppercase()
}

/// The target of a by-reference relationship: the content item at the
/// path of ordinal positions in Referenced Content Item Identifier (the
/// root is 1).
fn resolve<'a>(root: &'a DataSet, child: &DataSet) -> Option<&'a DataSet> {
    let path = child.u32s(tag::REFERENCED_CONTENT_ITEM_IDENTIFIER).ok()??;
    let (first, rest) = path.split_first()?;
    if *first != 1 {
        return None;
    }
    let mut item = root;
    for position in rest {
        let position = usize::try_from(*position).ok()?.checked_sub(1)?;
        item = item.items(tag::CONTENT_SEQUENCE).get(position)?;
    }
    Some(item)
}

/// A content item's children: (relationship type, target item), the
/// targets of by-reference relationships resolved.
fn children<'a>(root: &'a DataSet, item: &'a DataSet) -> Vec<(String, &'a DataSet)> {
    item.items(tag::CONTENT_SEQUENCE)
        .iter()
        .filter_map(|child| {
            let relationship = child
                .text(tag::RELATIONSHIP_TYPE)
                .unwrap_or_default()
                .to_ascii_uppercase();
            let target = if child.contains(tag::VALUE_TYPE) {
                Some(child)
            } else {
                resolve(root, child)
            };
            target.map(|t| (relationship, t))
        })
        .collect()
}

/// The measurement groups of a report, wherever they are (by-value
/// containers only, so a hostile file cannot loop).
fn measurement_groups<'a>(item: &'a DataSet, depth: usize, out: &mut Vec<&'a DataSet>) {
    if depth > part10::MAX_DEPTH {
        return;
    }
    for child in item.items(tag::CONTENT_SEQUENCE) {
        if value_type(child) != "CONTAINER" {
            continue;
        }
        if concept(child).is_some_and(|c| c.is(&MEASUREMENT_GROUP)) {
            out.push(child);
        } else {
            measurement_groups(child, depth + 1, out);
        }
    }
}

/// A NUM content item as an annotation property (`[name] [unit]` → value,
/// as for the measurements of bulk annotations; the values of its concept
/// modifiers, such as its derivation, in parentheses after its name).
fn measurement(item: &DataSet) -> Option<(String, String)> {
    let name = concept(item)
        .map(|c| c.label())
        .filter(|n| !n.is_empty())
        .unwrap_or_else(|| "Measurement".to_string());
    let measured = item.items(tag::MEASURED_VALUE_SEQUENCE).first()?;
    let unit = measured
        .items(tag::MEASUREMENT_UNITS_CODE_SEQUENCE)
        .first()
        .and_then(Coded::of)
        .map(|c| c.value)
        .unwrap_or_default();
    let value = measured
        .f64s(tag::FLOATING_POINT_VALUE)
        .ok()
        .flatten()
        .and_then(|v| v.first().copied())
        .filter(|v| v.is_finite())
        .map(|v| format!("{v}"))
        .or_else(|| {
            measured
                .text(tag::NUMERIC_VALUE)
                .and_then(|t| t.split('\\').next().map(|v| v.trim().to_string()))
                .filter(|v| !v.is_empty())
        })?;
    // What tells measurements of one thing apart (a derivation: "Mean").
    let modifiers: Vec<String> = item
        .items(tag::CONTENT_SEQUENCE)
        .iter()
        .filter(|c| {
            c.text(tag::RELATIONSHIP_TYPE).as_deref() == Some("HAS CONCEPT MOD")
                && value_type(c) == "CODE"
        })
        .filter_map(|c| {
            c.items(tag::CONCEPT_CODE_SEQUENCE)
                .first()
                .and_then(Coded::of)
        })
        .map(|c| c.label())
        .filter(|l| !l.is_empty())
        .collect();
    let name = if modifiers.is_empty() {
        name
    } else {
        format!("{name} ({})", modifiers.join(", "))
    };
    let key = if unit.is_empty() || unit == "1" {
        name
    } else {
        format!("{name} [{unit}]")
    };
    Some((short_text(&key, 64), value))
}

/// The coordinate values of an SCOORD or SCOORD3D item (FL; FD and OD as
/// some write them).
fn graphic_data(item: &DataSet) -> Result<Vec<f64>, String> {
    let unusable = || {
        // Translators: a reason why an annotation of an imported file was skipped.
        tr!("annotation with unusable coordinates")
    };
    let element = item.get(tag::GRAPHIC_DATA).ok_or_else(unusable)?;
    let values = if matches!(element.vr, Vr::FD | Vr::OD) {
        item.f64s(tag::GRAPHIC_DATA)
    } else {
        item.f32s(tag::GRAPHIC_DATA)
            .map(|v| v.map(|v| v.into_iter().map(f64::from).collect()))
    };
    let values = values
        .map_err(|_| unusable())?
        .filter(|v| !v.is_empty())
        .ok_or_else(unusable)?;
    if !values.iter().all(|v| v.is_finite()) {
        return Err(tr!("annotation with non-finite coordinates"));
    }
    Ok(values)
}

/// An ellipse from its centre and the vectors from it to the ends of its
/// two axes (in pixels): eov's ellipse when the axes run along the image's
/// (within `tolerance` pixels), else a polygon through its points.
fn ellipse(center: [f64; 2], u: [f64; 2], v: [f64; 2], tolerance: f64) -> (Geometry, bool) {
    let length = u[0].hypot(u[1]).max(v[0].hypot(v[1]));
    let tolerance = tolerance.max(1e-6 * length.max(1.0));
    let [cx, cy] = center;
    if u[1].abs() <= tolerance && v[0].abs() <= tolerance {
        let (rx, ry) = (u[0].abs(), v[1].abs());
        (Geometry::Ellipse { cx, cy, rx, ry }, false)
    } else if u[0].abs() <= tolerance && v[1].abs() <= tolerance {
        let (rx, ry) = (v[0].abs(), u[1].abs());
        (Geometry::Ellipse { cx, cy, rx, ry }, false)
    } else {
        let exterior = (0..ELLIPSE_VERTICES)
            .map(|i| {
                let t = i as f64 / ELLIPSE_VERTICES as f64 * std::f64::consts::TAU;
                let (cos, sin) = (t.cos(), t.sin());
                [cx + u[0] * cos + v[0] * sin, cy + u[1] * cos + v[1] * sin]
            })
            .collect();
        (
            Geometry::Polygon {
                exterior,
                holes: Vec::new(),
            },
            true,
        )
    }
}

/// The shapes of an image region in pixels, by its graphic type (`dims`:
/// 2 for SCOORD, 3 for SCOORD3D, whose closed POLYLINEs stay lines).
fn shapes(
    graphic: &str,
    mut points: Vec<[f64; 2]>,
    dims: usize,
    tolerance: f64,
    rotated: &mut usize,
) -> Result<Vec<Geometry>, String> {
    let unusable = || tr!("annotation with unusable coordinates");
    let point = |p: [f64; 2]| Geometry::Point { x: p[0], y: p[1] };
    let closed = |p: &[[f64; 2]]| p.len() > 3 && p.first() == p.last();
    Ok(match graphic {
        "POINT" if points.len() == 1 => vec![point(points[0])],
        "MULTIPOINT" => points.into_iter().map(point).collect(),
        // A 2D polyline whose last point is its first is a polygon (C.18.6).
        "POLYLINE" if dims == 2 && closed(&points) => {
            points.pop();
            vec![Geometry::Polygon {
                exterior: points,
                holes: Vec::new(),
            }]
        }
        "POLYLINE" if points.len() >= 2 => vec![Geometry::Polyline { points }],
        "POLYGON" if points.len() >= 3 => {
            if closed(&points) {
                points.pop();
            }
            vec![Geometry::Polygon {
                exterior: points,
                holes: Vec::new(),
            }]
        }
        "CIRCLE" if dims == 2 && points.len() == 2 => {
            let r = (points[1][0] - points[0][0]).hypot(points[1][1] - points[0][1]);
            vec![Geometry::Ellipse {
                cx: points[0][0],
                cy: points[0][1],
                rx: r,
                ry: r,
            }]
        }
        "ELLIPSE" if points.len() == 4 => {
            let (a, b, c, d) = (points[0], points[1], points[2], points[3]);
            let center = [(a[0] + b[0]) / 2.0, (a[1] + b[1]) / 2.0];
            let u = [(b[0] - a[0]) / 2.0, (b[1] - a[1]) / 2.0];
            let v = [(d[0] - c[0]) / 2.0, (d[1] - c[1]) / 2.0];
            let (geometry, turned) = ellipse(center, u, v, tolerance);
            *rotated += usize::from(turned);
            vec![geometry]
        }
        "POINT" | "POLYLINE" | "POLYGON" | "ELLIPSE" | "" => return Err(unusable()),
        "CIRCLE" if dims == 2 => return Err(unusable()),
        other => {
            // Translators: a reason why an annotation of an imported file was
            // skipped; {} is a DICOM graphic type ("ELLIPSOID", "CIRCLE").
            return Err(tr!("annotation of graphic type {}", isolate(other)));
        }
    })
}

/// The rectangle a polygon's four points are the corners of (within
/// `tolerance` pixels).
fn rectangle_of(points: &[[f64; 2]], tolerance: f64) -> Option<Geometry> {
    if points.len() != 4 {
        return None;
    }
    let b = Bounds::of_points(points);
    let corners = [
        [b.min_x, b.min_y],
        [b.max_x, b.min_y],
        [b.max_x, b.max_y],
        [b.min_x, b.max_y],
    ];
    let near = |p: &[f64; 2], q: &[f64; 2]| {
        (p[0] - q[0]).abs() <= tolerance && (p[1] - q[1]).abs() <= tolerance
    };
    let corner = |p: &[f64; 2]| corners.iter().any(|c| near(p, c));
    let reached = |c: &[f64; 2]| points.iter().any(|p| near(p, c));
    (points.iter().all(corner) && corners.iter().all(reached)).then_some(Geometry::Rectangle {
        x: b.min_x,
        y: b.min_y,
        width: b.width(),
        height: b.height(),
    })
}

/// The ellipse a polygon's points lie on (within `tolerance` pixels), its
/// axes along the image's: the one that fits its bounding box.
fn ellipse_of(points: &[[f64; 2]], tolerance: f64) -> Option<Geometry> {
    let b = Bounds::of_points(points);
    let [cx, cy] = b.center();
    let (rx, ry) = (b.width() / 2.0, b.height() / 2.0);
    if points.len() < 8 || rx <= 0.0 || ry <= 0.0 {
        return None;
    }
    let on = points.iter().all(|p| {
        let (dx, dy) = (p[0] - cx, p[1] - cy);
        // The distance to the ellipse along the ray from its centre.
        let q = (dx / rx).hypot(dy / ry);
        q > 0.0 && dx.hypot(dy) * (1.0 - 1.0 / q).abs() <= tolerance
    });
    on.then_some(Geometry::Ellipse { cx, cy, rx, ry })
}

/// Why a region was not read.
enum Skip {
    Because(String),
    /// In another slide's frame of reference.
    OtherSlide,
    /// In millimetres, which the open slide cannot place.
    Unplaceable,
}

impl From<String> for Skip {
    fn from(reason: String) -> Self {
        Skip::Because(reason)
    }
}

/// Reads a structured report.
struct Reader<'a> {
    root: &'a DataSet,
    stem: &'a str,
    slide: Result<SlideGeometry, Unplaceable>,
    private: Option<PrivateReport>,
    entries: BTreeMap<String, usize>,
    doc: ImportDoc,
    reference: Reference,
    total: usize,
    rotated: usize,
    poi_missing: bool,
    unknown_poi: Option<String>,
    other_slide: usize,
    unplaceable: usize,
    placed_mm: usize,
    regions: usize,
}

impl<'a> Reader<'a> {
    /// The geometry of a 2D region (pixels of the image it is selected
    /// from).
    fn scoord(&mut self, item: &DataSet) -> Result<Vec<Geometry>, Skip> {
        let interpretation = item
            .text(tag::PIXEL_ORIGIN_INTERPRETATION)
            .unwrap_or_default()
            .to_ascii_uppercase();
        let (mut frames, mut wsi, mut instances) = (false, false, Vec::new());
        for (relationship, image) in children(self.root, item) {
            if relationship != "SELECTED FROM" || value_type(image) != "IMAGE" {
                continue;
            }
            for reference in image.items(tag::REFERENCED_SOP_SEQUENCE) {
                instances.extend(
                    reference
                        .text(tag::REFERENCED_SOP_INSTANCE_UID)
                        .filter(|u| is_uid(u)),
                );
                wsi |= reference.text(tag::REFERENCED_SOP_CLASS_UID).as_deref()
                    == Some(WSI_SOP_CLASS_UID);
                frames |= reference.contains(tag::REFERENCED_FRAME_NUMBER);
            }
        }
        let frame_relative = || {
            Skip::Because(tr!(
                // Translators: a reason why an annotation of an imported file was
                // skipped: its coordinates are relative to one tile of the image.
                "annotation relative to a single frame (tile) of the image"
            ))
        };
        match interpretation.as_str() {
            "VOLUME" => {}
            "FRAME" => return Err(frame_relative()),
            // Without the attribute, coordinates are relative to frames
            // (C.18.6): clearly so when frames are named.
            "" if frames => return Err(frame_relative()),
            "" => self.poi_missing |= wsi,
            other => {
                self.unknown_poi.get_or_insert_with(|| other.to_string());
            }
        }
        let values = graphic_data(item)?;
        if values.len() % 2 != 0 {
            return Err(tr!("annotation with unusable coordinates").into());
        }
        let points: Vec<[f64; 2]> = values.as_chunks::<2>().0.to_vec();
        let max = values.iter().fold(0.0f64, |m, v| m.max(v.abs()));
        let graphic = item
            .text(tag::GRAPHIC_TYPE)
            .unwrap_or_default()
            .to_ascii_uppercase();
        let tolerance = 2.0 * f64::from(f32::EPSILON) * max;
        let found = shapes(&graphic, points, 2, tolerance, &mut self.rotated)?;
        for instance in instances {
            if !self.reference.instances.contains(&instance) {
                self.reference.instances.push(instance);
            }
        }
        Ok(found)
    }

    /// The geometry of a 3D region (millimetres in a frame of reference),
    /// placed on the slide.
    fn scoord3d(&mut self, item: &DataSet) -> Result<Vec<Geometry>, Skip> {
        let Ok(slide) = &self.slide else {
            return Err(Skip::Unplaceable);
        };
        let frame = item
            .text(tag::REFERENCED_FRAME_OF_REFERENCE_UID)
            .unwrap_or_default();
        if frame != slide.frame_of_reference {
            return Err(Skip::OtherSlide);
        }
        let values = graphic_data(item)?;
        if values.len() % 3 != 0 {
            return Err(tr!("annotation with unusable coordinates").into());
        }
        let millimetres = values.as_chunks::<3>().0;
        let points: Vec<[f64; 2]> = millimetres.iter().map(|p| slide.to_image(*p)).collect();
        let max = values.iter().fold(0.0f64, |m, v| m.max(v.abs()));
        let tolerance = slide.precision_px(max);
        let graphic = item
            .text(tag::GRAPHIC_TYPE)
            .unwrap_or_default()
            .to_ascii_uppercase();
        let found = shapes(&graphic, points, 3, tolerance, &mut self.rotated)?;
        self.placed_mm += found.len();
        Ok(found)
    }

    /// Converts millimetres of eov's private attributes (in `frame`).
    fn private_points(&self, frame: &str, points: &[[f64; 3]]) -> Result<Vec<[f64; 2]>, Skip> {
        let Ok(slide) = &self.slide else {
            return Err(Skip::Unplaceable);
        };
        if frame != slide.frame_of_reference {
            return Err(Skip::OtherSlide);
        }
        if !points.iter().flatten().all(|v| v.is_finite()) {
            return Err(tr!("annotation with non-finite coordinates").into());
        }
        Ok(points.iter().map(|p| slide.to_image(*p)).collect())
    }

    fn skip(&mut self, skip: Skip) {
        match skip {
            Skip::Because(reason) => self.doc.skip(reason),
            Skip::OtherSlide => self.other_slide += 1,
            Skip::Unplaceable => self.unplaceable += 1,
        }
    }

    /// A layer by name, created when missing.
    fn layer(&mut self, layer: ImportLayer) -> usize {
        match self.doc.layers.iter().position(|l| l.name == layer.name) {
            Some(i) => i,
            None => {
                self.doc.layers.push(layer);
                self.doc.layers.len() - 1
            }
        }
    }

    /// The layer of eov's private description at `index`.
    fn private_layer(&mut self, index: usize) -> Option<usize> {
        let layer = self.private.as_ref()?.layers.get(index)?.clone();
        if layer.name.trim().is_empty() {
            return None;
        }
        Some(self.layer(ImportLayer {
            name: layer.name,
            color: layer.color.as_deref().and_then(Color::parse),
            notes: layer.notes,
            visible: layer.visible,
            role: LayerRole::parse(&layer.role),
            annotations: Vec::new(),
        }))
    }

    /// The class of eov's private description at `index`, noted with its
    /// colour.
    fn private_class(&mut self, index: Option<usize>) -> Option<String> {
        let class = self.private.as_ref()?.classes.get(index?)?.clone();
        let name = class.name.trim().to_string();
        if name.is_empty() {
            return None;
        }
        self.doc
            .note_class(&name, class.color.as_deref().and_then(Color::parse));
        Some(name)
    }

    /// Adds an annotation, unless the file has given too many.
    fn push(&mut self, layer: usize, annotation: ImportAnnotation) {
        if self.total >= MAX_ANNOTATIONS {
            self.doc.skip(tr!(
                "annotations beyond the limit of {} per file",
                MAX_ANNOTATIONS
            ));
            return;
        }
        self.total += 1;
        self.doc.layers[layer].annotations.push(annotation);
    }

    fn read_group(&mut self, group: &'a DataSet) {
        let mut name = String::new();
        let mut uid: Option<String> = None;
        let mut finding: Option<String> = None;
        let mut category: Option<String> = None;
        let mut properties: Vec<(String, String)> = Vec::new();
        let mut direct: Vec<&'a DataSet> = Vec::new();
        let mut inferred: Vec<&'a DataSet> = Vec::new();
        let root = self.root;
        for (_, child) in children(root, group) {
            let kind = value_type(child);
            let concept = concept(child);
            let is = |code: &Code| concept.as_ref().is_some_and(|c| c.is(code));
            let label = concept
                .as_ref()
                .map(Coded::label)
                .filter(|l| !l.is_empty())
                .map(|l| short_text(&l, 64));
            match kind.as_str() {
                "SCOORD" | "SCOORD3D" => direct.push(child),
                "TEXT" if is(&TRACKING_IDENTIFIER) => {
                    if name.is_empty() {
                        name = child.text(tag::TEXT_VALUE).unwrap_or_default();
                    }
                }
                "CODE" if is(&FINDING) => {
                    finding = child
                        .items(tag::CONCEPT_CODE_SEQUENCE)
                        .first()
                        .and_then(Coded::of)
                        .map(|c| c.label());
                }
                "NUM" => {
                    if let Some(m) = measurement(child) {
                        properties.push(m);
                    }
                    // TID 300 measurements locate what they measure.
                    for (_, target) in children(root, child) {
                        if matches!(value_type(target).as_str(), "SCOORD" | "SCOORD3D") {
                            inferred.push(target);
                        }
                    }
                }
                "CODE" => {
                    let value = child
                        .items(tag::CONCEPT_CODE_SEQUENCE)
                        .first()
                        .and_then(Coded::of)
                        .map(|c| c.label());
                    if is(&FINDING_CATEGORY) {
                        category = value.clone();
                    }
                    if let (Some(label), Some(value)) = (label, value) {
                        properties.push((label, value));
                    }
                }
                "TEXT" | "UIDREF" => {
                    let value = child
                        .text(if kind == "TEXT" {
                            tag::TEXT_VALUE
                        } else {
                            tag::UID
                        })
                        .unwrap_or_default();
                    if is(&TRACKING_UID) {
                        uid.get_or_insert_with(|| value.clone());
                    }
                    if let Some(label) = label
                        && !value.trim().is_empty()
                    {
                        properties.push((label, value.chars().take(1000).collect()));
                    }
                }
                _ => {}
            }
        }
        let regions = if direct.is_empty() { inferred } else { direct };
        if regions.is_empty() {
            // Translators: a reason why part of an imported file was skipped (a
            // "measurement group" is a part of a DICOM structured report).
            self.doc
                .skip(tr!("measurement group without spatial coordinates"));
            return;
        }
        self.regions += regions.len();
        let entry = uid
            .as_ref()
            .and_then(|u| self.entries.get(u).copied())
            .and_then(|i| self.private.as_ref()?.annotations.get(i).cloned());
        properties.truncate(MAX_GROUP_PROPERTIES);
        let name = text_value(&name);
        for item in regions {
            let found = if value_type(item) == "SCOORD" {
                self.scoord(item)
            } else {
                self.scoord3d(item)
            };
            let found = match found {
                Ok(found) => found,
                Err(skip) => {
                    self.skip(skip);
                    continue;
                }
            };
            for geometry in found {
                match &entry {
                    Some(entry) => self.restore(entry, geometry, &name, finding.clone()),
                    None => {
                        let class = finding.clone().or_else(|| category.clone());
                        if let Some(class) = &class {
                            self.doc.note_class(class, None);
                        }
                        let layer_name = class
                            .clone()
                            .filter(|c| !c.trim().is_empty())
                            .unwrap_or_else(|| self.stem.to_string());
                        let layer = self.layer(ImportLayer {
                            name: layer_name,
                            ..Default::default()
                        });
                        let mut a = ImportAnnotation::new(geometry);
                        a.name = name.clone();
                        a.class = class;
                        a.properties = properties.clone();
                        self.push(layer, a);
                    }
                }
            }
        }
    }

    /// An annotation eov wrote, with what its private attributes kept. Its
    /// shape comes from the content, which another program may have edited:
    /// a polygon is a rectangle or an ellipse again only while its points
    /// still lie on one, and stays a polygon otherwise.
    fn restore(
        &mut self,
        entry: &PrivateEntry,
        geometry: Geometry,
        name: &str,
        finding: Option<String>,
    ) {
        let frame = self
            .private
            .as_ref()
            .map(|p| p.frame_of_reference.clone())
            .unwrap_or_default();
        // Well over the rounding of 32-bit floats (a few hundredths of a
        // pixel), well under what anyone edits.
        let tolerance = self
            .slide
            .as_ref()
            .map_or(0.5, |s| (4.0 * s.precision_px(80.0)).max(0.5));
        let geometry = match (entry.kind.as_str(), geometry) {
            ("text", Geometry::Point { x, y }) => Geometry::Text { x, y },
            ("rectangle", Geometry::Polygon { exterior, holes }) => {
                rectangle_of(&exterior, tolerance).unwrap_or(Geometry::Polygon { exterior, holes })
            }
            ("ellipse", Geometry::Polygon { exterior, holes }) => {
                ellipse_of(&exterior, tolerance).unwrap_or(Geometry::Polygon { exterior, holes })
            }
            (_, Geometry::Polygon { exterior, .. }) if !entry.holes.is_empty() => {
                let mut holes = Vec::new();
                for hole in &entry.holes {
                    match self.private_points(&frame, hole) {
                        Ok(points) => holes.push(points),
                        Err(skip) => {
                            self.skip(skip);
                            return;
                        }
                    }
                }
                Geometry::Polygon { exterior, holes }
            }
            (_, geometry) => geometry,
        };
        let layer = match self.private_layer(entry.layer) {
            Some(layer) => layer,
            None => self.layer(ImportLayer {
                name: self.stem.to_string(),
                ..Default::default()
            }),
        };
        let class = self.private_class(entry.class).or(finding);
        if let Some(class) = &class {
            self.doc.note_class(class, None);
        }
        let mut a = ImportAnnotation::new(geometry);
        a.name = name.to_string();
        a.class = class;
        a.description = entry.description.clone();
        a.status = Status::parse(&entry.status).unwrap_or_default();
        self.push(layer, a);
    }

    /// The lines and arrows only eov's private attributes hold.
    fn read_extra(&mut self) {
        let Some(private) = self.private.clone() else {
            return;
        };
        for extra in &private.extra {
            let points = match self.private_points(&private.frame_of_reference, &extra.points) {
                Ok(points) if points.len() >= 2 => points,
                Ok(_) => {
                    self.doc.skip(tr!("annotation with unusable coordinates"));
                    continue;
                }
                Err(skip) => {
                    self.skip(skip);
                    continue;
                }
            };
            let geometry = if extra.kind == GeometryKind::Arrow.as_str() {
                Geometry::Arrow { points }
            } else {
                Geometry::Polyline { points }
            };
            let layer = match self.private_layer(extra.layer) {
                Some(layer) => layer,
                None => self.layer(ImportLayer {
                    name: self.stem.to_string(),
                    ..Default::default()
                }),
            };
            let mut a = ImportAnnotation::new(geometry);
            a.name = extra.name.clone();
            a.class = self.private_class(extra.class);
            a.description = extra.description.clone();
            a.status = Status::parse(&extra.status).unwrap_or_default();
            self.push(layer, a);
        }
    }
}

/// Why the report's millimetres cannot be placed on the open slide.
fn unplaceable(why: Unplaceable) -> String {
    match why {
        Unplaceable::NotDicom => tr!(
            "The structured report places its annotations in the slide coordinates (millimetres) of a DICOM slide, and this slide is not a DICOM image, so they cannot be placed on it."
        ),
        Unplaceable::Missing(name) => tr!(
            // Translators: {} is the name of a DICOM attribute, in English
            // ("Image Orientation (Slide)").
            "The structured report places its annotations in slide coordinates (millimetres), and this slide does not give a usable {}, which is needed to convert them to pixels.",
            isolate(name)
        ),
    }
}

/// Reads a structured report (`ds`, of SOP class `sop_class`) for the open
/// slide, whose properties (`slide`) place 3D coordinates in its pixels.
pub fn parse(
    ds: &DataSet,
    sop_class: &str,
    stem: &str,
    slide: &PropertyMap,
) -> Result<ImportDoc, String> {
    if !READ_SOP_CLASSES.contains(&sop_class) {
        return Err(tr!(
            "This DICOM structured report is of a kind eov does not read (SOP class {}). eov reads measurement reports in Enhanced, Comprehensive, Comprehensive 3D and Extensible SR.",
            isolate(sop_class)
        ));
    }
    let mut groups = Vec::new();
    measurement_groups(ds, 0, &mut groups);
    if groups.is_empty() {
        return Err(tr!(
            "This structured report holds no measurement groups (it is not a TID 1500 measurement report), so it has no annotations eov can read."
        ));
    }
    let mut doc = ImportDoc {
        format: "DICOM structured report",
        ..Default::default()
    };
    let private = match private_text(ds, PRIVATE_REPORT) {
        Some(text) => match serde_json::from_str::<PrivateReport>(&text) {
            Ok(report) if report.format == REPORT_FORMAT => Some(report),
            _ => {
                doc.warnings.push(tr!(
                    "eov's private attributes in this report are unreadable; it was read from its DICOM content alone."
                ));
                None
            }
        },
        None => None,
    };
    let entries = private
        .as_ref()
        .map(|p| {
            let mut map = BTreeMap::new();
            for (i, entry) in p.annotations.iter().enumerate() {
                map.entry(entry.uid.clone()).or_insert(i);
            }
            map
        })
        .unwrap_or_default();
    private_slide_hint(ds, &mut doc);
    let mut reader = Reader {
        root: ds,
        stem,
        slide: SlideGeometry::of_slide(slide),
        private,
        entries,
        doc,
        reference: Reference::default(),
        total: 0,
        rotated: 0,
        poi_missing: false,
        unknown_poi: None,
        other_slide: 0,
        unplaceable: 0,
        placed_mm: 0,
        regions: 0,
    };
    for group in groups {
        reader.read_group(group);
    }
    reader.read_extra();
    let has_extra = reader.private.as_ref().is_some_and(|p| !p.extra.is_empty());
    if reader.regions == 0 && !has_extra {
        return Err(tr!(
            "The structured report's measurement groups have no image regions (spatial coordinates), so there is nothing to draw."
        ));
    }
    let mut doc = reader.doc;
    if reader.unplaceable > 0 {
        if let Err(why) = &reader.slide
            && doc.annotation_count() == 0
        {
            doc.blocked = Some(unplaceable(*why));
        } else {
            *doc.skipped
                .entry(tr!(
                    // Translators: a reason why an annotation of an imported file was
                    // skipped: its coordinates are millimetres on the glass slide.
                    "annotation in slide coordinates (millimetres), which cannot be placed on this slide"
                ))
                .or_default() += reader.unplaceable;
        }
    } else if reader.other_slide > 0 {
        if doc.annotation_count() == 0 {
            doc.blocked = Some(tr!(
                "The structured report's annotations are in the slide coordinates of another DICOM slide (another frame of reference), so they cannot be placed on this one."
            ));
        } else {
            *doc.skipped
                .entry(tr!(
                    // Translators: a reason why an annotation of an imported file was skipped.
                    "annotation in the slide coordinates of another DICOM slide"
                ))
                .or_default() += reader.other_slide;
        }
    }
    if let Some(other) = &reader.unknown_poi {
        doc.warnings.push(tr!(
            "Unknown pixel origin interpretation \"{}\"; coordinates are taken relative to the whole image.",
            isolate(other)
        ));
    }
    if reader.poi_missing {
        doc.warnings.push(tr!(
            "Some annotations drawn on a whole slide image do not say whether their pixel coordinates are relative to the whole image or to one frame (Pixel Origin Interpretation is missing); they were placed relative to the whole image."
        ));
    }
    if reader.rotated > 0 {
        doc.warnings.push(tr!(
            "{n} rectangle or ellipse not aligned with the image axes became a polygon."
                | "{n} rectangles and ellipses not aligned with the image axes became polygons."
                    % reader.rotated
        ));
    }
    // What the file was made for: the images of its pixel coordinates, the
    // series of its evidence, and the frame of reference of the
    // millimetres placed on this slide.
    let mut reference = reader.reference;
    reference.study = ds.text(tag::STUDY_INSTANCE_UID).filter(|u| is_uid(u));
    for sequence in [
        tag::CURRENT_REQUESTED_PROCEDURE_EVIDENCE_SEQUENCE,
        tag::PERTINENT_OTHER_EVIDENCE_SEQUENCE,
    ] {
        for study in ds.items(sequence) {
            for series in study.items(tag::REFERENCED_SERIES_SEQUENCE) {
                if let Some(uid) = series.text(tag::SERIES_INSTANCE_UID).filter(|u| is_uid(u))
                    && !reference.series.contains(&uid)
                {
                    reference.series.push(uid);
                }
            }
        }
    }
    if reader.placed_mm > 0 {
        reference.frame_of_reference = reader
            .slide
            .as_ref()
            .ok()
            .map(|s| s.frame_of_reference.clone());
    }
    if !reference.series.is_empty()
        || !reference.instances.is_empty()
        || reference.frame_of_reference.is_some()
    {
        doc.slide.dicom = Some(reference);
    }
    Ok(doc)
}

#[cfg(test)]
mod tests;
