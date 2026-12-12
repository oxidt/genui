//! Lucide icons for key figures, inlined as SVG (ISC licence).

#[cfg(feature = "topcoat")]
use topcoat::view::Unescaped;

const fn svg(body: &'static str) -> &'static str {
    body
}

const MOON: &str = svg(r#"<path d="M12 3a6 6 0 0 0 9 9 9 9 0 1 1-9-9Z"/>"#);
// Key figures: weather and place.
const THERMOMETER: &str = svg(r#"<path d="M14 4v10.54a4 4 0 1 1-4 0V4a2 2 0 0 1 4 0Z"/>"#);
const SUN: &str = svg(
    r#"<circle cx="12" cy="12" r="4"/><path d="M12 2v2"/><path d="M12 20v2"/><path d="m4.93 4.93 1.41 1.41"/><path d="m17.66 17.66 1.41 1.41"/><path d="M2 12h2"/><path d="M20 12h2"/><path d="m6.34 17.66-1.41 1.41"/><path d="m19.07 4.93-1.41 1.41"/>"#,
);
const CLOUD_SUN: &str = svg(
    r#"<path d="M12 2v2"/><path d="m4.93 4.93 1.41 1.41"/><path d="M20 12h2"/><path d="m19.07 4.93-1.41 1.41"/><path d="M15.947 12.65a4 4 0 0 0-5.925-4.128"/><path d="M13 22H7a5 5 0 1 1 4.9-6H13a3 3 0 0 1 0 6Z"/>"#,
);
const CLOUD_MOON: &str = svg(
    r#"<path d="M13 16a3 3 0 1 1 0 6H7a5 5 0 1 1 4.9-6Z"/><path d="M10.1 9A6 6 0 0 1 16 4a4.24 4.24 0 0 0 6 6 6 6 0 0 1-3 5.197"/>"#,
);
const CLOUD: &str = svg(r#"<path d="M17.5 19H9a7 7 0 1 1 6.71-9h1.79a4.5 4.5 0 1 1 0 9Z"/>"#);
const CLOUD_FOG: &str = svg(
    r#"<path d="M4 14.899A7 7 0 1 1 15.71 8h1.79a4.5 4.5 0 0 1 2.5 8.242"/><path d="M16 17H7"/><path d="M17 21H9"/>"#,
);
const WIND: &str = svg(
    r#"<path d="M17.7 7.7a2.5 2.5 0 1 1 1.8 4.3H2"/><path d="M9.6 4.6A2 2 0 1 1 11 8H2"/><path d="M12.6 19.4A2 2 0 1 0 14 16H2"/>"#,
);
const CLOUD_RAIN: &str = svg(
    r#"<path d="M4 14.899A7 7 0 1 1 15.71 8h1.79a4.5 4.5 0 0 1 2.5 8.242"/><path d="M16 14v6"/><path d="M8 14v6"/><path d="M12 16v6"/>"#,
);
const CLOUD_SNOW: &str = svg(
    r#"<path d="M4 14.899A7 7 0 1 1 15.71 8h1.79a4.5 4.5 0 0 1 2.5 8.242"/><path d="M8 15h.01"/><path d="M8 19h.01"/><path d="M12 17h.01"/><path d="M12 21h.01"/><path d="M16 15h.01"/><path d="M16 19h.01"/>"#,
);
const CLOUD_HAIL: &str = svg(
    r#"<path d="M4 14.899A7 7 0 1 1 15.71 8h1.79a4.5 4.5 0 0 1 2.5 8.242"/><path d="M16 14v2"/><path d="M8 14v2"/><path d="M16 20h.01"/><path d="M8 20h.01"/><path d="M12 16v2"/><path d="M12 22h.01"/>"#,
);
const CLOUD_LIGHTNING: &str = svg(
    r#"<path d="M6 16.326A7 7 0 1 1 15.71 8h1.79a4.5 4.5 0 0 1 .5 8.973"/><path d="m13 12-3 5h4l-3 5"/>"#,
);
const DROPLETS: &str = svg(
    r#"<path d="M7 16.3c2.2 0 4-1.83 4-4.05 0-1.16-.57-2.26-1.71-3.19S7.29 6.75 7 5.3c-.29 1.45-1.14 2.84-2.29 3.76S3 11.1 3 12.25c0 2.22 1.8 4.05 4 4.05z"/><path d="M12.56 6.6A10.97 10.97 0 0 0 14 3.02c.5 2.5 2 4.9 4 6.5s3 3.5 3 5.5a6.98 6.98 0 0 1-11.91 4.97"/>"#,
);
const MAP_PIN: &str = svg(
    r#"<path d="M20 10c0 6-8 12-8 12s-8-6-8-12a8 8 0 0 1 16 0Z"/><circle cx="12" cy="10" r="3"/>"#,
);

/// The icon a key figure names, as the engine picks it: "thermometer", "cloud-fog", …
pub(super) fn figure(name: &str) -> Option<&'static str> {
    Some(match name {
        "thermometer" => THERMOMETER,
        "sun" => SUN,
        "moon" => MOON,
        "cloud-sun" => CLOUD_SUN,
        "cloud-moon" => CLOUD_MOON,
        "cloud" => CLOUD,
        "cloud-fog" => CLOUD_FOG,
        "wind" => WIND,
        "cloud-rain" => CLOUD_RAIN,
        "cloud-snow" => CLOUD_SNOW,
        "cloud-hail" => CLOUD_HAIL,
        "cloud-lightning" => CLOUD_LIGHTNING,
        "droplets" => DROPLETS,
        "map-pin" => MAP_PIN,
        _ => return None,
    })
}

/// An inline, decorative (`aria-hidden`) icon.
#[cfg(feature = "topcoat")]
pub(super) fn icon(body: &'static str, size: u32) -> Unescaped<String> {
    Unescaped::new_unchecked(format!(
        r#"<svg xmlns="http://www.w3.org/2000/svg" width="{size}" height="{size}" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true">{body}</svg>"#
    ))
}
