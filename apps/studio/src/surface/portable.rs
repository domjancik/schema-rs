//! The remote player uses Studio's widget drawing list and hit geometry.
//! It never constructs an editor, a local project, or an evaluation session.
use super::*;
#[cfg(target_arch = "wasm32")]
use wasm_bindgen::prelude::*;

fn drawing(op: &Shape) -> Result<Value, String> {
    Ok(match op {
        Shape::Fill(r, radius, color) => json!(["fill", r, radius, color]),
        Shape::Clip(r) => json!(["clip", r]),
        Shape::Pop => json!(["pop"]),
        Shape::Line(from, to, width, color) => json!(["line", from, to, width, color]),
        Shape::Text(pt, text, h, color, weight) => json!(["text", pt, text, h, color, weight]),
        Shape::Readout(pt, text, h, color, bold) => json!(["number", pt, text, h, color, bold]),
        _ => return Err("Unsupported drawing primitive on instrument surface".into()),
    })
}

pub(super) fn frame(
    snapshot: &Value,
    width: f32,
    pressed: Option<u32>,
    available: Option<f32>,
) -> Result<Value, String> {
    let stack: Stack =
        serde_json::from_value(snapshot["surface"].clone()).map_err(|e| e.to_string())?;
    surface::validate(&stack)?;
    let tabs: Option<Vec<schema_rs::surface_tabs::Tab>> = snapshot
        .get("surface_tabs")
        .map(|v| serde_json::from_value(v.clone()).map_err(|e| e.to_string()))
        .transpose()?;
    let pages = schema_rs::surface_tabs::split(stack, tabs.as_deref());
    let active = snapshot["active_tab"].as_u64();
    let stack = pages
        .iter()
        .find(|p| Some(p.root.id) == active)
        .unwrap_or(&pages[0]);
    let items = surface::snapshot_descriptors(snapshot)?;
    let mut canvas = Canvas::default();
    let ideal = surface_height(&stack.root);
    let height = available
        .unwrap_or(ideal)
        .clamp(widget_height(&stack.root, true), ideal * 1.25)
        .min(3000.);
    let key = pressed.map(|id| format!("instrument:widget:{id}"));
    view::paint_widgets(
        None,
        key.as_deref(),
        |d| d.reference.instance.clone(),
        &mut canvas,
        rect(0., 0., width, height),
        stack,
        &items,
    );
    let ops = canvas
        .ops
        .iter()
        .map(drawing)
        .collect::<Result<Vec<_>, _>>()?;
    let hits = canvas
        .hits
        .iter()
        .map(|hit| {
            let id = hit
                .key
                .strip_prefix("instrument:widget:")
                .and_then(|s| s.parse::<u32>().ok())
                .ok_or("Invalid widget ID")?;
            let node = stack.root.find(id.into()).ok_or("Missing widget")?;
            let level = |k: &str| node.properties.get(k)
                .and_then(|v| surface::descriptor(&items,v))
                .and_then(surface::level);
            let position = match node.behavior.as_str() {
                "Slider" => Some([level("Target").unwrap_or_default(),0.]),
                "XY Pad" => Some([level("X").unwrap_or_default(),level("Y").unwrap_or_default()]),
                _ => None,
            };
            Ok::<_, String>(json!({"id":id,"kind":node.behavior,"label":hit.label,"r":hit.r,"position":position}))
        })
        .collect::<Result<Vec<_>, _>>()?;
    Ok(json!({"width":width,"height":height,"ops":ops,"hits":hits}))
}

#[cfg(target_arch = "wasm32")]
#[wasm_bindgen]
pub fn surface_frame(
    snapshot: &str,
    width: f32,
    pressed: Option<u32>,
    available: Option<f32>,
) -> Result<String, JsValue> {
    let data = serde_json::from_str(snapshot).map_err(|e| e.to_string())?;
    Ok(frame(&data, width, pressed, available)?.to_string())
}

#[cfg_attr(target_arch = "wasm32", wasm_bindgen)]
pub fn surface_position(w: f32, h: f32, x: f32, y: f32) -> Vec<f64> {
    play::position(rect(0., 0., w, h), p(x, y)).to_vec()
}

#[test]
fn instrument_surface_shares_draw_ops_hit_bounds_and_axes() {
    let project = schema_rs::instrument_package::breathing_demo()
        .unwrap()
        .project;
    let rows = catalogue(&project);
    let mut stack = surface::parse(surface::EXAMPLE).unwrap();
    let pad = stack.root.children[0].children.last_mut().unwrap();
    for (axis, d) in ["X", "Y"].iter().zip(&rows) {
        pad.properties.insert(axis.to_string(), json!(d.reference));
    }
    let snapshot = json!({"surface":stack,"parameters":rows});
    for width in [320., 700.] {
        let mut local = Canvas::default();
        view::paint_widgets(
            None,
            None,
            |d| d.reference.instance.clone(),
            &mut local,
            rect(0., 0., width, surface_height(&stack.root)),
            &stack,
            &rows,
        );
        let remote = frame(&snapshot, width, None, None).unwrap();
        assert_eq!(
            remote["ops"],
            json!(
                local
                    .ops
                    .iter()
                    .map(drawing)
                    .collect::<Result<Vec<_>, _>>()
                    .unwrap()
            )
        );
        assert_eq!(remote["hits"].as_array().unwrap().len(), 3);
        for (hit, r) in local.hits.iter().zip(remote["hits"].as_array().unwrap()) {
            assert_eq!(json!(hit.r), r["r"]);
            assert_eq!(hit.label, r["label"]);
        }
    }
    let short = frame(&snapshot, 360., None, Some(215.)).unwrap();
    for hit in short["hits"].as_array().unwrap() {
        assert!(hit["r"]["h"].as_f64().unwrap() >= 44.);
    }
    assert_eq!(surface_position(80., 100., 20., 25.), [0.25, 0.75]);
    assert_eq!(surface_position(80., 100., 90., -5.), [1., 1.]);
}
