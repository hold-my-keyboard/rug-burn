//! Builds as text people send each other: the short share code, and whatever else somebody may paste.
//!
//! A code is `RR64-` and then base 58 (no `0 O I l`, no punctuation, so chat programs leave it
//! alone) of: a version byte, [`Loadout::encode`] with its runs of zeros squeezed, and a checksum.

use core_sim::prelude::*;

const PREFIX: &str = "RR64-";
/// Raise it when the byte layout of [`Loadout`] changes: old codes then say so instead of
/// decoding into nonsense.
const VERSION: u8 = 1;
const CHECKSUM: usize = 3;
const ALPHABET: &[u8; 58] = b"123456789ABCDEFGHJKLMNPQRSTUVWXYZabcdefghijkmnopqrstuvwxyz";
/// Longer than any real code. Keeps a pasted novel from being decoded.
const LONGEST: usize = 400;

/// The share code of a build.
pub fn code(loadout: &Loadout) -> String {
    let mut bytes = vec![VERSION];
    bytes.extend(squeeze(&loadout.encode()));
    let sum = checksum(&bytes);
    bytes.extend(sum);
    format!("{PREFIX}{}", to_base58(&bytes))
}

/// A build from pasted text: a share code, or the contents of an exported JSON or RON file.
/// The error is a sentence for the player.
pub fn read(text: &str) -> Result<Loadout, String> {
    let text = text.trim().trim_matches(['`', '"', '\'', '<', '>']).trim();
    if text.is_empty() {
        return Err("There is nothing to paste".into());
    }
    if text.starts_with('{') {
        return Loadout::from_json(text).map_err(|e| format!("This JSON is not a build: {e}"));
    }
    if text.starts_with('(') || text.starts_with("Loadout") {
        return Loadout::from_ron(text).map_err(|e| format!("This RON is not a build: {e}"));
    }
    // Chat programs wrap long words and people copy a little too much.
    let start = text
        .to_ascii_uppercase()
        .find(PREFIX)
        .ok_or("That is not a garage code. Codes start with RR64-")?;
    let words: Vec<&str> = text[start + PREFIX.len()..].split_whitespace().collect();
    let Some(first) = words.first() else {
        return Err("This code is cut off".into());
    };
    // One word is the usual case. A code broken over lines needs the next words too, and the
    // checksum tells when it is complete.
    let mut body = String::new();
    for word in words.iter().take(LONGEST / 20) {
        body.push_str(word);
        if let Ok(build) = read_body(&body) {
            return Ok(build);
        }
    }
    read_body(first)
}

fn read_body(body: &str) -> Result<Loadout, String> {
    let body = body.trim_end_matches(|c: char| !c.is_ascii_alphanumeric());
    if body.len() > LONGEST {
        return Err("That code is far too long".into());
    }
    let damaged = "This code is damaged: a character is missing or wrong";
    let bytes = from_base58(body).ok_or(damaged)?;
    if bytes.len() <= CHECKSUM + 1 {
        return Err("This code is cut off".into());
    }
    let (content, sum) = bytes.split_at(bytes.len() - CHECKSUM);
    if checksum(content) != sum {
        return Err(damaged.into());
    }
    if content[0] != VERSION {
        return Err("This code comes from another version of the game".into());
    }
    unsqueeze(&content[1..])
        .and_then(|bytes| Loadout::decode(&bytes))
        .ok_or_else(|| damaged.into())
}

/// FNV-1a, cut to the bytes a code has room for. It catches typing mistakes, not cheats: the server
/// checks every build anyway.
fn checksum(bytes: &[u8]) -> [u8; CHECKSUM] {
    let hash = bytes.iter().fold(0x811c_9dc5_u32, |h, b| {
        (h ^ u32::from(*b)).wrapping_mul(0x0100_0193)
    });
    let folded = hash ^ (hash >> 24);
    let [_, a, b, c] = folded.to_be_bytes();
    [a, b, c]
}

/// Empty stickers are long rows of zeros: write a zero as a zero and how many there are.
fn squeeze(bytes: &[u8]) -> Vec<u8> {
    let mut out = Vec::with_capacity(bytes.len());
    let mut rest = bytes;
    while let Some(&first) = rest.first() {
        if first == 0 {
            let run = rest.iter().take(255).take_while(|b| **b == 0).count();
            out.extend([0, run as u8]);
            rest = &rest[run..];
        } else {
            out.push(first);
            rest = &rest[1..];
        }
    }
    out
}

