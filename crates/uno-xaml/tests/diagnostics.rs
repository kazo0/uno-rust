//! Diagnostics suite (XAML-07): parse errors are `XamlParseException`s carrying file, line and
//! column, and strict diagnostics turn unresolved names, keys and states into positioned records.

use uno_xaml::{XamlParseException, XamlReader};

const PRESENTATION: &str = "http://schemas.microsoft.com/winfx/2006/xaml/presentation";
const XAML: &str = "http://schemas.microsoft.com/winfx/2006/xaml";

fn ns(xaml: &str) -> String {
    xaml.replace("NS", &format!(r#"xmlns="{PRESENTATION}" xmlns:x="{XAML}""#))
}

fn exception(xaml: &str, base_uri: Option<&str>) -> XamlParseException {
    XamlReader::load(&ns(xaml), base_uri).err().expect("load fails").to_exception()
}

#[test]
fn tracer_bad_attribute_reports_file_line_and_column() {
    // The unknown `Bogus` attribute starts on line 3, column 9.
    let xaml = "<Border NS>\n  <Border\n        Bogus=\"1\"/>\n</Border>";
    let error = exception(xaml, Some("ms-appx:///Page.xaml"));
    assert_eq!(error.file, "ms-appx:///Page.xaml");
    assert_eq!((error.line, error.column), (3, 9), "{error}");
    assert!(error.to_string().starts_with("ms-appx:///Page.xaml:3:9: "), "{error}");
    assert!(error.message.contains("Bogus"), "{error}");
}

#[test]
fn tracer_unclosed_tag_reports_line_one() {
    let error = exception("<Border NS><TextBlock>", None);
    assert_eq!(error.line, 1, "{error}");
    assert!(error.column >= 1, "{error}");
    assert!(error.to_string().starts_with("<string>:1:"), "{error}");
}

#[test]
fn markup_extension_failure_is_an_exception_at_the_extension() {
    let xaml = "<Border NS\n  Background=\"{StaticResource Missing}\"/>";
    let error = XamlReader::load(&ns(xaml), None).err().expect("load fails");
    let exception = error.to_exception();
    assert_eq!(exception.line, 2, "{exception}");
    assert!(exception.message.contains("Missing"), "{exception}");
    assert_eq!(error.last_error_string(), exception.to_string());
}
