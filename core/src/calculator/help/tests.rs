use super::*;
use crate::calculator::engine::{Angle, Key as CalcKey, Radix, Word};
use crate::calculator::form::{CalculatorWindow, Command};
use crate::help::wire;
use crate::help::Style::Link;
use crate::kit::{Form, Key, Mods};
use std::collections::BTreeSet;

const ERAS: [Era; 1] = [Era::Win2000];


#[test]
fn each_book_is_well_formed_and_crosses_the_wire_unchanged() {
    for era in ERAS {
        let book = catalog(era);
        let n = book.topics.len();
        assert!(book.home < n, "{era:?} home");
        for entry in &book.contents {
            assert!(entry.topic.is_none_or(|t| t < n), "{era:?} contents entry {}", entry.label);
            assert_eq!(
                entry.topic.is_none(),
                entry.icon == EntryIcon::Book,
                "{era:?} {} is a book or a page",
                entry.label
            );
        }
        for keyword in &book.index {
            assert!(keyword.topic < n, "{era:?} keyword {}", keyword.label);
        }
        for (i, topic) in book.topics.iter().enumerate() {
            assert!(!topic.title.is_empty(), "{era:?} topic {i} has a title");
            assert!(
                matches!(topic.paragraphs[0].style, Title | Subhead),
                "{era:?} {} starts with its heading",
                topic.title
            );
            for p in &topic.paragraphs {
                match &p.style {
                    Link(t) => assert!(*t < n, "{era:?} {} link", topic.title),
                    Related(ts) => assert!(
                        !ts.is_empty() && ts.iter().all(|t| *t < n && *t != i),
                        "{era:?} {} related",
                        topic.title
                    ),
                    _ => {}
                }
            }
        }
        let mut packet = Vec::new();
        wire::write(&mut packet, &book).unwrap();
        assert_eq!(wire::read(&mut packet.as_slice()).unwrap(), book, "{era:?} round trip");
    }
}

#[test]
fn every_topic_can_be_reached_from_contents_the_index_or_a_link() {
    for era in ERAS {
        let book = catalog(era);
        let mut reached: BTreeSet<usize> = book.contents.iter().filter_map(|e| e.topic).collect();
        reached.extend(book.index.iter().map(|k| k.topic));
        reached.insert(book.home);
        for topic in &book.topics {
            for p in &topic.paragraphs {
                match &p.style {
                    Link(t) => {
                        reached.insert(*t);
                    }
                    Related(ts) => reached.extend(ts),
                    _ => {}
                }
            }
        }
        assert_eq!(reached.len(), book.topics.len(), "{era:?}");
    }
}


/// FNV-1a of each original article's visible words, read directly from CALC.HLP
/// and the two decompiled CHMs. Ignore whitespace used for layout (including table
/// gutters), but retain case, punctuation, order and every cell in the printed book.
#[test]
fn each_article_matches_its_reference_text() {
    #[rustfmt::skip]
    let originals: [&[u64]; 1] = [
        &[0xf4dfad171ec9b746, 0xe926d2b7cc5d77b5, 0x2896243bcc354ea4, 0x47577a34916e792,
          0xf54c61384e223968, 0x831962cf0c4b9f7d, 0xd5519d4f5ec7e5f1, 0x641b270eedc4021c,
          0xce5f3ad938623286, 0x657cfccf6bc7fc67, 0xb7500f30a9333bdd, 0x98d9392131b9b8d2],
    ];
    for (era, expected) in ERAS.into_iter().zip(originals) {
        let topics = catalog(era).topics;
        assert_eq!(topics.len(), expected.len());
        for (topic, &expected) in topics.iter().zip(expected) {
            let words = topic.paragraphs.iter().flat_map(|p| p.text.split_whitespace()).collect::<Vec<_>>().join(" ");
            let hash =
                words.bytes().fold(0xcbf29ce484222325u64, |h, byte| (h ^ u64::from(byte)).wrapping_mul(0x100000001b3));
            assert_eq!(hash, expected, "{era:?}: {}", topic.title);
        }
    }
}

