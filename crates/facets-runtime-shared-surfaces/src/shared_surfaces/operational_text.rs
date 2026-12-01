use std::cmp::Ordering;

pub(crate) fn utf16_len(s: &str) -> usize {
    s.encode_utf16().count()
}

fn is_js_trim_space(c: char) -> bool {
    is_js_white_space(c as u32) || matches!(c, '\n' | '\r' | '\u{2028}' | '\u{2029}')
}

fn is_js_white_space(c: u32) -> bool {
    matches!(
        c,
        0x09 | 0x0B | 0x0C | 0x20 | 0xA0 | 0xFEFF | 0x1680 | 0x2000
            ..=0x200A | 0x202F | 0x205F | 0x3000
    )
}

pub(crate) fn js_non_blank(s: &str) -> bool {
    !s.chars().all(is_js_trim_space)
}

pub(crate) fn js_trim(s: &str) -> &str {
    s.trim_matches(is_js_trim_space)
}

pub(crate) fn is_valid_record_id(id: &str) -> bool {
    id.chars().any(|c| !c.is_whitespace()) && !id.contains('\0')
}

pub(crate) fn js_cmp(a: &str, b: &str) -> Ordering {
    a.encode_utf16().cmp(b.encode_utf16())
}

pub(crate) fn is_timestamp(s: &str) -> bool {
    js_non_blank(s) && date_parse(s).is_some()
}

pub(crate) fn same_instant(left: &str, right: &str) -> bool {
    left == right || date_parse(left).is_some_and(|at| date_parse(right) == Some(at))
}

pub(crate) fn is_local_date(s: &str) -> bool {
    let b = s.as_bytes();
    let digits = |r: std::ops::Range<usize>| b[r].iter().all(u8::is_ascii_digit);
    if b.len() != 10
        || b[4] != b'-'
        || b[7] != b'-'
        || !digits(0..4)
        || !digits(5..7)
        || !digits(8..10)
    {
        return false;
    }
    let n = |r: std::ops::Range<usize>| s[r].parse::<i64>().unwrap();
    let (year, month, day) = (n(0..4), n(5..7), n(8..10));
    let utc_year = if year <= 99 { 1900 + year } else { year };
    let (_, m1, d1) = civil_from_days(make_day(utc_year, month - 1) + day - 1);
    let (y2, m2, d2) = civil_from_days(make_day(year, m1) + d1 - 1);
    y2 == year && m2 == month - 1 && d2 == day
}

fn make_day(year: i64, month0: i64) -> i64 {
    let y = year + month0.div_euclid(12);
    let m = month0.rem_euclid(12);
    let leap = (y % 4 == 0 && y % 100 != 0) || y % 400 == 0;
    let table = if leap {
        [0, 31, 60, 91, 121, 152, 182, 213, 244, 274, 305, 335]
    } else {
        [0, 31, 59, 90, 120, 151, 181, 212, 243, 273, 304, 334]
    };
    days_from_year(y) + table[m as usize]
}

fn days_from_year(y: i64) -> i64 {
    let d = |y: i64| 365 * y + y.div_euclid(4) - y.div_euclid(100) + y.div_euclid(400);
    d(y - 1) - d(1969)
}

fn civil_from_days(days: i64) -> (i64, i64, i64) {
    let mut y = 1970 + days.div_euclid(366);
    while days_from_year(y + 1) <= days {
        y += 1;
    }
    while days_from_year(y) > days {
        y -= 1;
    }
    let mut m = 11;
    while make_day(y, m) > days {
        m -= 1;
    }
    (y, m, days - make_day(y, m) + 1)
}

const NONE: i32 = i32::MAX;
const MAX_SIGNIFICANT_DIGITS: i32 = 9;
const MS_PER_DAY: f64 = 86_400_000.0;
const MAX_TIME_MS: f64 = 8.64e15;
const MAX_TIME_BEFORE_UTC_MS: f64 = 8.64e15 + 2_592_000_000.0;

