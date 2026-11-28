use super::{flag, hsv, num, rgb, text, wled::Context};
use crate::model::{Bank, Result};
use serde_json::Value;
use std::collections::BTreeMap;

pub(crate) fn dimensions(count: usize, columns: usize) -> Result<(usize, usize)> {
    if columns == 0 {
        return Ok((count, 1));
    }
    if columns > count || !count.is_multiple_of(columns) {
        return Err("WLED needs complete matrix rows".into());
    }
    Ok((columns, count / columns))
}

pub(crate) fn published_pixels<'a>(
    prior: &'a crate::model::Snapshot,
    fixture: &str,
    layer: usize,
) -> Result<Option<&'a [[f64; 4]]>> {
    let Some(published) = prior
        .fixtures
        .iter()
        .find(|item| item.fixture.id == fixture)
    else {
        return if prior.frame == 0 {
            Ok(None)
        } else {
            Err(format!("Could not find published fixture {fixture}"))
        };
    };
    let bank = if layer == 0 {
        Some(&published.result)
    } else {
        published.layers.get(layer - 1)
    };
    bank.and_then(|bank| bank.colors.as_deref())
        .filter(|colors| !colors.is_empty())
        .map(Some)
        .ok_or_else(|| format!("Fixture {fixture} has no published pixel colors for layer {layer}"))
}

pub(crate) fn copy_segment(
    props: &BTreeMap<String, Value>,
    children: &[Bank],
    count: usize,
    context: &Context<'_>,
) -> Result<Vec<[f64; 4]>> {
    let fixture = text(props, "Source fixture", "");
    let source = if fixture.is_empty() {
        let Some(source) = children.iter().find_map(|bank| bank.colors.as_deref()) else {
            return Ok(vec![[0.; 4]; count]);
        };
        Some(source)
    } else {
        let layer = num(props, "Source layer", 0.) as usize;
        let Some(colors) = published_pixels(context.prior, fixture, layer)? else {
            return Ok(vec![[0.; 4]; count]);
        };
        Some(colors)
    }
    .filter(|colors| !colors.is_empty())
    .ok_or("WLED Copy Segment needs a child color bank or a source fixture with pixel colors")?;

    let (dw, _) = dimensions(count, num(props, "Columns", 0.) as usize)?;
    let (sw, sh) = dimensions(source.len(), num(props, "Source Columns", 0.) as usize)?;
    let transpose = sh > 1 && flag(props, "Transpose", false);
    let shift = num(props, "Hue shift", 0.).clamp(0., 1.);
    let lighten = num(props, "Lighten", 0.).clamp(0., 1.);
    let brighten = num(props, "Brighten", 0.).clamp(0., 1.);
    Ok((0..count)
        .map(|index| {
            let color = if sh == 1 {
                source.get(index).copied()
            } else {
                let (x, y) = (index % dw, index / dw);
                let (x, y) = if transpose { (y, x) } else { (x, y) };
                (x < sw && y < sh).then(|| source[y * sw + x])
            };
            let Some(color) = color else {
                return [0.; 4];
            };
            if shift == 0. && lighten == 0. && brighten == 0. {
                return color;
            }
            let [h, s, v, a] = hsv(color);
            rgb([h + shift, s * (1. - lighten), v + (1. - v) * brighten, a])
        })
        .collect())
}
