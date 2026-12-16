//! Port of:
//!   winui@14364e6c src/dxaml/xcp/components/winuri/lib/WinURI.cpp
//!   winui@14364e6c src/dxaml/xcp/components/winuri/inc/winuri.h
//! Implements: Windows.Foundation.Uri
//!
//! WinURI.cpp delegates to Win32 `CreateUri` and `UrlCombine`; this module ports
//! the parse/combine contract (scheme, host, path, query, fragment; RFC 3986
//! resolution for `Combine`) without a new dependency. Drive-letter `file://c:/...`
//! URIs are not given the Win32 implicit-file-scheme special case.

use std::fmt;

use crate::types::{ConvertError, ConvertErrorKind};

/// A parsed URI reference (absolute or relative).
#[derive(Clone, Debug, PartialEq, Eq, Default)]
pub struct Uri {
    scheme: Option<String>,
    host: Option<String>,
    path: String,
    query: Option<String>,
    fragment: Option<String>,
}

fn is_valid_scheme(s: &str) -> bool {
    let mut bytes = s.bytes();
    let Some(first) = bytes.next() else {
        return false;
    };
    first.is_ascii_alphabetic()
        && bytes.all(|b| b.is_ascii_alphanumeric() || matches!(b, b'+' | b'-' | b'.'))
}

fn is_uri_byte(b: u8) -> bool {
    b > 0x20
        && b != 0x7f
        && !matches!(
            b,
            b'"' | b'<' | b'>' | b'\\' | b'^' | b'`' | b'{' | b'|' | b'}'
        )
}

fn validate_bytes(s: &str) -> Result<(), ConvertError> {
    for (i, &b) in s.as_bytes().iter().enumerate() {
        if !is_uri_byte(b) {
            return Err(ConvertError {
                offset: i,
                kind: ConvertErrorKind::InvalidUri,
            });
        }
    }
    Ok(())
}

fn parse_authority(authority: &str) -> String {
    let host_port = match authority.rfind('@') {
        Some(at) => &authority[at + 1..],
        None => authority,
    };
    let host = if host_port.starts_with('[') {
        match host_port.find(']') {
            Some(end) => &host_port[..=end],
            None => host_port,
        }
    } else {
        match host_port.find(':') {
            Some(colon) => &host_port[..colon],
            None => host_port,
        }
    };
    host.to_ascii_lowercase()
}

/// RFC 3986 §5.2.4 `remove_dot_segments`.
fn remove_dot_segments(path: &str) -> String {
    let mut input = path;
    let mut out = String::with_capacity(path.len());
    while !input.is_empty() {
        if let Some(rest) = input.strip_prefix("../") {
            input = rest;
        } else if let Some(rest) = input.strip_prefix("./") {
            input = rest;
        } else if input.starts_with("/./") {
            input = &input[2..];
        } else if input == "/." {
            input = "/";
        } else if input.starts_with("/../") {
            input = &input[3..];
            pop_last_segment(&mut out);
        } else if input == "/.." {
            input = "/";
            pop_last_segment(&mut out);
        } else if input == "." || input == ".." {
            input = "";
        } else {
            let start = usize::from(input.starts_with('/'));
            let end = input[start..]
                .find('/')
                .map(|p| start + p)
                .unwrap_or(input.len());
            out.push_str(&input[..end]);
            input = &input[end..];
        }
    }
    out
}

fn pop_last_segment(out: &mut String) {
    match out.rfind('/') {
        Some(pos) => out.truncate(pos),
        None => out.clear(),
    }
}

