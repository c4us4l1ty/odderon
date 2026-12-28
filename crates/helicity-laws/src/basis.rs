//! Basis sets as data: the Basis Set Exchange's JSON, read by the kernel — B3.11e.
//!
//! B3.11a–d integrate a basis somebody built by hand, and the hand is the thing that has to go: an even-tempered
//! `a·b^i` set reaches a Hartree–Fock limit by brute force and never reaches a *published* basis, so a correlation
//! energy computed in it has no published counterpart to be held against. Water's `E₂` "per basis" needs the
//! basis, and the basis is data with a distributor, a revision and a licence.
//!
//! ## Why this is a parser rather than a table
//!
//! BSE's terms were read on 2026-12-16 as `redistributable: false` — the bytes are fine, redistribution is not —
//! so the decision that put AME2020, NUCLEBASE and REACLIB behind the seam (`DATA-LICENSING.md` §6.2) puts these
//! behind it too: **no basis set is compiled into this crate.** What ships here is the reader, and the caller
//! supplies the file, exactly as `nuclear::endf` reads an ENDF section the caller owns.
//!
//! ## What the format is, and what is refused
//!
//! MolSSI's schema `0.1` is JSON, and the JSON is read by a scanner written for it rather than by a dependency:
//! the kernel is `no_std` and `DETERMINISM.md` §2.3 forbids a runtime dependency outright, so a JSON library was
//! never on the table. Unknown members are *skipped structurally* — a schema revision that adds a field must not
//! be a parse error — while every member this reader needs is either understood or refused by name:
//!
//! * **Numbers are strings.** `"0.3425250914E+01"` is an exponent, and `"1.0000000"` is a coefficient with no
//!   exponent at all: both are numbers here, and anything else is refused rather than read as far as it goes.
//! * **Several exponents, one contraction each.** `coefficients` is a list of *columns* over the same exponent
//!   set, because an `sp` shell shares its primitives between an `s` and a `p` function. A shell whose column
//!   count disagrees with its `angular_momentum` length is refused, not padded.
//! * **Angular momentum above `f` is refused**, and an `f` (like a `d`) column is refused *until the caller
//!   says which it is*.
//!   This is the one place the format is silent about a fact the arithmetic depends on: `electron_shell` in schema
//!   `0.1` has exactly five members — `function_type`, `region`, `angular_momentum`, `exponents`, `coefficients` —
//!   and **none of them says whether an `[2]` column means six Cartesian quadratics or five pure spherical
//!   harmonics**. The distinction lives in the basis set's prose (`notes`) and in its family's convention: a Pople
//!   set is 6d, a correlation-consistent set is 5d, and both files look identical to a parser. Reading one as the
//!   other is a *different basis set* that parses, integrates and converges — the exact silent substitution this
//!   file exists to prevent — so [`basis`] refuses a `d` column with [`BasisError::Harmonic`] and
//!   [`basis_cartesian`] is the caller's claim that these are Cartesian. Six is what that claim buys, because six
//!   Cartesian functions are what this crate can integrate; the five pure ones need a spherical transform it does
//!   not have, so a caller who means those has nothing to call and is told so. Above `d` (an `f`) there is nothing
//!   to be honest about yet, and the file is refused instead of being silently narrowed. The same ambiguity
//!   now extends to `f` — ten Cartesian cubics or seven pure harmonics — so the claim requirement covers
//!   `l ≥ 2`, and the capacity runs to `f` because def2-SVP's gold needs one; above `f` remains refused.
//! * **Capacity is refused, not truncated.** A shell with more primitives or columns than this reader holds, or
//!   an element with more shells, returns the number it needed — a truncated basis is a different basis that
//!   parses.
//! * **`function_type` must be `gto`.** An ECP or an STO file is a different object with a different meaning, and
//!   reading one as Gaussians would be a silent substitution.
//!
//! ## The gate that needs no data
//!
//! A parser can only be gated by a file, and the files may not travel, so the tests carry a small schema-`0.1`
//! document written here — exponents invented for the purpose — and use it to check every refusal above. The real
//! files are then read by an `#[ignore]`d test when somebody has them: it takes a directory from
//! `HELICITY_BASIS_DIR` and checks the parse against a digest that *is* in this crate. Numbers, not tables: a
//! fingerprint is a fact about the file, and publishing it redistributes nothing.
//!
//! ## The seam, and why the read takes a source rather than a string
//!
//! A reader that takes `&str` says nothing about where the text came from, so a bond length computed from it is a
//! number with no table attached — and the class gate's whole argument is that a value and its table travel
//! together or not at all. [`BasisSource`] is that seam: `dataset`, `revision` and the bytes, the same shape
//! [`crate::nuclear::NuclideSource`] has for masses, and [`read`] attaches the source's provenance to the element
//! it returns. Whether the source may be used is [`crate::nuclear::admits`]'s question, asked by the caller with a
//! [`crate::nuclear::BuildProfile`], for the reason that function documents: an argument keeps both branches in
//! one test suite instead of one branch dead at build time.
//!
//! There is no install function and no registry, and this crate is `no_std`: a backend has nowhere to live
//! except the caller's hands, which is the only shape that keeps `redistributable: false` true.

