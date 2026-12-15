//! Money, from sokkel-design `parts/money` (preview), and the sums the money parts share.
//!
//! A sum held in whole minor units of its currency (cents, øre, yen), written in a locale with the
//! currency's decimals, its symbol or code where the locale puts it, and the minus sign (U+2212) for
//! a negative sum: `$72.50` and `−$15.00` in en-US, `72,50 kr` in nb-NO, `¥1,250`. With `was`, the
//! sum it replaces stands before it struck through, as a price lowered from 90 to 72.
//!
//! The spec has no `cells` note yet; this is sokkel-tui's reading (proposal c64):
//!
//! - **The locale.** A terminal has no `Intl`: [`MoneyLocale`] holds what a sum needs of a locale
//!   (the decimal mark, the group mark, whether the mark stands after the number, and the symbols
//!   the locale writes its own way), for en-US (the default, as sokkel-ui's), en-GB, nb-NO, sv-SE,
//!   da-DK, de-DE and fr-FR; another tag reads as en-US, and an app may give its own. The currencies
//!   it knows by ISO 4217 carry their exponent, symbol, narrow symbol and English name; another code
//!   is written as its code with two decimals unless `exponent` says.
//! - **One row.** The sum is one row, never wrapped: the former, a column (6 px), then the sum.
//!   Tabular figures change nothing in a cell. Where the room is narrower than both, the former is
//!   left out (the sum is what holds now); narrower than the sum, it is cut at its end.
//! - **The former** is struck through (crossed out) in `muted-foreground`; the sum after it in
//!   `foreground`. Without color the strike still shows it.
//! - **ASCII.** In the ASCII character set the minus sign is `-`, a no-break space is a space, and
//!   a currency's mark that is not ASCII (`€`, `£`, `¥`) is written as its code (`EUR 72.50`).
//! - **Words.** No screen reader hears a cell; [`Money::said`] gives `words.was` for the status
//!   line or an app that speaks.

use crate::glyphs::Charset;
use crate::look::{Look, Rgba};
use crate::number_field::NumberFormat;
use crate::text::{self, TextRole};
use ratatui::buffer::Buffer;
use ratatui::layout::Rect;
use ratatui::style::Modifier;
use ratatui::widgets::Widget;

/// The minus sign (U+2212) a sum is written with, in place of a hyphen.
pub const MINUS: char = '\u{2212}';
const NBSP: char = '\u{a0}';

/// How a sum names its currency.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum MoneyDisplay {
    /// Its symbol as the locale writes it: `$`, `kr` in nb-NO, `NOK` in en-US.
    #[default]
    Symbol,
    /// A narrow symbol: `kr` for NOK in any locale.
    NarrowSymbol,
    /// Its code: `NOK`.
    Code,
    /// Its name after the number: `1,249.50 Norwegian kroner`.
    Name,
    /// Nothing: the number alone.
    None,
}

/// When a sum is written with a sign.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum MoneySign {
    /// A minus alone.
    #[default]
    Auto,
    /// A plus before a gain too, and on nothing: `+$4.00`, for a change.
    Always,
    /// A plus before a gain and no sign on nothing.
    ExceptZero,
}

/// One currency as ISO 4217 and an English locale know it.
struct Currency {
    code: &'static str,
    exponent: u32,
    symbol: &'static str,
    narrow: &'static str,
    one: &'static str,
    other: &'static str,
}

const CURRENCIES: &[Currency] = &[
    cur("USD", 2, "$", "$", "US dollar", "US dollars"),
    cur("EUR", 2, "€", "€", "euro", "euros"),
    cur("GBP", 2, "£", "£", "British pound", "British pounds"),
    cur("NOK", 2, "NOK", "kr", "Norwegian krone", "Norwegian kroner"),
    cur("SEK", 2, "SEK", "kr", "Swedish krona", "Swedish kronor"),
    cur("DKK", 2, "DKK", "kr", "Danish krone", "Danish kroner"),
    cur("ISK", 0, "ISK", "kr", "Icelandic króna", "Icelandic krónur"),
    cur("CHF", 2, "CHF", "CHF", "Swiss franc", "Swiss francs"),
    cur("JPY", 0, "¥", "¥", "Japanese yen", "Japanese yen"),
    cur("CNY", 2, "CN¥", "¥", "Chinese yuan", "Chinese yuan"),
    cur("INR", 2, "₹", "₹", "Indian rupee", "Indian rupees"),
    cur("CAD", 2, "CA$", "$", "Canadian dollar", "Canadian dollars"),
    cur("AUD", 2, "A$", "$", "Australian dollar", "Australian dollars"),
    cur("KWD", 3, "KWD", "KWD", "Kuwaiti dinar", "Kuwaiti dinars"),
    cur("BHD", 3, "BHD", "BHD", "Bahraini dinar", "Bahraini dinars"),
    cur("KRW", 0, "₩", "₩", "South Korean won", "South Korean won"),
];

