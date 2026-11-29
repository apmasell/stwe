use crossterm::cursor::SetCursorStyle;
use ratatui::prelude::Color;
use rust_pty::WindowSize;
use serde::{Deserialize, Serialize};
use termpane::{Color as TColor, DamageGrid};

#[derive(Clone, Copy, Debug, Eq, PartialEq, Serialize, Deserialize)]
pub enum EncodedColor {
    Z,
    I(u8),
    C(u8, u8, u8),
}

#[derive(Copy, Clone, Eq, PartialEq, Serialize, Deserialize)]
pub struct Size {
    pub rows: u16,
    pub cols: u16,
}

#[derive(Copy, Clone, Debug, Eq, PartialEq, Serialize, Deserialize)]
pub enum Cursor {
    Block,
    BlinkingBlock,
    Underline,
    BlinkingUnderline,
    Beam,
    BlinkingBeam,
}

impl From<WindowSize> for Size {
    fn from(value: WindowSize) -> Self {
        Size {
            rows: value.rows,
            cols: value.cols,
        }
    }
}

impl From<ratatui::layout::Size> for Size {
    fn from(value: ratatui::layout::Size) -> Self {
        Self {
            cols: value.width,
            rows: value.height,
        }
    }
}

impl From<TColor> for EncodedColor {
    fn from(value: TColor) -> Self {
        match value {
            TColor::Default => EncodedColor::Z,
            TColor::Idx(i) => EncodedColor::I(i),
            TColor::Rgb(r, g, b) => EncodedColor::C(r, g, b),
        }
    }
}

pub fn cursor_from_grid(grid: &DamageGrid) -> Option<(Cursor, u16, u16)> {
    if grid.hide_cursor() {
        None
    } else {
        let (y, x) = grid.cursor_position();
        Some((
            match grid.cursor_style() {
                2 => Cursor::Block,
                3 => Cursor::BlinkingUnderline,
                4 => Cursor::Underline,
                5 => Cursor::BlinkingBeam,
                6 => Cursor::Beam,
                _ => Cursor::BlinkingBlock,
            },
            x,
            y,
        ))
    }
}

impl From<Size> for WindowSize {
    fn from(value: Size) -> Self {
        WindowSize {
            cols: value.cols,
            rows: value.rows,
            xpixel: 0,
            ypixel: 0,
        }
    }
}

impl From<Size> for ratatui::layout::Size {
    fn from(value: Size) -> Self {
        Self {
            width: value.cols,
            height: value.rows,
        }
    }
}

impl From<Cursor> for SetCursorStyle {
    fn from(value: Cursor) -> Self {
        match value {
            Cursor::Block => SetCursorStyle::SteadyBlock,
            Cursor::BlinkingBlock => SetCursorStyle::BlinkingBlock,
            Cursor::Underline => SetCursorStyle::SteadyUnderScore,
            Cursor::BlinkingUnderline => SetCursorStyle::BlinkingUnderScore,
            Cursor::Beam => SetCursorStyle::SteadyBar,
            Cursor::BlinkingBeam => SetCursorStyle::BlinkingBar,
        }
    }
}

