use std::{
    path::PathBuf,
    str::FromStr,
    sync::atomic::{self, AtomicBool},
};

use pareg::{ArgError, FromArg, FromArgs, Pareg, check, parsef, parsef_part};

#[test]
pub fn test_from_arg() {
    #[derive(PartialEq, Eq, Debug, FromArg)]
    enum Answer {
        #[arg("yes")]
        Always,
        #[arg("no")]
        Never,
        Auto,
    }

    assert_eq!(Answer::from_arg("always").unwrap(), Answer::Always);
    assert_eq!(Answer::from_arg("Always").unwrap(), Answer::Always);
    assert_eq!(Answer::from_arg("ALWAYS").unwrap(), Answer::Always);
    assert_eq!(Answer::from_arg("ALwAyS").unwrap(), Answer::Always);
    assert_eq!(Answer::from_arg("yes").unwrap(), Answer::Always);
    assert_eq!(Answer::from_arg("Yes").unwrap(), Answer::Always);
    assert_eq!(Answer::from_arg("YES").unwrap(), Answer::Always);
    assert_eq!(Answer::from_arg("YeS").unwrap(), Answer::Always);
    assert_eq!(Answer::from_arg("never").unwrap(), Answer::Never);
    assert_eq!(Answer::from_arg("no").unwrap(), Answer::Never);
    assert_eq!(Answer::from_arg("auto").unwrap(), Answer::Auto);
}

#[test]
pub fn test_from_parser() {
    #[derive(PartialEq, Eq, Debug, FromArg)]
    enum Value {
        #[arg(parser = |a| pareg::split_arg(a, ","), default)]
        Path(Vec<String>),
        #[arg(parser = |a| pareg::split_arg(a, ","))]
        List(Vec<usize>),
    }

    assert_eq!(
        Value::from_arg("path=a,b").unwrap(),
        Value::Path(vec!["a".to_string(), "b".to_string()])
    );
    assert_eq!(
        Value::from_arg("list=1,2,3").unwrap(),
        Value::List(vec![1, 2, 3])
    );
}

#[test]
pub fn test_parsef() {
    #[derive(Debug, Default, PartialEq)]
    struct Address {
        adr: (u8, u8, u8, u8),
        mask: u8,
    }

    impl FromStr for Address {
        type Err = ArgError;

        fn from_str(s: &str) -> Result<Self, Self::Err> {
            let mut res = Self::default();
            parsef!(
                &mut s.into(),
                "{}.{}.{}.{}/{}",
                &mut res.adr.0,
                &mut res.adr.1,
                &mut res.adr.2,
                &mut res.adr.3,
                &mut check::InRange(&mut res.mask, 0..33),
            )?;

            Ok(res)
        }
    }

    assert_eq!(
        Address::from_str("127.5.20.1/24").unwrap(),
        Address {
            adr: (127, 5, 20, 1),
            mask: 24
        }
    );

    let mut adr = Address::default();
    let res = parsef_part!(
        &mut "127.5.20.1/24some other stuff".into(),
        "{}.{}.{}.{}/{}",
        &mut adr.adr.0,
        &mut adr.adr.1,
        &mut adr.adr.2,
        &mut adr.adr.3,
        &mut check::InRange(&mut adr.mask, 0..33),
    );
    assert!(res.is_ok());

    assert_eq!(
        adr,
        Address {
            adr: (127, 5, 20, 1),
            mask: 24
        }
    );

    let mut a = (0., 0., 0.);
    let res = parsef!(
        &mut "3.1415/1.5E3/-.2".into(),
        "{}/{}/{}",
        &mut a.0,
        &mut a.1,
        &mut a.2,
    );

    assert!(res.is_ok());
    assert_eq!(a.0, 3.1415);
    assert_eq!(a.1, 1.5E3);
    assert_eq!(a.2, -0.2);
}