const fn cur(
    code: &'static str,
    exponent: u32,
    symbol: &'static str,
    narrow: &'static str,
    one: &'static str,
    other: &'static str,
) -> Currency {
    Currency {
        code,
        exponent,
        symbol,
        narrow,
        one,
        other,
    }
}

fn currency(code: &str) -> Option<&'static Currency> {
    CURRENCIES.iter().find(|c| c.code.eq_ignore_ascii_case(code))
}

/// The digits after the decimal mark a currency is written with, from ISO 4217: 2 for NOK and USD,
/// 0 for JPY, 3 for KWD; 2 for a code it does not know.
pub fn currency_exponent(code: &str) -> u32 {
    currency(code).map_or(2, |c| c.exponent)
}

/// What a sum needs of a locale: its marks, where the currency's mark stands, and the symbols it
/// writes its own way.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MoneyLocale {
    /// The locale's tag (`en-US`).
    pub tag: String,
    pub decimal: char,
    pub group: char,
    /// The currency's mark after the number, a no-break space before it (`72,50 kr`); before it
    /// otherwise, spaced only after a letter (`$72.50`, `NOK 72.50`).
    pub mark_after: bool,
    /// The symbols the locale writes its own way, by code (`NOK` is `kr` in nb-NO).
    pub symbols: Vec<(String, String)>,
    /// Whether the currencies' English names are the locale's (`display` name); a locale without
    /// them names a currency by its code.
    pub english: bool,
}

impl Default for MoneyLocale {
    fn default() -> MoneyLocale {
        MoneyLocale::en_us()
    }
}

impl MoneyLocale {
    pub fn en_us() -> MoneyLocale {
        MoneyLocale::new("en-US", '.', ',', false, &[], true)
    }

    fn new(
        tag: &str,
        decimal: char,
        group: char,
        mark_after: bool,
        own: &[(&str, &str)],
        english: bool,
    ) -> MoneyLocale {
        MoneyLocale {
            tag: tag.into(),
            decimal,
            group,
            mark_after,
            symbols: own.iter().map(|&(c, s)| (c.into(), s.into())).collect(),
            english,
        }
    }

    /// The locale a tag names: en-US, en-GB, nb-NO (also `nb`, `no`, `nn`), sv-SE, da-DK, de-DE
    /// and fr-FR by their language; any other is en-US.
    pub fn of(tag: &str) -> MoneyLocale {
        let lower = tag.to_ascii_lowercase().replace('_', "-");
        let lang = lower.split('-').next().unwrap_or("");
        match lang {
            "en" if lower.ends_with("-gb") => MoneyLocale::new(tag, '.', ',', false, &[("USD", "US$")], true),
            "nb" | "no" | "nn" => MoneyLocale::new(
                tag,
                ',',
                NBSP,
                true,
                &[("NOK", "kr"), ("USD", "USD"), ("JPY", "JPY")],
                false,
            ),
            "sv" => MoneyLocale::new(
                tag,
                ',',
                NBSP,
                true,
                &[("SEK", "kr"), ("USD", "US$"), ("JPY", "JPY")],
                false,
            ),
            "da" => MoneyLocale::new(
                tag,
                ',',
                '.',
                true,
                &[("DKK", "kr."), ("USD", "US$"), ("JPY", "JPY")],
                false,
            ),
            "de" => MoneyLocale::new(tag, ',', '.', true, &[], false),
            "fr" => MoneyLocale::new(
                tag,
                ',',
                '\u{202f}',
                true,
                &[("USD", "$US"), ("GBP", "£GB"), ("JPY", "JPY")],
                false,
            ),
            _ => MoneyLocale::en_us(),
        }
    }

