//! What is real about each moon's picture, one click away (ADR-070). Sources in full:
//! docs/PLANET-MAPS.md.

use super::planet_words::Words;
use crate::render::planet_map::Body;
use cosmos_reference::small::{self, Form, Seen, Small};

/// Below all of them: what is finer than any map is ours.
const FINE: &str = "Craters finer than its map, a few kilometres and less, are made up in \
                    the numbers that such ground has.";
const SHADED: &str = "Heights were read by us from light and shade in the pictures: right in \
                      shape, not measured.";

/// How wide the largest craters are, in kilometres, that the maps' maker put where the
/// pictures are smeared: 2.4 degrees (`examples/natural/craters.rs`).
fn filled(name: &str) -> String {
    let km = match name {
        "Mimas" => 8,
        "Tethys" => 22,
        "Dione" => 23,
        "Rhea" => 32,
        "Iapetus" => 31,
        "Ganymede" => 110,
        "Callisto" => 100,
        _ => return FINE.to_string(),
    };
    format!(
        "Craters finer than its map are made up in the numbers that such ground has, and \
         where the pictures are smeared or show no shadows also larger ones, up to {km} km wide."
    )
}

/// A world without a map: what is known of it, and what is made up.
fn made_up(s: &Small) -> Words {
    let name = s.name;
    let measured = !small::COLOUR_BY_KIND.contains(&name);
    let worked_out = small::BRIGHTNESS_WORKED_OUT.contains(&name);
    let colour = match (measured, worked_out) {
        (true, false) => ", its brightness and its colour",
        (true, true) => " and its colour",
        (false, false) => " and its brightness",
        (false, true) => "",
    };
    let are = if colour.is_empty() { "is" } else { "are" };
    // What people know it by, where that is in here.
    let known = match name {
        "Arrokoth" => " So are its two bodies and the bright neck between them.",
        "Mathilde" => " Its nine largest named craters are where they are.",
        "Eros" => " Its largest craters are where they are, also the saddle Himeros.",
        "Ida" | "Gaspra" => " Its largest craters are where they are.",
        "Itokawa" => {
            " Its two smooth seas of gravel and its four highest blocks are where they are, and it has as many boulders as were counted."
        }
        "Bennu" => " Its largest boulder and crater are where they are.",
        _ => "",
    };
    let lobes = match s.form {
        Form::Lobes {
            measured: false, ..
        } => " Its lobes are set by eye.",
        _ => "",
    };
    let (real, drawn, credit) = match s.seen {
        Seen::Shape => (
            format!("Seen: the shape of {name}{colour}, by telescopes on Earth."),
            "Made up: all of its ground.",
            match s.form {
                Form::Egg => "Shape: DAMIT (CC BY 4.0)",
                _ => "Shape: Marchis and others 2021",
            },
        ),
        Seen::Flown => (
            format!(
                "Seen: a spacecraft was at {name}. How long it is each way{colour} {are} as \
                 measured.{known}"
            ),
            if known.is_empty() {
                "Made up: all of its ground. There is no map of it in here."
            } else {
                "Made up: all else on it. There is no map of it in here."
            },
            match name {
                "Arrokoth" => "Shape: Porter and others 2026",
                "Mathilde" | "Eros" | "Ida" | "Gaspra" | "Itokawa" | "Bennu" => {
                    "Names and places: IAU, USGS"
                }
                _ => "",
            },
        ),
        Seen::Axes => (
            format!("Measured: how long {name} is each way{colour}. Nobody saw it."),
            "Made up: everything on it.",
            "",
        ),
        _ => (
            format!("Measured: the size of {name}{colour}. No telescope ever saw more than a dot."),
            "Made up: everything on it, and which way it is tilted.",
            "",
        ),
    };
    let kind = if measured {
        ""
    } else {
        " Its colour is that of its kind: nobody was found who measured it."
    };
    let red = match name {
        "Arrokoth" => " Its red is drawn stronger than measured, as in the published pictures.",
        _ => "",
    };
    let bright = if worked_out {
        " How bright it is was worked out from its size, not measured."
    } else {
        ""
    };
    Words {
        real: format!("{real} Its place is that of this day.").into(),
        drawn: format!("{drawn}{lobes}{bright}{kind}{red}").into(),
        credit,
    }
}