#[test]
pub fn test_format() {
    let mut num: u32 = 0;
    let res = parsef!(&mut "fea".into(), "{num:X}");

    assert!(res.is_ok());
    assert_eq!(num, 0xfea);

    let res = parsef_part!(&mut "123".into(), "{num:2}");

    assert!(res.is_ok());
    assert_eq!(num, 12);

    let res = parsef!(&mut " 123".into(), "{num}");
    assert!(res.is_err());

    let res = parsef!(&mut " 123".into(), "{num:>}");

    assert!(res.is_ok());
    assert_eq!(num, 123);

    let mut s = String::new();
    let res = parsef!(&mut "  ab    ".into(), "{s:^2..4}");

    assert!(res.is_ok());
    assert_eq!(s, "ab");

    let res = parsef!(&mut "  ab c  ".into(), "{s:^2..4}");

    assert!(res.is_ok());
    assert_eq!(s, "ab c");

    let res = parsef!(&mut "  ab    ".into(), "{s:^4}");

    assert!(res.is_ok());
    assert_eq!(s, "ab  ");

    let res = parsef!(&mut "  ab    ".into(), "{s:^3..4}");

    assert!(res.is_ok());
    assert_eq!(s, "ab ");
}

#[test]
pub fn test_from_args() {
    static HELPED: AtomicBool = AtomicBool::new(false);

    #[derive(FromArgs)]
    #[from_args(match start {
        "-h" | "-?" | "--help" => HELPED.store(true, atomic::Ordering::Relaxed)
    })]
    #[from_args(positional_guard)]
    struct Args {
        #[from_args("-o", "--output", default = "output.png".into())]
        output: PathBuf,
        #[from_args("-v", "--verbose", flag, default)]
        verbose: bool,
        #[from_args("-i", "--input1", positional)]
        input1: PathBuf,
        #[from_args("-i", "--input2", positional)]
        input2: PathBuf,
    }

    let mut args =
        Pareg::new(vec!["-o", "test.png", "-i", "img.png", "img2.png"]);
    let parsed: Args = args.next_sub().unwrap();

    assert_eq!(parsed.output, PathBuf::from("test.png"));
    assert_eq!(parsed.input1, PathBuf::from("img.png"));
    assert_eq!(parsed.input2, PathBuf::from("img2.png"));
    assert_eq!(parsed.verbose, false);
    assert!(!HELPED.load(atomic::Ordering::Relaxed));

    let mut args = Pareg::new(vec!["-v", "img2.png", "img3.png"]);
    let parsed: Args = args.next_sub().unwrap();

    assert_eq!(parsed.output, PathBuf::from("output.png"));
    assert_eq!(parsed.input1, PathBuf::from("img2.png"));
    assert_eq!(parsed.input2, PathBuf::from("img3.png"));
    assert_eq!(parsed.verbose, true);
    assert!(!HELPED.load(atomic::Ordering::Relaxed));

    let mut args = Pareg::new(vec!["--input2", "img2.png", "img1.png"]);
    let parsed: Args = args.next_sub().unwrap();

    assert_eq!(parsed.output, PathBuf::from("output.png"));
    assert_eq!(parsed.input1, PathBuf::from("img1.png"));
    assert_eq!(parsed.input2, PathBuf::from("img2.png"));
    assert_eq!(parsed.verbose, false);
    assert!(!HELPED.load(atomic::Ordering::Relaxed));

    let mut args = Pareg::new(vec!["--input2", "img2.png", "-i", "img1.png"]);
    let parsed: Args = args.next_sub().unwrap();

    assert_eq!(parsed.output, PathBuf::from("output.png"));
    assert_eq!(parsed.input1, PathBuf::from("img1.png"));
    assert_eq!(parsed.input2, PathBuf::from("img2.png"));
    assert_eq!(parsed.verbose, false);
    assert!(!HELPED.load(atomic::Ordering::Relaxed));

    let mut args = Pareg::new(vec!["-h", "img.png"]);
    assert!(args.next_sub::<Args>().is_err());

    let mut args = Pareg::new(vec!["-h", "img.png", "img2.png", "img3.png"]);
    assert!(args.next_sub::<Args>().is_err());

    let mut args =
        Pareg::new(vec!["-h", "img.png", "img2.png", "-i", "img3.png"]);
    assert!(args.next_sub::<Args>().is_err());

    let mut args = Pareg::new(vec!["-h", "--lol"]);
    assert!(args.next_sub::<Args>().is_err());
    assert!(HELPED.load(atomic::Ordering::Relaxed));
}