    fn symbol(&self, code: &str) -> String {
        let code = code.to_ascii_uppercase();
        if let Some((_, s)) = self.symbols.iter().find(|(c, _)| *c == code) {
            return s.clone();
        }
        currency(&code).map_or(code, |c| c.symbol.to_string())
    }

    /// A number in the locale's marks, its whole part grouped by thousands.
    fn digits(&self, whole: u128, fraction: Option<String>) -> String {
        let plain = whole.to_string();
        let mut out = String::new();
        for (k, c) in plain.chars().enumerate() {
            if k > 0 && (plain.len() - k).is_multiple_of(3) {
                out.push(self.group);
            }
            out.push(c);
        }
        if let Some(f) = fraction {
            out.push(self.decimal);
            out.push_str(&f);
        }
        out
    }
}

/// How sums in one currency are written: the money parts' `currency`, `exponent`, `display`,
/// `sign`, `trim` and `locale`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MoneyStyle {
    pub currency: String,
    pub locale: MoneyLocale,
    /// The digits after the decimal mark; the currency's own when none.
    pub exponent: Option<u32>,
    pub display: MoneyDisplay,
    pub sign: MoneySign,
    /// A whole sum without its decimals: `50 kr` rather than `50,00 kr`.
    pub trim: bool,
    /// Written for the ASCII character set: `-` for the minus sign, spaces for no-break ones, a
    /// mark that is not ASCII as the currency's code.
    pub ascii: bool,
}

impl MoneyStyle {
    pub fn new(currency: impl Into<String>) -> MoneyStyle {
        MoneyStyle {
            currency: currency.into().to_ascii_uppercase(),
            locale: MoneyLocale::en_us(),
            exponent: None,
            display: MoneyDisplay::Symbol,
            sign: MoneySign::Auto,
            trim: false,
            ascii: false,
        }
    }

    /// The digits after the decimal mark: the given exponent, else the currency's own.
    pub fn exponent(&self) -> u32 {
        self.exponent.unwrap_or_else(|| currency_exponent(&self.currency))
    }

    /// The currency's mark as the locale writes it, and whether it stands before the number; none
    /// with display none. A name stands after.
    pub fn mark(&self) -> Option<(String, bool)> {
        self.mark_for(false)
    }

    fn mark_for(&self, one: bool) -> Option<(String, bool)> {
        let code = &self.currency;
        let known = currency(code);
        let text = match self.display {
            MoneyDisplay::None => return None,
            MoneyDisplay::Symbol => self.locale.symbol(code),
            MoneyDisplay::NarrowSymbol => known.map_or_else(|| code.clone(), |c| c.narrow.to_string()),
            MoneyDisplay::Code => code.clone(),
            MoneyDisplay::Name => match known {
                Some(c) if self.locale.english => (if one { c.one } else { c.other }).to_string(),
                _ => code.clone(),
            },
        };
        let text = if self.ascii && !text.is_ascii() {
            code.clone()
        } else {
            text
        };
        let before = !self.locale.mark_after && self.display != MoneyDisplay::Name;
        Some((text, before))
    }

    /// The number of a sum in minor units in the locale's marks, with exactly the currency's
    /// decimals (fewer with `trim` on a whole sum), no sign and no mark.
    fn number(&self, minor: i64) -> String {
        let e = self.exponent();
        let scale = 10u128.pow(e);
        let abs = minor.unsigned_abs() as u128;
        let (whole, frac) = (abs / scale, abs % scale);
        let fraction = (e > 0 && !(self.trim && frac == 0)).then(|| format!("{frac:0w$}", w = e as usize));
        self.locale.digits(whole, fraction)
    }