/// What a key of the list must do in Bevel95's Calculator, and how it is sent.
enum Sent {
    Char(char),
    Key(Key, Mods),
}

fn sent(key: &str) -> Vec<Sent> {
    let plain = Mods::default();
    match key {
        "0-9" => ('0'..='9').map(Sent::Char).collect(),
        "A-F" => ('a'..='f').map(Sent::Char).collect(),
        ". or ," => vec![Sent::Char('.'), Sent::Char(',')],
        "ENTER" => vec![Sent::Key(Key::Enter, plain)],
        "ESC" => vec![Sent::Key(Key::Escape, plain)],
        "DEL" => vec![Sent::Key(Key::Delete, plain)],
        "INS" => vec![Sent::Key(Key::Other(0x2D), plain)],
        "BACKSP" | "Backspace" | "BACKSPACE" => vec![Sent::Key(Key::Other(0x08), plain)],
        "|(pipe)" => vec![Sent::Char('|')],
        "F4" => vec![Sent::Key(Key::F4, plain)],
        _ if key.starts_with("CTRL+") => {
            vec![Sent::Key(Key::Other(u16::from(key.as_bytes()[5])), Mods { ctrl: true, shift: false })]
        }
        _ if key.starts_with('F') && key.len() > 1 => {
            let n: u16 = key[1..].parse().unwrap();
            vec![Sent::Key(Key::Other(0x70 + n - 1), plain)]
        }
        _ => {
            assert_eq!(key.chars().count(), 1, "a single character: {key}");
            vec![Sent::Char(key.chars().next().unwrap())]
        }
    }
}

/// Every line of each look's keyboard list does what it says in Bevel95's Calculator: the key
/// pushes in the button of that caption (or chooses that option, ticks that box).
#[test]
fn the_keyboard_lists_agree_with_the_calculator() {
    for era in ERAS {
        for &(button, key) in keyboard_list(era) {
            let standard = matches!(button, "sqrt" | "%");
            for (n, how) in sent(key).into_iter().enumerate() {
                let mut w = CalculatorWindow::new(era);
                if !standard {
                    w.command(Command::Scientific);
                }
                let radix = match button {
                    "A-F" | "Qword" | "Dword" | "Word" | "Byte" | "Dec" => Radix::Hex,
                    _ => Radix::Dec,
                };
                w.command(Command::Radix(radix));
                if matches!(button, "Deg" | "Degrees") {
                    w.command(Command::Angle(Angle::Radians));
                }
                // Each option is chosen from another one (2000 starts in Qword, 98 in Dword).
                if matches!(button, "Dword" | "Qword") {
                    w.command(Command::Word(Word::Byte));
                }
                match how {
                    Sent::Char(ch) => {
                        w.typed(ch);
                    }
                    Sent::Key(k, mods) => {
                        w.key(k, mods);
                    }
                }
                let what = format!("{era:?} {button} = {key}");
                let e = &w.engine;
                match button {
                    "Hex" => assert_eq!(e.radix(), Radix::Hex, "{what}"),
                    "Dec" => assert_eq!(e.radix(), Radix::Dec, "{what}"),
                    "Oct" => assert_eq!(e.radix(), Radix::Oct, "{what}"),
                    "Bin" => assert_eq!(e.radix(), Radix::Bin, "{what}"),
                    "Deg" | "Degrees" => assert_eq!(e.angle(), Angle::Degrees, "{what}"),
                    "Rad" | "Radians" => assert_eq!(e.angle(), Angle::Radians, "{what}"),
                    "Grad" | "Gradients" | "Grads" => assert_eq!(e.angle(), Angle::Grads, "{what}"),
                    "Qword" => assert_eq!(e.word(), Word::Qword, "{what}"),
                    "Dword" => assert_eq!(e.word(), Word::Dword, "{what}"),
                    "Word" => assert_eq!(e.word(), Word::Word, "{what}"),
                    "Byte" => assert_eq!(e.word(), Word::Byte, "{what}"),
                    "Inv" => assert!(e.inv_ticked(), "{what}"),
                    "Hyp" => assert!(e.hyp_ticked(), "{what}"),
                    _ => {
                        let caption = match (button, era) {
                            ("0-9", _) => ["0", "1", "2", "3", "4", "5", "6", "7", "8", "9"][n],
                            ("A-F", _) => ["A", "B", "C", "D", "E", "F"][n],
                            ("Back", _) => "Backspace",
                            ("PI", _) => "pi",
                            _ => button,
                        };
                        assert_eq!(w.flashing(), Some(caption), "{what}");
                    }
                }
            }
        }
    }
}