fn unsqueeze(bytes: &[u8]) -> Option<Vec<u8>> {
    let mut out = Vec::new();
    let mut each = bytes.iter();
    while let Some(&byte) = each.next() {
        if byte == 0 {
            let run = *each.next()?;
            out.extend(std::iter::repeat_n(0, usize::from(run)));
        } else {
            out.push(byte);
        }
        if out.len() > LONGEST {
            return None;
        }
    }
    Some(out)
}

fn to_base58(bytes: &[u8]) -> String {
    let mut digits: Vec<u8> = Vec::new();
    for &byte in bytes {
        let mut carry = u32::from(byte);
        for digit in &mut digits {
            carry += u32::from(*digit) << 8;
            *digit = (carry % 58) as u8;
            carry /= 58;
        }
        while carry > 0 {
            digits.push((carry % 58) as u8);
            carry /= 58;
        }
    }
    let zeros = bytes.iter().take_while(|b| **b == 0).count();
    digits.extend(std::iter::repeat_n(0, zeros));
    digits
        .iter()
        .rev()
        .map(|d| ALPHABET[usize::from(*d)] as char)
        .collect()
}

fn from_base58(text: &str) -> Option<Vec<u8>> {
    let mut bytes: Vec<u8> = Vec::new();
    for c in text.bytes() {
        let mut carry = ALPHABET.iter().position(|a| *a == c)? as u32;
        for byte in &mut bytes {
            carry += u32::from(*byte) * 58;
            *byte = (carry & 0xff) as u8;
            carry >>= 8;
        }
        while carry > 0 {
            bytes.push((carry & 0xff) as u8);
            carry >>= 8;
        }
    }
    let zeros = text.bytes().take_while(|c| *c == ALPHABET[0]).count();
    bytes.extend(std::iter::repeat_n(0, zeros));
    bytes.reverse();
    Some(bytes)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_stock_build_survives_a_code_and_codes_are_short() {
        for shell in Shell::ALL {
            let build = Loadout::stock(shell);
            let code = code(&build);
            assert_eq!(read(&code).unwrap(), build);
            // Every sticker makes it about twelve characters longer; the Zipline has three.
            assert!(code.len() <= 96, "{} characters: {code}", code.len());
        }
    }

    #[test]
    fn codes_survive_how_people_copy_them() {
        let build = Loadout::stock(Shell::Skiff);
        let code = code(&build);
        let (a, b) = code.split_at(30);
        for messy in [
            format!("  {code}\n"),
            format!("`{code}`"),
            format!("try this one: {code} it is great"),
            format!("{a}\n{b}"),
            code.replacen("RR64", "rr64", 1),
        ] {
            assert_eq!(read(&messy), Ok(build.clone()), "{messy}");
        }
    }

    #[test]
    fn files_can_be_pasted_too() {
        let build = Loadout::stock(Shell::Bulwark);
        assert_eq!(read(&build.to_json()), Ok(build.clone()));
        assert_eq!(read(&build.to_ron()), Ok(build));
    }

    #[test]
    fn wrong_codes_say_what_is_wrong() {
        let code = code(&Loadout::stock(Shell::Dustmite));
        assert!(read("").unwrap_err().contains("nothing"));
        assert!(read("hello there").unwrap_err().contains("RR64-"));
        assert!(read("RR64-").unwrap_err().contains("cut off"));
        assert!(
            read(&code[..code.len() - 4])
                .unwrap_err()
                .contains("damaged")
        );
        assert!(read("{\"shell\": 5}").unwrap_err().contains("JSON"));
        // Any single wrong character is noticed.
        for at in PREFIX.len()..code.len() {
            let mut wrong = code.clone().into_bytes();
            wrong[at] = if wrong[at] == b'z' { b'y' } else { b'z' };
            assert!(read(&String::from_utf8(wrong).unwrap()).is_err(), "{at}");
        }
        assert!(read(&format!("RR64-{}", "z".repeat(5000))).is_err());
    }

    #[test]
    fn base58_and_zero_runs_are_exact() {
        for bytes in [vec![], vec![0, 0, 1], vec![255; 40], vec![7, 0, 0, 0, 9, 0]] {
            assert_eq!(from_base58(&to_base58(&bytes)), Some(bytes.clone()));
            assert_eq!(unsqueeze(&squeeze(&bytes)), Some(bytes));
        }
        let long = vec![0; 300];
        assert_eq!(unsqueeze(&squeeze(&long)), Some(long));
        assert_eq!(unsqueeze(&[0]), None);
    }
}
