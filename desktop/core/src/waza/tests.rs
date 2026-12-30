use super::*;

const BODY: &str = "0123456789abcdefghij";
fn item(id: &str, body: &str) -> Prompt {
    Prompt {
        id: id.into(),
        version: 1,
        body: body.into(),
        effect: Some(Effect {
            id: "fx".into(),
            version: 1,
            sha256: "a".repeat(64),
        }),
    }
}
fn library() -> Library {
    let mut lib = Library::default();
    lib.replace("w", vec![item("a", BODY), item("b", "短文")]);
    lib
}
fn copy(lib: &mut Library, now: Instant) {
    assert!(lib.copied("w", Some(("a", 1)), Some("s".into()), now));
}
fn hit(lib: &mut Library, text: &str, now: Instant) -> Option<Hit> {
    match lib.resolve("w", "s", text, true, now) {
        Resolution::Matched(hit) => Some(hit),
        Resolution::Skip => None,
        Resolution::TimedOut => panic!("unexpected timeout"),
    }
}

#[test]
fn edit_boundary_and_append() {
    let mut lib = library();
    let now = Instant::now();
    for (prefix, edits) in [
        (BODY, 0),
        ("XXXX456789abcdefghij", 4),
        ("0123456789abcdef", 4),
        ("01234abcd56789abcdefghij", 4),
    ] {
        copy(&mut lib, now);
        let text = format!("{prefix}{}", "补".repeat(40000));
        assert_eq!(hit(&mut lib, &text, now).unwrap().edits, edits);
        assert!(hit(&mut lib, &text, now).is_none());
    }
    copy(&mut lib, now);
    for msg in [
        "XXXXX56789abcdefghij",
        "0123456789abcde",
        "title",
        "abcde",
        "引用一段：0123456789abcdefghij",
    ] {
        assert!(hit(&mut lib, msg, now).is_none());
    }
    assert!(matches!(
        lib.resolve("w", "s", &format!("{BODY}more"), false, now),
        Resolution::Skip
    ));
    assert_eq!(
        hit(&mut lib, &format!("{BODY}\r\n {}", "x".repeat(50000)), now)
            .unwrap()
            .edits,
        0
    );
}

#[test]
fn normalized_exact_unique_longest_and_conflicts() {
    let now = Instant::now();
    let mut lib = library();
    lib.replace(
        "w",
        vec![item("a", "é"), item("b", "é\n  X!"), item("c", "é")],
    );
    for msg in ["é", "é\n  x!", "é\n X!", "é\n  X", "éx"] {
        assert!(hit(&mut lib, msg, now).is_none())
    }
    assert_eq!(
        hit(&mut lib, "e\u{301}\r\n  X!\rplan", now).unwrap().id,
        "b"
    );
    copy(&mut lib, now);
    assert!(hit(&mut lib, "é\n  X!", now).is_none());
    assert!(hit(&mut lib, "éx", now).is_none());
    assert_eq!(hit(&mut lib, "é", now).unwrap().id, "a");
    lib.replace(
        "w",
        vec![item("a", BODY), item("b", "X123456789abcdefghij")],
    );
    copy(&mut lib, now);
    assert!(hit(&mut lib, "X123456789abcdefghij", now).is_none());
}

#[test]
fn snapshot_expiry_session_and_revocation() {
    let now = Instant::now();
    let mut lib = library();
    let edit = "x123456789abcdefghij";
    copy(&mut lib, now);
    assert!(matches!(
        lib.resolve("w", "other", BODY, true, now),
        Resolution::Skip
    ));
    assert!(matches!(
        lib.resolve("x", "s", BODY, true, now),
        Resolution::Skip
    ));
    let mut revised = item("a", "another");
    revised.version = 2;
    lib.replace("w", vec![revised]);
    assert_eq!(hit(&mut lib, edit, now).unwrap().version, 1);
    lib = library();
    copy(&mut lib, now);
    assert!(hit(&mut lib, edit, now + TTL).is_none());
    assert!(hit(&mut lib, BODY, now + TTL).is_some());
    for op in 0..6 {
        lib = library();
        let mut unbound = item("b", "child");
        unbound.effect = None;
        lib.replace("w", vec![item("a", BODY), unbound]);
        copy(&mut lib, now);
        match op {
            0 => assert!(lib.copied("w", None, None, now)),
            1 => assert!(lib.copied("w", Some(("b", 1)), None, now)),
            2 => lib.clear(),
            3 => {
                lib.replace("other", vec![item("a", BODY)]);
            }
            4 => {
                lib.replace("w", vec![]);
            }
            _ => {
                let mut p = item("a", BODY);
                p.effect = None;
                lib.replace("w", vec![p]);
            }
        }
        assert!(hit(&mut lib, BODY, now).is_none());
        assert!(hit(&mut lib, edit, now).is_none());
    }
}