use core::fmt;

use crate::nuclear::{Licenced, Provenance};

use helicity_dmath::is_finite;

/// Largest primitive count this reader holds. 6-31G's oxygen `1s` shell is the widest at six.
pub const MAX_PRIMITIVES: usize = 8;

/// Largest number of contraction columns in one shell: an `spd` shell carries three.
///
/// Two was enough for `sp` shells — every basis in the Pople family that has no polarisation function. A `d` shell
/// on its own is one column; `spd` is the shape that needs three, and it is why the constant moved.
pub const MAX_COLUMNS: usize = 3;

/// Largest number of shells one element may have. 6-31G's oxygen has three; def2-SVP's gold has twelve.
pub const MAX_SHELLS: usize = 16;

/// One `electron_shell`: an exponent set, and one contracted function per column over it.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Shell {
    primitives: usize,
    columns: usize,
    exponents: [f64; MAX_PRIMITIVES],
    angular: [u8; MAX_COLUMNS],
    coefficients: [[f64; MAX_PRIMITIVES]; MAX_COLUMNS],
}

impl Shell {
    /// How many Gaussians the contraction is built from.
    pub fn primitives(&self) -> usize {
        self.primitives
    }

    /// How many contracted functions this shell yields — one per column.
    pub fn columns(&self) -> usize {
        self.columns
    }

    /// The angular momentum of `column`: `0` for `s`, `1` for `p`, `2` for `d`, `3` for `f`.
    pub fn angular(&self, column: usize) -> u8 {
        self.angular[column]
    }

    /// The `k`th exponent.
    pub fn exponent(&self, k: usize) -> f64 {
        self.exponents[k]
    }

    /// The `k`th coefficient of `column`.
    pub fn coefficient(&self, column: usize, k: usize) -> f64 {
        self.coefficients[column][k]
    }

    /// How many Cartesian functions one column spans: `1` for `s`, `3` for `p`, `6` for `d`, `10` for `f`.
    ///
    /// Not `2l + 1`, which is the count of *pure* functions: see [`crate::gaussian::components`] for why this
    /// reader's `d` is the six Cartesian quadratics and what that costs a file that meant five.
    pub fn cartesians(&self, column: usize) -> usize {
        crate::gaussian::components(self.angular[column])
    }

    /// Whether `column` is a single primitive with a unit coefficient — a contraction that contracts nothing.
    ///
    /// It is a real case and not a curiosity: 6-31G's hydrogen **valence** `s` function is one Gaussian with
    /// `"1.0000000"`, so a reader that expands every column into a shell of one primitive would still be right
    /// there and wrong nowhere else — which is exactly the kind of correctness that is worth having a name for,
    /// because it is the case a "contraction" implementation can get wrong by adding a factor it did not need.
    pub fn is_uncontracted(&self, column: usize) -> bool {
        self.primitives == 1 && self.coefficients[column][0] == 1.0
    }
}

