//! How a part is mounted, and how its maker's model lies on it: the `solid`
//! and `mount` aspects.
//!
//! Both are stated in the part's own frame. Seen from the front, x runs
//! right along the part's width, y up along its height and z out of the
//! wall along its depth. The origin is its bottom left corner on the plane
//! it is mounted at: the rail's front face on a rail, the wall's face on a
//! wall. Behind that plane is only what reaches into the carrier.

use serde_json::Value;

use crate::AspectError;

/// The `solid` aspect: the maker's model, a STEP file, and how it lies in
/// the part's frame. The model's axes are those the file places it in,
/// any assembly placement it states applied, as it is tessellated.
#[derive(Debug, Clone, PartialEq)]
pub struct Solid {
    /// The file, as `load()` names it: `@library/...`.
    pub file: String,
    /// The model's directions that are the part's right and up, as unit
    /// vectors at right angles.
    pub right: [f64; 3],
    pub up: [f64; 3],
    /// The model point at the part's origin, in the model's axes, in mm.
    pub origin: [f64; 3],
    /// How much of the model a drawing of the part from the front draws:
    /// `fine`, `calm` (the default) or `coarse`.
    pub detail: String,
}

impl Solid {
    /// The part's out of the wall, in the model's axes: right × up.
    pub fn out(&self) -> [f64; 3] {
        let (r, u) = (self.right, self.up);
        [
            r[1] * u[2] - r[2] * u[1],
            r[2] * u[0] - r[0] * u[2],
            r[0] * u[1] - r[1] * u[0],
        ]
    }

    /// What tells this solid from another: its file and its frame. One
    /// file stated in two frames is two solids.
    pub fn key(&self) -> String {
        format!(
            "{} {:?} {:?} {:?} {}",
            self.file, self.right, self.up, self.origin, self.detail
        )
    }

    /// The 4 by 4 matrix, column-major, that takes a model point into the
    /// part's frame.
    pub fn placing(&self) -> [f64; 16] {
        let rows = [self.right, self.up, self.out()];
        let dot = |a: [f64; 3], b: [f64; 3]| a[0] * b[0] + a[1] * b[1] + a[2] * b[2];
        let mut m = [0.0; 16];
        for (row, axis) in rows.iter().enumerate() {
            for column in 0..3 {
                m[column * 4 + row] = axis[column];
            }
            m[12 + row] = -dot(*axis, self.origin);
        }
        m[15] = 1.0;
        m
    }
}

impl TryFrom<&Value> for Solid {
    type Error = AspectError;
    fn try_from(value: &Value) -> Result<Self, AspectError> {
        let wrong = |message: &str| AspectError::new("solid", message);
        let file = value
            .get("file")
            .and_then(Value::as_str)
            .ok_or_else(|| wrong("names no file"))?
            .to_owned();
        let triple =
            |name: &str, read: &dyn Fn(&Value) -> Option<f64>| -> Result<[f64; 3], AspectError> {
                let Some(Value::Array(items)) = value.get(name) else {
                    return Err(wrong(&format!("states no {name}")));
                };
                let numbers: Option<Vec<f64>> = items.iter().map(read).collect();
                match numbers.as_deref() {
                    Some(&[x, y, z]) if [x, y, z].iter().all(|c| c.is_finite()) => Ok([x, y, z]),
                    _ => Err(wrong(&format!("its {name} is not three numbers"))),
                }
            };
        let right = triple("right", &Value::as_f64)?;
        let up = triple("up", &Value::as_f64)?;
        let origin = triple("origin", &|c| millimetres(c))?;
        let length = |v: [f64; 3]| (v[0] * v[0] + v[1] * v[1] + v[2] * v[2]).sqrt();
        let across = right[0] * up[0] + right[1] * up[1] + right[2] * up[2];
        if (length(right) - 1.0).abs() > 1e-6 || (length(up) - 1.0).abs() > 1e-6 {
            return Err(wrong("its right and up are unit directions"));
        }
        if across.abs() > 1e-6 {
            return Err(wrong("its right and up are not at right angles"));
        }
        let detail = match value.get("detail") {
            None | Some(Value::Null) => "calm".to_owned(),
            Some(Value::String(level)) if ["fine", "calm", "coarse"].contains(&level.as_str()) => {
                level.clone()
            }
            Some(other) => {
                return Err(wrong(&format!(
                    "its detail is fine, calm or coarse; got {other}"
                )))
            }
        };
        Ok(Solid {
            file,
            right,
            up,
            origin,
            detail,
        })
    }
}

/// The `mount` aspect: what carries the part.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Mount {
    /// It snaps onto a rail whose centre line runs across it at `line`
    /// above its bottom edge, in mm.
    Rail { line: f64 },
    /// It is screwed flat to a wall, its back on the wall's face: a
    /// cabinet's mounting plate, or a wall of the plant.
    Wall,
}