/// Windows 98's book retained the Windows 95 labels for several renamed controls.
#[test]
fn the_keyboard_lists_name_every_button() {
    for era in ERAS {
        let listed: BTreeSet<&str> = keyboard_list(era).iter().map(|&(button, _)| button).collect();
        let mut w = CalculatorWindow::new(era);
        let mut captions: BTreeSet<&str> = w.captions().into_iter().collect();
        w.command(Command::Scientific);
        captions.extend(w.captions());
        captions.extend(w.option_captions());
        // The 2000 word sizes show in Hex; the angles in Dec (both are in the list).
        w.command(Command::Radix(Radix::Hex));
        captions.extend(w.option_captions());
        for caption in captions {
            let caption = match (caption, era) {
                (c, _) if c.len() == 1 && c.chars().all(|ch| ch.is_ascii_digit()) => "0-9",
                (c, _) if c.len() == 1 && ('A'..='F').contains(&c.chars().next().unwrap()) && c != "C" => "A-F",
                (c, _) => c,
            };
            assert!(listed.contains(caption), "{era:?}: {caption} is in the list");
        }
        // C is both the Clear button and a hexadecimal digit.
        assert!(listed.contains("A-F") && listed.contains("C"));
    }
}

#[test]
fn the_pasted_sequences_do_what_the_books_say() {
    use crate::calculator::engine::paste_keys_in;
    assert_eq!(
        paste_keys_in(":c:m:p:q:r", false),
        [CalcKey::MemoryClear, CalcKey::MemoryStore, CalcKey::MemoryAdd, CalcKey::Clear, CalcKey::MemoryRecall]
    );
    assert_eq!(paste_keys_in(":e\\", true), [CalcKey::Exp, CalcKey::Dat]);
    // 2000's Notepad example includes a space between the number and the command.
    for era in ERAS {
        let mut w = CalculatorWindow::new(era);
        w.paste_text("123 :m");
        w.paste_text(":q:r");
        assert_eq!(w.engine.display().trim_end_matches([' ', '.']), "123", "{era:?}");
    }
}

fn shown(w: &CalculatorWindow) -> String {
    w.engine.display().trim().trim_end_matches('.').to_string()
}

#[test]
fn the_calculator_handles_percent_overflow_and_digit_grouping() {
    for era in ERAS {
        // 50 + 25 % shows 12.5, and = gives 62.5.
        let mut w = CalculatorWindow::new(era);
        w.paste_text("50+25%");
        assert_eq!(shown(&w), "12.5", "{era:?} percent");
        w.paste_text("=");
        assert_eq!(shown(&w), "62.5", "{era:?} percent result");
    }
    // 2000's large numbers: FFFF * 2 in Hex with Word shows FFFE.
    let mut w = CalculatorWindow::new(Era::Win2000);
    w.command(Command::Scientific);
    w.command(Command::Radix(Radix::Hex));
    w.command(Command::Word(Word::Word));
    w.paste_text("FFFF*2=");
    assert_eq!(shown(&w), "FFFE");
    // 2000's digit grouping: commas in decimal, a space every four hexadecimal digits.
    let mut w = CalculatorWindow::new(Era::Win2000);
    w.command(Command::DigitGrouping);
    w.paste_text("1234567");
    assert_eq!(shown(&w), "1,234,567");
    w.command(Command::Scientific);
    w.command(Command::Radix(Radix::Hex));
    w.paste_text("12345");
    assert_eq!(shown(&w), "1 2345");
}
