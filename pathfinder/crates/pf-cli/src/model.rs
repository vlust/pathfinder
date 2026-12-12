//! Inspect an unplaced vendor model before it has a library type.
use std::{error::Error, fs, path::Path};

use pf_build::model::Inspection;
use serde_json::json;

pub fn inspect(file: &Path, svg: Option<&Path>, json: bool) -> Result<(), Box<dyn Error>> {
    let bytes = fs::read(file).map_err(|e| format!("{}: {e}", file.display()))?;
    let Inspection {
        low,
        high,
        size,
        triangles,
        problems,
        sheet,
    } = pf_build::model::inspect(&file.to_string_lossy(), &bytes, svg.is_some())
        .map_err(|e| format!("{}: {e}", file.display()))?;
    if let (Some(path), Some(sheet)) = (svg, sheet) {
        if path
            .canonicalize()
            .is_ok_and(|p| file.canonicalize().as_ref().ok() == Some(&p))
        {
            return Err("give the SVG a different path from the model".into());
        }
        fs::write(path, sheet).map_err(|e| format!("{}: {e}", path.display()))?;
    }
    if json {
        println!(
            "{}",
            json!({"units":"mm","min":low,"max":high,"size":size,
            "triangles":triangles,"problems":problems})
        );
    } else {
        for (i, axis) in ["X", "Y", "Z"].iter().enumerate() {
            println!(
                "{axis}  {:>10.3} to {:>10.3} mm  ({:.3} mm)",
                low[i], high[i], size[i]
            );
        }
        println!("{} triangles", triangles);
        for problem in problems {
            eprintln!("{}: {problem}", file.display());
        }
    }
    Ok(())
}
