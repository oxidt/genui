//! Only the 14 figure icons can be selected by card data.
use oxidt_icons::svg;
#[cfg(feature = "topcoat")]
use topcoat::view::Unescaped;

pub(super) fn figure(name: &str) -> Option<&'static str> {
    Some(match name {
        "thermometer" => svg::THERMOMETER,
        "sun" => svg::SUN,
        "moon" => svg::MOON,
        "cloud" => svg::CLOUD,
        "cloud-sun" => svg::CLOUD_SUN,
        "cloud-moon" => svg::CLOUD_MOON,
        "cloud-fog" => svg::CLOUD_FOG,
        "wind" => svg::WIND,
        "cloud-rain" => svg::CLOUD_RAIN,
        "cloud-snow" => svg::CLOUD_SNOW,
        "cloud-hail" => svg::CLOUD_HAIL,
        "cloud-lightning" => svg::CLOUD_LIGHTNING,
        "droplets" => svg::DROPLETS,
        "map-pin" => svg::MAP_PIN,
        _ => return None,
    })
}

#[cfg(feature = "topcoat")]
pub(super) fn icon(body: &'static str, size: u32) -> Unescaped<String> {
    Unescaped::new_unchecked(format!(
        r#"<svg xmlns="http://www.w3.org/2000/svg" width="{size}" height="{size}" viewBox="0 0 20 20" aria-hidden="true">{body}</svg>"#
    ))
}
