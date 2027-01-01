//! Makes the tables: `cargo run --release -p cosmos-rock --example bake -- FOLDER [name]`.
//! The folder holds the published ones (research/notes/true-rock.md says where they are).

use cosmos_rock::bake::{Cut, Fine, table};
use cosmos_rock::source::Source;
use cosmos_rock::water::Water;
use cosmos_rock::{Kind, Matter};
use std::path::Path;

fn main() -> std::io::Result<()> {
    let mut args = std::env::args().skip(1);
    let from = args.next().expect("the folder with the sources");
    let only = args.next();
    let wanted = |kind: Kind| only.as_ref().is_none_or(|o| o == kind.name());
    let from = Path::new(&from);
    for (kind, folder) in [
        (Kind::Rock, "pyrolite"),
        (Kind::Alloy, "Fe85Si15"),
        (Kind::Iron, "iron"),
    ] {
        if wanted(kind) {
            let cut = Cut::aneos();
            let fine = Fine::new(Source::aneos(&from.join(folder))?, cut.top());
            write(&table(&fine, &cut, kind))?;
        }
    }
    if wanted(Kind::Water) {
        let cut = Cut::aqua();
        write(&table(
            &Water::aqua(&from.join("aqua"), cut.top())?,
            &cut,
            Kind::Water,
        ))?;
    }
    Ok(())
}

fn write(t: &Matter) -> std::io::Result<()> {
    println!(
        "{}: {} columns, {} bytes on the card",
        t.kind.name(),
        t.columns().count(),
        t.table.len() * 16,
    );
    let to = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("tables")
        .join(format!("{}.bin", t.kind.name()));
    std::fs::write(to, t.to_bytes())
}
