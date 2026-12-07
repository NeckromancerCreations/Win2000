//! Calculator Help as printed in each edition's book: CALC.HLP on Windows 95 and calc.chm on
//! Windows 98 and 2000. Contents and index entries point into that same edition's topics.
use crate::help::{Catalog, Entry, EntryIcon, Keyword, Paragraph, Style, Topic};
use crate::theme::Era;
use Style::{Body, Bullet, Note, Related, Step, Subhead, Table, Title};

/// A button label and its equivalent key, spelled as printed in the book.
pub type KeyRow = (&'static str, &'static str);



#[rustfmt::skip]
const KEYS_2000: &[KeyRow] = &[
    ("%", "%"), ("(", "("), (")", ")"), ("*", "*"), ("+", "+"), ("+/-", "F9"), ("-", "-"), (".", ". or ,"),
    ("/", "/"), ("0-9", "0-9"), ("1/x", "r"), ("=", "ENTER"), ("A-F", "A-F"), ("And", "&"), ("Ave", "CTRL+A"),
    ("Backspace", "BACKSPACE"), ("Bin", "F8"), ("Byte", "F4"), ("C", "ESC"), ("CE", "DEL"), ("cos", "o"),
    ("Dat", "INS"), ("Dec", "F6"), ("Degrees", "F2"), ("dms", "m"), ("Dword", "F2"), ("Exp", "x"), ("F-E", "v"),
    ("Grads", "F4"), ("Hex", "F5"), ("Hyp", "h"), ("Int", ";"), ("Inv", "i"), ("ln", "n"), ("log", "l"), ("Lsh", "<"),
    ("M+", "CTRL+P"), ("MC", "CTRL+L"), ("Mod", "%"), ("MR", "CTRL+R"), ("MS", "CTRL+M"), ("n!", "!"), ("Not", "~"),
    ("Oct", "F7"), ("Or", "|(pipe)"), ("pi", "p"), ("Qword", "F12"), ("Radians", "F3"), ("s", "CTRL+D"), ("sin", "s"),
    ("sqrt", "@"), ("Sta", "CTRL+S"), ("Sum", "CTRL+T"), ("tan", "t"), ("Word", "F3"), ("Xor", "^"), ("x^2", "@"),
    ("x^3", "#"), ("x^y", "y"),
];

/// The keyboard list of `era`'s book.
pub fn keyboard_list(era: Era) -> &'static [KeyRow] {
    match era {
        Era::Win2000 => KEYS_2000,
    }
}

/// The printed lists read down the columns. Both WinHelp and HTML Help show the entries by row.
fn keyboard_table(era: Era) -> String {
    let keys = keyboard_list(era);
    let columns = 2;
    let height = keys.len().div_ceil(columns);
    let heading = match era {
        Era::Win2000 => "Button\tKey",
    };
    let mut rows = vec![vec![heading; columns].join("\t")];
    let separator = "\t";
    for i in 0..height {
        let row = keys
            .iter()
            .skip(i)
            .step_by(height)
            .map(|(button, key)| format!("{button}{separator}{key}"))
            .collect::<Vec<_>>();
        rows.push(row.join("\t"));
    }
    rows.join("\n")
}

fn page(label: &str, depth: usize, topic: usize, icon: EntryIcon) -> Entry {
    Entry { label: label.into(), depth, topic: Some(topic), icon }
}

fn book(label: &str, depth: usize) -> Entry {
    Entry { label: label.into(), depth, topic: None, icon: EntryIcon::Book }
}

/// Every keyword with each topic it opens, in the original's order of topics.
fn keywords(rows: &[(&str, &[usize])]) -> Vec<Keyword> {
    rows.iter()
        .flat_map(|&(label, topics)| topics.iter().map(move |&topic| Keyword { label: label.into(), topic }))
        .collect()
}

pub fn catalog(era: Era) -> Catalog {
    match era {
        Era::Win2000 => windows_2000(),
    }
}