#[test]
pub fn test_from_args_collect() {
    #[derive(FromArgs)]
    #[from_args(positional_guard)]
    struct Args {
        #[from_args("-o", "--output", default = "output.png".into(), no_rewrite)]
        output: PathBuf,
        #[from_args("-v", "--verbose", flag, default)]
        verbose: bool,
        #[from_args("-i", "--input", positional, collect = 2..)]
        inputs: Vec<PathBuf>,
    }

    let mut args =
        Pareg::new(vec!["-o", "test.png", "-i", "img.png", "img2.png"]);
    let parsed: Args = args.next_sub().unwrap();

    assert_eq!(parsed.output, PathBuf::from("test.png"));
    assert_eq!(
        parsed.inputs,
        vec![PathBuf::from("img.png"), PathBuf::from("img2.png")]
    );
    assert_eq!(parsed.verbose, false);

    let mut args = Pareg::new(vec!["-v", "img2.png", "img3.png"]);
    let parsed: Args = args.next_sub().unwrap();

    assert_eq!(parsed.output, PathBuf::from("output.png"));
    assert_eq!(
        parsed.inputs,
        vec![PathBuf::from("img2.png"), PathBuf::from("img3.png")]
    );
    assert_eq!(parsed.verbose, true);

    let mut args = Pareg::new(vec!["img.png"]);
    assert!(args.next_sub::<Args>().is_err());

    let mut args = Pareg::new(vec!["img.png", "img2.png", "img3.png"]);
    let parsed: Args = args.next_sub().unwrap();

    assert_eq!(parsed.output, PathBuf::from("output.png"));
    assert_eq!(
        parsed.inputs,
        vec![
            PathBuf::from("img.png"),
            PathBuf::from("img2.png"),
            PathBuf::from("img3.png")
        ]
    );
    assert_eq!(parsed.verbose, false);

    let mut args = Pareg::new(vec!["img.png", "img2.png", "-i", "img3.png"]);
    let parsed: Args = args.next_sub().unwrap();

    assert_eq!(parsed.output, PathBuf::from("output.png"));
    assert_eq!(
        parsed.inputs,
        vec![
            PathBuf::from("img.png"),
            PathBuf::from("img2.png"),
            PathBuf::from("img3.png")
        ]
    );
    assert_eq!(parsed.verbose, false);

    let mut args = Pareg::new(vec!["--lol"]);
    assert!(args.next_sub::<Args>().is_err());

    let mut args = Pareg::new(vec!["-o", "in.png", "-o", "in2.png"]);
    assert!(args.next_sub::<Args>().is_err());
}

#[test]
pub fn test_from_args_option() {
    #[derive(FromArgs)]
    #[from_args(positional_guard)]
    struct Args {
        #[from_args("-v", "--verbose", option)]
        verbose: Option<bool>,
        #[from_args("-i", "--input", positional, option, collect)]
        input: Option<Vec<String>>,
    }

    let mut args = Pareg::new(vec!["-v", "true"]);
    let parsed: Args = args.next_sub().unwrap();
    assert_eq!(parsed.verbose, Some(true));
    assert_eq!(parsed.input, None);

    let mut args = Pareg::new(vec!["-v", "false"]);
    let parsed: Args = args.next_sub().unwrap();
    assert_eq!(parsed.verbose, Some(false));
    assert_eq!(parsed.input, None);

    let mut args = Pareg::new(vec!["one", "two"]);
    let parsed: Args = args.next_sub().unwrap();
    assert_eq!(parsed.verbose, None);
    assert_eq!(
        parsed.input,
        Some(vec!["one".to_string(), "two".to_string()])
    );
}