/// Where a basis set comes from: the seam that keeps the exchange's tables out of the binary.
///
/// `dataset` must be the name `src/classes.json` gives the record and `revision` what the distributor states —
/// neither can be checked against the JSON at run time, because the kernel has no file system. The class gate
/// keeps the record honest; this trait carries it.
pub trait BasisSource: Licenced {
    /// The dataset's name, as the class gate names it.
    fn dataset(&self) -> &'static str;
    /// The revision, as the distributor states it.
    fn revision(&self) -> &'static str;
    /// The file's text, exactly as the caller obtained it.
    fn text(&self) -> &str;
}

/// One element's basis functions, and the table they came from.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Element {
    /// The shells, as [`basis`] returns them.
    pub basis: Basis,
    /// The dataset and revision, so a geometry computed from this element inherits the table rather than the
    /// number alone.
    pub prov: Provenance,
}

/// Read `z` from `source`, with the source's own provenance attached.
///
/// The caller cannot pass a provenance in, which is the point: a basis and its table arrive together or not at
/// all. Whether the source may be used at all is a separate question, asked with [`crate::nuclear::admits`].
///
/// # Errors
///
/// Whatever [`basis`] refuses, unchanged — a source that does not parse is not made to look like one that does.
pub fn read(source: &dyn BasisSource, z: u8) -> Result<Element, BasisError> {
    element(source, basis(source.text(), z)?)
}

/// [`read`] with the caller's claim that the document's `d` columns are Cartesian; see [`basis_cartesian`].
///
/// # Errors
///
/// The same refusals as [`read`], minus [`BasisError::Harmonic`].
pub fn read_cartesian(source: &dyn BasisSource, z: u8) -> Result<Element, BasisError> {
    element(source, basis_cartesian(source.text(), z)?)
}

/// The shells and the source's own provenance, together — the one place an [`Element`] is built.
fn element(source: &dyn BasisSource, basis: Basis) -> Result<Element, BasisError> {
    Ok(Element {
        basis,
        prov: Provenance::new(source.dataset(), source.revision()),
    })
}

/// One element's shells, in file order.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Basis {
    shells: [Shell; MAX_SHELLS],
    count: usize,
}

impl Basis {
    /// The shells, in the order the file lists them.
    pub fn shells(&self) -> &[Shell] {
        &self.shells[..self.count]
    }

    /// How many basis functions the element has — every column counted as the Cartesian functions it spans.
    ///
    /// This is the number a basis's *name* implies: STO-3G's oxygen is five functions (`1s 2s 2pₓ 2p_y 2p_z`) and
    /// 6-31G's is nine (`3s 2pₓ 2p_y 2p_z` counted twice). Checking it against the name is a gate no table of
    /// exponents can supply, because it is a fact about the shell structure rather than about the numbers in it.
    pub fn functions(&self) -> usize {
        let mut total = 0;
        for shell in self.shells() {
            for column in 0..shell.columns() {
                total += shell.cartesians(column);
            }
        }
        total
    }

    /// The widest contraction in the element, in primitives.
    pub fn widest(&self) -> usize {
        let mut widest = 0;
        for shell in self.shells() {
            if shell.primitives() > widest {
                widest = shell.primitives();
            }
        }
        widest
    }
}