fn between(x: i32, lo: i32, hi: i32) -> bool {
    (x.wrapping_sub(lo) as u32) <= (hi.wrapping_sub(lo) as u32)
}
fn is_minute(x: i32) -> bool {
    between(x, 0, 59)
}
fn is_hour(x: i32) -> bool {
    between(x, 0, 23)
}
fn is_month(x: i32) -> bool {
    between(x, 1, 12)
}
fn is_day(x: i32) -> bool {
    between(x, 1, 31)
}
fn is_digit(c: u32) -> bool {
    (b'0' as u32..=b'9' as u32).contains(&c)
}
fn is_ws_or_lt(c: u32) -> bool {
    is_js_white_space(c) || matches!(c, 0x0A | 0x0D | 0x2028 | 0x2029)
}

struct OperationalDateReader<'a> {
    buf: &'a [u16],
    index: usize,
    ch: u32,
}
impl<'a> OperationalDateReader<'a> {
    fn new(buf: &'a [u16]) -> Self {
        let mut r = OperationalDateReader {
            buf,
            index: 0,
            ch: 0,
        };
        r.advance();
        r
    }
    fn advance(&mut self) {
        self.ch = self.buf.get(self.index).map_or(0, |&c| c as u32);
        self.index += 1;
    }
    fn numeral(&mut self) -> i32 {
        let (mut n, mut i) = (0i32, 0);
        while self.ch == b'0' as u32 {
            self.advance();
        }
        while is_digit(self.ch) {
            if i < MAX_SIGNIFICANT_DIGITS {
                n = n * 10 + (self.ch - b'0' as u32) as i32;
            }
            i += 1;
            self.advance();
        }
        n
    }
    fn word(&mut self, prefix: &mut [u32; 3]) -> i32 {
        let mut len = 0;
        while self.ch >= b'A' as u32 && !is_js_white_space(self.ch) {
            if len < 3 {
                prefix[len as usize] = self.ch | 0x20;
            }
            self.advance();
            len += 1;
        }
        len
    }
    fn skip(&mut self, c: u8) -> bool {
        if self.ch == c as u32 {
            self.advance();
            true
        } else {
            false
        }
    }
    fn skip_parentheses(&mut self) -> bool {
        if self.ch != b'(' as u32 {
            return false;
        }
        let mut balance = 0;
        loop {
            if self.ch == b')' as u32 {
                balance -= 1
            } else if self.ch == b'(' as u32 {
                balance += 1
            }
            self.advance();
            if !(balance > 0 && self.ch != 0) {
                break;
            }
        }
        true
    }
}

#[derive(Clone, Copy, PartialEq)]
enum OperationalDateKeyword {
    Invalid,
    Month,
    TimeZone,
    TimeSep,
    AmPm,
}
#[derive(Clone, Copy)]
enum OperationalDateToken {
    Invalid,
    Unknown,
    Space,
    Number(i32, i32),
    Symbol(u8),
    End,
    Keyword(OperationalDateKeyword, i32, i32),
}
impl OperationalDateToken {
    fn is_number(self) -> bool {
        matches!(self, OperationalDateToken::Number(..))
    }
    fn fixed(self, len: i32) -> bool {
        matches!(self, OperationalDateToken::Number(_, l) if l == len)
    }
    fn num(self) -> i32 {
        if let OperationalDateToken::Number(n, _) = self {
            n
        } else {
            unreachable!()
        }
    }
    fn sym(self, c: u8) -> bool {
        matches!(self, OperationalDateToken::Symbol(s) if s == c)
    }
    fn sign(self) -> Option<i32> {
        match self {
            OperationalDateToken::Symbol(b'+') => Some(1),
            OperationalDateToken::Symbol(b'-') => Some(-1),
            _ => None,
        }
    }
    fn is_z(self) -> bool {
        matches!(
            self,
            OperationalDateToken::Keyword(OperationalDateKeyword::TimeZone, 0, 1)
        )
    }
}