impl Uri {
    /// WinURI `CWinUriImpl::Create`: parse an absolute or relative URI reference.
    pub fn parse(input: &str) -> Result<Uri, ConvertError> {
        if input.is_empty() {
            return Err(ConvertError {
                offset: 0,
                kind: ConvertErrorKind::Empty,
            });
        }
        validate_bytes(input)?;

        let mut rest = input;
        let mut scheme = None;
        if let Some(colon) = rest.find(':') {
            let candidate = &rest[..colon];
            if is_valid_scheme(candidate) {
                scheme = Some(candidate.to_ascii_lowercase());
                rest = &rest[colon + 1..];
            }
        }

        let (before_fragment, fragment) = match rest.find('#') {
            Some(pos) => (&rest[..pos], Some(rest[pos + 1..].to_string())),
            None => (rest, None),
        };
        let (before_query, query) = match before_fragment.find('?') {
            Some(pos) => (
                &before_fragment[..pos],
                Some(before_fragment[pos + 1..].to_string()),
            ),
            None => (before_fragment, None),
        };

        let (host, raw_path) = if let Some(after_slashes) = before_query.strip_prefix("//") {
            match after_slashes.find('/') {
                Some(pos) => (
                    Some(parse_authority(&after_slashes[..pos])),
                    &after_slashes[pos..],
                ),
                None => (Some(parse_authority(after_slashes)), ""),
            }
        } else {
            (None, before_query)
        };

        let path = if host.is_some() || raw_path.starts_with('/') {
            remove_dot_segments(raw_path)
        } else {
            raw_path.to_string()
        };

        Ok(Uri {
            scheme,
            host,
            path,
            query,
            fragment,
        })
    }

    /// WinURI `CWinUriImpl::Combine`: resolve `relative` against `self` (RFC 3986
    /// §5.3). An empty relative string yields the base without its fragment.
    pub fn combine(&self, relative: &str) -> Result<Uri, ConvertError> {
        if relative.is_empty() {
            return Ok(Uri {
                scheme: self.scheme.clone(),
                host: self.host.clone(),
                path: self.path.clone(),
                query: self.query.clone(),
                fragment: None,
            });
        }
        let r = Uri::parse(relative)?;
        if r.scheme.is_some() {
            let path = if r.host.is_some() || r.path.starts_with('/') {
                remove_dot_segments(&r.path)
            } else {
                r.path
            };
            return Ok(Uri {
                scheme: r.scheme,
                host: r.host,
                path,
                query: r.query,
                fragment: r.fragment,
            });
        }
        if r.host.is_some() {
            return Ok(Uri {
                scheme: self.scheme.clone(),
                host: r.host,
                path: remove_dot_segments(&r.path),
                query: r.query,
                fragment: r.fragment,
            });
        }
        if r.path.is_empty() {
            return Ok(Uri {
                scheme: self.scheme.clone(),
                host: self.host.clone(),
                path: self.path.clone(),
                query: if r.query.is_some() {
                    r.query
                } else {
                    self.query.clone()
                },
                fragment: r.fragment,
            });
        }
        let path = if r.path.starts_with('/') {
            remove_dot_segments(&r.path)
        } else {
            let merged = if self.host.is_some() && self.path.is_empty() {
                format!("/{}", r.path)
            } else {
                match self.path.rfind('/') {
                    Some(pos) => format!("{}{}", &self.path[..=pos], r.path),
                    None => r.path.clone(),
                }
            };
            remove_dot_segments(&merged)
        };
        Ok(Uri {
            scheme: self.scheme.clone(),
            host: self.host.clone(),
            path,
            query: r.query,
            fragment: r.fragment,
        })
    }

    pub fn scheme(&self) -> &str {
        self.scheme.as_deref().unwrap_or("")
    }

    pub fn host(&self) -> &str {
        self.host.as_deref().unwrap_or("")
    }

    pub fn path(&self) -> &str {
        &self.path
    }

    pub fn query(&self) -> Option<&str> {
        self.query.as_deref()
    }

    pub fn fragment(&self) -> Option<&str> {
        self.fragment.as_deref()
    }
}

/// WinURI `GetCanonical`: the recomposed URI string (`uri.to_string()` via `Display`).
impl fmt::Display for Uri {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        if let Some(scheme) = &self.scheme {
            write!(f, "{scheme}:")?;
        }
        if let Some(host) = &self.host {
            write!(f, "//{host}")?;
        }
        f.write_str(&self.path)?;
        if let Some(query) = &self.query {
            write!(f, "?{query}")?;
        }
        if let Some(fragment) = &self.fragment {
            write!(f, "#{fragment}")?;
        }
        Ok(())
    }
}
