use core::fmt::{self, Display, Write};

fn transform_case<W: Write, F, G>(
    s: &str,
    mut w: W,
    mut write_word: F,
    mut boundrary: G,
) -> fmt::Result
where
    F: FnMut(&mut W, &str) -> fmt::Result,
    G: FnMut(&mut W) -> fmt::Result,
{
    let mut first_word = true;
    let mut boundrary = |w: &mut W| -> fmt::Result {
        if !first_word {
            boundrary(w)?;
        }
        first_word = false;
        Ok(())
    };

    for word in s.split(|c: char| !c.is_alphanumeric()) {
        let mut chars = word.char_indices().peekable();
        let mut last_index = 0;

        let mut write_word = |w: &mut W, i: usize| -> fmt::Result {
            write_word(w, &word[last_index..=i])?;
            last_index = i + 1;
            Ok(())
        };

        while let Some((i, c)) = chars.next() {
            if let Some((_, next)) = chars.peek() {
                if c.is_lowercase() && next.is_uppercase() {
                    boundrary(&mut w)?;
                    write_word(&mut w, i)?;
                }
            } else {
                boundrary(&mut w)?;
                write_word(&mut w, i)?;
            }
        }
    }

    Ok(())
}

fn write_lowercase<W: Write>(f: &mut W, word: &str) -> fmt::Result {
    write!(f, "{}", word.to_lowercase())
}

fn write_uppercase<W: Write>(f: &mut W, word: &str) -> fmt::Result {
    write!(f, "{}", word.to_uppercase())
}

fn write_capitalized<W: Write>(f: &mut W, word: &str) -> fmt::Result {
    if let Some(c) = word.chars().next() {
        write!(f, "{}", c.to_uppercase())?;
        write_lowercase(f, &word[c.len_utf8()..])?;
    }
    Ok(())
}

macro_rules! casings {
    ($($as:ident => $to:ident($to_fn:ident) {
        $word:expr, $boundary:expr $(,$outer:stmt )?
            => $test_fn:ident[$($in:literal = $out:literal),* $(,)?]
    }),* $(,)?) => {$(
        pub struct $as<T: AsRef<str>>(pub T);

        impl<T: AsRef<str>> Display for $as<T> {
            fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
                $($outer)?

                transform_case(self.0.as_ref(), f, $word, $boundary)
            }
        }

        pub trait $to: ToOwned {
            fn $to_fn(&self) -> Self::Owned;
        }

        impl $to for str {
            fn $to_fn(&self) -> Self::Owned {
                $as(self).to_string()
            }
        }

        #[cfg(test)]
        #[test]
        fn $test_fn() {
            $(
                assert_eq!($in.$to_fn(), $out);
            )*
        }
    )*}
}

casings! {
    AsSnakeCase => ToSnakeCase(to_snake_case) {
        write_lowercase, |f| write!(f, "_") => test_snake_case[
            "HelloWorld" = "hello_world",
            "helloWorld" = "hello_world",
            "hello_world" = "hello_world",
            "hello-world" = "hello_world",
        ]
    },
    AsUpperSnakeCase => ToUpperSnakeCase(to_upper_snake_case) {
        write_uppercase, |f| write!(f, "_") => test_upper_snake_case[
            "HelloWorld" = "HELLO_WORLD",
            "helloWorld" = "HELLO_WORLD",
            "hello_world" = "HELLO_WORLD",
            "hello-world" = "HELLO_WORLD",
        ]
    },
    AsPascalCase => ToPascalCase(to_pascal_case) {
        write_capitalized, |_| Ok(()) => test_pascal_case[
            "HelloWorld" = "HelloWorld",
            "helloWorld" = "HelloWorld",
            "hello_world" = "HelloWorld",
            "hello-world" = "HelloWorld",
        ]
    },
    AsCamelCase => ToCamelCase(to_camel_case) {
        |f, w| {
            if first_word {
                first_word = false; write_lowercase(f, w)
            } else {
                write_capitalized(f, w)
            }
        },
        |_| Ok(()),
        let mut first_word = true

        => test_camel_case[
            "HelloWorld" = "helloWorld",
            "helloWorld" = "helloWorld",
            "hello_world" = "helloWorld",
            "hello-world" = "helloWorld",
        ]
    },
    AsKebabCase => ToKebabCase(to_kebab_case) {
        write_lowercase, |f| write!(f, "-") => test_kebab_case[
            "HelloWorld" = "hello-world",
            "helloWorld" = "hello-world",
            "hello_world" = "hello-world",
            "hello-world" = "hello-world",
        ]
    },
    AsUpperKebabCase => ToUpperKebabCase(to_upper_kebab_case) {
        write_uppercase, |f| write!(f, "-") => test_upper_kebab_case[
            "HelloWorld" = "HELLO-WORLD",
            "helloWorld" = "HELLO-WORLD",
            "hello_world" = "HELLO-WORLD",
            "hello-world" = "HELLO-WORLD",
        ]
    },
    AsTrainCase => ToTrainCase(to_train_case) {
        write_capitalized, |f| write!(f, "-") => test_train_case[
            "HelloWorld" = "Hello-World",
            "helloWorld" = "Hello-World",
            "hello_world" = "Hello-World",
            "hello-world" = "Hello-World",
        ]
    },
    AsTitleCase => ToTitleCase(to_title_case) {
        write_capitalized, |f| write!(f, " ") => test_title_case[
            "HelloWorld" = "Hello World",
            "helloWorld" = "Hello World",
            "hello_world" = "Hello World",
            "hello-world" = "Hello World",
        ]
    },
}