/// Why a basis was refused.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum BasisError {
    /// The document is not JSON this reader understands, at the byte offset it stopped believing it.
    Syntax(usize),
    /// A number that is malformed or has an unrepresentable mantissa, at the offset where it starts.
    NotANumber(usize),
    /// A number whose exponent is malformed or cannot be represented, at the offset where the number starts.
    BadNumberExponent(usize),
    /// An exponent that is not positive and finite: a Gaussian with a zero width is not a function.
    BadExponent(usize),
    /// A shell whose `coefficients` has a different length from its `angular_momentum`.
    ColumnsDisagree {
        /// Columns present in `coefficients`.
        coefficients: usize,
        /// Entries in `angular_momentum`.
        angular: usize,
    },
    /// A column whose length is not the exponent count.
    RaggedColumn {
        /// The exponent count.
        exponents: usize,
        /// The column's length.
        coefficients: usize,
    },
    /// A shell with more primitives than [`MAX_PRIMITIVES`]: the number it needed.
    TooManyPrimitives(usize),
    /// A shell with more columns than [`MAX_COLUMNS`]: the number it needed.
    TooManyColumns(usize),
    /// An element with more shells than [`MAX_SHELLS`]: the number it needed.
    TooManyShells(usize),
    /// An angular momentum above `d`, which this crate cannot integrate.
    Angular(u8),
    /// A `d` column, in the column it appeared in: the file does not say whether its `d` functions are six
    /// Cartesian or five pure, so [`basis`] will not guess and [`basis_cartesian`] is the claim.
    Harmonic(usize),
    /// A `function_type` other than `gto`.
    NotGto,
    /// A `molssi_bse_schema.schema_version` this reader was not written for.
    Schema(u16),
    /// The element is not in the file.
    NoElement(u8),
    /// The element has no shells at all.
    NoShells,
}

impl fmt::Display for BasisError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            BasisError::Syntax(at) => write!(f, "not JSON this reader understands, at byte {at}"),
            BasisError::NotANumber(at) => {
                write!(
                    f,
                    "the number at byte {at} is malformed or has a bad mantissa"
                )
            }
            BasisError::BadNumberExponent(at) => {
                write!(f, "the number at byte {at} has a bad exponent")
            }
            BasisError::BadExponent(k) => write!(f, "exponent {k} is not positive and finite"),
            BasisError::ColumnsDisagree {
                coefficients,
                angular,
            } => write!(
                f,
                "{coefficients} coefficient columns for {angular} angular momenta"
            ),
            BasisError::RaggedColumn {
                exponents,
                coefficients,
            } => write!(f, "a column of {coefficients} for {exponents} exponents"),
            BasisError::TooManyPrimitives(n) => write!(f, "{n} primitives, over {MAX_PRIMITIVES}"),
            BasisError::TooManyColumns(n) => write!(f, "{n} columns, over {MAX_COLUMNS}"),
            BasisError::TooManyShells(n) => write!(f, "{n} shells, over {MAX_SHELLS}"),
            BasisError::Angular(l) => write!(f, "angular momentum {l} is above f"),
            BasisError::Harmonic(column) => write!(
                f,
                "column {column} is a d shell, and schema 0.1 does not say whether that is \
                 six Cartesian functions or five pure ones: `basis` refuses it, \
                 `basis_cartesian` states the convention"
            ),
            BasisError::NotGto => write!(f, "function_type is not \"gto\""),
            BasisError::Schema(v) => write!(f, "schema version {v} is not 0.1"),
            BasisError::NoElement(z) => write!(f, "element {z} is not in the file"),
            BasisError::NoShells => write!(f, "the element has no electron shells"),
        }
    }
}

/// Whether a `d` column means six Cartesian functions or five pure ones. Only [`Cartesian`] can be read.
///
/// The format has no member for this — see the module doc — so it is an argument the caller supplies or a refusal,
/// never a default. There is deliberately no third variant for "not stated": that is [`basis`]'s refusal, and a
/// variant would turn the absence of a fact into a value.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Harmonic {
    /// Six Cartesian quadratics per `d` column: the Pople convention, and the only one this crate integrates.
    Cartesian,
}