#[test]
pub fn test_from_args_check() {
    #[derive(Debug, Clone, PartialEq, Eq, FromArg, Default)]
    enum Mode {
        #[default]
        Mode1,
        Mode2,
        Mode3,
    }

    #[derive(FromArgs)]
    #[from_args(
        check = mode != Some(Mode::Mode3)
            || extension.as_deref() != Some("lol"),
        check_msg = "Mode 3 doesn't support the extension `lol`."
    )]
    struct Args {
        #[from_args("-m", "--mode", default)]
        mode: Mode,
        #[from_args(
            "-e", check = matches!(mode, Some(Mode::Mode2 | Mode::Mode3)),
            check_msg = format!(
                "Extension `{extension}` can be used only with modes 2 and 3."
            ),
        )]
        extension: String,
    }

    let mut args = Pareg::new(vec!["-m", "mode2", "-e", "lol"]);
    let parsed: Args = args.next_sub().unwrap();
    assert_eq!(parsed.mode, Mode::Mode2);
    assert_eq!(parsed.extension, "lol");

    let mut args = Pareg::new(vec!["-m", "mode3", "-e", "lo2"]);
    let parsed: Args = args.next_sub().unwrap();
    assert_eq!(parsed.mode, Mode::Mode3);
    assert_eq!(parsed.extension, "lo2");

    let mut args = Pareg::new(vec!["-m", "mode3", "-e", "lol"]);
    assert!(args.next_sub::<Args>().is_err());

    let mut args = Pareg::new(vec!["-e", "lol"]);
    assert!(args.next_sub::<Args>().is_err());
}

#[test]
pub fn test_from_args_otherwise() {
    #[derive(Debug, Clone, PartialEq, Eq, FromArg, Default)]
    enum Mode {
        #[default]
        Mode1,
        Mode2,
        Mode3,
    }

    #[derive(FromArgs)]
    struct Args {
        #[from_args("-m", "--mode", default)]
        mode: Mode,
        #[from_args(
            "-e", option,
            otherwise = matches!(mode, None | Some(Mode::Mode1 | Mode::Mode2))
        )]
        extension: Option<String>,
    }

    let mut args = Pareg::new(vec!["-e", "lol"]);
    let parsed: Args = args.next_sub().unwrap();
    assert_eq!(parsed.mode, Mode::Mode1);
    assert_eq!(parsed.extension, Some("lol".into()));

    let mut args = Pareg::new(vec!["-m", "mode2", "-e", "lol"]);
    let parsed: Args = args.next_sub().unwrap();
    assert_eq!(parsed.mode, Mode::Mode2);
    assert_eq!(parsed.extension, Some("lol".to_string()));

    let mut args = Pareg::new(vec!["-m", "mode3", "-e", "lo2"]);
    let parsed: Args = args.next_sub().unwrap();
    assert_eq!(parsed.mode, Mode::Mode3);
    assert_eq!(parsed.extension, Some("lo2".to_string()));

    let mut args = Pareg::<&str>::new(vec![]);
    let parsed: Args = args.next_sub().unwrap();
    assert_eq!(parsed.mode, Mode::Mode1);
    assert_eq!(parsed.extension, None);

    let mut args = Pareg::new(vec!["-m", "mode2"]);
    let parsed: Args = args.next_sub().unwrap();
    assert_eq!(parsed.mode, Mode::Mode2);
    assert_eq!(parsed.extension, None);

    let mut args = Pareg::new(vec!["-m", "mode3"]);
    assert!(args.next_sub::<Args>().is_err());
}

#[test]
pub fn test_from_args_conflict() {
    #[derive(FromArgs)]
    struct Args {
        #[from_args("--p1", flag, default)]
        prop1: bool,
        #[from_args("--p2", flag, default, conflict = [prop1])]
        prop2: bool,
    }

    let mut args = Pareg::<&str>::new(vec![]);
    let parsed: Args = args.next_sub().unwrap();
    assert!(!parsed.prop1);
    assert!(!parsed.prop2);

    let mut args = Pareg::new(vec!["--p1"]);
    let parsed: Args = args.next_sub().unwrap();
    assert!(parsed.prop1);
    assert!(!parsed.prop2);

    let mut args = Pareg::new(vec!["--p2"]);
    let parsed: Args = args.next_sub().unwrap();
    assert!(!parsed.prop1);
    assert!(parsed.prop2);

    let mut args = Pareg::new(vec!["--p1", "--p2"]);
    assert!(args.next_sub::<Args>().is_err());
}