const KEYWORDS: [(&[u8; 3], OperationalDateKeyword, i32); 27] = [
    (b"jan", OperationalDateKeyword::Month, 1),
    (b"feb", OperationalDateKeyword::Month, 2),
    (b"mar", OperationalDateKeyword::Month, 3),
    (b"apr", OperationalDateKeyword::Month, 4),
    (b"may", OperationalDateKeyword::Month, 5),
    (b"jun", OperationalDateKeyword::Month, 6),
    (b"jul", OperationalDateKeyword::Month, 7),
    (b"aug", OperationalDateKeyword::Month, 8),
    (b"sep", OperationalDateKeyword::Month, 9),
    (b"oct", OperationalDateKeyword::Month, 10),
    (b"nov", OperationalDateKeyword::Month, 11),
    (b"dec", OperationalDateKeyword::Month, 12),
    (b"am\0", OperationalDateKeyword::AmPm, 0),
    (b"pm\0", OperationalDateKeyword::AmPm, 12),
    (b"ut\0", OperationalDateKeyword::TimeZone, 0),
    (b"utc", OperationalDateKeyword::TimeZone, 0),
    (b"z\0\0", OperationalDateKeyword::TimeZone, 0),
    (b"gmt", OperationalDateKeyword::TimeZone, 0),
    (b"cdt", OperationalDateKeyword::TimeZone, -5),
    (b"cst", OperationalDateKeyword::TimeZone, -6),
    (b"edt", OperationalDateKeyword::TimeZone, -4),
    (b"est", OperationalDateKeyword::TimeZone, -5),
    (b"mdt", OperationalDateKeyword::TimeZone, -6),
    (b"mst", OperationalDateKeyword::TimeZone, -7),
    (b"pdt", OperationalDateKeyword::TimeZone, -7),
    (b"pst", OperationalDateKeyword::TimeZone, -8),
    (b"t\0\0", OperationalDateKeyword::TimeSep, 0),
];

struct OperationalDateScanner<'a> {
    r: OperationalDateReader<'a>,
    next: OperationalDateToken,
}
impl<'a> OperationalDateScanner<'a> {
    fn new(buf: &'a [u16]) -> Self {
        let mut r = OperationalDateReader::new(buf);
        let next = Self::scan(&mut r);
        OperationalDateScanner { r, next }
    }
    fn take(&mut self) -> OperationalDateToken {
        let t = self.next;
        self.next = Self::scan(&mut self.r);
        t
    }
    fn peek(&self) -> OperationalDateToken {
        self.next
    }
    fn skip_symbol(&mut self, c: u8) -> bool {
        if self.next.sym(c) {
            self.next = Self::scan(&mut self.r);
            true
        } else {
            false
        }
    }
    fn scan(r: &mut OperationalDateReader) -> OperationalDateToken {
        let pre = r.index;
        if r.ch == 0 {
            return OperationalDateToken::End;
        }
        if is_digit(r.ch) {
            let n = r.numeral();
            return OperationalDateToken::Number(n, (r.index - pre) as i32);
        }
        for c in [b':', b'-', b'+', b'.', b')'] {
            if r.skip(c) {
                return OperationalDateToken::Symbol(c);
            }
        }
        if r.ch >= b'A' as u32 && !is_js_white_space(r.ch) {
            let mut p = [0u32; 3];
            let len = r.word(&mut p);
            for (k, kind, value) in KEYWORDS {
                if (0..3).all(|j| p[j] == k[j] as u32)
                    && (len <= 3 || kind == OperationalDateKeyword::Month)
                {
                    return OperationalDateToken::Keyword(kind, value, len);
                }
            }
            return OperationalDateToken::Keyword(OperationalDateKeyword::Invalid, 0, len);
        }
        if is_ws_or_lt(r.ch) {
            r.advance();
            return OperationalDateToken::Space;
        }
        if r.skip_parentheses() {
            return OperationalDateToken::Unknown;
        }
        r.advance();
        OperationalDateToken::Unknown
    }
}