impl EncodedColor {
    pub fn convert(self, default: Color) -> Color {
        match self {
            EncodedColor::Z => default,
            EncodedColor::I(0) => Color::Black,
            EncodedColor::I(1) => Color::Red,
            EncodedColor::I(2) => Color::Green,
            EncodedColor::I(3) => Color::Yellow,
            EncodedColor::I(4) => Color::Blue,
            EncodedColor::I(5) => Color::Magenta,
            EncodedColor::I(6) => Color::Cyan,
            EncodedColor::I(7) => Color::Gray,
            EncodedColor::I(8) => Color::DarkGray,
            EncodedColor::I(9) => Color::LightRed,
            EncodedColor::I(10) => Color::LightGreen,
            EncodedColor::I(11) => Color::LightYellow,
            EncodedColor::I(12) => Color::LightBlue,
            EncodedColor::I(13) => Color::LightMagenta,
            EncodedColor::I(14) => Color::LightCyan,
            EncodedColor::I(15) => Color::White,
            EncodedColor::I(16) => Color::Rgb(0, 0, 0),
            EncodedColor::I(17) => Color::Rgb(0, 0, 95),
            EncodedColor::I(18) => Color::Rgb(0, 0, 135),
            EncodedColor::I(19) => Color::Rgb(0, 0, 175),
            EncodedColor::I(20) => Color::Rgb(0, 0, 215),
            EncodedColor::I(21) => Color::Rgb(0, 0, 255),
            EncodedColor::I(22) => Color::Rgb(0, 95, 0),
            EncodedColor::I(23) => Color::Rgb(0, 95, 95),
            EncodedColor::I(24) => Color::Rgb(0, 95, 135),
            EncodedColor::I(25) => Color::Rgb(0, 95, 175),
            EncodedColor::I(26) => Color::Rgb(0, 95, 215),
            EncodedColor::I(27) => Color::Rgb(0, 95, 255),
            EncodedColor::I(28) => Color::Rgb(0, 135, 0),
            EncodedColor::I(29) => Color::Rgb(0, 135, 95),
            EncodedColor::I(30) => Color::Rgb(0, 135, 135),
            EncodedColor::I(31) => Color::Rgb(0, 135, 175),
            EncodedColor::I(32) => Color::Rgb(0, 135, 215),
            EncodedColor::I(33) => Color::Rgb(0, 135, 255),
            EncodedColor::I(34) => Color::Rgb(0, 175, 0),
            EncodedColor::I(35) => Color::Rgb(0, 175, 95),
            EncodedColor::I(36) => Color::Rgb(0, 175, 135),
            EncodedColor::I(37) => Color::Rgb(0, 175, 175),
            EncodedColor::I(38) => Color::Rgb(0, 175, 215),
            EncodedColor::I(39) => Color::Rgb(0, 175, 255),
            EncodedColor::I(40) => Color::Rgb(0, 215, 0),
            EncodedColor::I(41) => Color::Rgb(0, 215, 95),
            EncodedColor::I(42) => Color::Rgb(0, 215, 135),
            EncodedColor::I(43) => Color::Rgb(0, 215, 175),
            EncodedColor::I(44) => Color::Rgb(0, 215, 215),
            EncodedColor::I(45) => Color::Rgb(0, 215, 255),
            EncodedColor::I(46) => Color::Rgb(0, 255, 0),
            EncodedColor::I(47) => Color::Rgb(0, 255, 95),
            EncodedColor::I(48) => Color::Rgb(0, 255, 135),
            EncodedColor::I(49) => Color::Rgb(0, 255, 175),
            EncodedColor::I(50) => Color::Rgb(0, 255, 215),
            EncodedColor::I(51) => Color::Rgb(0, 255, 255),
            EncodedColor::I(52) => Color::Rgb(95, 0, 0),
            EncodedColor::I(53) => Color::Rgb(95, 0, 95),
            EncodedColor::I(54) => Color::Rgb(95, 0, 135),
            EncodedColor::I(55) => Color::Rgb(95, 0, 175),
            EncodedColor::I(56) => Color::Rgb(95, 0, 215),
            EncodedColor::I(57) => Color::Rgb(95, 0, 255),
            EncodedColor::I(58) => Color::Rgb(95, 95, 0),
            EncodedColor::I(59) => Color::Rgb(95, 95, 95),
            EncodedColor::I(60) => Color::Rgb(95, 95, 135),
            EncodedColor::I(61) => Color::Rgb(95, 95, 175),
            EncodedColor::I(62) => Color::Rgb(95, 95, 215),
            EncodedColor::I(63) => Color::Rgb(95, 95, 255),
            EncodedColor::I(64) => Color::Rgb(95, 135, 0),
            EncodedColor::I(65) => Color::Rgb(95, 135, 95),
            EncodedColor::I(66) => Color::Rgb(95, 135, 135),
            EncodedColor::I(67) => Color::Rgb(95, 135, 175),
            EncodedColor::I(68) => Color::Rgb(95, 135, 215),
            EncodedColor::I(69) => Color::Rgb(95, 135, 255),
            EncodedColor::I(70) => Color::Rgb(95, 175, 0),
            EncodedColor::I(71) => Color::Rgb(95, 175, 95),
            EncodedColor::I(72) => Color::Rgb(95, 175, 135),
            EncodedColor::I(73) => Color::Rgb(95, 175, 175),
            EncodedColor::I(74) => Color::Rgb(95, 175, 215),
            EncodedColor::I(75) => Color::Rgb(95, 175, 255),
            EncodedColor::I(76) => Color::Rgb(95, 215, 0),
            EncodedColor::I(77) => Color::Rgb(95, 215, 95),
            EncodedColor::I(78) => Color::Rgb(95, 215, 135),
            EncodedColor::I(79) => Color::Rgb(95, 215, 175),
            EncodedColor::I(80) => Color::Rgb(95, 215, 215),
            EncodedColor::I(81) => Color::Rgb(95, 215, 255),
            EncodedColor::I(82) => Color::Rgb(95, 255, 0),
            EncodedColor::I(83) => Color::Rgb(95, 255, 95),
            EncodedColor::I(84) => Color::Rgb(95, 255, 135),
            EncodedColor::I(85) => Color::Rgb(95, 255, 175),
            EncodedColor::I(86) => Color::Rgb(95, 255, 215),
            EncodedColor::I(87) => Color::Rgb(95, 255, 255),
            EncodedColor::I(88) => Color::Rgb(135, 0, 0),
            EncodedColor::I(89) => Color::Rgb(135, 0, 95),
            EncodedColor::I(90) => Color::Rgb(135, 0, 135),
            EncodedColor::I(91) => Color::Rgb(135, 0, 175),
            EncodedColor::I(92) => Color::Rgb(135, 0, 215),
            EncodedColor::I(93) => Color::Rgb(135, 0, 255),
            EncodedColor::I(94) => Color::Rgb(135, 95, 0),
            EncodedColor::I(95) => Color::Rgb(135, 95, 95),
            EncodedColor::I(96) => Color::Rgb(135, 95, 135),
            EncodedColor::I(97) => Color::Rgb(135, 95, 175),
            EncodedColor::I(98) => Color::Rgb(135, 95, 215),
            EncodedColor::I(99) => Color::Rgb(135, 95, 255),
            EncodedColor::I(100) => Color::Rgb(135, 135, 0),
            EncodedColor::I(101) => Color::Rgb(135, 135, 95),
            EncodedColor::I(102) => Color::Rgb(135, 135, 135),
            EncodedColor::I(103) => Color::Rgb(135, 135, 175),
            EncodedColor::I(104) => Color::Rgb(135, 135, 215),
            EncodedColor::I(105) => Color::Rgb(135, 135, 255),
            EncodedColor::I(106) => Color::Rgb(135, 175, 0),
            EncodedColor::I(107) => Color::Rgb(135, 175, 95),
            EncodedColor::I(108) => Color::Rgb(135, 175, 135),
            EncodedColor::I(109) => Color::Rgb(135, 175, 175),
            EncodedColor::I(110) => Color::Rgb(135, 175, 215),
            EncodedColor::I(111) => Color::Rgb(135, 175, 255),
            EncodedColor::I(112) => Color::Rgb(135, 215, 0),
            EncodedColor::I(113) => Color::Rgb(135, 215, 95),
            EncodedColor::I(114) => Color::Rgb(135, 215, 135),
            EncodedColor::I(115) => Color::Rgb(135, 215, 175),
            EncodedColor::I(116) => Color::Rgb(135, 215, 215),
            EncodedColor::I(117) => Color::Rgb(135, 215, 255),
            EncodedColor::I(118) => Color::Rgb(135, 255, 0),
            EncodedColor::I(119) => Color::Rgb(135, 255, 95),
            EncodedColor::I(120) => Color::Rgb(135, 255, 135),
            EncodedColor::I(121) => Color::Rgb(135, 255, 175),
            EncodedColor::I(122) => Color::Rgb(135, 255, 215),
            EncodedColor::I(123) => Color::Rgb(135, 255, 255),
            EncodedColor::I(124) => Color::Rgb(175, 0, 0),
            EncodedColor::I(125) => Color::Rgb(175, 0, 95),
            EncodedColor::I(126) => Color::Rgb(175, 0, 135),
            EncodedColor::I(127) => Color::Rgb(175, 0, 175),
            EncodedColor::I(128) => Color::Rgb(175, 0, 215),
            EncodedColor::I(129) => Color::Rgb(175, 0, 255),
            EncodedColor::I(130) => Color::Rgb(175, 95, 0),
            EncodedColor::I(131) => Color::Rgb(175, 95, 95),
            EncodedColor::I(132) => Color::Rgb(175, 95, 135),
            EncodedColor::I(133) => Color::Rgb(175, 95, 175),
            EncodedColor::I(134) => Color::Rgb(175, 95, 215),
            EncodedColor::I(135) => Color::Rgb(175, 95, 255),
            EncodedColor::I(136) => Color::Rgb(175, 135, 0),
            EncodedColor::I(137) => Color::Rgb(175, 135, 95),
            EncodedColor::I(138) => Color::Rgb(175, 135, 135),
            EncodedColor::I(139) => Color::Rgb(175, 135, 175),
            EncodedColor::I(140) => Color::Rgb(175, 135, 215),
            EncodedColor::I(141) => Color::Rgb(175, 135, 255),
            EncodedColor::I(142) => Color::Rgb(175, 175, 0),
            EncodedColor::I(143) => Color::Rgb(175, 175, 95),
            EncodedColor::I(144) => Color::Rgb(175, 175, 135),
            EncodedColor::I(145) => Color::Rgb(175, 175, 175),
            EncodedColor::I(146) => Color::Rgb(175, 175, 215),
            EncodedColor::I(147) => Color::Rgb(175, 175, 255),
            EncodedColor::I(148) => Color::Rgb(175, 215, 0),
            EncodedColor::I(149) => Color::Rgb(175, 215, 95),
            EncodedColor::I(150) => Color::Rgb(175, 215, 135),
            EncodedColor::I(151) => Color::Rgb(175, 215, 175),
            EncodedColor::I(152) => Color::Rgb(175, 215, 215),
            EncodedColor::I(153) => Color::Rgb(175, 215, 255),
            EncodedColor::I(154) => Color::Rgb(175, 255, 0),
            EncodedColor::I(155) => Color::Rgb(175, 255, 95),
            EncodedColor::I(156) => Color::Rgb(175, 255, 135),
            EncodedColor::I(157) => Color::Rgb(175, 255, 175),
            EncodedColor::I(158) => Color::Rgb(175, 255, 215),
            EncodedColor::I(159) => Color::Rgb(175, 255, 255),
            EncodedColor::I(160) => Color::Rgb(215, 0, 0),
            EncodedColor::I(161) => Color::Rgb(215, 0, 95),
            EncodedColor::I(162) => Color::Rgb(215, 0, 135),
            EncodedColor::I(163) => Color::Rgb(215, 0, 175),
            EncodedColor::I(164) => Color::Rgb(215, 0, 215),
            EncodedColor::I(165) => Color::Rgb(215, 0, 255),
            EncodedColor::I(166) => Color::Rgb(215, 95, 0),
            EncodedColor::I(167) => Color::Rgb(215, 95, 95),
            EncodedColor::I(168) => Color::Rgb(215, 95, 135),
            EncodedColor::I(169) => Color::Rgb(215, 95, 175),
            EncodedColor::I(170) => Color::Rgb(215, 95, 215),
            EncodedColor::I(171) => Color::Rgb(215, 95, 255),
            EncodedColor::I(172) => Color::Rgb(215, 135, 0),
            EncodedColor::I(173) => Color::Rgb(215, 135, 95),
            EncodedColor::I(174) => Color::Rgb(215, 135, 135),
            EncodedColor::I(175) => Color::Rgb(215, 135, 175),
            EncodedColor::I(176) => Color::Rgb(215, 135, 215),
            EncodedColor::I(177) => Color::Rgb(215, 135, 255),
            EncodedColor::I(178) => Color::Rgb(215, 175, 0),
            EncodedColor::I(179) => Color::Rgb(215, 175, 95),
            EncodedColor::I(180) => Color::Rgb(215, 175, 135),
            EncodedColor::I(181) => Color::Rgb(215, 175, 175),
            EncodedColor::I(182) => Color::Rgb(215, 175, 215),
            EncodedColor::I(183) => Color::Rgb(215, 175, 255),
            EncodedColor::I(184) => Color::Rgb(215, 215, 0),
            EncodedColor::I(185) => Color::Rgb(215, 215, 95),
            EncodedColor::I(186) => Color::Rgb(215, 215, 135),
            EncodedColor::I(187) => Color::Rgb(215, 215, 175),
            EncodedColor::I(188) => Color::Rgb(215, 215, 215),
            EncodedColor::I(189) => Color::Rgb(215, 215, 255),
            EncodedColor::I(190) => Color::Rgb(215, 255, 0),
            EncodedColor::I(191) => Color::Rgb(215, 255, 95),
            EncodedColor::I(192) => Color::Rgb(215, 255, 135),
            EncodedColor::I(193) => Color::Rgb(215, 255, 175),
            EncodedColor::I(194) => Color::Rgb(215, 255, 215),
            EncodedColor::I(195) => Color::Rgb(215, 255, 255),
            EncodedColor::I(196) => Color::Rgb(255, 0, 0),
            EncodedColor::I(197) => Color::Rgb(255, 0, 95),
            EncodedColor::I(198) => Color::Rgb(255, 0, 135),
            EncodedColor::I(199) => Color::Rgb(255, 0, 175),
            EncodedColor::I(200) => Color::Rgb(255, 0, 215),
            EncodedColor::I(201) => Color::Rgb(255, 0, 255),
            EncodedColor::I(202) => Color::Rgb(255, 95, 0),
            EncodedColor::I(203) => Color::Rgb(255, 95, 95),
            EncodedColor::I(204) => Color::Rgb(255, 95, 135),
            EncodedColor::I(205) => Color::Rgb(255, 95, 175),
            EncodedColor::I(206) => Color::Rgb(255, 95, 215),
            EncodedColor::I(207) => Color::Rgb(255, 95, 255),
            EncodedColor::I(208) => Color::Rgb(255, 135, 0),
            EncodedColor::I(209) => Color::Rgb(255, 135, 95),
            EncodedColor::I(210) => Color::Rgb(255, 135, 135),
            EncodedColor::I(211) => Color::Rgb(255, 135, 175),
            EncodedColor::I(212) => Color::Rgb(255, 135, 215),
            EncodedColor::I(213) => Color::Rgb(255, 135, 255),
            EncodedColor::I(214) => Color::Rgb(255, 175, 0),
            EncodedColor::I(215) => Color::Rgb(255, 175, 95),
            EncodedColor::I(216) => Color::Rgb(255, 175, 135),
            EncodedColor::I(217) => Color::Rgb(255, 175, 175),
            EncodedColor::I(218) => Color::Rgb(255, 175, 215),
            EncodedColor::I(219) => Color::Rgb(255, 175, 255),
            EncodedColor::I(220) => Color::Rgb(255, 215, 0),
            EncodedColor::I(221) => Color::Rgb(255, 215, 95),
            EncodedColor::I(222) => Color::Rgb(255, 215, 135),
            EncodedColor::I(223) => Color::Rgb(255, 215, 175),
            EncodedColor::I(224) => Color::Rgb(255, 215, 215),
            EncodedColor::I(225) => Color::Rgb(255, 215, 255),
            EncodedColor::I(226) => Color::Rgb(255, 255, 0),
            EncodedColor::I(227) => Color::Rgb(255, 255, 95),
            EncodedColor::I(228) => Color::Rgb(255, 255, 135),
            EncodedColor::I(229) => Color::Rgb(255, 255, 175),
            EncodedColor::I(230) => Color::Rgb(255, 255, 215),
            EncodedColor::I(231) => Color::Rgb(255, 255, 255),
            EncodedColor::I(232) => Color::Rgb(8, 8, 8),
            EncodedColor::I(233) => Color::Rgb(18, 18, 18),
            EncodedColor::I(234) => Color::Rgb(28, 28, 28),
            EncodedColor::I(235) => Color::Rgb(38, 38, 38),
            EncodedColor::I(236) => Color::Rgb(48, 48, 48),
            EncodedColor::I(237) => Color::Rgb(58, 58, 58),
            EncodedColor::I(238) => Color::Rgb(68, 68, 68),
            EncodedColor::I(239) => Color::Rgb(78, 78, 78),
            EncodedColor::I(240) => Color::Rgb(88, 88, 88),
            EncodedColor::I(241) => Color::Rgb(96, 96, 96),
            EncodedColor::I(242) => Color::Rgb(102, 102, 102),
            EncodedColor::I(243) => Color::Rgb(118, 118, 118),
            EncodedColor::I(244) => Color::Rgb(128, 128, 128),
            EncodedColor::I(245) => Color::Rgb(138, 138, 138),
            EncodedColor::I(246) => Color::Rgb(148, 148, 148),
            EncodedColor::I(247) => Color::Rgb(158, 158, 158),
            EncodedColor::I(248) => Color::Rgb(168, 168, 168),
            EncodedColor::I(249) => Color::Rgb(178, 178, 178),
            EncodedColor::I(250) => Color::Rgb(188, 188, 188),
            EncodedColor::I(251) => Color::Rgb(198, 198, 198),
            EncodedColor::I(252) => Color::Rgb(208, 208, 208),
            EncodedColor::I(253) => Color::Rgb(218, 218, 218),
            EncodedColor::I(254) => Color::Rgb(228, 228, 228),
            EncodedColor::I(255) => Color::Rgb(238, 238, 238),
            EncodedColor::C(r, g, b) => Color::Rgb(r, g, b),
        }
    }
}
