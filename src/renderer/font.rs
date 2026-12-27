//! The built-in bitmap font, covering printable ASCII.
//!
//! Sizes are heights in world units. 4 has its own capitals-only design, 8 is
//! the main design, and 16 is the 8 doubled with its diagonals smoothed.

/// One of the sizes the font comes in.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub enum FontSize {
    Px4,
    #[default]
    Px8,
    Px16,
}

impl FontSize {
    /// The distance from one character to the next.
    pub fn advance(self) -> usize {
        match self {
            Self::Px4 => 4,
            Self::Px8 => 6,
            Self::Px16 => 12,
        }
    }

    /// The width and height of a character, without the space after it.
    fn cell(self) -> (usize, usize) {
        match self {
            Self::Px4 => (3, 4),
            Self::Px8 => (5, 8),
            Self::Px16 => (10, 16),
        }
    }
}

/// The filled pixels of a line of text, relative to its top left. Characters
/// the font lacks are shown as `?`.
pub fn pixels(text: &str, size: FontSize) -> impl Iterator<Item = (usize, usize)> + '_ {
    let (width, height) = size.cell();
    text.chars().enumerate().flat_map(move |(i, character)| {
        let index = match character {
            ' '..='~' => character as usize - ' ' as usize,
            _ => '?' as usize - ' ' as usize,
        };
        (0..height)
            .flat_map(move |y| (0..width).map(move |x| (x, y)))
            .filter(move |&(x, y)| lit(index, size, x, y))
            .map(move |(x, y)| (i * size.advance() + x, y))
    })
}

fn lit(index: usize, size: FontSize, x: usize, y: usize) -> bool {
    match size {
        FontSize::Px4 => {
            // Lowercase letters are drawn as capitals.
            let index = match (index as u8 + b' ') as char {
                c @ 'a'..='z' => c.to_ascii_uppercase() as usize - ' ' as usize,
                '{' => 65,
                '|' => 66,
                '}' => 67,
                '~' => 68,
                _ => index,
            };
            SMALL[index] >> ((3 - y) * 3 + (2 - x)) & 1 == 1
        }
        FontSize::Px8 => medium(index, x as isize, y as isize),
        FontSize::Px16 => {
            // The EPX upscaling rule: a corner of a doubled pixel takes after
            // the two neighbors beside it when they agree with each other and
            // not with the other two.
            let (px, py) = ((x / 2) as isize, (y / 2) as isize);
            let at = |dx, dy| medium(index, px + dx, py + dy);
            let side = if x % 2 == 0 { -1 } else { 1 };
            let end = if y % 2 == 0 { -1 } else { 1 };
            let (near_x, near_y) = (at(side, 0), at(0, end));
            let (far_x, far_y) = (at(-side, 0), at(0, -end));
            if near_x == near_y && near_x != far_x && near_y != far_y {
                near_x
            } else {
                at(0, 0)
            }
        }
    }
}

fn medium(index: usize, x: isize, y: isize) -> bool {
    (0..5).contains(&x) && (0..8).contains(&y) && MEDIUM[index][y as usize] >> (4 - x) & 1 == 1
}

/// 3 by 4. Each octal digit is a row, top first. Starts at the space and skips
/// the lowercase letters.
#[rustfmt::skip]
const SMALL: [u16; 69] = [
    0o0000, 0o2202, 0o5500, 0o5757, 0o3662, 0o5125, 0o2537, 0o2200, // space to '
    0o1221, 0o4224, 0o5250, 0o0272, 0o0024, 0o0070, 0o0002, 0o1124, // ( to /
    0o7557, 0o2627, 0o6127, 0o7317, 0o5571, 0o7616, 0o3477, 0o7122, // 0 to 7
    0o7757, 0o7716, 0o0202, 0o0224, 0o1241, 0o0707, 0o4214, 0o6202, // 8 to ?
    0o2743, 0o2575, 0o6656, 0o3443, 0o6556, 0o7647, 0o7464, 0o3453, // @ to G
    0o5755, 0o7227, 0o1152, 0o5655, 0o4447, 0o7755, 0o6555, 0o2552, // H to O
    0o6564, 0o2563, 0o6565, 0o3616, 0o7222, 0o5557, 0o5552, 0o5577, // P to W
    0o5225, 0o5522, 0o7247, 0o6446, 0o4421, 0o3113, 0o2500, 0o0007, // X to _
    0o4200, 0o3623, 0o2222, 0o6326, // ` { | }
    0o0360, // ~
];

