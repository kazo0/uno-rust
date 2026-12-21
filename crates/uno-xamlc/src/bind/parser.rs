//! Port of:
//!   winui@14364e6c src/src/XamlCompiler/BuildTasks/BindingPath/BindingPath.g4
//!   uno@2644c82a6f src/SourceGenerators/Uno.UI.SourceGenerators/XamlGenerator/Utils/XBindExpressionParser.cs
//! Paths are evaluation-order steps. Only calls and grouped expressions recurse.
//! Offsets are bytes in the original path (or full extension for parse_binding).
use uno_xaml::markup_extensions::MAX_MARKUP_NESTING;

#[derive(Debug, PartialEq, Eq)]
pub struct BindPathError {
    pub kind: &'static str,
    pub offset: usize,
}

impl std::fmt::Display for BindPathError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{} at offset {}", self.kind, self.offset)
    }
}

impl std::error::Error for BindPathError {}

#[derive(Debug, PartialEq, Eq)]
pub struct Step {
    pub offset: usize,
    pub kind: Kind,
}

pub type Path = Vec<Step>;

#[derive(Debug, PartialEq, Eq)]
pub enum Kind {
    Member(String),
    Index(u32),
    Key(String),
    Cast(String),
    Attached(String, String),
    Call(String, Vec<Argument>),
}

#[derive(Debug, PartialEq, Eq)]
pub struct Argument {
    pub offset: usize,
    pub value: ArgumentValue,
}

#[derive(Debug, PartialEq, Eq)]
pub enum ArgumentValue {
    Path(Path),
    String(String),
    Number(String),
    Bool(bool),
    Null,
}

type Result<T> = std::result::Result<T, BindPathError>;

pub fn parse(text: &str) -> Result<Path> {
    let mut parser = Parser::new(text);
    let steps = if parser.rest().is_empty() {
        Vec::new()
    } else {
        parser.path(0)?
    };
    if !parser.rest().is_empty() {
        return Err(parser.error("unexpected character"));
    }
    Ok(steps)
}

pub(super) struct Parser<'a> {
    text: &'a str,
    pub offset: usize,
}

impl<'a> Parser<'a> {
    pub fn new(text: &'a str) -> Self {
        let mut parser = Self { text, offset: 0 };
        parser.ws();
        parser
    }

