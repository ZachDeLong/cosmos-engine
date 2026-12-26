//! Where the archives' pictures lie on a body. Each file says it itself, and no two
//! have to say the same: the USGS' colours of Mercury begin at 180° west and its
//! heights at 0°.

use std::f64::consts::{FRAC_PI_2, PI, TAU};
use tiff::decoder::Decoder;

type Any = Box<dyn std::error::Error>;

/// Where a TIFF says that its picture lies on the ground (GeoTIFF 1.1, OGC 19-008).
#[derive(Clone, Debug, Default)]
pub struct Ground {
    /// Size of a pixel: metres, or degrees if it is no projection.
    pixel: Vec<f64>,
    /// A place in the picture and the same on the ground.
    tie: Vec<f64>,
    keys: Vec<u16>,
    numbers: Vec<f64>,
}

impl Ground {
    pub fn of<R: std::io::Read + std::io::Seek>(d: &mut Decoder<R>) -> Result<Self, Any> {
        use tiff::tags::Tag;
        let mut some = |tag| -> Result<Vec<f64>, Any> {
            let all = d.find_tag(tag)?.map(|v| v.into_f64_vec());
            Ok(all.transpose()?.unwrap_or_default())
        };
        Ok(Self {
            pixel: some(Tag::ModelPixelScaleTag)?,
            tie: some(Tag::ModelTiepointTag)?,
            numbers: some(Tag::GeoDoubleParamsTag)?,
            keys: d
                .find_tag_unsigned_vec(Tag::GeoKeyDirectoryTag)?
                .unwrap_or_default(),
        })
    }

    /// What the file says under the number `key`.
    fn key(&self, key: u16) -> Option<f64> {
        let all = self.keys.as_chunks::<4>().0.iter().skip(1);
        let [_, place, _, value] = *all.clone().find(|k| k[0] == key)?;
        match place {
            0 => Some(value as f64),
            34_736 => self.numbers.get(value as usize).copied(),
            _ => None,
        }
    }

    /// Longitude of the left edge in radians, for a picture `wide` pixels across.
    /// `None`: the file does not say. An error: it lies some other way than all
    /// round, evenly, with north above.
    fn left(&self, wide: u32) -> Result<Option<f64>, Any> {
        const MODEL: u16 = 1024;
        const RADIUS: u16 = 2057;
        const PROJECTION: u16 = 3075;
        const EVEN: f64 = 17.0;
        const ASIDE: u16 = 3082;
        const MIDDLE: u16 = 3088;
        if self.keys.is_empty() && self.tie.is_empty() {
            return Ok(None);
        }
        let ([step, ..], [column, row, _, x, y, _]) = (&self.pixel[..], &self.tie[..]) else {
            return Err("it lies on the ground in a way that is not foreseen".into());
        };
        // Radians for each unit on the ground, and the longitude where that is 0.
        let (by, zero) = match self.key(MODEL) {
            Some(1.0) if self.key(PROJECTION) == Some(EVEN) => {
                let radius = self.key(RADIUS).ok_or("no radius")?;
                let middle = self.key(MIDDLE).ok_or("no longitude of the middle")?;
                let aside = self.key(ASIDE).unwrap_or(0.0);
                (1.0 / radius, middle.to_radians() - aside / radius)
            }
            Some(2.0) => (PI / 180.0, 0.0),
            _ => return Err("a projection that is not foreseen".into()),
        };
        // All round and up to the pole, or it is of a part of the body only.
        let round = step * wide as f64 * by;
        let top = (y + row * step) * by;
        if (round / TAU - 1.0).abs() > 1e-3 || (top / FRAC_PI_2 - 1.0).abs() > 2e-3 {
            return Err(format!("it goes {round} round, up to {top}").into());
        }
        let left = zero + (x - column * step) * by;
        // Some count from the middle of a pixel and some from its edge.
        let whole = left.to_degrees().round().to_radians();
        let near = (left - whole).abs() <= step * by;
        Ok(Some(if near { whole } else { left }))
    }
}

/// The left edge of a picture whose file says nothing about it.
#[derive(Clone, Copy)]
pub enum Edge {
    /// The file has to say.
    InFile,
    /// Longitude in degrees, from the page or the label that came with it. A file
    /// that says something else is refused.
    Page(f64),
}