#[test]
pub fn test_from_args_mutual_conflict() {
    #[derive(FromArgs)]
    #[from_args(conflict = [prop1, prop2, prop3])]
    struct Args {
        #[from_args("-1", flag, default)]
        prop1: bool,
        #[from_args("-2", flag, default)]
        prop2: bool,
        #[from_args("-3", flag, default)]
        prop3: bool,
    }

    let mut args = Pareg::<&str>::new(vec![]);
    let parsed: Args = args.next_sub().unwrap();
    assert!(!parsed.prop1);
    assert!(!parsed.prop2);
    assert!(!parsed.prop3);

    let mut args = Pareg::new(vec!["-1"]);
    let parsed: Args = args.next_sub().unwrap();
    assert!(parsed.prop1);
    assert!(!parsed.prop2);
    assert!(!parsed.prop3);

    let mut args = Pareg::new(vec!["-2"]);
    let parsed: Args = args.next_sub().unwrap();
    assert!(!parsed.prop1);
    assert!(parsed.prop2);
    assert!(!parsed.prop3);

    let mut args = Pareg::new(vec!["-3"]);
    let parsed: Args = args.next_sub().unwrap();
    assert!(!parsed.prop1);
    assert!(!parsed.prop2);
    assert!(parsed.prop3);

    let mut args = Pareg::new(vec!["-1", "-2"]);
    assert!(args.next_sub::<Args>().is_err());

    let mut args = Pareg::new(vec!["-2", "-3"]);
    assert!(args.next_sub::<Args>().is_err());

    let mut args = Pareg::new(vec!["-1", "-3"]);
    assert!(args.next_sub::<Args>().is_err());

    let mut args = Pareg::new(vec!["-1", "-2", "-3"]);
    assert!(args.next_sub::<Args>().is_err());
}

#[test]
pub fn test_from_args_require() {
    #[derive(FromArgs)]
    struct Args {
        #[from_args("--p1", flag, default, require = [prop2])]
        prop1: bool,
        #[from_args("--p2", flag, default)]
        prop2: bool,
    }

    let mut args = Pareg::<&str>::new(vec![]);
    let parsed: Args = args.next_sub().unwrap();
    assert!(!parsed.prop1);
    assert!(!parsed.prop2);

    let mut args = Pareg::new(vec!["--p1"]);
    assert!(args.next_sub::<Args>().is_err());

    let mut args = Pareg::new(vec!["--p2"]);
    let parsed: Args = args.next_sub().unwrap();
    assert!(!parsed.prop1);
    assert!(parsed.prop2);

    let mut args = Pareg::new(vec!["--p1", "--p2"]);
    let parsed: Args = args.next_sub().unwrap();
    assert!(parsed.prop1);
    assert!(parsed.prop2);
}

#[test]
pub fn test_from_args_mutual_require() {
    #[derive(FromArgs)]
    #[from_args(require = [prop1, prop2, prop3])]
    struct Args {
        #[from_args("-1", flag, default)]
        prop1: bool,
        #[from_args("-2", flag, default)]
        prop2: bool,
        #[from_args("-3", flag, default)]
        prop3: bool,
    }

    let mut args = Pareg::<&str>::new(vec![]);
    let parsed: Args = args.next_sub().unwrap();
    assert!(!parsed.prop1);
    assert!(!parsed.prop2);
    assert!(!parsed.prop3);

    let mut args = Pareg::new(vec!["-1"]);
    assert!(args.next_sub::<Args>().is_err());

    let mut args = Pareg::new(vec!["-2"]);
    assert!(args.next_sub::<Args>().is_err());

    let mut args = Pareg::new(vec!["-3"]);
    assert!(args.next_sub::<Args>().is_err());

    let mut args = Pareg::new(vec!["-1", "-2"]);
    assert!(args.next_sub::<Args>().is_err());

    let mut args = Pareg::new(vec!["-2", "-3"]);
    assert!(args.next_sub::<Args>().is_err());

    let mut args = Pareg::new(vec!["-1", "-3"]);
    assert!(args.next_sub::<Args>().is_err());

    let mut args = Pareg::new(vec!["-1", "-2", "-3"]);
    let parsed: Args = args.next_sub().unwrap();
    assert!(parsed.prop1);
    assert!(parsed.prop2);
    assert!(parsed.prop3);
}

