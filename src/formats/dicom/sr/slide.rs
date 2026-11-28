//! Where the pixels of a DICOM slide are in its slide coordinate system,
//! for the millimetres of a structured report's 3D coordinates (SCOORD3D).
//!
//! OpenSlide publishes the attributes of a DICOM slide's level-0 instance as
//! `dicom.*` properties: a single value as `dicom.<Keyword>`, the values of a
//! multi-valued attribute as `dicom.<Keyword>[i]` and the attributes of a
//! sequence's items as `dicom.<Sequence>[i].<Keyword>`. The conversion uses
//!
//! - Frame of Reference UID (`dicom.FrameOfReferenceUID`), which names the
//!   slide coordinate system a report's coordinates are in;
//! - Total Pixel Matrix Origin Sequence
//!   (`dicom.TotalPixelMatrixOriginSequence[0].XOffsetInSlideCoordinateSystem`,
//!   likewise `Y…`, in mm, and `Z…`, in µm, zero when absent): where pixel
//!   1\1 of the total pixel matrix is;
//! - Image Orientation (Slide) (`dicom.ImageOrientationSlide[0]` to `[5]`):
//!   the direction cosines of the rows (the direction in which the column
//!   index grows) and of the columns;
//! - Pixel Spacing of the shared functional groups
//!   (`dicom.SharedFunctionalGroupsSequence[0].PixelMeasuresSequence[0].PixelSpacing[0]`
//!   and `[1]`, else the first frame's): the spacing between rows, then
//!   between columns, in mm (OpenSlide's `mpp-y` and `mpp-x`).
//!
//! Image coordinates (column, row), with (0, 0) at the top-left corner of
//! the top-left pixel (eov's level-0 pixels and DICOM's SCOORD), become
//! slide coordinates by PS3.3 Equation C.7.6.2.1-2, the origin being the
//! centre of the top-left pixel:
//!
//! `P = O + R · Δc · (column − ½) + C · Δr · (row − ½)`
//!
//! with O the origin, R and C the row and column direction cosines, Δc the
//! column spacing and Δr the row spacing. highdicom and
//! dicom-microscopy-viewer (Slim) shift by the same half pixel. Back, a
//! point is projected onto the image plane (its height above the glass does
//! not move it in the image).

use super::super::is_uid;
use eov_plugin_api::protocol::PropertyMap;

/// Why a slide's pixels cannot be placed in slide coordinates.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Unplaceable {
    /// The slide is not a DICOM image.
    NotDicom,
    /// The DICOM attribute (named as the standard names it) is missing or
    /// unusable.
    Missing(&'static str),
}

/// The DICOM names of what [`SlideGeometry::of_slide`] needs.
pub const FRAME_OF_REFERENCE_UID: &str = "Frame of Reference UID";
pub const IMAGE_ORIENTATION: &str = "Image Orientation (Slide)";
pub const TOTAL_PIXEL_MATRIX_ORIGIN: &str = "Total Pixel Matrix Origin Sequence";
pub const PIXEL_SPACING: &str = "Pixel Spacing";

/// The position of a DICOM slide's level-0 pixels in its slide coordinate
/// system.
#[derive(Debug, Clone, PartialEq)]
pub struct SlideGeometry {
    pub frame_of_reference: String,
    /// The centre of the top-left pixel, in mm.
    origin: [f64; 3],
    /// Direction cosines of the rows and of the columns.
    row: [f64; 3],
    column: [f64; 3],
    /// Spacing between columns (along a row) and between rows, in mm.
    column_spacing: f64,
    row_spacing: f64,
}

/// Whether the slide is a DICOM image (OpenSlide's DICOM reader opened it).
pub fn is_dicom(props: &PropertyMap) -> bool {
    props.get("openslide.vendor").map(String::as_str) == Some("dicom")
        || props.keys().any(|k| k.starts_with("dicom."))
}