/// Read one element's shells out of a BSE document, refusing any `d` column.
///
/// `z` is the nuclear charge, which is the key the file uses: `"8"` for oxygen. The document is read, not stored:
/// nothing here holds a table that could ship.
///
/// A document with no `d` column is read exactly as it always was; a document with one is refused with
/// [`BasisError::Harmonic`], because whether that column is six functions or five is not in the file. Use
/// [`basis_cartesian`] to state the convention and get the six.
///
/// # Errors
///
/// Every refusal in [`BasisError`], with the offset of the byte that caused it where there is one.
pub fn basis(text: &str, z: u8) -> Result<Basis, BasisError> {
    parse_element(text, z, None)
}

/// Read one element's shells, taking the caller's word that its `d` columns are Cartesian.
///
/// This is a claim, not a setting: a correlation-consistent set read through this function is a different basis
/// set, silently, and the reason the claim has to be made out loud is that nothing in the file contradicts it.
///
/// # Errors
///
/// The same refusals as [`basis`], minus [`BasisError::Harmonic`].
pub fn basis_cartesian(text: &str, z: u8) -> Result<Basis, BasisError> {
    parse_element(text, z, Some(Harmonic::Cartesian))
}

fn parse_element(text: &str, z: u8, harmonic: Option<Harmonic>) -> Result<Basis, BasisError> {
    let mut s = Scanner::new(text);
    let wanted = Decimal::of(z);
    let mut basis = Basis {
        shells: [Shell {
            primitives: 0,
            columns: 0,
            exponents: [0.0; MAX_PRIMITIVES],
            angular: [0; MAX_COLUMNS],
            coefficients: [[0.0; MAX_PRIMITIVES]; MAX_COLUMNS],
        }; MAX_SHELLS],
        count: 0,
    };
    let mut found = false;
    s.object(|s| match s.key()? {
        "molssi_bse_schema" => s.object(|s| match s.key()? {
            "schema_version" => {
                let version = s.string()?;
                if version != "0.1" {
                    let major = match version.as_bytes().first() {
                        Some(byte) if byte.is_ascii_digit() => (byte - b'0') as u16,
                        _ => 0,
                    };
                    return Err(BasisError::Schema(major));
                }
                Ok(())
            }
            _ => s.skip_value(),
        }),
        "elements" => s.object(|s| {
            let key = s.key()?;
            if key == wanted.text() {
                found = true;
                s.object(|s| match s.key()? {
                    "electron_shells" => s.array(|s| {
                        if basis.count == MAX_SHELLS {
                            let needed = basis.count + 1;
                            return Err(BasisError::TooManyShells(needed));
                        }
                        let shell = read_shell(s, harmonic)?;
                        basis.shells[basis.count] = shell;
                        basis.count += 1;
                        Ok(())
                    }),
                    _ => s.skip_value(),
                })
            } else {
                s.skip_value()
            }
        }),
        _ => s.skip_value(),
    })?;
    if !found {
        return Err(BasisError::NoElement(z));
    }
    if basis.count == 0 {
        return Err(BasisError::NoShells);
    }
    Ok(basis)
}

