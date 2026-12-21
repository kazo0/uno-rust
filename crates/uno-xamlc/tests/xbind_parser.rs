//! Port of:
//!   uno@2644c82a6f src/SourceGenerators/Uno.UI.SourceGenerators/XamlGenerator/Utils/XBindExpressionParser.cs
//! Tests: uno@2644c82a6f src/SourceGenerators/Uno.UI.SourceGenerators.Tests/Given_XBindParser.cs
//! Tests: uno@2644c82a6f src/SourceGenerators/Uno.UI.SourceGenerators.Tests/Given_xBindPathParser.cs
//!
//! The Rust emitter consumes steps directly. Assert the parsed expression and option
//! boundaries that Uno preserves through its temporary encoded document rewrite.
use uno_xamlc::bind::{
    Mode, parse_binding,
    parser::{ArgumentValue, Kind, Kind::*, parse},
};

fn path(text: &str) -> Vec<Kind> {
    parse(text).unwrap().into_iter().map(|s| s.kind).collect()
}
fn m(name: &str) -> Kind {
    Member(name.into())
}

fn call(text: &str, receiver: &[Kind], args: &[&[Kind]]) -> String {
    let mut steps = path(text);
    let Some(Call(name, values)) = steps.pop() else {
        panic!("{text}")
    };
    assert_eq!(steps, receiver);
    assert_eq!(values.len(), args.len());
    for (value, expected) in values.iter().zip(args) {
        let ArgumentValue::Path(arg) = &value.value else {
            panic!("{text}")
        };
        assert!(arg.iter().map(|s| &s.kind).eq(expected.iter()));
    }
    name
}

#[test]
fn when_parsing_empty_string() {
    assert!(path("").is_empty());
}

#[test]
fn when_parsing_identifier_single_character() {
    assert_eq!(path("A"), [m("A")]);
}

#[test]
fn when_parsing_identifier_multiple_characters_with_digits() {
    assert_eq!(path("ABC2"), [m("ABC2")]);
}

#[test]
fn when_parsing_member_access() {
    assert_eq!(path("A.B"), [m("A"), m("B")]);
}

#[test]
fn when_parsing_indexer_access_numeric() {
    assert_eq!(path("A.B[0]"), [m("A"), m("B"), Index(0)]);
}

