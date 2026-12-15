use super::{choice, group, knob, Page};

pub fn page() -> Page {
    Page {
        id: "matrix".into(),
        title: "Routing".into(),
        groups: (0..16)
            .map(|i| {
                group(
                    &format!("route{i}"),
                    &format!("Route {}", i + 1),
                    2,
                    vec![
                        choice(
                            &format!("mod.{i}.source"),
                            "Source",
                            &[
                                "Off",
                                "LFO 1",
                                "LFO 2",
                                "Amp ENV",
                                "Filter ENV",
                                "Mod ENV",
                                "Velocity",
                                "Key",
                                "Random",
                                "Macro 1",
                                "Macro 2",
                                "Macro 3",
                                "Macro 4",
                                "LFO 3",
                                "LFO 4",
                                "Pressure",
                                "Slide",
                                "Bend",
                            ],
                        ),
                        choice(
                            &format!("mod.{i}.target"),
                            "Target",
                            &[
                                "Pitch",
                                "Cutoff",
                                "A position",
                                "B position",
                                "A warp",
                                "B warp",
                                "FM",
                                "Ring",
                                "A/B mix",
                                "Pan",
                                "Level",
                                "C position",
                                "C warp",
                                "A level",
                                "B level",
                                "C level",
                                "Noise level",
                                "Sub level",
                                "Resonance",
                                "Cutoff 2",
                                "Resonance 2",
                                "A pitch",
                                "B pitch",
                                "C pitch",
                                "A warp 2",
                                "B warp 2",
                                "C warp 2",
                            ],
                        ),
                        knob(&format!("mod.{i}.amount"), "Amount"),
                        knob(&format!("mod.{i}.curve"), "Curve"),
                    ],
                )
            })
            .collect(),
    }
}
