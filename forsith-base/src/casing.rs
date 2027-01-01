use core::fmt::{self, Display, Write};

fn transform_case<W: Write, F, G>(s: &str, mut w: W, mut write_word: F, mut boundrary: G) -> fmt::Result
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

pub struct AsSnakeCase<T: AsRef<str>>(pub T);

impl<T: AsRef<str>> Display for AsSnakeCase<T> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        transform_case(
            self.0.as_ref(),
            f,
            write_lowercase,
            |f| write!(f, "_"),
        )
    }
}

pub trait ToSnakeCase: ToOwned {
    fn to_snake_case(&self) -> Self::Owned;
}

impl ToSnakeCase for str {
    fn to_snake_case(&self) -> Self::Owned {
        AsSnakeCase(self).to_string()
    }
}

pub struct PascalCase<T: AsRef<str>>(pub T);

impl<T: AsRef<str>> Display for PascalCase<T> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        transform_case(
            self.0.as_ref(),
            f,
            write_capitalized,
            |_| Ok(()),
        )
    }
}

pub trait ToPascalCase: ToOwned {
    fn to_pascal_case(&self) -> Self::Owned;
}

impl ToPascalCase for str {
    fn to_pascal_case(&self) -> Self::Owned {
        PascalCase(self).to_string()
    }
}

pub struct UpperSnakeCase<T: AsRef<str>>(pub T);

impl<T: AsRef<str>> Display for UpperSnakeCase<T> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        transform_case(
            self.0.as_ref(),
            f,
            write_uppercase,
            |f| write!(f, "_"),
        )
    }
}

pub trait ToUpperSnakeCase: ToOwned {
    fn to_upper_snake_case(&self) -> Self::Owned;
}

impl ToUpperSnakeCase for str {
    fn to_upper_snake_case(&self) -> Self::Owned {
        UpperSnakeCase(self).to_string()
    }
}