#[test]
fn when_parsing_indexer_access_string() {
    assert_eq!(path(r#"A.B["Key"]"#), [m("A"), m("B"), Key("Key".into())]);
}

#[test]
fn when_parsing_cast_followed_by_member_access() {
    assert_eq!(
        path("((TextBox)obj).Text"),
        [m("obj"), Cast("TextBox".into()), m("Text")]
    );
}

#[test]
fn when_parsing_pathless_cast() {
    assert_eq!(
        path("(global::System.String)"),
        [Cast("global::System.String".into())]
    );
}

#[test]
fn when_parsing_pathless_cast_in_argument() {
    assert_eq!(
        call(
            "Method((global::System.String))",
            &[],
            &[&[Cast("global::System.String".into())]],
        ),
        "Method"
    );
}

#[test]
fn when_invocation_from_identifier() {
    assert_eq!(
        call(
            "SingleTypeProperty.ToUpper()",
            &[m("SingleTypeProperty")],
            &[],
        ),
        "ToUpper"
    );
}

#[test]
fn when_invocation_from_member_access() {
    assert_eq!(
        call(
            "SingleTypeProperty.A.ToUpper()",
            &[m("SingleTypeProperty"), m("A")],
            &[],
        ),
        "ToUpper"
    );
}

#[test]
fn when_invocation_with_three_arguments() {
    // The upstream name says three. Its actual expression has two path arguments.
    assert_eq!(
        call(
            "Static.TestFunction3(TypeProperty1.InnerProp.InnerInnerProp, TypeProperty2.InnerProp)",
            &[m("Static")],
            &[
                &[m("TypeProperty1"), m("InnerProp"), m("InnerInnerProp")],
                &[m("TypeProperty2"), m("InnerProp")],
            ],
        ),
        "TestFunction3"
    );
}

#[test]
fn when_invocation_with_two_arguments() {
    assert_eq!(
        call(
            "Static.TestFunction3(TypeProperty1.InnerProp, TypeProperty2)",
            &[m("Static")],
            &[&[m("TypeProperty1"), m("InnerProp")], &[m("TypeProperty2")]],
        ),
        "TestFunction3"
    );
}

#[test]
fn when_invocation_with_one_argument() {
    assert_eq!(
        call(
            "Static.TestFunction(TypeProperty1)",
            &[m("Static")],
            &[&[m("TypeProperty1")]],
        ),
        "TestFunction"
    );
}

#[test]
fn when_invocation_with_two_identifier_argument() {
    assert_eq!(
        call(
            "Static.TestFunction2(TypeProperty1, TypeProperty2)",
            &[m("Static")],
            &[&[m("TypeProperty1")], &[m("TypeProperty2")]],
        ),
        "TestFunction2"
    );
}

#[test]
fn when_invocation_static_with_one_identifier_argument() {
    assert_eq!(
        call(
            "global::Static.TestFunction2(TypeProperty1)",
            &[m("global::Static")],
            &[&[m("TypeProperty1")]],
        ),
        "TestFunction2"
    );
}

#[test]
fn when_invocation_from_identifier_with_two_identifier_argument() {
    assert_eq!(
        call(
            "Max(TypeProperty1, TypeProperty2)",
            &[],
            &[&[m("TypeProperty1")], &[m("TypeProperty2")]],
        ),
        "Max"
    );
}

#[test]
fn when_indexer_followed_by_access() {
    assert_eq!(path("A.B[0].C"), [m("A"), m("B"), Index(0), m("C")]);
}

#[test]
fn when_indexer_followed_by_two_accesses() {
    assert_eq!(
        path("A.B[0].C.D"),
        [m("A"), m("B"), Index(0), m("C"), m("D")]
    );
}

#[test]
fn when_indexer_in_invocation_path_and_argument() {
    assert_eq!(
        call(
            "A.B[0].C.D(A.B[0])",
            &[m("A"), m("B"), Index(0), m("C")],
            &[&[m("A"), m("B"), Index(0)]],
        ),
        "D"
    );
}

#[test]
fn when_indexer_in_invocation_path_and_argument_complex() {
    assert_eq!(
        call(
            "A.B[0].C.D(A.B[0].C.D)",
            &[m("A"), m("B"), Index(0), m("C")],
            &[&[m("A"), m("B"), Index(0), m("C"), m("D")]],
        ),
        "D"
    );
}
fn attached(owner: &str) -> Vec<Kind> {
    vec![
        m("instance"),
        Attached(owner.into(), "P1".into()),
        Attached(owner.into(), "P2".into()),
    ]
}

#[test]
fn when_chained_attached_properties() {
    assert_eq!(
        path("instance.(AttachedProps.P1).(AttachedProps.P2)"),
        attached("AttachedProps")
    );
}

#[test]
fn when_chained_attached_properties_globalized() {
    assert_eq!(
        path("instance.(global::NS.AttachedProps.P1).(global::NS.AttachedProps.P2)"),
        attached("global::NS.AttachedProps")
    );
}

#[test]
fn parse_xbind() {
    // Keep absolute byte offsets, including nested function arguments.
    fn assert_expression(b: &uno_xamlc::bind::Binding, input: &str, expression: &str) {
        let start = input.rfind(expression).unwrap();
        assert_eq!(
            b.path,
            parse(&format!("{}{expression}", " ".repeat(start))).unwrap()
        );
    }
    for (input, expected, mode) in [
        (
            "{x:Bind Model.Items, Mode=OneWay}",
            "Model.Items",
            Mode::OneWay,
        ),
        (
            "{x:Bind Model.SelectedItem, Mode=TwoWay}",
            "Model.SelectedItem",
            Mode::TwoWay,
        ),
        ("{x:Bind}", "", Mode::OneTime),
        ("{x:Bind }", "", Mode::OneTime),
        ("{x:Bind a}", "a", Mode::OneTime),
        ("{x:Bind Test(a)}", "Test(a)", Mode::OneTime),
        ("{x:Bind Path=a}", "a", Mode::OneTime),
        ("{x:Bind Path=Test(a)}", "Test(a)", Mode::OneTime),
    ] {
        let b = parse_binding(input).unwrap();
        assert_eq!(b.mode, mode);
        assert_expression(&b, input, expected);
        assert!(b.options.is_empty());
    }
    for ws in [" ", "\n", "\r\n", "\t\t\t"] {
        let b = parse_binding(&format!("{{x:Bind{ws}Test(a,b)}}")).unwrap();
        assert!(matches!(&b.path[0].kind,Call(name,args) if name=="Test" && args.len()==2));
    }
    for (body, expected) in [
        ("Test(a,b), Converter={StaticResource Res1}", "Test(a,b)"),
        (
            "Test(a, (int)b), Converter={StaticResource Res1}",
            "Test(a, (int)b)",
        ),
        ("Converter={StaticResource Res1}, Path=a", "a"),
        ("Converter={StaticResource Res1}, Path=Test(a)", "Test(a)"),
    ] {
        let b = parse_binding(&format!("{{x:Bind {body}}}")).unwrap();
        assert_expression(&b, &format!("{{x:Bind {body}}}"), expected);
        assert_eq!(b.options["Converter"], "{StaticResource Res1}");
    }
    let b = parse_binding("{x:Bind dateTimeField,Converter={StaticResource StringFormatConverter},ConverterParameter='Started: {0:MMM dd, yyyy hh:mm tt}',Mode=OneWay}").unwrap();
    assert_eq!(b.path[0].kind, m("dateTimeField"));
    assert_eq!(b.mode, Mode::OneWay);
    assert_eq!(
        b.options["Converter"],
        "{StaticResource StringFormatConverter}"
    );
    assert_eq!(
        b.options["ConverterParameter"],
        "Started: {0:MMM dd, yyyy hh:mm tt}"
    );
    let b = parse_binding(
        "{x:Bind sys:String.Format('{0}, ^'{1}^'', InstanceProperty, StaticProperty)}",
    )
    .unwrap();
    assert_eq!(b.path[0].kind, m("sys:String"));
    let Call(name, args) = &b.path[1].kind else {
        panic!()
    };
    assert_eq!(name, "Format");
    assert_eq!(args.len(), 3);
    assert_eq!(args[0].value, ArgumentValue::String("{0}, '{1}'".into()));
    for (arg, expected) in args[1..].iter().zip(["InstanceProperty", "StaticProperty"]) {
        assert!(matches!(&arg.value,ArgumentValue::Path(p) if p[0].kind == m(expected)));
    }
    let b = parse_binding(
        "{x:Bind Converter={StaticResource DebugConverter}, Mode=OneWay, ConverterParameter=test}",
    )
    .unwrap();
    assert!(b.path.is_empty());
    assert_eq!(b.mode, Mode::OneWay);
    assert_eq!(b.options["Converter"], "{StaticResource DebugConverter}");
    assert_eq!(b.options["ConverterParameter"], "test");
}

#[test]
fn binding_options_and_literals() {
    let b = parse_binding("{x:Bind Format(x:True, x:False, -2.5, x:Null), Mode=TwoWay, BindBack=Update, ConverterLanguage=en, FallbackValue='a,b', TargetNullValue=n, UpdateSourceTrigger=Explicit}").unwrap();
    assert_eq!(b.bind_back.unwrap()[0].kind, m("Update"));
    assert_eq!(b.options["FallbackValue"], "a,b");
    assert_eq!(b.options["TargetNullValue"], "n");
    assert_eq!(b.options["UpdateSourceTrigger"], "Explicit");
    assert_eq!(b.options["ConverterLanguage"], "en");
    let Call(_, args) = &b.path[0].kind else {
        panic!()
    };
    use ArgumentValue::*;
    assert_eq!(
        args.iter().map(|a| &a.value).collect::<Vec<_>>(),
        [&Bool(true), &Bool(false), &Number("-2.5".into()), &Null]
    );
    assert_eq!(path("Box As Button"), [m("Box"), Cast("Button".into())]);
    assert_eq!(
        path("Box.As(Button).Content"),
        [m("Box"), Cast("Button".into()), m("Content")]
    );
}

#[test]
fn bounded_nesting_and_byte_offsets() {
    for (text, offset) in [
        ("A.", 2),
        ("A['k'", 5),
        ("A[-1]", 2),
        ("F(a,)", 4),
        ("A.B;panic!()", 3),
        ("é..x", 3),
    ] {
        assert_eq!(parse(text).unwrap_err().offset, offset, "{text}");
    }
    for text in [
        "F(".repeat(10000),
        "(".repeat(10000),
        "(Button)".repeat(10000),
    ] {
        assert!(parse(&text).unwrap_err().kind.contains("nesting"));
    }
    for text in [
        "{x:Bind a, Path=b}",
        "{x:Bind a, Mode=Bad}",
        "{x:Bind a, Other=x}",
        "{x:Bind F('abc)}",
        "{x:Bind a, Converter={StaticResource X}",
    ] {
        assert!(parse_binding(text).is_err(), "{text}");
    }
}
