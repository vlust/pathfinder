//! A part's front view from the STEP model its maker ships.
use pf_scene::{front, tessellate, transform};

/// WAGO's TOPJOB S 2002-1204 as CADENAS serves it from 3dfindit: an AP242
/// file (`AP242_MANAGED_MODEL_BASED_3D_ENGINEERING_MIM_LF`), licensed by its
/// own header under CC BY-ND 4.0 and kept here unchanged. Its block lies
/// with its width along the model's z, its height along x and its depth
/// along y, the rail's face at y = 0.
const WAGO: &[u8] = include_bytes!("../../../tests/fixtures/step/2002-1204_HI.stp");

/// The model's z is the part's right, its x the part's up, and the part's
/// bottom left on the rail's face is the model's (-28.55, 0, 0).
fn wago_placing() -> transform::Matrix {
    [
        0.0, 1.0, 0.0, 0.0, //
        0.0, 0.0, 1.0, 0.0, //
        1.0, 0.0, 0.0, 0.0, //
        0.0, 28.55, 0.0, 1.0,
    ]
}

#[test]
fn an_ap242_model_reads_and_is_seen_from_the_front_at_its_size() {
    let model = tessellate(WAGO).unwrap();
    assert!(model.problems.is_empty(), "{:?}", model.problems);
    assert!(model.triangles() > 4000);
    let seen = front(&model, &wago_placing(), &pf_scene::Detail::FINE).unwrap();
    if let Ok(out) = std::env::var("PF_VIEW_SVG") {
        let [l, b, r, t] = seen.bounds;
        std::fs::write(out, format!(
            "<svg xmlns='http://www.w3.org/2000/svg' viewBox='{} {} {} {}' width='{}' height='{}'><g transform='scale(1,-1)'><path d='{}' fill='none' stroke='black' stroke-width='0.05'/></g></svg>",
            l - 1.0, -t - 1.0, r - l + 2.0, t - b + 2.0, (r - l + 2.0) * 12.0, (t - b + 2.0) * 12.0, seen.path)).unwrap();
    }
    // 5.2 mm wide on the rail and 48.45 mm tall, as WAGO's sheet states,
    // to the depth buffer's cell where a rounded end meets the bounds.
    let [left, bottom, right, top] = seen.bounds;
    assert!(
        left.abs() < 0.05 && bottom.abs() < 0.05,
        "{:?}",
        seen.bounds
    );
    assert!(
        (right - 5.2).abs() < 0.05 && (top - 48.45).abs() < 0.05,
        "{:?}",
        seen.bounds
    );
    assert!(seen.runs > 30, "{} runs", seen.runs);
}
