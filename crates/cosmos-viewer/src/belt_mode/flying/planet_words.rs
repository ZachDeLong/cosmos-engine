//! What is real about each planet's picture, one click away (ADR-056). Sources in
//! full, with licences: docs/PLANET-MAPS.md.

use cosmos_reference::planets::World;

pub struct Words {
    /// What was measured, and when.
    pub real: std::borrow::Cow<'static, str>,
    /// What we drew or filled in, and how true the colours are.
    pub drawn: std::borrow::Cow<'static, str>,
    pub credit: &'static str,
}

/// `today`: Saturn's ring is the one that was measured, and not what a player has made
/// of it.
pub fn words(world: World, bare: bool, today: bool) -> Words {
    let of = |real: &'static str, drawn: &'static str, credit| Words {
        real: real.into(),
        drawn: drawn.into(),
        credit,
    };
    match world {
        World::Mercury => of(
            "Ground and relief as MESSENGER saw them, 2011 to 2015. Relief to scale.",
            "Colours close to natural, worked out from two of its filters. Around both \
             poles the colour is filled in.",
            "NASA, JHUAPL, Arizona State University, Carnegie Institution, USGS",
        ),
        World::Venus if bare => of(
            "The ground below the clouds, by the radar of Magellan, 1990 to 1992. No eye \
             can see it from here.",
            "The colours were chosen by the makers of the map, and it is lit as if there \
             were no air. Gaps are filled in.",
            "NASA, JPL, USGS",
        ),
        World::Venus => of(
            "To the eye Venus is a nearly blank cloud. Its size and tilt are real.",
            "The clouds are drawn by us, with bands fainter than you will notice.",
            "",
        ),
        World::Earth => of(
            "Land as in December 2004. The clouds of one day, 22 September 2026. Relief to \
             scale. City lights of 2016.",
            "Drawn by us: the colour of the sea by its depth, its glint, the shadows of the \
             clouds and the blue air. Exposed for the clouds, as on film: to the eye the sea \
             is paler. Cities are far too bright beside a day. Over snow and ice no clouds \
             are shown, and floating ice counts as cloud.",
            "NASA Earth Observatory, NASA GIBS, NOAA",
        ),
        World::Moon => of(
            "Lunar Reconnaissance Orbiter, from 2009 on. Relief by its laser, to scale.",
            "Colours close to natural, a little stronger. Beyond 70° north and south they \
             come from a coarser map. Craters finer than its map, a few kilometres and less, \
             are made up in the numbers that such ground has.",
            "NASA's Scientific Visualization Studio, Arizona State University",
        ),
        World::Mars => of(
            "Bright and dark ground by the Viking orbiters, 1976 to 1980. Relief by Mars \
             Global Surveyor's laser, to scale.",
            "The colours are ours, by eye: that map shows dark ground as blue, and it is \
             not. The haze is drawn. No dust storms, and the ice caps do not change.",
            "NASA, JPL, USGS, PDS Geosciences Node",
        ),
        World::Jupiter => of(
            "Cassini's pictures of 11 and 12 December 2000. The clouds have moved since, \
             and the Great Red Spot has shrunk.",
            "The balance of colours is from Hubble, December 2025, and a part of the blue \
             and of the contrast in Cassini's map is taken out after it. To the eye the \
             bands would be paler still. The far south is filled in.",
            "NASA, JPL, Space Science Institute; Hubble OPAL: NASA, ESA, A.A. Simon, M.H. Wong \
             (CC BY 4.0)",
        ),
        World::Saturn if !today => of(
            "Saturn: the clouds of April 2008, from Cassini's pictures, and the colours of \
             September 2026, worked out from four filters of Hubble's. Its light fades toward \
             edge and night as Cassini measured it. Size, tilt, shadows and the places of the \
             moons are those of this day.",
            "The ring is as you left it. How much ice is where comes from this program's \
             simulation, its brightness and colour by distance from the Voyagers and Hubble. \
             It is drawn like the real one: exposed as on film, in stronger colours, and up \
             to eight times longer from the night side. On Saturn itself the clouds stand out \
             three times as strongly as measured, belts and colours a little more than \
             measured: the real one is paler and calmer. Its north pole is from 2017, a strip \
             north of the equator from 2010, and a few gaps are filled in. Close by, clouds \
             finer than some 160 km are ours.",
            "Cassini: NASA, JPL, Space Science Institute; Hubble OPAL: NASA, ESA, A.A. Simon, \
             M.H. Wong (CC BY 4.0); Hubble: NASA, ESA, STScI; NASA PDS Ring-Moon Systems \
             Node: Voyager ISS (Showalter and Gordon 2004); JPL Horizons",
        ),
        World::Saturn => of(
            "Saturn: the clouds of April 2008, from Cassini's pictures, and the colours of \
             September 2026, worked out from four filters of Hubble's. Its light fades toward \
             edge and night as Cassini measured it. The ring: how much ice there is, for each \
             kilometre, by Cassini in 2008. How bright both sides are by the Voyagers, 1980 \
             and 1981, its colour by Hubble in 2018. Size, tilt, shadows and the places of \
             the moons are those of this day.",
            "By us: the ring's side in the Sun is exposed as on film, up to twice as bright \
             beside Saturn as it is, in stronger colours. On the way round to the night side \
             all is exposed longer, up to eight times. How brightly the ring glows against \
             the light is a guess, and so is the faint light in Saturn's shadow. The \
             asteroids behind it are dimmed. Very close by, grooves finer than a kilometre \
             are ours. The faint rings of dust farther in and out are missing. On Saturn \
             itself the clouds stand out three times as strongly as measured, belts and \
             colours a little more than measured: the real one is paler and calmer. Its north \
             pole is from 2017, a strip north of the equator from 2010, and a few gaps are \
             filled in. Close by, clouds finer than some 160 km are ours.",
            "Cassini: NASA, JPL, Space Science Institute; Hubble OPAL: NASA, ESA, A.A. Simon, \
             M.H. Wong (CC BY 4.0); Hubble: NASA, ESA, STScI; NASA PDS Ring-Moon Systems \
             Node: Cassini UVIS, Voyager ISS (Showalter and Gordon 2004); JPL Horizons",
        ),
        World::Uranus => of(
            "Hubble's pictures of 19 October 2026, with natural colours worked out from four \
             filters. It is a plain world.",
            "The pale cap and the bands stand out nearly twice as strongly as measured. The \
             southern half is in its long night and filled in. Close by, the finest streaks \
             are ours.",
            "Hubble OPAL: NASA, ESA, A.A. Simon, M.H. Wong (CC BY 4.0)",
        ),
        World::Neptune => of(
            "Hubble's pictures of 31 August 2026, with natural colours worked out from four \
             filters. It is hardly bluer than Uranus. The dark spots and white clouds are those \
             that Voyager 2 saw in August 1989. The large spot was gone by 1994.",
            "Spots, bands and clouds stand out two and a half times as strongly as measured. \
             The spots have their measured size and latitude, drawn by us from the numbers; how \
             white the clouds beside them are is by eye. The north was out of sight and is \
             filled in. Close by, the finest streaks are ours.",
            "Hubble OPAL: NASA, ESA, A.A. Simon, M.H. Wong (CC BY 4.0)",
        ),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::render::planet_map::WORLDS;

    /// The names that Hubble's OPAL maps ask for in their own headers (`LIC_ATTR`),
    /// with their licence, wherever they are used.
    #[test]
    fn hubble_is_credited_as_it_asks() {
        const THEIRS: &str = "NASA, ESA, A.A. Simon, M.H. Wong";
        for world in WORLDS {
            let hubble = [World::Jupiter, World::Saturn, World::Uranus, World::Neptune];
            let words = words(world, false, true);
            let named = words.credit.contains(THEIRS) && words.credit.contains("CC BY 4.0");
            assert_eq!(
                named,
                hubble.contains(&world),
                "{world:?}: {}",
                words.credit
            );
        }
        let maps = include_str!("../../../assets/MAPS.txt");
        assert!(maps.contains(THEIRS) && maps.contains("creativecommons.org/licenses/by/4.0/"));
    }

    /// Whatever ring is there, the words say how far Saturn's look is from the measured
    /// one (`saturn.rs` in the shader: `MORE`, `FIRST`).
    #[test]
    fn saturns_clouds_are_said_to_be_stronger_than_real() {
        for today in [false, true] {
            let words = words(World::Saturn, false, today);
            assert!(words.real.contains("clouds of April 2008"));
            assert!(words.drawn.contains("three times as strongly as measured"));
            assert!(words.drawn.contains("finer than some 160 km are ours"));
            assert!(words.credit.contains("Space Science Institute"));
        }
        let shader = include_str!("../../../../../shaders/cosmos-planet/src/saturn.rs");
        assert!(shader.contains("const MORE: f32 = 3.0;"));
        assert!(shader.contains("const FIRST: f32 = 160.0;"));
    }

    /// What the program carries that is not ours is named beside the MIT licence, and
    /// what did not come from JPL is not credited to it.
    #[test]
    fn nothing_of_others_goes_as_ours() {
        let licence = include_str!("../../../../../docs/DATA-SOURCES.md");
        let readme = include_str!("../../../../../README.md");
        assert!(
            readme.contains("(docs/DATA-SOURCES.md)"),
            "nobody finds the list"
        );
        let assets = concat!(env!("CARGO_MANIFEST_DIR"), "/assets");
        for file in std::fs::read_dir(assets).expect("the folder") {
            let name = file.expect("a file").file_name();
            let name = name.to_str().expect("a name");
            if name.ends_with(".bin") || name.ends_with(".csv") {
                assert!(licence.contains(name), "{name} is not in the list");
            }
        }
        for name in ["maps/", "known-asteroids.bin", "CC BY 4.0"] {
            assert!(licence.contains(name), "{name} is not in the list");
        }
        let asteroids = include_str!("../../../../../packaging/KNOWN-ASTEROIDS.txt");
        assert!(asteroids.contains("Wikipedia"));
    }
}