pub fn test_from_args_set() {
    #[derive(FromArgs)]
    #[from_args(match start {
        "-h" | "--help" => helped = true,
    })]
    struct Args {
        #[from_args(set)]
        helped: bool,
    }

    let mut args = Pareg::<&str>::new(vec![]);
    assert!(!args.next_sub::<Args>().unwrap().helped);

    let mut args = Pareg::new(vec!["-h"]);
    assert!(args.next_sub::<Args>().unwrap().helped);

    let mut args = Pareg::new(vec!["--help"]);
    assert!(args.next_sub::<Args>().unwrap().helped);
}

#[test]
pub fn test_do() {
    static HELPED: AtomicBool = AtomicBool::new(false);

    #[derive(FromArgs)]
    #[from_args(positional_guard)]
    struct Args {
        #[from_args("-o", "--output", default = "output.png".into())]
        output: PathBuf,
        #[from_args("-v", "--verbose", flag, default)]
        verbose: bool,
        #[from_args("-i", "--input1", positional)]
        input1: PathBuf,
        #[from_args("-i", "--input2", positional)]
        input2: PathBuf,
        #[from_args("-h", "-?", "--help", default, flag, act = HELPED.store(true, atomic::Ordering::Relaxed))]
        helped: bool,
    }

    let mut args =
        Pareg::new(vec!["-o", "test.png", "-i", "img.png", "img2.png"]);
    let parsed: Args = args.next_sub().unwrap();

    assert_eq!(parsed.output, PathBuf::from("test.png"));
    assert_eq!(parsed.input1, PathBuf::from("img.png"));
    assert_eq!(parsed.input2, PathBuf::from("img2.png"));
    assert_eq!(parsed.verbose, false);
    assert!(!parsed.helped);
    assert!(!HELPED.load(atomic::Ordering::Relaxed));

    let mut args = Pareg::new(vec!["-v", "img2.png", "img3.png"]);
    let parsed: Args = args.next_sub().unwrap();

    assert_eq!(parsed.output, PathBuf::from("output.png"));
    assert_eq!(parsed.input1, PathBuf::from("img2.png"));
    assert_eq!(parsed.input2, PathBuf::from("img3.png"));
    assert_eq!(parsed.verbose, true);
    assert!(!parsed.helped);
    assert!(!HELPED.load(atomic::Ordering::Relaxed));

    let mut args = Pareg::new(vec!["--input2", "img2.png", "img1.png", "-h"]);
    let parsed: Args = args.next_sub().unwrap();

    assert_eq!(parsed.output, PathBuf::from("output.png"));
    assert_eq!(parsed.input1, PathBuf::from("img1.png"));
    assert_eq!(parsed.input2, PathBuf::from("img2.png"));
    assert_eq!(parsed.verbose, false);
    assert!(parsed.helped);
    assert!(HELPED.load(atomic::Ordering::Relaxed));
    HELPED.store(false, atomic::Ordering::Relaxed);

    let mut args = Pareg::new(vec!["--input2", "img2.png", "-i", "img1.png"]);
    let parsed: Args = args.next_sub().unwrap();

    assert_eq!(parsed.output, PathBuf::from("output.png"));
    assert_eq!(parsed.input1, PathBuf::from("img1.png"));
    assert_eq!(parsed.input2, PathBuf::from("img2.png"));
    assert_eq!(parsed.verbose, false);
    assert!(!parsed.helped);
    assert!(!HELPED.load(atomic::Ordering::Relaxed));

    let mut args = Pareg::new(vec!["-h", "img.png"]);
    assert!(args.next_sub::<Args>().is_err());

    let mut args = Pareg::new(vec!["-h", "img.png", "img2.png", "img3.png"]);
    assert!(args.next_sub::<Args>().is_err());

    let mut args =
        Pareg::new(vec!["-h", "img.png", "img2.png", "-i", "img3.png"]);
    assert!(args.next_sub::<Args>().is_err());

    let mut args = Pareg::new(vec!["-h", "--lol"]);
    assert!(args.next_sub::<Args>().is_err());
    assert!(HELPED.load(atomic::Ordering::Relaxed));
}