/// One `electron_shell` object.
fn read_shell(s: &mut Scanner<'_>, harmonic: Option<Harmonic>) -> Result<Shell, BasisError> {
    let mut shell = Shell {
        primitives: 0,
        columns: 0,
        exponents: [0.0; MAX_PRIMITIVES],
        angular: [0; MAX_COLUMNS],
        coefficients: [[0.0; MAX_PRIMITIVES]; MAX_COLUMNS],
    };
    let mut angular = 0;
    let mut columns = 0;
    s.object(|s| match s.key()? {
        "function_type" => {
            if s.string()? != "gto" {
                return Err(BasisError::NotGto);
            }
            Ok(())
        }
        "angular_momentum" => {
            angular = 0;
            s.array(|s| {
                if angular == MAX_COLUMNS {
                    let needed = angular + 1;
                    return Err(BasisError::TooManyColumns(needed));
                }
                let l = s.number()? as u8;
                if l > 3 {
                    return Err(BasisError::Angular(l));
                }
                // A `d` (or `f`) column is only meaningful once somebody has said which one it is; `sp` needs
                // no such statement, which is why the older path is untouched by this.
                if l >= 2 && harmonic.is_none() {
                    return Err(BasisError::Harmonic(angular));
                }
                shell.angular[angular] = l;
                angular += 1;
                Ok(())
            })
        }
        "exponents" => {
            shell.primitives = 0;
            s.array(|s| {
                if shell.primitives == MAX_PRIMITIVES {
                    let needed = shell.primitives + 1;
                    return Err(BasisError::TooManyPrimitives(needed));
                }
                let exponent = s.number_string()?;
                if exponent <= 0.0 || !is_finite(exponent) {
                    return Err(BasisError::BadExponent(shell.primitives));
                }
                shell.exponents[shell.primitives] = exponent;
                shell.primitives += 1;
                Ok(())
            })
        }
        "coefficients" => {
            columns = 0;
            s.array(|s| {
                if columns == MAX_COLUMNS {
                    let needed = columns + 1;
                    return Err(BasisError::TooManyColumns(needed));
                }
                let mut k = 0;
                s.array(|s| {
                    if k == MAX_PRIMITIVES {
                        let needed = k + 1;
                        return Err(BasisError::TooManyPrimitives(needed));
                    }
                    shell.coefficients[columns][k] = s.number_string()?;
                    k += 1;
                    Ok(())
                })?;
                if k != shell.primitives {
                    return Err(BasisError::RaggedColumn {
                        exponents: shell.primitives,
                        coefficients: k,
                    });
                }
                columns += 1;
                Ok(())
            })
        }
        _ => s.skip_value(),
    })?;
    if columns != angular {
        return Err(BasisError::ColumnsDisagree {
            coefficients: columns,
            angular,
        });
    }
    shell.columns = columns;
    Ok(shell)
}

/// A nuclear charge as the decimal key the file uses.
struct Decimal {
    digits: [u8; 3],
    len: usize,
}

impl Decimal {
    fn of(z: u8) -> Self {
        let mut digits = [0u8; 3];
        let mut len = 0;
        let mut value = z as u32;
        if value == 0 {
            digits[0] = b'0';
            len = 1;
        } else {
            let mut reverse = [0u8; 3];
            while value > 0 {
                reverse[len] = b'0' + (value % 10) as u8;
                value /= 10;
                len += 1;
            }
            for i in 0..len {
                digits[i] = reverse[len - 1 - i];
            }
        }
        Decimal { digits, len }
    }

    fn text(&self) -> &str {
        // The digits are ASCII by construction.
        core::str::from_utf8(&self.digits[..self.len]).unwrap_or("")
    }
}

/// A byte-level reader for the subset of JSON the schema uses.
struct Scanner<'a> {
    text: &'a str,
    bytes: &'a [u8],
    at: usize,
}

impl<'a> Scanner<'a> {
    fn new(text: &'a str) -> Self {
        Scanner {
            text,
            bytes: text.as_bytes(),
            at: 0,
        }
    }

    fn skip_whitespace(&mut self) {
        while let Some(byte) = self.peek() {
            if byte == b' ' || byte == b'\n' || byte == b'\r' || byte == b'\t' {
                self.at += 1;
            } else {
                break;
            }
        }
    }

    fn peek(&self) -> Option<u8> {
        self.bytes.get(self.at).copied()
    }

    fn eat(&mut self, byte: u8) -> Result<(), BasisError> {
        self.skip_whitespace();
        if self.peek() == Some(byte) {
            self.at += 1;
            Ok(())
        } else {
            Err(BasisError::Syntax(self.at))
        }
    }

    /// Walk an object, handing each member's key to `each`, which must consume the value.
    fn object(
        &mut self,
        mut each: impl FnMut(&mut Self) -> Result<(), BasisError>,
    ) -> Result<(), BasisError> {
        self.eat(b'{')?;
        self.skip_whitespace();
        if self.peek() == Some(b'}') {
            self.at += 1;
            return Ok(());
        }
        loop {
            each(self)?;
            self.skip_whitespace();
            match self.peek() {
                Some(b',') => self.at += 1,
                Some(b'}') => {
                    self.at += 1;
                    return Ok(());
                }
                _ => return Err(BasisError::Syntax(self.at)),
            }
        }
    }