struct OperationalDateZone {
    sign: i32,
    hour: i32,
    minute: i32,
}
impl OperationalDateZone {
    fn set(&mut self, h: i32) {
        self.sign = if h < 0 { -1 } else { 1 };
        self.hour = h * self.sign;
        self.minute = 0;
    }
    fn expecting(&self, n: i32) -> bool {
        self.hour != NONE && self.minute == NONE && is_minute(n)
    }
    fn is_utc(&self) -> bool {
        self.hour == 0 && self.minute == 0
    }
    fn write(&mut self) -> Option<Option<f64>> {
        if self.sign == NONE {
            return Some(None);
        }
        if self.hour == NONE {
            self.hour = 0;
        }
        if self.minute == NONE {
            self.minute = 0;
        }
        let total = (self.hour as u32)
            .wrapping_mul(3600)
            .wrapping_add((self.minute as u32).wrapping_mul(60));
        if total > i32::MAX as u32 {
            return None;
        }
        Some(Some(if self.sign < 0 {
            -(total as f64)
        } else {
            total as f64
        }))
    }
}
struct OperationalDateClock {
    comp: [i32; 4],
    index: usize,
    hour_offset: i32,
}
impl OperationalDateClock {
    fn is_empty(&self) -> bool {
        self.index == 0
    }
    fn expecting(&self, n: i32) -> bool {
        (self.index == 1 && is_minute(n))
            || (self.index == 2 && is_minute(n))
            || (self.index == 3 && between(n, 0, 999))
    }
    fn add(&mut self, n: i32) -> bool {
        if self.index < 4 {
            self.comp[self.index] = n;
            self.index += 1;
            true
        } else {
            false
        }
    }
    fn add_final(&mut self, n: i32) -> bool {
        if !self.add(n) {
            return false;
        }
        while self.index < 4 {
            self.comp[self.index] = 0;
            self.index += 1;
        }
        true
    }
    fn write(&mut self) -> Option<[i32; 4]> {
        while self.index < 4 {
            self.comp[self.index] = 0;
            self.index += 1;
        }
        let [mut h, m, s, ms] = self.comp;
        if self.hour_offset != NONE {
            if !between(h, 0, 12) {
                return None;
            }
            h %= 12;
            h += self.hour_offset;
        }
        if !is_hour(h) || !is_minute(m) || !is_minute(s) || !between(ms, 0, 999) {
            if h != 24 || m != 0 || s != 0 || ms != 0 {
                return None;
            }
        }
        Some([h, m, s, ms])
    }
}
struct OperationalDateDay {
    comp: [i32; 3],
    index: usize,
    named_month: i32,
    iso: bool,
}
impl OperationalDateDay {
    fn add(&mut self, n: i32) -> bool {
        if self.index < 3 {
            self.comp[self.index] = n;
            self.index += 1;
            true
        } else {
            false
        }
    }
    fn write(&mut self) -> Option<(i32, i32, i32)> {
        if self.index < 1 {
            return None;
        }
        while self.index < 3 {
            self.comp[self.index] = 1;
            self.index += 1;
        }
        let c = self.comp;
        let (mut year, month, day);
        if self.named_month == NONE {
            if self.iso || (self.index == 3 && !is_day(c[0])) {
                year = c[0];
                month = c[1];
                day = c[2];
            } else {
                month = c[0];
                day = c[1];
                year = if self.index == 3 { c[2] } else { 0 };
            }
        } else {
            month = self.named_month;
            if self.index == 1 {
                day = c[0];
                year = 0;
            } else if !is_day(c[0]) {
                year = c[0];
                day = c[1];
            } else {
                day = c[0];
                year = c[1];
            }
        }
        if !self.iso {
            if between(year, 0, 49) {
                year += 2000
            } else if between(year, 50, 99) {
                year += 1900
            }
        }
        if !is_month(month) || !is_day(day) {
            return None;
        }
        Some((year, month - 1, day))
    }
}

fn read_ms(t: OperationalDateToken) -> i32 {
    let OperationalDateToken::Number(mut number, mut length) = t else {
        unreachable!()
    };
    if length == 1 {
        number *= 100
    } else if length == 2 {
        number *= 10
    } else if length > 3 {
        if length > MAX_SIGNIFICANT_DIGITS {
            length = MAX_SIGNIFICANT_DIGITS;
        }
        let mut f = 1;
        while length > 3 {
            f *= 10;
            length -= 1;
        }
        number /= f;
    }
    number
}