#[test]
pub fn test_with() {
    #[derive(Debug, FromArgs)]
    struct Args {
        #[from_args(positional, with = |a| pareg::split_arg(a, ","))]
        items: Vec<String>,
    }

    let mut args = Pareg::new(vec!["a,b,c,d"]);
    let parsed: Args = args.next_sub().unwrap();

    assert_eq!(parsed.items, vec!["a", "b", "c", "d"]);
}

#[test]
pub fn test_or() {
    #[derive(Debug, FromArgs)]
    struct Args {
        #[from_args("-p", or = [helped])]
        path: PathBuf,
        #[from_args("-h", flag)]
        helped: bool,
    }

    let mut args = Pareg::new(vec!["-h"]);
    let parsed: Args = args.next_sub().unwrap();

    assert!(parsed.helped);
    assert_eq!(parsed.path, PathBuf::default());

    let mut args = Pareg::new(vec!["-p", "hi"]);
    let parsed: Args = args.next_sub().unwrap();

    assert!(!parsed.helped);
    assert_eq!(parsed.path, PathBuf::from("hi"));

    let mut args = Pareg::new(vec!["-p", "hi", "-h"]);
    let parsed: Args = args.next_sub().unwrap();

    assert!(parsed.helped);
    assert_eq!(parsed.path, PathBuf::from("hi"));

    let mut args = Pareg::<String>::new(vec![]);
    assert!(args.next_sub::<Args>().is_err());
}

#[test]
pub fn test_either() {
    #[derive(Debug, FromArgs)]
    #[from_args(either = [path, helped])]
    struct Args {
        #[from_args("-p", default)]
        path: PathBuf,
        #[from_args("-h", flag)]
        helped: bool,
    }

    let mut args = Pareg::new(vec!["-h"]);
    let parsed: Args = args.next_sub().unwrap();

    assert!(parsed.helped);
    assert_eq!(parsed.path, PathBuf::default());

    let mut args = Pareg::new(vec!["-p", "hi"]);
    let parsed: Args = args.next_sub().unwrap();

    assert!(!parsed.helped);
    assert_eq!(parsed.path, PathBuf::from("hi"));

    let mut args = Pareg::new(vec!["-p", "hi", "-h"]);
    let parsed: Args = args.next_sub().unwrap();

    assert!(parsed.helped);
    assert_eq!(parsed.path, PathBuf::from("hi"));

    let mut args = Pareg::<String>::new(vec![]);
    assert!(args.next_sub::<Args>().is_err());
}

pub fn test_bitflags() {
    #[derive(FromArgs)]
    struct Args {
        #[from_args(bitflags = match 0x10 {
            "-n1" => 0x1,
            "-n2" => 0x2,
        })]
        norm: u32,
        #[from_args(set, bitflags = match 0x20 {
            "-s1" => 0x1,
            "-s2" => 0x2,
        })]
        wset: u32,
        #[from_args("-c", collect, bitflags = match 0x30 {
            "-c1" => 0x1,
            "-c2" => 0x2,
        })]
        wcollect: Vec<u32>,
    }

    let mut args =
        Pareg::new(vec!["-n2", "-s1", "-s2", "-c1", "-c", "64", "-c2"]);
    let parsed: Args = args.next_sub().unwrap();

    assert_eq!(parsed.norm, 0x12);
    assert_eq!(parsed.wset, 0x23);
    assert_eq!(parsed.wcollect, vec![0x31, 0x41]);
}

#[test]
pub fn test_flag_set() {
    #[derive(Debug, FromArgs)]
    struct Args {
        #[from_args("-v", flag = 2, default = 1)]
        verbosity: u32,
    }

    let mut args = Pareg::<String>::new(vec![]);
    let parsed: Args = args.next_sub().unwrap();

    assert_eq!(parsed.verbosity, 1);

    let mut args = Pareg::new(vec!["-v"]);
    let parsed: Args = args.next_sub().unwrap();

    assert_eq!(parsed.verbosity, 2);
}

