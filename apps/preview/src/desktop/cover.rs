//! A two-to-one record sleeve for the demo. The glass towers, sails and
//! their broken reflections share a single horizon and a limited ink palette.
use crate::app::preview::alpha;
use gpui::{prelude::*, *};

const PAPER: u32 = 0xf6edd6;
const CLOUD: u32 = 0xd7e6d8;
const FOAM: u32 = 0xa9d4cd;
const WATER: u32 = 0x5ab0a9;
const JADE: u32 = 0x31888c;
const DEEP: u32 = 0x18576b;
const INK: u32 = 0x13354d;
const SAIL: u32 = 0xf36e45;

pub(super) fn sleeve() -> impl IntoElement {
    canvas(
        |_, _, _| {},
        |area, _, window, _| {
            let mut art = Print { area, window };
            art.sky();
            art.quay();
            art.harbor();
        },
    )
    .size_full()
}

struct Print<'a> {
    window: &'a mut Window,
    area: Bounds<Pixels>,
}

impl Print<'_> {
    fn at(&self, x: f32, y: f32) -> Point<Pixels> {
        self.area.origin
            + point(
                self.area.size.width * (x / 354.),
                self.area.size.height * (y / 176.),
            )
    }

    fn panel(&mut self, color: u32, points: &[(f32, f32)]) {
        let mut path = PathBuilder::fill();
        path.move_to(self.at(points[0].0, points[0].1));
        for &(x, y) in &points[1..] {
            path.line_to(self.at(x, y));
        }
        path.close();
        if let Ok(path) = path.build() {
            self.window.paint_path(path, rgb(color));
        }
    }

    fn bar(&mut self, ink: u32, x: f32, y: f32, w: f32, h: f32, opacity: f32) {
        let bounds = Bounds::from_corners(self.at(x, y), self.at(x + w, y + h));
        self.window.paint_quad(fill(bounds, alpha(ink, opacity)));
    }

    fn sky(&mut self) {
        self.bar(PAPER, 0., 0., 354., 176., 1.);
        for (y, x, w) in [
            (14., 151., 76.),
            (18., 120., 82.),
            (33., 261., 91.),
            (36., 288., 66.),
        ] {
            self.bar(CLOUD, x, y, w, 1.6, 1.);
        }
        self.panel(
            CLOUD,
            &[
                (65., 110.),
                (174., 47.),
                (214., 71.),
                (299., 22.),
                (354., 52.),
                (354., 110.),
            ],
        );
        self.panel(
            FOAM,
            &[
                (148., 110.),
                (299., 22.),
                (276., 55.),
                (354., 83.),
                (354., 110.),
            ],
        );
        self.panel(
            WATER,
            &[
                (200., 110.),
                (255., 75.),
                (270., 84.),
                (354., 33.),
                (354., 110.),
            ],
        );
        self.panel(JADE, &[(275., 110.), (354., 65.), (354., 110.)]);
        self.panel(DEEP, &[(314., 110.), (354., 88.), (354., 110.)]);
        for (x, y, w) in [(204., 32., 7.), (219., 27., 5.), (224., 37., 4.)] {
            self.panel(
                INK,
                &[(x - w, y - 1.5), (x, y), (x + w, y - 3.), (x, y + 1.4)],
            );
        }
    }

    fn quay(&mut self) {
        // Adjacent panes meet at a bright edge. Uprights suggest organ pipes.
        for (x, y, w, light, shade) in [
            (129., 69., 16., JADE, DEEP),
            (169., 91., 9., JADE, DEEP),
            (81., 36., 25., WATER, JADE),
            (112., 56., 13., FOAM, DEEP),
            (42., 8., 29., JADE, INK),
            (3., -6., 17., DEEP, INK),
            (78., 62., 15., DEEP, INK),
            (52., 79., 13., WATER, DEEP),
            (138., 83., 16., DEEP, INK),
        ] {
            let e = w * 0.54;
            self.panel(light, &[(x - w, 111.), (x - w, y + e), (x, y), (x, 111.)]);
            self.panel(shade, &[(x, 111.), (x, y), (x + w, y + e), (x + w, 111.)]);
            self.bar(PAPER, x, y, 0.65, 110. - y, 0.8);
            for i in 1..5 {
                let p = i as f32 / 5.;
                self.bar(PAPER, x - p * w, y + p * e, 0.65, 110. - y - p * e, 0.35);
            }
        }
        self.panel(
            INK,
            &[
                (0., 63.),
                (48., 90.),
                (48., 104.),
                (119., 104.),
                (144., 109.),
                (0., 117.),
            ],
        );
        self.bar(INK, 151., 107., 54., 3., 1.);
        self.bar(INK, 193., 90., 1., 17., 1.);
        self.bar(SAIL, 193., 90., 7., 4., 1.);
    }

    fn harbor(&mut self) {
        self.bar(FOAM, 0., 110., 354., 66., 1.);
        self.panel(
            WATER,
            &[
                (0., 110.),
                (179., 110.),
                (112., 147.),
                (224., 147.),
                (172., 176.),
                (0., 176.),
            ],
        );
        self.panel(JADE, &[(0., 110.), (135., 110.), (20., 176.), (0., 176.)]);
        self.panel(JADE, &[(290., 110.), (354., 110.), (354., 148.)]);
        self.panel(DEEP, &[(0., 110.), (81., 110.), (0., 155.)]);
        self.bar(INK, 0., 110., 142., 3., 1.);
        self.bar(INK, 0., 115., 97., 3., 1.);
        self.panel(
            DEEP,
            &[(210., 126.), (269., 126.), (259., 132.), (219., 132.)],
        );
        self.bar(INK, 240., 59., 1.3, 68., 1.);
        self.panel(SAIL, &[(238., 60.), (238., 123.), (201., 123.)]);
        self.panel(PAPER, &[(244., 74.), (268., 123.), (244., 123.)]);
        for i in 0..9 {
            let y = 134. + (i as f32) * 4.7;
            let left = 210. + i as f32 * 1.3 + ((i * 7) % 11) as f32;
            self.bar(SAIL, left, y, 243. - left, 3.7 - i as f32 * 0.23, 0.9);
            self.bar(PAPER, left + 31., y, 22. - i as f32 * 1.6, 2., 0.86);
        }
        // Broken horizontal strokes cross the planes in a staggered rhythm.
        for i in 0..68 {
            let x = ((i * 131 + 31) % 362) as f32 - 8.;
            let y = 111. + ((i * 43) % 65) as f32;
            let width = 3. + ((i * 79) % 31) as f32;
            if y < 134. && x < 270. && x + width > 201. {
                continue;
            }
            self.bar(
                if i % 4 == 1 { DEEP } else { PAPER },
                x,
                y,
                width,
                if i % 6 == 0 { 1.8 } else { 0.8 },
                0.56,
            );
        }
    }
}