/// 5 by 8, a byte per row. The last row is for descenders.
#[rustfmt::skip]
const MEDIUM: [[u8; 8]; 95] = [
    [0, 0, 0, 0, 0, 0, 0, 0], // space
    [4, 4, 4, 4, 4, 0, 4, 0], // !
    [10, 10, 10, 0, 0, 0, 0, 0], // "
    [10, 10, 31, 10, 31, 10, 10, 0], // #
    [4, 15, 20, 14, 5, 30, 4, 0], // $
    [24, 25, 2, 4, 8, 19, 3, 0], // %
    [12, 18, 20, 8, 21, 18, 13, 0], // &
    [4, 4, 8, 0, 0, 0, 0, 0], // '
    [2, 4, 8, 8, 8, 4, 2, 0], // (
    [8, 4, 2, 2, 2, 4, 8, 0], // )
    [0, 4, 21, 14, 21, 4, 0, 0], // *
    [0, 4, 4, 31, 4, 4, 0, 0], // +
    [0, 0, 0, 0, 0, 4, 4, 8], // ,
    [0, 0, 0, 31, 0, 0, 0, 0], // -
    [0, 0, 0, 0, 0, 12, 12, 0], // .
    [0, 1, 2, 4, 8, 16, 0, 0], // /
    [14, 17, 19, 21, 25, 17, 14, 0], // 0
    [4, 12, 4, 4, 4, 4, 14, 0], // 1
    [14, 17, 1, 2, 4, 8, 31, 0], // 2
    [31, 2, 4, 2, 1, 17, 14, 0], // 3
    [2, 6, 10, 18, 31, 2, 2, 0], // 4
    [31, 16, 30, 1, 1, 17, 14, 0], // 5
    [6, 8, 16, 30, 17, 17, 14, 0], // 6
    [31, 1, 2, 4, 8, 8, 8, 0], // 7
    [14, 17, 17, 14, 17, 17, 14, 0], // 8
    [14, 17, 17, 15, 1, 2, 12, 0], // 9
    [0, 12, 12, 0, 12, 12, 0, 0], // :
    [0, 12, 12, 0, 12, 4, 8, 0], // ;
    [2, 4, 8, 16, 8, 4, 2, 0], // <
    [0, 0, 31, 0, 31, 0, 0, 0], // =
    [8, 4, 2, 1, 2, 4, 8, 0], // >
    [14, 17, 1, 2, 4, 0, 4, 0], // ?
    [14, 17, 1, 13, 21, 21, 14, 0], // @
    [14, 17, 17, 31, 17, 17, 17, 0], // A
    [30, 17, 17, 30, 17, 17, 30, 0], // B
    [14, 17, 16, 16, 16, 17, 14, 0], // C
    [28, 18, 17, 17, 17, 18, 28, 0], // D
    [31, 16, 16, 30, 16, 16, 31, 0], // E
    [31, 16, 16, 30, 16, 16, 16, 0], // F
    [14, 17, 16, 23, 17, 17, 15, 0], // G
    [17, 17, 17, 31, 17, 17, 17, 0], // H
    [14, 4, 4, 4, 4, 4, 14, 0], // I
    [7, 2, 2, 2, 2, 18, 12, 0], // J
    [17, 18, 20, 24, 20, 18, 17, 0], // K
    [16, 16, 16, 16, 16, 16, 31, 0], // L
    [17, 27, 21, 21, 17, 17, 17, 0], // M
    [17, 17, 25, 21, 19, 17, 17, 0], // N
    [14, 17, 17, 17, 17, 17, 14, 0], // O
    [30, 17, 17, 30, 16, 16, 16, 0], // P
    [14, 17, 17, 17, 21, 18, 13, 0], // Q
    [30, 17, 17, 30, 20, 18, 17, 0], // R
    [15, 16, 16, 14, 1, 1, 30, 0], // S
    [31, 4, 4, 4, 4, 4, 4, 0], // T
    [17, 17, 17, 17, 17, 17, 14, 0], // U
    [17, 17, 17, 17, 17, 10, 4, 0], // V
    [17, 17, 17, 21, 21, 21, 10, 0], // W
    [17, 17, 10, 4, 10, 17, 17, 0], // X
    [17, 17, 17, 10, 4, 4, 4, 0], // Y
    [31, 1, 2, 4, 8, 16, 31, 0], // Z
    [14, 8, 8, 8, 8, 8, 14, 0], // [
    [0, 16, 8, 4, 2, 1, 0, 0], // backslash
    [14, 2, 2, 2, 2, 2, 14, 0], // ]
    [4, 10, 17, 0, 0, 0, 0, 0], // ^
    [0, 0, 0, 0, 0, 0, 31, 0], // _
    [8, 4, 2, 0, 0, 0, 0, 0], // `
    [0, 0, 14, 1, 15, 17, 15, 0], // a
    [16, 16, 22, 25, 17, 17, 30, 0], // b
    [0, 0, 14, 16, 16, 17, 14, 0], // c
    [1, 1, 13, 19, 17, 17, 15, 0], // d
    [0, 0, 14, 17, 31, 16, 14, 0], // e
    [6, 9, 8, 28, 8, 8, 8, 0], // f
    [0, 0, 15, 17, 17, 15, 1, 14], // g
    [16, 16, 22, 25, 17, 17, 17, 0], // h
    [4, 0, 12, 4, 4, 4, 14, 0], // i
    [2, 0, 6, 2, 2, 2, 18, 12], // j
    [16, 16, 18, 20, 24, 20, 18, 0], // k
    [12, 4, 4, 4, 4, 4, 14, 0], // l
    [0, 0, 26, 21, 21, 21, 21, 0], // m
    [0, 0, 22, 25, 17, 17, 17, 0], // n
    [0, 0, 14, 17, 17, 17, 14, 0], // o
    [0, 0, 30, 17, 17, 30, 16, 16], // p
    [0, 0, 15, 17, 17, 15, 1, 1], // q
    [0, 0, 22, 25, 16, 16, 16, 0], // r
    [0, 0, 15, 16, 14, 1, 30, 0], // s
    [8, 8, 28, 8, 8, 9, 6, 0], // t
    [0, 0, 17, 17, 17, 19, 13, 0], // u
    [0, 0, 17, 17, 17, 10, 4, 0], // v
    [0, 0, 17, 17, 21, 21, 10, 0], // w
    [0, 0, 17, 10, 4, 10, 17, 0], // x
    [0, 0, 17, 17, 17, 15, 1, 14], // y
    [0, 0, 31, 2, 4, 8, 31, 0], // z
    [2, 4, 4, 8, 4, 4, 2, 0], // {
    [4, 4, 4, 4, 4, 4, 4, 0], // |
    [8, 4, 4, 2, 4, 4, 8, 0], // }
    [0, 0, 8, 21, 2, 0, 0, 0], // ~
];

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_character_fits_its_cell_and_all_but_space_show() {
        for size in [FontSize::Px4, FontSize::Px8, FontSize::Px16] {
            let (width, height) = size.cell();
            for character in ' '..='~' {
                let text = character.to_string();
                let drawn: Vec<_> = pixels(&text, size).collect();
                assert_eq!(drawn.is_empty(), character == ' ', "{character} {size:?}");
                assert!(drawn.iter().all(|&(x, y)| x < width && y < height));
            }
        }
    }
}