/// calc.chm of Windows 2000: the overview and its eleven topics under one book, each with the
/// original's Related Topics inside this book.
fn windows_2000() -> Catalog {
    const OVERVIEW: usize = 0;
    const SIMPLE: usize = 1;
    const SCI: usize = 2;
    const STATS: usize = 3;
    const TRANSFER: usize = 4;
    const MEMORY: usize = 5;
    const GROUPING: usize = 6;
    const CONVERT: usize = 7;
    const KEYLIST: usize = 8;
    const SEQ: usize = 9;
    const PRECISION: usize = 10;
    const OVERFLOW: usize = 11;
    let keys = keyboard_table(Era::Win2000);
    let mut topics = vec![
        Topic::from_paragraphs(
            "Calculator overview",
            &[
                (Title, "Calculator overview"),
                (
                    Body,
                    "You can use Calculator to perform any of the standard operations for which you would normally use a handheld calculator. Calculator performs basic arithmetic, such as addition and subtraction, as well as functions found on a scientific calculator, such as logarithms and factorials.",
                ),
            ],
        ),
        Topic::from_paragraphs(
            "Perform a simple calculation",
            &[
                (Subhead, "To perform a simple calculation"),
                (Step(1), "Type the first number in the calculation."),
                (Step(2), "Click + to add, - to subtract, * to multiply, or / to divide."),
                (Step(3), "Type the next number in the calculation."),
                (Step(4), "Type any remaining operators and numbers."),
                (Step(5), "Click =."),
                (Note, "Note"),
                (Bullet, "You can also use your numeric keypad to type numbers and operators by pressing NUM LOCK."),
            ],
        ),
        Topic::from_paragraphs(
            "Perform a scientific calculation",
            &[
                (Subhead, "To perform a scientific calculation"),
                (Step(1), "On the View menu, click Scientific."),
                (Step(2), "Click a number system."),
                (Step(3), "Click the display size you want to use, and then continue with your calculation."),
                (Note, "Note"),
                (Bullet, "You can also use your numeric keypad to type numbers and operators by pressing NUM LOCK."),
            ],
        ),
        Topic::from_paragraphs(
            "Perform a statistical calculation",
            &[
                (Subhead, "To perform a statistical calculation"),
                (Step(1), "On the View menu, click Scientific."),
                (Step(2), "Type your first piece of data, and then click Sta to open the Statistics Box."),
                (Step(3), "Click RET to return to Calculator, and then click Dat to save the value."),
                (Step(4), "Type the rest of the data, clicking Dat after each entry."),
                (Step(5), "Click Ave, Sum, or s."),
                (Note, "Notes"),
                (Bullet, "You can also use your numeric keypad to type numbers and operators by pressing NUM LOCK."),
                (
                    Bullet,
                    "Ave calculates the mean of the values saved in the Statistics Box, Sum calculates the sum of the values, and s calculates the standard deviation.",
                ),
                (Bullet, "After you have entered all of your data, you can see the list by clicking Sta."),
                (
                    Bullet,
                    "The Statistics Box tracks the number of values that you have saved at the bottom of the dialog box. You can delete a specific value from the list by clicking CD, or you can delete all of the values by clicking CAD. Clicking Load changes the number in the Calculator display area to the number selected in the Statistics Box.",
                ),
            ],
        ),
        Topic::from_paragraphs(
            "Transfer numbers between Standard and Scientific view",
            &[
                (Subhead, "To transfer numbers between Standard and Scientific view"),
                (Step(1), "Click MS to store the displayed number."),
                (Step(2), "On the View menu, click the desired view."),
                (Step(3), "Click MR to recall the stored number."),
                (Note, "Notes"),
                (
                    Bullet,
                    "Calculator clears the display when switching between the Standard and Scientific views. Steps 1-3 above allow numbers to be transferred between views.",
                ),
                (
                    Bullet,
                    "A number typed in hexadecimal, octal, or binary format will be converted to decimal format when transferring from Scientific to Standard view.",
                ),
            ],
        ),
        Topic::from_paragraphs(
            "Work with numbers stored in memory",
            &[
                (Subhead, "To work with numbers stored in memory"),
                (Bullet, "To store the displayed number, click MS."),
                (Bullet, "To recall a stored number, click MR."),
                (Bullet, "To clear the memory, click MC."),
                (
                    Bullet,
                    "To add the displayed number to the number already in memory, click M+. To see the new number, click MR.",
                ),
                (Note, "Note"),
                (
                    Bullet,
                    "When you store a number, an M appears in the box above the memory options. If you store another number, it replaces the one currently in memory.",
                ),
            ],
        ),
        Topic::from_paragraphs(
            "Use digit grouping",
            &[
                (Subhead, "To use digit grouping"),
                (Bullet, "On the View menu, click Digit grouping."),
                (Note, "Notes"),
                (Bullet, "You can use digit grouping to view numbers as logically grouped."),
                (Bullet, "Calculator uses commas to group decimal numbers, and spaces to group hexadecimal numbers."),
            ],
        ),
        Topic::from_paragraphs(
            "Convert a value to another number system",
            &[
                (Subhead, "To convert a value to another number system"),
                (Step(1), "On the View menu, click Scientific."),
                (Step(2), "Type the number you want to convert."),
                (Step(3), "Click the number system you want to convert to."),
                (Step(4), "Click the display size you want to use."),
                (Note, "Notes"),
                (
                    Bullet,
                    "When you convert a decimal number that contains decimal places to another number system, the number is shortened to an integer.",
                ),
                (
                    Bullet,
                    "Numbers converted to decimal from hexadecimal, octal, or binary appear as positive integers.",
                ),
            ],
        ),
        Topic::from_paragraphs(
            "Using keyboard equivalents of Calculator buttons",
            &[
                (Title, "Using keyboard equivalents of Calculator buttons"),
                (
                    Body,
                    "The following is an alphabetical list of Calculator buttons and their keyboard equivalents. You can print this list by clicking the Options menu, and then clicking Print. When using Calculator, you can see any Calculator button's keyboard equivalent by right-clicking the button, and then clicking What's This?.",
                ),
                (Table { header: true }, &keys),
            ],
        ),
        Topic::from_paragraphs(
            "Using key sequences as functions",
            &[
                (Title, "Using key sequences as functions"),
                (
                    Body,
                    "The following key sequences are interpreted as functions when you paste data into Calculator. For example, open Notepad and type the following:",
                ),
                (Body, "123 :m"),
                (
                    Body,
                    "Copy 123 :m from Notepad and paste it into Calculator. The number 123 is displayed and is also stored in Calculator's memory.",
                ),
                (
                    Table { header: false },
                    concat!(
                        ":c\tClears memory.\n",
                        ":e\tEnables you to type scientific notation numbers in decimal form.\n",
                        ":m\tStores the displayed number in memory.\n",
                        ":p\tAdds the displayed number to the number in memory.\n",
                        ":q\tClears the current calculation.\n",
                        ":r\tDisplays the number stored in memory.\n",
                        "\\\tFunctions the same as Dat. Click Sta before using this key.",
                    ),
                ),
                (Note, "Note"),
                (
                    Bullet,
                    "To open an accessory, click Start, point to Programs, point to Accessories, and then click the appropriate icon.",
                ),
            ],
        ),
        Topic::from_paragraphs(
            "Understanding extended precision",
            &[
                (Title, "Understanding extended precision"),
                (
                    Body,
                    "Extended Precision, a feature of Calculator, means that all operations are accurate to at least 32 digits. Calculator also stores rational numbers as fractions to retain accuracy. For example, 1/3 is stored as 1/3, rather than .333. However, errors accumulate during repeated operations on irrational numbers. For example, Calculator will truncate pi to 32 digits, so repeated operations on pi will lose accuracy as the number of operations increases.",
                ),
            ],
        ),
        Topic::from_paragraphs(
            "Performing calculations with large numbers",
            &[
                (Title, "Performing calculations with large numbers"),
                (
                    Body,
                    "In the hexadecimal, binary, and octal number systems, Calculator displays only the lower digits of an answer when the result has more digits than your display size allows. This behavior mimics the way calculations work in computers.",
                ),
                (
                    Body,
                    "For the hexadecimal number system, QWORD results can contain up to 16 digits, DWORD results can contain up to eight digits; Word results can contain up to four digits; and Byte results can contain up to two digits.",
                ),
                (
                    Body,
                    "For example, using the hexadecimal number system displayed as Word, the largest result you can generate is FFFF (equal to 65535 in decimal). If you double that number (FFFFx2), the answer is 1FFFE. This contains five digits, so Calculator will display only the lower four digits of the answer: FFFE.",
                ),
            ],
        ),
    ];
    for (t, links) in topics.iter_mut().zip([
        vec![SIMPLE, SCI],
        vec![GROUPING, SCI, STATS],
        vec![GROUPING, SIMPLE, STATS],
        vec![GROUPING, SCI, SIMPLE],
        vec![MEMORY, SIMPLE, SCI, OVERFLOW],
        vec![KEYLIST, SEQ, TRANSFER],
        vec![SIMPLE, SCI, STATS],
        vec![OVERFLOW, GROUPING],
        vec![MEMORY, OVERFLOW, SIMPLE, SCI, STATS],
        vec![KEYLIST, MEMORY, SIMPLE, SCI, STATS],
        vec![OVERFLOW, SIMPLE, STATS, SCI],
        vec![PRECISION, CONVERT, KEYLIST],
    ]) {
        t.paragraphs.push(Paragraph { style: Related(links), text: "Related Topics".into() });
    }
    #[rustfmt::skip]
    let index = keywords(&[
        ("- (subtraction operator)", &[SIMPLE]), ("* (multiplication operator)", &[SIMPLE]),
        ("/ (division operator)", &[SIMPLE]), ("\\ (backslash)", &[SEQ]), ("+ (addition operator)", &[SIMPLE]),
        ("about Calculator", &[OVERVIEW]), ("accuracy of Calculator", &[PRECISION]), ("adding", &[SIMPLE, SEQ, MEMORY]),
        ("asterisk (multiplication operator)", &[SIMPLE]), ("averages", &[STATS]), ("backslash", &[SEQ]),
        ("binary calculations", &[CONVERT, SCI, OVERFLOW]), ("buttons", &[SEQ, KEYLIST]),
        ("Byte results", &[CONVERT, OVERFLOW]),
        ("calculations, converting to another number system", &[CONVERT]),
        ("calculations, extended precision", &[PRECISION]), ("calculations, large-number", &[OVERFLOW]),
        ("calculations, scientific", &[SCI]), ("calculations, simple", &[SIMPLE]),
        ("calculations, statistical", &[STATS]), ("calculations, stored numbers", &[MEMORY]),
        ("clearing current calculation", &[SEQ]), ("clearing memory", &[SEQ, MEMORY]),
        ("converting values", &[CONVERT, TRANSFER]), ("copying data", &[SEQ]),
        ("decimal calculations", &[CONVERT, OVERFLOW, SEQ, GROUPING]), ("degrees", &[CONVERT]),
        ("digit grouping", &[GROUPING]), ("display size", &[OVERFLOW]), ("displayed results", &[OVERFLOW]),
        ("displaying numbers stored in memory", &[SEQ, MEMORY]), ("dividing", &[SIMPLE]),
        ("Dword results", &[CONVERT, OVERFLOW]), ("entering numbers", &[SIMPLE]), ("equals sign", &[SIMPLE]),
        ("equivalents, keyboard", &[SEQ, KEYLIST]), ("extended precision", &[PRECISION]), ("functions", &[SEQ]),
        ("gradients", &[CONVERT]), ("grouping numbers", &[GROUPING]),
        ("hexadecimal calculations", &[CONVERT, SCI, OVERFLOW, SEQ, GROUPING]), ("irrational numbers", &[PRECISION]),
        ("keyboard equivalents", &[SEQ, KEYLIST]), ("keyboard sequences", &[SEQ]), ("keypad", &[SCI, SIMPLE, STATS]),
        ("large-number calculations", &[OVERFLOW]), ("means", &[STATS]), ("memory, common tasks", &[MEMORY]),
        ("memory, key sequences", &[SEQ]), ("minus sign", &[SIMPLE]), ("multiplying", &[SIMPLE]),
        ("NUM LOCK key", &[SCI, SIMPLE, STATS]), ("number systems", &[OVERFLOW, CONVERT, SCI, TRANSFER]),
        ("numeric keypad", &[SCI, SIMPLE, STATS]), ("octal calculations", &[CONVERT, SCI, OVERFLOW, TRANSFER]),
        ("operators", &[SCI, SIMPLE, STATS]), ("overflow", &[OVERFLOW]), ("overview", &[OVERVIEW]),
        ("pasting data", &[SEQ]), ("pi", &[PRECISION]), ("plus sign", &[SIMPLE]), ("precision", &[PRECISION]),
        ("printing a list of button-to-keyboard equivalents", &[KEYLIST]), ("Qword results", &[OVERFLOW]),
        ("radians", &[CONVERT]), ("rational numbers", &[PRECISION]),
        ("recalling numbers from memory", &[TRANSFER, SEQ, MEMORY]),
        ("scientific calculations", &[CONVERT, SCI, STATS, TRANSFER, SEQ]), ("scientific notation", &[SCI]),
        ("separators in digit grouping", &[GROUPING]), ("sequences, keyboard", &[SEQ, KEYLIST]),
        ("simple calculations", &[SIMPLE]), ("slash (division operator)", &[SIMPLE]),
        ("standard deviation", &[STATS]), ("standard view", &[TRANSFER]), ("statistical calculations", &[STATS, SEQ]),
        ("storing numbers in memory", &[TRANSFER, SEQ, MEMORY]), ("subtracting", &[SIMPLE]), ("sum", &[STATS]),
        ("systems, number", &[CONVERT, SCI, OVERFLOW]),
        ("transferring numbers between Standard and Scientific views", &[TRANSFER]), ("truncations", &[PRECISION]),
        ("viewing button-to-keyboard equivalents", &[KEYLIST]), ("views, transferring between", &[TRANSFER]),
        ("Word results", &[CONVERT, OVERFLOW]),
    ]);
    Catalog {
        title: "Calculator".into(),
        home: OVERVIEW,
        topics,
        contents: vec![
            book("Calculator", 0),
            page("Calculator overview", 1, OVERVIEW, EntryIcon::Overview),
            page("Perform a simple calculation ", 1, SIMPLE, EntryIcon::Page),
            page("Perform a scientific calculation ", 1, SCI, EntryIcon::Page),
            page("Perform a statistical calculation ", 1, STATS, EntryIcon::Page),
            page("Transfer numbers between Standard and Scientific view", 1, TRANSFER, EntryIcon::Page),
            page("Work with numbers stored in memory", 1, MEMORY, EntryIcon::Page),
            page("Use digit grouping", 1, GROUPING, EntryIcon::Page),
            page("Convert a value to another number system", 1, CONVERT, EntryIcon::Page),
            page("Using keyboard equivalents of Calculator buttons", 1, KEYLIST, EntryIcon::Overview),
            page("Using key sequences as functions", 1, SEQ, EntryIcon::Overview),
            page("Understanding extended precision", 1, PRECISION, EntryIcon::Overview),
            page("Performing calculations with large numbers", 1, OVERFLOW, EntryIcon::Overview),
        ],
        index,
    }
}

#[cfg(test)]
mod tests;
