macro_rules! combined_glyph_cases {
    ($($name:ident: $pairs:expr => $glyph:expr,)*) => {$(
        #[test]
        fn $name() {
            let lines = Shape::Lines {
                pairs: $pairs,
                ends: 0,
                solid: true,
            };

            assert_eq!(glyph(lines), $glyph);
        }
    )*};
}

macro_rules! dot_cases {
    ($($name:ident: $edges:expr => $filled:expr, $hollow:expr,)*) => {$(
        #[test]
        fn $name() {
            let dot = |marker| glyph(Shape::Node { marker, edges: $edges });

            assert_eq!((dot(Marker::Commit), dot(Marker::Merge)), ($filled, $hollow));
        }
    )*};
}

pub(super) use {combined_glyph_cases, dot_cases};