impl TryFrom<&Value> for Mount {
    type Error = AspectError;
    fn try_from(value: &Value) -> Result<Self, AspectError> {
        match value.get("on").and_then(Value::as_str) {
            Some("rail") => match value.get("line").and_then(millimetres) {
                Some(line) if line.is_finite() && line >= 0.0 => Ok(Mount::Rail { line }),
                _ => Err(AspectError::new("mount", "a rail's line is a length in mm")),
            },
            Some("wall") => Ok(Mount::Wall),
            _ => Err(AspectError::new(
                "mount",
                format!("is on a rail or on a wall; got {value}"),
            )),
        }
    }
}

/// A length as the standard library writes one, `{"value": 12, "unit":
/// "mm"}`, in mm.
fn millimetres(value: &Value) -> Option<f64> {
    (value.get("unit")?.as_str()? == "mm").then(|| value.get("value")?.as_f64())?
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn apply(m: &[f64; 16], p: [f64; 3]) -> [f64; 3] {
        let mut out = [0.0; 3];
        for (row, value) in out.iter_mut().enumerate() {
            *value = m[row] * p[0] + m[4 + row] * p[1] + m[8 + row] * p[2] + m[12 + row];
        }
        out
    }

    #[test]
    fn a_solid_takes_its_model_into_the_parts_frame() {
        // Beckhoff's 12 mm terminal: it stands on the model's x, its width
        // along z, its origin on the rail 36.2 mm above its bottom.
        let solid = Solid::try_from(&json!({
            "file": "@lib/t.stp",
            "right": [0, 0, 1],
            "up": [1, 0, 0],
            "origin": [{"value": -36.2, "unit": "mm"}, {"value": 0, "unit": "mm"}, {"value": 0, "unit": "mm"}],
        }))
        .unwrap();
        assert_eq!(solid.out(), [0.0, 1.0, 0.0]);
        let m = solid.placing();
        let close = |a: [f64; 3], b: [f64; 3]| a.iter().zip(b).all(|(a, b)| (a - b).abs() < 1e-9);
        assert!(close(apply(&m, [-36.2, 0.0, 0.0]), [0.0, 0.0, 0.0]));
        // Its top at the model's x 63.8, its right side at z 12, its front
        // at y 60.4.
        assert!(close(apply(&m, [63.8, 60.4, 12.0]), [12.0, 100.0, 60.4]));
    }

    #[test]
    fn a_solid_whose_up_runs_down_a_models_axis_turns_it_that_way() {
        // A supply whose model's height runs down its z from 129.65 and
        // whose front is at its y 123: up is -z, so out of the wall is
        // right x up = +y.
        let mm = |v: f64| json!({"value": v, "unit": "mm"});
        let solid = Solid::try_from(&json!({
            "file": "@lib/t.stp",
            "right": [1, 0, 0],
            "up": [0, 0, -1],
            "origin": [mm(0.0), mm(0.0), mm(129.65)],
        }))
        .unwrap();
        assert_eq!(solid.out(), [0.0, 1.0, 0.0]);
        let m = solid.placing();
        let close = |a: [f64; 3], b: [f64; 3]| a.iter().zip(b).all(|(a, b)| (a - b).abs() < 1e-9);
        // Its bottom left on the wall, its top right at the front.
        assert!(close(apply(&m, [0.0, 0.0, 129.65]), [0.0, 0.0, 0.0]));
        assert!(close(apply(&m, [36.0, 123.0, 0.0]), [36.0, 129.65, 123.0]));
        // A right that runs down an axis turns the part about its height.
        let solid = Solid::try_from(&json!({
            "file": "@lib/t.stp",
            "right": [-1, 0, 0],
            "up": [0, 1, 0],
            "origin": [mm(36.0), mm(0.0), mm(0.0)],
        }))
        .unwrap();
        assert_eq!(solid.out(), [0.0, 0.0, -1.0]);
        assert!(close(
            apply(&solid.placing(), [0.0, 10.0, -5.0]),
            [36.0, 10.0, 5.0]
        ));
    }

    #[test]
    fn a_solid_whose_axes_are_not_at_right_angles_is_refused() {
        let solid = |right: Value, up: Value| {
            Solid::try_from(&json!({"file": "f.stp", "right": right, "up": up,
                "origin": [{"value": 0, "unit": "mm"}, {"value": 0, "unit": "mm"}, {"value": 0, "unit": "mm"}]}))
        };
        assert!(solid(json!([1, 0, 0]), json!([1, 0, 0])).is_err());
        assert!(solid(json!([2, 0, 0]), json!([0, 1, 0])).is_err());
        assert!(solid(json!([1, 0, 0]), json!([0, 1, 0])).is_ok());
    }

    #[test]
    fn a_mount_is_on_a_rail_at_a_line_or_on_a_wall() {
        let rail = json!({"on": "rail", "line": {"value": 36.2, "unit": "mm"}});
        assert_eq!(Mount::try_from(&rail).unwrap(), Mount::Rail { line: 36.2 });
        assert_eq!(
            Mount::try_from(&json!({"on": "wall"})).unwrap(),
            Mount::Wall
        );
        assert!(Mount::try_from(&json!({"on": "ceiling"})).is_err());
        assert!(Mount::try_from(&json!({"on": "rail"})).is_err());
    }
}