pub fn left_edge(ground: &Ground, wide: u32, edge: Edge) -> Result<f64, Any> {
    let (file, page) = match (ground.left(wide)?, edge) {
        (Some(file), Edge::InFile) => return Ok(file),
        (None, Edge::Page(page)) => return Ok(page.to_radians()),
        (None, Edge::InFile) => return Err("nothing says at which longitude it begins".into()),
        (Some(file), Edge::Page(page)) => (file, page.to_radians()),
    };
    if (file - page).abs() > 1e-3 {
        return Err(format!("it begins at {:.2} degrees", file.to_degrees()).into());
    }
    Ok(file)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// As the USGS writes it: the middle at a longitude, and metres from there.
    fn even(middle: f64, radius: f64, left: f64, step: f64) -> Ground {
        Ground {
            pixel: vec![step, step, 0.0],
            tie: vec![0.0, 0.0, 0.0, left, radius * FRAC_PI_2, 0.0],
            keys: vec![
                1, 1, 0, 5, 1024, 0, 1, 1, 2057, 34_736, 1, 2, 3075, 0, 1, 17, 3082, 34_736, 1, 1,
                3088, 34_736, 1, 0,
            ],
            numbers: vec![middle, 0.0, radius],
        }
    }

    /// `ground` in a TIFF of so many pixels, and read from it.
    fn written(ground: &Ground, wide: u32) -> Ground {
        use tiff::encoder::{TiffEncoder, colortype::Gray8};
        use tiff::tags::Tag;
        let mut file = std::io::Cursor::new(vec![]);
        let mut to = TiffEncoder::new(&mut file).unwrap();
        let mut image = to.new_image::<Gray8>(wide, wide / 2).unwrap();
        for (tag, numbers) in [
            (Tag::ModelPixelScaleTag, &ground.pixel),
            (Tag::ModelTiepointTag, &ground.tie),
            (Tag::GeoDoubleParamsTag, &ground.numbers),
        ] {
            if !numbers.is_empty() {
                image.encoder().write_tag(tag, &numbers[..]).unwrap();
            }
        }
        if !ground.keys.is_empty() {
            let keys = &ground.keys[..];
            image
                .encoder()
                .write_tag(Tag::GeoKeyDirectoryTag, keys)
                .unwrap();
        }
        image
            .write_data(&vec![0; (wide * wide / 2) as usize])
            .unwrap();
        file.set_position(0);
        Ground::of(&mut Decoder::new(file).unwrap()).unwrap()
    }

    /// The numbers of the USGS' two files of Mercury: the pixels lie alike in both,
    /// and yet the colours begin at 180° west and the heights at 0°.
    #[test]
    fn a_picture_begins_where_its_file_says() {
        let kept = |g: &Ground| written(g, 36);
        let of = |middle| even(middle, 2_439_400.0, -7_663_601.119_167, 665.243_152_71);
        let left = |g: &Ground, edge| left_edge(g, 23_040, edge).map(f64::to_degrees);
        assert!((left(&of(0.0), Edge::InFile).unwrap() + 180.0).abs() < 1e-3);
        assert!(left(&of(180.0), Edge::InFile).unwrap().abs() < 1e-3);
        // Degrees, as NOAA's relief of Earth has them.
        let step = 360.0 / 23_040.0;
        let mut earth = even(0.0, 1.0, -180.0, step);
        (earth.tie[4], earth.keys) = (90.0, vec![1, 1, 1, 1, 1024, 0, 1, 2]);
        assert!((left(&earth, Edge::InFile).unwrap() + 180.0).abs() < 1e-9);
        // Out of a file, as the tool gets them.
        let radius = 2_439_400.0;
        let small = even(180.0, radius, -radius * PI, radius * TAU / 36.0);
        assert!(left_edge(&kept(&small), 36, Edge::InFile).unwrap().abs() < 1e-9);
        assert!(left_edge(&kept(&Ground::default()), 36, Edge::InFile).is_err());
        // A file that says nothing needs somebody who does, and nobody overrules one
        // that does.
        let none = Ground::default();
        assert!(left(&none, Edge::InFile).is_err());
        assert_eq!(left(&none, Edge::Page(-180.0)).unwrap(), -180.0);
        assert!(left(&of(180.0), Edge::Page(-180.0)).is_err());
        assert!(left(&of(180.0), Edge::Page(0.0)).is_ok());
        // Half of a body, another projection, or half of what it takes to know.
        assert!(left_edge(&of(0.0), 11_520, Edge::InFile).is_err());
        let mut other = of(0.0);
        other.keys[15] = 1;
        assert!(left(&other, Edge::InFile).is_err());
        let mut less = of(0.0);
        less.tie.clear();
        assert!(left(&less, Edge::InFile).is_err());
    }
}