/// `yours`: it is a moon that the player threw, which only wears this face.
pub fn words(body: Body, yours: bool) -> Words {
    let small = small::find(body.name())
        .filter(|s| !matches!(body.name(), "Pallas" | "Hygiea" if s.seen == Seen::Shape));
    if let Some(small) = small.filter(|s| s.seen != Seen::Mapped) {
        return made_up(small);
    }
    let cassini = "NASA, JPL-Caltech, Space Science Institute, Lunar and Planetary Institute \
                   (Paul Schenk); shape and size: IAU";
    let (real, drawn, credit): (&str, String, &'static str) = match body.name() {
        name @ ("Mimas" | "Tethys" | "Dione" | "Rhea" | "Iapetus") => (
            match name {
                "Mimas" => {
                    "Mimas as Cassini saw it, 2004 to 2014. The great crater is Herschel, 139 km wide."
                }
                "Tethys" => {
                    "Tethys as Cassini saw it, 2004 to 2014, with the crater Odysseus and the valley Ithaca."
                }
                "Dione" => {
                    "Dione as Cassini saw it, 2004 to 2014. The bright lines are cliffs of ice."
                }
                "Rhea" => "Rhea as Cassini saw it, 2004 to 2014.",
                _ => {
                    "Iapetus as Cassini saw it, 2004 to 2014: one half dark as coal, one bright as snow."
                }
            },
            match name {
                "Mimas" => format!("One grey for all of it, by us. {SHADED} {}", filled(name)),
                _ => format!(
                    "Colours worked out from infrared, green and ultraviolet, toned down. {SHADED} {}",
                    filled(name)
                ),
            },
            match name {
                "Mimas" => {
                    "NASA, JPL-Caltech, Space Science Institute, German Aerospace Center (DLR), \
                     Lunar and Planetary Institute (Paul Schenk); shape and size: IAU"
                }
                _ => cassini,
            },
        ),
        "Enceladus" => (
            "Enceladus as Cassini saw it, 2004 to 2014. Its large heights were measured \
             from pairs of pictures.",
            format!(
                "Colours worked out from infrared, green and ultraviolet, toned down. The jets at its south pole are missing. {FINE}"
            ),
            cassini,
        ),
        "Moon" => (
            "Our Moon by the Lunar Reconnaissance Orbiter, from 2009 on. Heights by its laser.",
            format!("Colours close to natural, a little stronger. {FINE}"),
            "NASA's Scientific Visualization Studio, Arizona State University",
        ),
        "Io" => (
            "Io as Galileo and Voyager saw it, 1979 to 2001.",
            "Its volcanoes have changed it since. The ground is almost flat here: nobody has measured all of it. Roughness finer than its map is made up."
                .to_string(),
            "NASA, JPL, University of Arizona, USGS",
        ),
        name @ ("Europa" | "Ganymede" | "Callisto") => (
            match name {
                "Europa" => "Europa as Galileo and Voyager saw it, 1979 to 2000.",
                "Ganymede" => "Ganymede as Galileo and Voyager saw it, 1979 to 2000.",
                _ => "Callisto as Galileo and Voyager saw it, 1979 to 2001.",
            },
            format!(
                "Parts were only seen from afar and are blurred. The colours are close to natural, by us. {SHADED} {}",
                filled(name)
            ),
            "NASA, JPL, USGS",
        ),
        "Titan" => (
            "Titan as the eye would see it: thick orange haze hides the ground, and thin blue \
             layers stand over it.",
            "The haze is drawn by us after pictures by Cassini, not measured: it has hardly a \
             feature."
                .to_string(),
            "",
        ),
        "Triton" => (
            "Neptune's moon Triton as Voyager 2 saw it on 25 August 1989, its only visit.",
            format!(
                "Voyager saw a third of it well, a third blurred, and the north not at all: low \
                 hills and spots there are made up. The colours are strengthened by those who \
                 made the map. {SHADED} {FINE}"
            ),
            "NASA, JPL, USGS",
        ),
        "Pluto" => (
            "Pluto as New Horizons saw it on 14 July 2015, in its natural colours, with heights \
             it measured.",
            format!(
                "The far side was seen from farther off and is blurred. South of 38° it was \
                 night, and all of that is made up. {FINE}"
            ),
            "NASA, Johns Hopkins University Applied Physics Laboratory, Southwest Research \
             Institute, Lunar and Planetary Institute, USGS",
        ),
        "Vesta" => (
            "Vesta as Dawn saw it, 2011 and 2012, in its true shape. Something hit the south \
             pole and took a piece off.",
            format!("One colour for all of it, as seen from Earth. {FINE}"),
            "NASA, JPL-Caltech, UCLA, MPS, DLR, IDA; map and heights: DLR, USGS",
        ),
        "Ceres" => (
            "Ceres as Dawn saw it, 2015, in its true shape. The white spots are salt.",
            format!(
                "One colour for all of it, as seen from Earth. It is dark as coal: exposed \
                 longer, as a camera there would. {FINE}"
            ),
            "NASA, JPL-Caltech, UCLA, MPS, DLR, IDA; map and heights: DLR, USGS",
        ),
        name @ ("Pallas" | "Hygiea") => (
            match name {
                "Pallas" => {
                    "Seen: Pallas' shape, brightness and colour, and that some 36 craters are \
                     wider than 30 km. By telescopes on Earth: nobody was there."
                }
                _ => {
                    "Seen: Hygiea's shape, brightness and colour, and two large craters. By \
                     telescopes on Earth: nobody was there."
                }
            },
            "Made up: where the craters are, and all that is smaller.".into(),
            "Shape: DAMIT (CC BY 4.0), from pictures of ESO's Very Large Telescope",
        ),
        _ => ("Its size and place are real.", FINE.to_string(), ""),
    };
    let real = match yours {
        true => {
            format!("Your moon is made up. It has the face of a real one of about its size: {real}")
        }
        false => format!("{real} Its size and place are those of this day."),
    };
    Words {
        real: real.into(),
        drawn: drawn.into(),
        credit,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::render::thrown::all_looks;

    #[test]
    fn what_a_thrown_moon_wears_is_told_and_credited() {
        // A made-up world says what was seen and what was not.
        for s in small::WORLDS.iter().filter(|s| s.seen != Seen::Mapped) {
            let name = s.name;
            let w = words(Body::named(name).unwrap(), false);
            assert!(w.drawn.starts_with("Made up:"), "{name}");
            assert!(w.real.starts_with("Seen:") || w.real.starts_with("Measured:"));
            let worked_out = small::BRIGHTNESS_WORKED_OUT.contains(&name);
            assert_eq!(w.drawn.contains("worked out from its size"), worked_out);
            assert!(
                !(worked_out && w.real.contains("brightness")),
                "{name}: {}",
                w.real
            );
            let by_kind = small::COLOUR_BY_KIND.contains(&name);
            assert_eq!(w.drawn.contains("colour is that of its kind"), by_kind);
            assert!(
                !(by_kind && w.real.contains("colour")),
                "{name}: {}",
                w.real
            );
        }
        for body in all_looks() {
            let w = words(body, true);
            assert!(w.real.contains("made up") && w.real.contains(body.name()));
            assert!(w.credit.contains("NASA"), "{}", body.name());
            assert!(w.drawn.contains("made up"));
        }
    }
}