#[test]
pub fn test_assign() {
    #[derive(Debug, FromArg, Default, PartialEq, Eq)]
    enum Enabled {
        Always,
        #[default]
        Auto,
        Never,
    }

    #[derive(Debug, FromArgs)]
    #[from_args(positional_guard)]
    struct Args {
        #[from_args("--color", flag = Enabled::Always, default, assign)]
        color: Enabled,
        #[from_args("--colour", default, assign)]
        colour: Enabled,
    }

    let mut args = Pareg::<String>::new(vec![]);
    let parsed: Args = args.next_sub().unwrap();

    assert_eq!(parsed.color, Enabled::Auto);

    let mut args = Pareg::new(vec!["--color"]);
    let parsed: Args = args.next_sub().unwrap();

    assert_eq!(parsed.color, Enabled::Always);

    let mut args = Pareg::new(vec!["--colour", "never"]);
    let parsed: Args = args.next_sub().unwrap();

    assert_eq!(parsed.colour, Enabled::Never);

    let mut args = Pareg::new(vec!["--color=never"]);
    let parsed: Args = args.next_sub().unwrap();

    assert_eq!(parsed.color, Enabled::Never);
}

#[test]
pub fn test_assign2() {
    #[derive(Debug, FromArgs)]
    #[from_args(positional_guard)]
    struct Args {
        #[from_args("-D", assign = "", collect)]
        defines: Vec<String>,
        #[from_args(positional, default)]
        file: String,
    }

    let mut args = Pareg::new(vec!["hello"]);
    let parsed: Args = args.next_sub().unwrap();

    assert_eq!(parsed.defines, vec![] as Vec<String>);
    assert_eq!(parsed.file, "hello");

    let mut args = Pareg::new(vec!["-DNDEBUG"]);
    let parsed: Args = args.next_sub().unwrap();

    assert_eq!(parsed.defines, vec!["NDEBUG"]);

    let mut args = Pareg::new(vec!["-D", "NDEBUG"]);
    let parsed: Args = args.next_sub().unwrap();

    assert_eq!(parsed.defines, vec!["NDEBUG"]);
}

#[test]
pub fn test_sub_break_on_unknown() {
    #[derive(Debug, FromArgs)]
    #[from_args(break_on_unknown)]
    struct SubArgs {
        #[from_args(positional)]
        path: String,
        #[from_args("-f", flag)]
        flag: bool,
    }

    #[derive(Debug, FromArgs)]
    #[from_args(positional_guard)]
    struct Args {
        #[from_args("-v", flag)]
        verbose: bool,
        #[from_args(positional)]
        file: String,
        #[from_args("--sub", sub)]
        sub: SubArgs,
    }

    let mut args = Pareg::new(vec!["hello", "-v", "--sub", "-f", "there"]);
    let args: Args = args.next_sub().unwrap();

    assert!(args.verbose);
    assert_eq!(args.file, "hello");
    assert!(args.sub.flag);
    assert_eq!(args.sub.path, "there");

    let mut args = Pareg::new(vec!["hello", "--sub", "-f", "there", "-v"]);
    let args: Args = args.next_sub().unwrap();

    assert!(args.verbose);
    assert_eq!(args.file, "hello");
    assert!(args.sub.flag);
    assert_eq!(args.sub.path, "there");

    let mut args = Pareg::new(vec!["--sub", "-f", "there", "hello"]);
    let args: Args = args.next_sub().unwrap();

    assert!(!args.verbose);
    assert_eq!(args.file, "hello");
    assert!(args.sub.flag);
    assert_eq!(args.sub.path, "there");

    let mut args = Pareg::new(vec!["--sub", "there", "hello"]);
    let args: Args = args.next_sub().unwrap();

    assert!(!args.verbose);
    assert_eq!(args.file, "hello");
    assert!(!args.sub.flag);
    assert_eq!(args.sub.path, "there");
}