fn es5(
    s: &mut OperationalDateScanner,
    day: &mut OperationalDateDay,
    time: &mut OperationalDateClock,
    tz: &mut OperationalDateZone,
) -> OperationalDateToken {
    if let Some(sign) = s.peek().sign() {
        let sign_tok = s.take();
        if !s.peek().fixed(6) {
            return sign_tok;
        }
        let year = s.take().num();
        if sign < 0 && year == 0 {
            return sign_tok;
        }
        day.add(sign * year);
    } else if s.peek().fixed(4) {
        day.add(s.take().num());
    } else {
        return s.take();
    }
    if s.skip_symbol(b'-') {
        if !s.peek().fixed(2) || !is_month(s.peek().num()) {
            return s.take();
        }
        day.add(s.take().num());
        if s.skip_symbol(b'-') {
            if !s.peek().fixed(2) || !is_day(s.peek().num()) {
                return s.take();
            }
            day.add(s.take().num());
        }
    }
    if !matches!(
        s.peek(),
        OperationalDateToken::Keyword(OperationalDateKeyword::TimeSep, ..)
    ) {
        if !matches!(s.peek(), OperationalDateToken::End) {
            return s.take();
        }
    } else {
        s.take();
        if !s.peek().fixed(2) || !between(s.peek().num(), 0, 24) {
            return OperationalDateToken::Invalid;
        }
        let h24 = s.peek().num() == 24;
        time.add(s.take().num());
        if !s.skip_symbol(b':') {
            return OperationalDateToken::Invalid;
        }
        if !s.peek().fixed(2) || !is_minute(s.peek().num()) || (h24 && s.peek().num() > 0) {
            return OperationalDateToken::Invalid;
        }
        time.add(s.take().num());
        if s.skip_symbol(b':') {
            if !s.peek().fixed(2) || !is_minute(s.peek().num()) || (h24 && s.peek().num() > 0) {
                return OperationalDateToken::Invalid;
            }
            time.add(s.take().num());
            if s.skip_symbol(b'.') {
                if !s.peek().is_number() || (h24 && s.peek().num() > 0) {
                    return OperationalDateToken::Invalid;
                }
                time.add(read_ms(s.take()));
            }
        }
        if s.peek().is_z() {
            s.take();
            tz.set(0);
        } else if let Some(sign) = s.peek().sign() {
            s.take();
            tz.sign = sign;
            if s.peek().fixed(4) {
                let hm = s.take().num();
                if !is_hour(hm / 100) || !is_minute(hm % 100) {
                    return OperationalDateToken::Invalid;
                }
                tz.hour = hm / 100;
                tz.minute = hm % 100;
            } else {
                if !s.peek().fixed(2) || !is_hour(s.peek().num()) {
                    return OperationalDateToken::Invalid;
                }
                tz.hour = s.take().num();
                if !s.skip_symbol(b':') {
                    return OperationalDateToken::Invalid;
                }
                if !s.peek().fixed(2) || !is_minute(s.peek().num()) {
                    return OperationalDateToken::Invalid;
                }
                tz.minute = s.take().num();
            }
        }
        if !matches!(s.peek(), OperationalDateToken::End) {
            return OperationalDateToken::Invalid;
        }
    }
    if tz.hour == NONE && time.is_empty() {
        tz.set(0);
    }
    day.iso = true;
    OperationalDateToken::End
}