    /// A sum in minor units written whole: the sign, the mark where the locale puts it and the
    /// number. 7250 NOK is `NOK 72.50` in en-US and `72,50 kr` in nb-NO; -1500 USD is `−$15.00`.
    pub fn write(&self, minor: i64) -> String {
        let sign = match (minor.signum(), self.sign) {
            (-1, _) => Some(if self.ascii { '-' } else { MINUS }),
            (1, MoneySign::Always | MoneySign::ExceptZero) | (0, MoneySign::Always) => Some('+'),
            _ => None,
        };
        let e = self.exponent();
        let number = self.number(minor);
        let one = minor.unsigned_abs() as u128 == 10u128.pow(e) && !number.contains(self.locale.decimal);
        let space = if self.ascii { ' ' } else { NBSP };
        let mut out = String::new();
        out.extend(sign);
        match self.mark_for(one) {
            Some((mark, true)) => {
                let spaced = mark.chars().last().is_some_and(char::is_alphabetic);
                out.push_str(&mark);
                if spaced {
                    out.push(space);
                }
                out.push_str(&number);
            }
            Some((mark, false)) => {
                out.push_str(&number);
                out.push(if self.display == MoneyDisplay::Name { ' ' } else { space });
                out.push_str(&mark);
            }
            None => out.push_str(&number),
        }
        if self.ascii {
            out = out.replace(['\u{202f}', NBSP], " ");
        }
        out
    }

    /// The number alone, as a money field writes and reads it (minor units as a number of minor
    /// units' worth of major ones): `1,250.50` in en-US, `1 250,50` in nb-NO. What is typed reads
    /// in the locale's marks (groups by three, spaces for a spaced group, a minus or a hyphen) and
    /// back unrounded, so a sum finer than one minor unit reads as a fraction of one.
    pub fn number_format(&self) -> NumberFormat {
        let writer = MoneyStyle {
            display: MoneyDisplay::None,
            sign: MoneySign::Auto,
            trim: false,
            ..self.clone()
        };
        let e = self.exponent() as i32;
        let reader = self.clone();
        NumberFormat::new(
            move |major| writer.write((major * 10f64.powi(e)).round() as i64),
            move |typed| reader.read(typed),
        )
    }

    /// A number typed in the locale's marks, as a number of major units: none where it does not
    /// read.
    pub fn read(&self, typed: &str) -> Option<f64> {
        let group = self.locale.group;
        let spaced = group.is_whitespace();
        let mut plain: String = typed.trim().to_string();
        if let Some(rest) = plain.strip_prefix(MINUS) {
            plain = format!("-{rest}");
        }
        if spaced {
            plain = plain
                .split(char::is_whitespace)
                .filter(|s| !s.is_empty())
                .collect::<Vec<_>>()
                .join(&group.to_string());
        }
        let mut parts = plain.split(self.locale.decimal);
        let whole = parts.next().unwrap_or("");
        let fraction = parts.next();
        if parts.next().is_some() {
            return None;
        }
        let unsigned = whole.trim_start_matches(['+', '-']);
        if unsigned.contains(group) {
            let groups: Vec<&str> = unsigned.split(group).collect();
            let ok = !groups[0].is_empty()
                && groups[0].len() <= 3
                && groups[1..].iter().all(|g| g.len() == 3)
                && groups.iter().all(|g| g.chars().all(|c| c.is_ascii_digit()));
            if !ok {
                return None;
            }
        }
        let joined: String = whole.chars().filter(|&c| c != group).collect();
        let read = match fraction {
            Some(f) => format!("{joined}.{f}"),
            None => joined,
        };
        crate::number_field::read_number(&read)
    }
}

/// The words money says, with the spec's English defaults.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MoneyWords {
    /// `{was}` and `{now}` written in (`money.was`).
    pub was: String,
}

impl Default for MoneyWords {
    fn default() -> MoneyWords {
        MoneyWords {
            was: "Was {was}, now {now}".into(),
        }
    }
}

impl MoneyWords {
    /// A word by its message id's key (`money.was` is `was`).
    pub fn by_id(&self, id: &str) -> Option<&str> {
        match id.strip_prefix("money.").unwrap_or(id) {
            "was" => Some(&self.was),
            _ => None,
        }
    }
}

/// A sum of money on one row. Build it each frame and draw it.
#[derive(Debug, Clone)]
pub struct Money<'a> {
    look: &'a Look,
    value: i64,
    was: Option<i64>,
    style: MoneyStyle,
    ink: Option<Rgba>,
    role: TextRole,
    words: MoneyWords,
}

