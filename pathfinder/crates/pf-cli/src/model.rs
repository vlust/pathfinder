//! Inspect an unplaced vendor model before it has a library type.
use std::{error::Error, fmt::Write, fs, path::Path};

use pf_scene::{Detail, Model, Triangles};
use serde_json::json;

pub fn inspect(file: &Path, svg: Option<&Path>, json: bool) -> Result<(), Box<dyn Error>> {
    let bytes = fs::read(file).map_err(|e| format!("{}: {e}", file.display()))?;
    let model = pf_scene::read_model(&file.to_string_lossy(), &bytes)
        .map_err(|e| format!("{}: {e}", file.display()))?;
    let [low, high] = model
        .meshes
        .iter()
        .filter_map(Triangles::bounds)
        .reduce(|[a, b], [c, d]| {
            [
                std::array::from_fn(|i| a[i].min(c[i])),
                std::array::from_fn(|i| b[i].max(d[i])),
            ]
        })
        .ok_or("the model has no vertices")?;
    let size = [0, 1, 2].map(|i| high[i] - low[i]);
    if let Some(path) = svg {
        if path
            .canonicalize()
            .is_ok_and(|p| file.canonicalize().as_ref().ok() == Some(&p))
        {
            return Err("give the SVG a different path from the model".into());
        }
        let sheet = projections(&model, size);
        fs::write(path, sheet).map_err(|e| format!("{}: {e}", path.display()))?;
    }
    if json {
        println!(
            "{}",
            json!({"units":"mm","min":low,"max":high,"size":size,
            "triangles":model.triangles(),"problems":model.problems})
        );
    } else {
        for (i, axis) in ["X", "Y", "Z"].iter().enumerate() {
            println!(
                "{axis}  {:>10.3} to {:>10.3} mm  ({:.3} mm)",
                low[i], high[i], size[i]
            );
        }
        println!("{} triangles", model.triangles());
        for problem in model.problems {
            eprintln!("{}: {problem}", file.display());
        }
    }
    Ok(())
}

// Keep the six projections to one scale. Each column looks at opposite
// faces, so the up axis stays put while both right and front reverse.
fn projections(model: &Model, size: [f64; 3]) -> String {
    let mut svg = String::from(
        r#"<svg xmlns="http://www.w3.org/2000/svg" width="1200" height="840" viewBox="0 0 1200 840" font-family="monospace" font-size="15" text-anchor="middle">
<rect width="100%" height="100%" fill="white"/>"#,
    );
    let scale = 350.0 / size.into_iter().fold(0., f64::max);
    for (column, (right, up, front)) in [(0, 1, 2), (1, 2, 0), (2, 0, 1)].into_iter().enumerate() {
        for (row, sign) in [1., -1.].into_iter().enumerate() {
            let mut matrix = [0.; 16];
            matrix[4 * right] = sign;
            matrix[4 * up + 1] = 1.;
            matrix[4 * front + 2] = sign;
            matrix[15] = 1.;
            let Some(view) = pf_scene::front(model, &matrix, &Detail::FINE) else {
                continue;
            };
            let [l, b, r, t] = view.bounds;
            let x = 200 + column * 400;
            let y = 206 + row * 420;
            let axes = ["X", "Y", "Z"];
            let side = if sign > 0. { "+" } else { "-" };
            writeln!(svg,r#"<g transform="translate({x} {y})">
<path transform="scale({scale} -{scale}) translate({} {})" d="{}" stroke="black" stroke-width="{}" fill="none"/>
<text y="198">{}{}   right {}{}   up +{}</text></g>"#,
                -(l+r)/2.,-(b+t)/2.,view.path,1./scale,side,axes[front],side,axes[right],axes[up]).unwrap();
        }
    }
    svg.push_str("</svg>\n");
    svg
}