fn text(props: &PropertyMap, key: &str) -> Option<String> {
    props
        .get(key)
        .map(|v| v.trim_matches(['\0', ' ']).to_string())
        .filter(|v| !v.is_empty())
}

fn number(text: &str) -> Option<f64> {
    text.trim_matches(['\0', ' '])
        .parse::<f64>()
        .ok()
        .filter(|v| v.is_finite())
}

/// The `n` values of a multi-valued attribute: `key[0]`…`key[n-1]` as
/// OpenSlide publishes them, or one value with `\` between them.
fn numbers(props: &PropertyMap, key: &str, n: usize) -> Option<Vec<f64>> {
    let indexed: Option<Vec<f64>> = (0..n)
        .map(|i| text(props, &format!("{key}[{i}]")).and_then(|t| number(&t)))
        .collect();
    indexed.or_else(|| {
        let values: Option<Vec<f64>> = text(props, key)?.split('\\').map(number).collect();
        values.filter(|v| v.len() == n)
    })
}

/// Direction cosines as written are rounded (`0.70710678`) or carry
/// floating-point noise (`6.1e-17`): values this close to 0 or ±1 are
/// taken as such.
fn snap(v: f64) -> f64 {
    if v.abs() < 1e-9 {
        0.0
    } else if (v.abs() - 1.0).abs() < 1e-9 {
        v.signum()
    } else {
        v
    }
}

fn dot(a: [f64; 3], b: [f64; 3]) -> f64 {
    a[0] * b[0] + a[1] * b[1] + a[2] * b[2]
}

impl SlideGeometry {
    /// The geometry of an open slide, from its properties, or what is
    /// missing for one.
    pub fn of_slide(props: &PropertyMap) -> Result<SlideGeometry, Unplaceable> {
        if !is_dicom(props) {
            return Err(Unplaceable::NotDicom);
        }
        let frame_of_reference = text(props, "dicom.FrameOfReferenceUID")
            .filter(|u| is_uid(u))
            .ok_or(Unplaceable::Missing(FRAME_OF_REFERENCE_UID))?;
        let orientation = numbers(props, "dicom.ImageOrientationSlide", 6)
            .ok_or(Unplaceable::Missing(IMAGE_ORIENTATION))?;
        let [row, column] = [0, 3].map(|i| {
            [
                snap(orientation[i]),
                snap(orientation[i + 1]),
                snap(orientation[i + 2]),
            ]
        });
        // Two perpendicular unit vectors (within the rounding of the six
        // decimal strings); they are used as given.
        let unit = |v: [f64; 3]| (dot(v, v).sqrt() - 1.0).abs() < 1e-3;
        if !unit(row) || !unit(column) || dot(row, column).abs() > 1e-3 {
            return Err(Unplaceable::Missing(IMAGE_ORIENTATION));
        }
        let origin = |axis: &str| {
            text(
                props,
                &format!(
                    "dicom.TotalPixelMatrixOriginSequence[0].{axis}OffsetInSlideCoordinateSystem"
                ),
            )
            .and_then(|t| number(&t))
        };
        let (Some(x), Some(y)) = (origin("X"), origin("Y")) else {
            return Err(Unplaceable::Missing(TOTAL_PIXEL_MATRIX_ORIGIN));
        };
        // Given in µm, and only when it is not zero.
        let z = origin("Z").map_or(0.0, |z| z / 1000.0);
        let spacing = [
            "dicom.SharedFunctionalGroupsSequence[0].PixelMeasuresSequence[0].PixelSpacing",
            "dicom.PerFrameFunctionalGroupsSequence[0].PixelMeasuresSequence[0].PixelSpacing",
        ]
        .into_iter()
        .find_map(|key| numbers(props, key, 2))
        .filter(|s| s.iter().all(|v| *v > 0.0))
        .ok_or(Unplaceable::Missing(PIXEL_SPACING))?;
        Ok(SlideGeometry {
            frame_of_reference,
            origin: [x, y, z],
            row,
            column,
            // Pixel Spacing is the spacing between rows, then between
            // columns.
            row_spacing: spacing[0],
            column_spacing: spacing[1],
        })
    }