    pub fn rest(&self) -> &'a str {
        &self.text[self.offset..]
    }

    pub fn error(&self, kind: &'static str) -> BindPathError {
        BindPathError {
            kind,
            offset: self.offset,
        }
    }

    pub fn ws(&mut self) {
        self.offset = self.text.len() - self.rest().trim_start().len();
    }

    pub fn take(&mut self, token: &str) -> bool {
        if self.rest().starts_with(token) {
            self.offset += token.len();
            self.ws();
            true
        } else {
            false
        }
    }

    pub fn expect(&mut self, token: &'static str) -> Result<()> {
        if self.take(token) {
            Ok(())
        } else {
            Err(self.error(match token {
                ")" => "expected ')'",
                "]" => "expected ']'",
                "}" => "expected '}'",
                "." => "expected '.'",
                _ => "expected delimiter",
            }))
        }
    }

    fn starts_name(&self) -> bool {
        self.rest()
            .starts_with(|c: char| c.is_alphabetic() || c == '_')
    }

    pub fn name(&mut self) -> Result<&'a str> {
        if !self.starts_name() {
            return Err(self.error("expected identifier"));
        }
        let start = self.offset;
        self.offset += self
            .rest()
            .find(|c: char| !c.is_alphanumeric() && c != '_')
            .unwrap_or(self.rest().len());
        let name = &self.text[start..self.offset];
        self.ws();
        Ok(name)
    }

    fn qualified(&mut self) -> Result<String> {
        let mut name = self.name()?.to_string();
        if self.take("::") {
            name.push_str("::");
            name.push_str(self.name()?);
        } else if self.take(":") {
            name.push(':');
            name.push_str(self.name()?);
        }
        Ok(name)
    }

    fn type_name(&mut self) -> Result<String> {
        let mut name = self.qualified()?;
        while self.take(".") {
            name.push('.');
            name.push_str(self.name()?);
        }
        Ok(name)
    }

    fn digits(&mut self) -> Result<&'a str> {
        let n = self.rest().bytes().take_while(u8::is_ascii_digit).count();
        if n == 0 {
            return Err(self.error("expected digits"));
        }
        let digits = &self.rest()[..n];
        self.offset += n;
        Ok(digits)
    }

    pub fn quoted(&mut self) -> Result<String> {
        let mut chars = self.rest().chars().peekable();
        let quote = chars.next().ok_or_else(|| self.error("expected quote"))?;
        self.offset += 1;
        let mut result = String::new();
        while let Some(c) = chars.next() {
            self.offset += c.len_utf8();
            if c == quote {
                self.ws();
                return Ok(result);
            }
            if c == '^' && matches!(chars.peek(), Some('\'' | '"')) {
                self.offset += 1;
                result.push(chars.next().expect("peeked quote"));
            } else {
                result.push(c);
            }
        }
        Err(self.error("unterminated string"))
    }

    fn argument(&mut self, depth: usize) -> Result<Argument> {
        let offset = self.offset;
        let value = if self.rest().starts_with(['\'', '"']) {
            ArgumentValue::String(self.quoted()?)
        } else if self.take("x:True") {
            ArgumentValue::Bool(true)
        } else if self.take("x:False") {
            ArgumentValue::Bool(false)
        } else if self.take("x:Null") {
            ArgumentValue::Null
        } else if self
            .rest()
            .starts_with(|c: char| c.is_ascii_digit() || c == '-')
        {
            if self.rest().starts_with('-') {
                self.offset += 1;
            }
            self.digits()?;
            if self.rest().starts_with('.') {
                self.offset += 1;
                self.digits()?;
            }
            let number = self.text[offset..self.offset].to_owned();
            self.ws();
            ArgumentValue::Number(number)
        } else {
            ArgumentValue::Path(self.path(depth)?)
        };
        Ok(Argument { offset, value })
    }

    fn member(&mut self, depth: usize) -> Result<Kind> {
        let name = self.qualified()?;
        if !self.take("(") {
            return Ok(Kind::Member(name));
        }
        let mut args = Vec::new();
        if !self.take(")") {
            loop {
                args.push(self.argument(depth + 1)?);
                if !self.take(",") {
                    break;
                }
            }
            self.expect(")")?;
        }
        Ok(Kind::Call(name, args))
    }

    pub fn path(&mut self, depth: usize) -> Result<Path> {
        if depth >= MAX_MARKUP_NESTING {
            return Err(self.error("x:Bind nesting limit exceeded"));
        }
        let offset = self.offset;
        let mut steps = Vec::new();
        if self.take("(") {
            if self.rest().starts_with('(') {
                steps = self.path(depth + 1)?;
                self.expect(")")?;
            } else {
                let name = self.type_name()?;
                self.expect(")")?;
                let kind = if self.starts_name() || self.rest().starts_with('(') {
                    steps = self.path(depth + 1)?;
                    Kind::Cast(name)
                } else if let Some((owner, prop)) = name.rsplit_once('.')
                    && !name.starts_with("global::")
                {
                    Kind::Attached(owner.into(), prop.into())
                } else {
                    Kind::Cast(name)
                };
                steps.push(Step { offset, kind });
            }
        } else {
            steps.push(Step {
                offset,
                kind: self.member(depth)?,
            });
        }
        loop {
            let mut offset = self.offset;
            let kind = if self.take("[") {
                let index = if self.rest().starts_with(['\'', '"']) {
                    Kind::Key(self.quoted()?)
                } else {
                    let n = self
                        .digits()?
                        .parse()
                        .map_err(|_| self.error("index out of range"))?;
                    self.ws();
                    Kind::Index(n)
                };
                self.expect("]")?;
                index
            } else if self.take(".") {
                offset = self.offset;
                if self.take("(") {
                    let name = self.type_name()?;
                    let (owner, prop) = name
                        .rsplit_once('.')
                        .ok_or_else(|| self.error("expected Owner.Property"))?;
                    self.expect(")")?;
                    Kind::Attached(owner.into(), prop.into())
                } else if self.take("As(") {
                    let name = self.type_name()?;
                    self.expect(")")?;
                    Kind::Cast(name)
                } else {
                    self.member(depth)?
                }
            } else if self
                .rest()
                .strip_prefix("As")
                .is_some_and(|s| s.starts_with(char::is_whitespace))
                && self.take("As")
            {
                Kind::Cast(self.qualified()?)
            } else {
                break;
            };
            steps.push(Step { offset, kind });
        }
        Ok(steps)
    }
}