#[test]
fn unicode_threshold_and_short_protection() {
    let now = Instant::now();
    let mut lib = library();
    for n in [19, 20, 21, 54] {
        lib.replace("w", vec![item("a", &"🦀".repeat(n))]);
        copy(&mut lib, now);
        for d in [n / 5 + 1, n / 5] {
            let text = format!("{}{}", "测".repeat(d), "🦀".repeat(n - d));
            assert_eq!(hit(&mut lib, &text, now).is_some(), n >= 20 && 5 * d <= n);
        }
    }
}

#[test]
fn maximum_size_and_deadline() {
    let now = Instant::now();
    let mut lib = library();
    let body = "界".repeat(32000);
    lib.replace("w", vec![item("a", &body)]);
    copy(&mut lib, now);
    let text = format!("x{}{}", "界".repeat(31999), "附".repeat(100000));
    let start = Instant::now();
    assert_eq!(hit(&mut lib, &text, now).unwrap().edits, 1);
    eprintln!("32k one edit + 100k append: {:?}", start.elapsed());
    let a = vec!['a'; 32000];
    let b = vec!['b'; 32000];
    assert!(distance(&a, &b, Duration::ZERO).is_err());
    let start = Instant::now();
    assert!(!matches!(distance(&a, &b, BUDGET), Ok(Some(_))));
    eprintln!("32k unrelated: {:?}", start.elapsed());
    assert!(hit(&mut lib, &body, now).is_some());
}

#[test]
fn wavefront_agrees_with_full_dp() {
    let mut seed = 17u32;
    let mut random = || {
        seed = seed.wrapping_mul(1664525).wrapping_add(1013904223);
        (seed >> 16) as usize
    };
    for _ in 0..2000 {
        let n = 20 + random() % 25;
        let a: Vec<char> = (0..n)
            .map(|_| if random() % 2 == 0 { 'a' } else { 'b' })
            .collect();
        let mut b = a.clone();
        for _ in 0..random() % 15 {
            let i = random() % b.len();
            match random() % 3 {
                0 => b.insert(i, 'x'),
                1 => {
                    b.remove(i);
                }
                _ => b[i] = 'a',
            }
        }
        let mut row: Vec<_> = (0..=b.len()).collect();
        for (i, c) in a.iter().enumerate() {
            let mut diag = row[0];
            row[0] = i + 1;
            for (j, m) in b.iter().enumerate() {
                let v = (row[j].min(row[j + 1]) + 1).min(diag + usize::from(c != m));
                diag = std::mem::replace(&mut row[j + 1], v);
            }
        }
        let want = row.iter().copied().min().filter(|d| *d <= n / 5);
        assert_eq!(
            distance(&a, &b, Duration::from_secs(1)),
            Ok(want),
            "{a:?} {b:?}"
        );
    }
}

#[test]
fn latest_copy_replaces_source_and_disable_retains_exact() {
    let now = Instant::now();
    let mut lib = library();
    copy(&mut lib, now);
    assert!(lib.copied("w", Some(("b", 1)), None, now));
    assert!(hit(&mut lib, BODY, now).is_none());
    assert!(hit(&mut lib, "短文续写", now).is_none());
    assert!(matches!(
        lib.resolve("w", "s", "短文\n说明", false, now),
        Resolution::Matched(_)
    ));
    copy(&mut lib, now);
    assert!(matches!(
        lib.resolve("w", "s", "x123456789abcdefghij", false, now),
        Resolution::Skip
    ));
    assert!(matches!(
        lib.resolve("w", "s", BODY, false, now),
        Resolution::Matched(_)
    ));
}