    /// Slide coordinates (mm) of image coordinates (level-0 pixels).
    ///
    /// Each component is computed on its own, so points that share a
    /// column or a row share the components the other axis does not move
    /// exactly (with direction cosines of 0 and ±1, the usual case): the
    /// axes of an ellipse stay exactly perpendicular in 32-bit floats.
    pub fn to_slide(&self, p: [f64; 2]) -> [f64; 3] {
        let along_row = self.column_spacing * (p[0] - 0.5);
        let along_column = self.row_spacing * (p[1] - 0.5);
        [0, 1, 2].map(|i| self.origin[i] + self.row[i] * along_row + self.column[i] * along_column)
    }

    /// Image coordinates (level-0 pixels) of slide coordinates (mm): the
    /// point's projection onto the image plane.
    pub fn to_image(&self, p: [f64; 3]) -> [f64; 2] {
        let a = self.row.map(|v| v * self.column_spacing);
        let b = self.column.map(|v| v * self.row_spacing);
        let d = [0, 1, 2].map(|i| p[i] - self.origin[i]);
        // Least squares (the exact inverse in the plane, also when the
        // direction cosines are not quite perpendicular).
        let (aa, ab, bb) = (dot(a, a), dot(a, b), dot(b, b));
        let (ad, bd) = (dot(a, d), dot(b, d));
        let det = aa * bb - ab * ab;
        [
            (bb * ad - ab * bd) / det + 0.5,
            (aa * bd - ab * ad) / det + 0.5,
        ]
    }

    /// Whether the image's rows and columns run along the slide's axes
    /// (direction cosines of 0 and ±1).
    pub fn axis_aligned(&self) -> bool {
        self.row
            .iter()
            .chain(&self.column)
            .all(|v| *v == 0.0 || v.abs() == 1.0)
    }

    /// How far apart, in pixels, two points may come out that were the
    /// same before their slide coordinates (at most `max_abs_mm` from the
    /// origin of the slide coordinate system) were rounded to 32-bit
    /// floats.
    pub fn precision_px(&self, max_abs_mm: f64) -> f64 {
        2.0 * f64::from(f32::EPSILON) * max_abs_mm / self.column_spacing.min(self.row_spacing)
    }

    /// The length in mm of `px` pixels along the rows and along the
    /// columns.
    pub fn millimetres(&self, px: [f64; 2]) -> [f64; 2] {
        [px[0] * self.column_spacing, px[1] * self.row_spacing]
    }
}

/// The one specimen a slide shows with its identifiers, the subject of a
/// report about it (Slim shows only reports about a specimen, and reads
/// these three from each).
#[derive(Debug, Clone, PartialEq)]
pub struct Specimen {
    pub uid: String,
    pub identifier: String,
    pub container: String,
}

impl Specimen {
    /// The specimen of a DICOM slide that describes exactly one with its
    /// UID, identifier and container identifier (which the VL Whole Slide
    /// Microscopy IOD requires); `None` otherwise.
    pub fn of_slide(props: &PropertyMap) -> Option<Specimen> {
        let several = props
            .keys()
            .any(|k| k.starts_with("dicom.SpecimenDescriptionSequence[1]"));
        if several {
            return None;
        }
        let of_sequence = |key: &str| {
            text(
                props,
                &format!("dicom.SpecimenDescriptionSequence[0].{key}"),
            )
        };
        Some(Specimen {
            uid: of_sequence("SpecimenUID").filter(|u| is_uid(u))?,
            identifier: of_sequence("SpecimenIdentifier")?,
            container: text(props, "dicom.ContainerIdentifier")?,
        })
    }
}