impl<'a> Money<'a> {
    /// `value` in whole minor units of `currency` (7250 is 72.50 NOK).
    pub fn new(look: &'a Look, value: i64, currency: impl Into<String>) -> Money<'a> {
        let mut style = MoneyStyle::new(currency);
        style.ascii = look.charset() == Charset::Ascii;
        Money {
            look,
            value,
            was: None,
            style,
            ink: None,
            role: TextRole::Body,
            words: MoneyWords::default(),
        }
    }

    /// The sum this one replaces, in the same minor units: before it, struck through.
    pub fn was(mut self, was: Option<i64>) -> Self {
        self.was = was;
        self
    }

    pub fn exponent(mut self, exponent: u32) -> Self {
        self.style.exponent = Some(exponent);
        self
    }

    pub fn display(mut self, display: MoneyDisplay) -> Self {
        self.style.display = display;
        self
    }

    pub fn sign(mut self, sign: MoneySign) -> Self {
        self.style.sign = sign;
        self
    }

    pub fn trim(mut self, on: bool) -> Self {
        self.style.trim = on;
        self
    }

    /// The locale by its tag (`nb-NO`); en-US by default.
    pub fn locale(mut self, tag: &str) -> Self {
        self.style.locale = MoneyLocale::of(tag);
        self
    }

    /// The app's own locale.
    pub fn money_locale(mut self, locale: MoneyLocale) -> Self {
        self.style.locale = locale;
        self
    }

    /// The ink of what holds it (`inherit`): a muted aside's, a stat's; the paint's own (the page's
    /// foreground) by default. A former sum's ink stays foreground.
    pub fn ink(mut self, ink: Rgba) -> Self {
        self.ink = Some(ink);
        self
    }

    /// The text role of what holds it (a stat's value, a table's cell); body by default.
    pub fn role(mut self, role: TextRole) -> Self {
        self.role = role;
        self
    }

    pub fn words(mut self, words: MoneyWords) -> Self {
        self.words = words;
        self
    }

    pub fn style(&self) -> &MoneyStyle {
        &self.style
    }

    /// The sum as written.
    pub fn text(&self) -> String {
        self.style.write(self.value)
    }

    /// The former sum as written, with `was`.
    pub fn former_text(&self) -> Option<String> {
        self.was.map(|w| self.style.write(w))
    }

    /// What a reader hears: the sum, or with `was` the spec's `words.was`.
    pub fn said(&self) -> String {
        match self.former_text() {
            Some(was) => self.words.was.replace("{was}", &was).replace("{now}", &self.text()),
            None => self.text(),
        }
    }

    /// The columns it takes on its row: the former, a column and the sum.
    pub fn width(&self) -> u16 {
        let sum = text::width(&self.text()) as u16;
        match self.former_text() {
            Some(f) => text::width(&f) as u16 + 1 + sum,
            None => sum,
        }
    }
}

impl Widget for &Money<'_> {
    fn render(self, area: Rect, buf: &mut Buffer) {
        let area = area.intersection(buf.area);
        if area.width == 0 || area.height == 0 {
            return;
        }
        let look = self.look;
        let t = |c: Rgba| look.terminal(c);
        let state = if self.was.is_some() { "former" } else { "rest" };
        let sum = self.text();
        let mut x = area.x;
        // The sum in the ink of what holds it (the app's, else the paint's flat form of inherit);
        // after a former, in foreground.
        let paint = look.paint(&format!("money.base.{state}.sum"), "ink");
        let ink = match state {
            "former" => paint,
            _ => self.ink.or(paint),
        }
        .unwrap_or_else(|| look.color("foreground"));
        let style = self.role.style(look).fg(t(ink));
        if let Some(former) = self.former_text()
            && self.width() <= area.width
        {
            let ink = look
                .paint("money.base.rest.former", "ink")
                .unwrap_or_else(|| look.color("muted-foreground"));
            let st = self.role.style(look).fg(t(ink)).add_modifier(Modifier::CROSSED_OUT);
            buf.set_string(x, area.y, &former, st);
            x += text::width(&former) as u16 + 1;
        }
        let room = (area.right() - x) as usize;
        let shown = if text::width(&sum) > room {
            text::truncate(&sum, room, look.glyphs().ellipsis)
        } else {
            sum
        };
        buf.set_stringn(x, area.y, shown, room, style);
    }
}
