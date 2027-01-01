//! What is real about two worlds of rock that break, one click away (research/notes/
//! impact-edge.md, first-contact.md).

use super::*;
use crate::belt_mode::flying::planet_words::Words;

const REAL: &str = "The run in front of you: how the pieces of both move, how hot each gets, \
                    and so where the ground melts, how far that reaches, what is thrown out and \
                    where it comes down. The Moon's rock holds it nearly round until it touches the \
                    Earth. Two worlds that are heavier than that are as soft as melt here, and \
                    stretch more than real rock would. \
                    How bright and red it glows follows from its heat. The light it throws on \
                    ground, clouds and the other world is added up from how much of it stands \
                    over each place, and clouds go when they have had the heat that boils them.";
const DRAWN: &str = "Drawn by us, for one piece is some 250 km wide: strands and rays in what \
                     flies, along the ways on which it falls; folds in clouds of rock, steam and \
                     dust; cracks; the flashes where pieces come down. A dark block stands for \
                     one piece that never melted; in truth it would be a swarm of smaller ones, \
                     no wider than some kilometres. The air is not a part of the run: it goes \
                     where the ground glows. Very bright light is held back as on film. No \
                     camera has seen such a hit; lava lakes and small shots in the laboratory \
                     were our example.";

impl Broken {
    /// For `who`, if it is one of two worlds of rock that are in pieces now.
    pub fn about(&self, who: Who) -> Option<Words> {
        let (hit, run) = (self.hit.as_ref()?, self.run()?);
        let one = hit.blow.bodies.iter().any(|b| who == Who::Run(b.id));
        let rock =
            !handover::is_strong(hit.blow.gm()) && !hit.blow.recipes.iter().any(|r| r.is_icy());
        (one && rock && run.touched() > 0.0).then(|| Words {
            real: REAL.into(),
            drawn: DRAWN.into(),
            credit: "",
        })
    }
}