fn parse_fields(units: &[u16]) -> Option<((i32, i32, i32), [i32; 4], Option<f64>)> {
    let mut s = OperationalDateScanner::new(units);
    let mut tz = OperationalDateZone {
        sign: NONE,
        hour: NONE,
        minute: NONE,
    };
    let mut time = OperationalDateClock {
        comp: [0; 4],
        index: 0,
        hour_offset: NONE,
    };
    let mut day = OperationalDateDay {
        comp: [0; 3],
        index: 0,
        named_month: NONE,
        iso: false,
    };
    let mut token = es5(&mut s, &mut day, &mut time, &mut tz);
    if matches!(token, OperationalDateToken::Invalid) {
        return None;
    }
    let mut has_read_number = day.index != 0;
    while !matches!(token, OperationalDateToken::End) {
        match token {
            OperationalDateToken::Number(n, _) => {
                has_read_number = true;
                if s.skip_symbol(b':') {
                    if s.skip_symbol(b':') {
                        if !time.is_empty() {
                            return None;
                        }
                        time.add(n);
                        time.add(0);
                    } else {
                        if !time.add(n) {
                            return None;
                        }
                        if s.peek().sym(b'.') {
                            s.take();
                        }
                    }
                } else if s.skip_symbol(b'.') && time.expecting(n) {
                    time.add(n);
                    if !s.peek().is_number() {
                        return None;
                    }
                    let ms = read_ms(s.take());
                    if ms < 0 {
                        return None;
                    }
                    time.add_final(ms);
                } else if tz.expecting(n) {
                    tz.minute = n;
                } else if time.expecting(n) {
                    time.add_final(n);
                    let p = s.peek();
                    if !matches!(p, OperationalDateToken::End | OperationalDateToken::Space)
                        && !p.is_z()
                        && p.sign().is_none()
                    {
                        return None;
                    }
                } else {
                    if !day.add(n) {
                        return None;
                    }
                    s.skip_symbol(b'-');
                }
            }
            OperationalDateToken::Keyword(kind, value, _) => {
                if kind == OperationalDateKeyword::AmPm && !time.is_empty() {
                    time.hour_offset = value;
                } else if kind == OperationalDateKeyword::Month {
                    day.named_month = value;
                    s.skip_symbol(b'-');
                } else if kind == OperationalDateKeyword::TimeZone && has_read_number {
                    tz.set(value);
                } else {
                    if has_read_number {
                        return None;
                    }
                    if s.peek().is_number() {
                        return None;
                    }
                }
            }
            OperationalDateToken::Symbol(_)
                if token.sign().is_some() && (tz.is_utc() || !time.is_empty()) =>
            {
                tz.sign = token.sign().unwrap();
                let (mut n, mut length) = (0, 0);
                if s.peek().is_number() {
                    let t = s.take();
                    if let OperationalDateToken::Number(v, l) = t {
                        n = v;
                        length = l;
                    }
                }
                has_read_number = true;
                if s.peek().sym(b':') {
                    tz.hour = n;
                    tz.minute = NONE;
                } else if length == 1 || length == 2 {
                    tz.hour = n;
                    tz.minute = 0;
                } else if length == 3 || length == 4 {
                    tz.hour = n / 100;
                    tz.minute = n % 100;
                } else {
                    return None;
                }
            }
            OperationalDateToken::Symbol(c)
                if (c == b'+' || c == b'-' || c == b')') && has_read_number =>
            {
                return None
            }
            _ => {}
        }
        token = s.take();
    }
    let d = day.write()?;
    let t = time.write()?;
    let z = tz.write()?;
    Some((d, t, z))
}

fn date_parse(value: &str) -> Option<f64> {
    let units: Vec<u16> = value.encode_utf16().collect();
    let ((year, month0, day), [h, m, s, ms], offset) = parse_fields(&units)?;
    let (year, month0) = (year as f64, month0 as f64);
    if !(-1_000_000.0..=1_000_000.0).contains(&year)
        || !(-10_000_000.0..=10_000_000.0).contains(&month0)
    {
        return None;
    }
    let days = make_day(year as i64, month0 as i64) as f64 + day as f64 - 1.0;
    let time = h as f64 * 3_600_000.0 + m as f64 * 60_000.0 + s as f64 * 1000.0 + ms as f64;
    let mut date = time + days * MS_PER_DAY;
    match offset {
        None => {
            if !(-MAX_TIME_BEFORE_UTC_MS..=MAX_TIME_BEFORE_UTC_MS).contains(&date) {
                return None;
            }
        }
        Some(o) => date -= o * 1000.0,
    }
    if !(-MAX_TIME_MS..=MAX_TIME_MS).contains(&date) {
        return None;
    }
    Some(date.trunc() + 0.0)
}