    /// Walk an array, handing each element to `each`.
    fn array(
        &mut self,
        mut each: impl FnMut(&mut Self) -> Result<(), BasisError>,
    ) -> Result<(), BasisError> {
        self.eat(b'[')?;
        self.skip_whitespace();
        if self.peek() == Some(b']') {
            self.at += 1;
            return Ok(());
        }
        loop {
            each(self)?;
            self.skip_whitespace();
            match self.peek() {
                Some(b',') => self.at += 1,
                Some(b']') => {
                    self.at += 1;
                    return Ok(());
                }
                _ => return Err(BasisError::Syntax(self.at)),
            }
        }
    }

    /// Read a member's key, and the colon after it.
    fn key(&mut self) -> Result<&'a str, BasisError> {
        let key = self.string()?;
        self.eat(b':')?;
        Ok(key)
    }

    /// Read a string. Escapes are refused rather than interpreted: no key or number in this schema has one, and a
    /// reader that pretended to unescape would be claiming a JSON it does not implement.
    fn string(&mut self) -> Result<&'a str, BasisError> {
        self.eat(b'"')?;
        let start = self.at;
        while let Some(byte) = self.peek() {
            match byte {
                b'"' => {
                    let end = self.at;
                    self.at += 1;
                    return Ok(&self.text[start..end]);
                }
                b'\\' => return Err(BasisError::Syntax(self.at)),
                _ => self.at += 1,
            }
        }
        Err(BasisError::Syntax(self.at))
    }

    /// Read a bare JSON number.
    fn number(&mut self) -> Result<f64, BasisError> {
        self.skip_whitespace();
        let start = self.at;
        while let Some(byte) = self.peek() {
            if byte.is_ascii_digit()
                || byte == b'-'
                || byte == b'+'
                || byte == b'.'
                || byte == b'e'
                || byte == b'E'
            {
                self.at += 1;
            } else {
                break;
            }
        }
        if self.at == start {
            return Err(BasisError::NotANumber(start));
        }
        parse_number(&self.text[start..self.at], start)
    }

    /// Read a number written as a *string*, which is how this schema writes every exponent and coefficient.
    fn number_string(&mut self) -> Result<f64, BasisError> {
        let start = self.at;
        let text = self.string()?;
        parse_number(text, start)
    }

    /// Step over one value of any kind, so a member this reader does not need cannot stop it.
    fn skip_value(&mut self) -> Result<(), BasisError> {
        self.skip_whitespace();
        match self.peek() {
            Some(b'"') => self.string().map(|_| ()),
            // A member is a key *and* a value: skipping the value alone would leave the key for the enclosing
            // object to trip over, which is how this reader first failed.
            Some(b'{') => self.object(|s| {
                s.key()?;
                s.skip_value()
            }),
            Some(b'[') => self.array(|s| s.skip_value()),
            Some(b't') => self.literal("true"),
            Some(b'f') => self.literal("false"),
            Some(b'n') => self.literal("null"),
            _ => self.number().map(|_| ()),
        }
    }

    fn literal(&mut self, word: &str) -> Result<(), BasisError> {
        let end = self.at + word.len();
        if self
            .bytes
            .get(self.at..end)
            .map(|slice| slice == word.as_bytes())
            == Some(true)
        {
            self.at = end;
            Ok(())
        } else {
            Err(BasisError::Syntax(self.at))
        }
    }
}

/// Largest exponent magnitude this reader will attempt. This is a work bound, not a guarantee that every value
/// at that magnitude is representable: the scaling below checks the resulting `f64` as well.
const MAX_NUMERIC_EXPONENT: u32 = 400;

/// `"−1.2345E−03"`, `"1.0000000"`, `"3"` — the three shapes this schema writes.
///
/// The exponent is applied by repeated multiplication by ten, the way `nuclear::endf` does it, so the bits do not
/// depend on a platform's `pow`. `offset` is the byte offset at which the caller found the number; it is attached
/// to every refusal so a bad exponent can be distinguished from a bad mantissa.
fn parse_number(text: &str, offset: usize) -> Result<f64, BasisError> {
    let bytes = text.as_bytes();
    let mut at = 0;
    let mut sign = 1.0;
    if let Some(&byte) = bytes.first() {
        if byte == b'-' || byte == b'+' {
            if byte == b'-' {
                sign = -1.0;
            }
            at += 1;
        }
    }
    // The digits are accumulated as an integer and divided once, rather than added as a running sum of
    // tenths: `0.9996723` is one rounding, and a digit-by-digit accumulation is a different number in the last
    // place of every coefficient in a basis file.
    let mut mantissa = 0.0;
    let mut digits = 0;
    let mut decimals = 0;
    while at < bytes.len() && bytes[at].is_ascii_digit() {
        mantissa = mantissa * 10.0 + (bytes[at] - b'0') as f64;
        digits += 1;
        at += 1;
    }
    if at < bytes.len() && bytes[at] == b'.' {
        at += 1;
        while at < bytes.len() && bytes[at].is_ascii_digit() {
            mantissa = mantissa * 10.0 + (bytes[at] - b'0') as f64;
            digits += 1;
            decimals += 1;
            at += 1;
        }
    }
    if digits == 0 || !is_finite(mantissa) {
        return Err(BasisError::NotANumber(offset));
    }
    let mut value = mantissa;
    for _ in 0..decimals {
        value /= 10.0;
    }
    // A nonzero mantissa that has already underflowed is a bad mantissa, not an exponent to repair.
    if value == 0.0 && mantissa != 0.0 {
        return Err(BasisError::NotANumber(offset));
    }
    let mut exponent = 0u32;
    let mut negative = false;
    let mut has_exponent = false;
    if at < bytes.len() && (bytes[at] == b'e' || bytes[at] == b'E') {
        has_exponent = true;
        at += 1;
        if at < bytes.len() && (bytes[at] == b'+' || bytes[at] == b'-') {
            negative = bytes[at] == b'-';
            at += 1;
        }
        let mut magnitude = 0u32;
        let mut exponent_digits = 0;
        while at < bytes.len() && bytes[at].is_ascii_digit() {
            let digit = (bytes[at] - b'0') as u32;
            // Check the accumulation itself: a long exponent must never wrap an integer, in either profile.
            magnitude = magnitude
                .checked_mul(10)
                .and_then(|n| n.checked_add(digit))
                .ok_or(BasisError::BadNumberExponent(offset))?;
            if magnitude > MAX_NUMERIC_EXPONENT {
                return Err(BasisError::BadNumberExponent(offset));
            }
            exponent_digits += 1;
            at += 1;
        }
        if exponent_digits == 0 {
            return Err(BasisError::BadNumberExponent(offset));
        }
        exponent = magnitude;
    }
    if at != bytes.len() {
        if has_exponent {
            return Err(BasisError::BadNumberExponent(offset));
        }
        return Err(BasisError::NotANumber(offset));
    }
    if !has_exponent {
        return Ok(sign * value);
    }
    // Keep the sign separate from the magnitude. In particular, no negation can see `i32::MIN`.
    for _ in 0..exponent {
        if negative {
            value /= 10.0;
        } else {
            value *= 10.0;
        }
    }
    let value = sign * value;
    // Infinity and a nonzero value rounded to zero are both refusals, never a saturated coefficient.
    if !is_finite(value) || (value == 0.0 && mantissa != 0.0) {
        return Err(BasisError::BadNumberExponent(offset));
    }
    Ok(value)
}

#[cfg(test)]
mod tests;
