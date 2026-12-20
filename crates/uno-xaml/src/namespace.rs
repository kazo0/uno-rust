//! `xmlns` URI classification (the presentation namespace, the `x` namespace and `using:` CLR
//! namespaces) and conditional XAML (XAML-03): `mc:Ignorable` and conditional namespaces
//! (`<uri>?IsApiContractPresent(...)`) decide whether an element or attribute is kept or
//! skipped before any schema resolution.
//!
//! Port of:
//!   winui@14364e6c src/dxaml/xcp/core/Parser/XamlSchemaContext.cpp (GetXamlNamespace)
//!   winui@14364e6c src/dxaml/xcp/core/Parser/XamlPredicateService.cpp
//!   winui@14364e6c src/dxaml/xcp/core/core/elements/XamlPredicate.cpp
//!   uno@2644c82a6f src/Uno.UI/UI/Xaml/Markup/Reader/XamlTypeResolver.cs
//!   uno@2644c82a6f src/Uno.UI/UI/Xaml/Markup/Reader/XamlNamespaceValidation.cs
//!   uno@2644c82a6f src/Uno.Foundation/Metadata/ApiInformation.shared.cs
//!   uno@2644c82a6f src/SourceGenerators/Uno.UI.SourceGenerators/XamlGenerator/XamlFileParser.cs (IsIncluded)
//!
//! WinUI evaluates a conditional namespace's predicate (`XamlPredicateService`) and skips nodes
//! in a root `mc:Ignorable` namespace that XAML does not resolve (`XamlScanner`). Uno's XAML
//! generator (`XamlFileParser.IsIncluded`) adds the platform prefixes (`not_win`, `wasm`, ...)
//! and answers predicates statically; WinUI's runtime `ApiInformation` query becomes Uno's fixed
//! contract table (see `tracking/deviations/06-03-xaml-conditional-contract-level.md`).

use std::collections::{HashMap, HashSet};

use uno_meta::metadata_api;

use crate::node::NamespaceDecl;

/// The WinUI presentation namespace (default `xmlns`).
pub const PRESENTATION_NAMESPACE: &str =
    "http://schemas.microsoft.com/winfx/2006/xaml/presentation";
/// The XAML language namespace (`xmlns:x`).
pub const XAML_NAMESPACE: &str = "http://schemas.microsoft.com/winfx/2006/xaml";
/// The markup-compatibility namespace (`xmlns:mc`), owner of `mc:Ignorable`.
pub const MARKUP_COMPATIBILITY_NAMESPACE: &str =
    "http://schemas.openxmlformats.org/markup-compatibility/2006";
/// URI the scanner binds to a prefix no `xmlns:` declares, so the name stays data.
pub(crate) const UNRESOLVED_PREFIX_URI: &str = "urn:uno-xaml:unresolved-prefix";

/// The highest `Windows.Foundation.UniversalApiContract` major version the core reports present.
pub const UNIVERSAL_API_CONTRACT_LEVEL: u16 = 14;

/// What an element or attribute namespace means to XAML.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum XamlNamespace<'a> {
    /// The presentation namespace, or no namespace at all.
    Presentation,
    /// The `x:` language namespace.
    Xaml,
    /// `using:<clr-namespace>`.
    Using(&'a str),
    /// The prefix was never declared.
    Unresolved,
    /// Any other URI (`mc:`, `d:`, a third-party schema URI).
    Other(&'a str),
}

/// Classifies a namespace URI. A conditional suffix (`...presentation?IsApiContractPresent(...)`)
/// is ignored here: [`ConditionalScope::decide`] has already kept or skipped the node.
pub fn classify(uri: Option<&str>) -> XamlNamespace<'_> {
    let Some(uri) = uri else {
        return XamlNamespace::Presentation;
    };
    let (base, _) = crack_conditional_xmlns(uri);
    if let Some(clr) = base.strip_prefix("using:") {
        return XamlNamespace::Using(clr);
    }
    match base {
        PRESENTATION_NAMESPACE => XamlNamespace::Presentation,
        XAML_NAMESPACE => XamlNamespace::Xaml,
        UNRESOLVED_PREFIX_URI => XamlNamespace::Unresolved,
        _ => XamlNamespace::Other(base),
    }
}

/// The CLR namespace of a `using:` URI (`using:Microsoft.UI.Xaml.Controls`).
pub fn clr_namespace(uri: &str) -> Option<&str> {
    match classify(Some(uri)) {
        XamlNamespace::Using(clr) => Some(clr),
        _ => None,
    }
}

/// The platform the core presents itself as when evaluating conditional XAML.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub enum PlatformProfile {
    /// Skia desktop (Windows, macOS, Linux): the Phase 6 target.
    #[default]
    SkiaDesktop,
    /// Desktop plus the IncludeXamlNamespaces item from Uno.UI.UnitTests.csproj.
    UnitTests,
    /// The browser (Phase 10).
    WebAssembly,
}

impl PlatformProfile {
    /// The profile of this build.
    pub const fn current() -> PlatformProfile {
        PlatformProfile::SkiaDesktop
    }

    /// Uno's `IncludeXamlNamespaces` for the target: prefixes always kept, resolved in the
    /// presentation namespace unless they alias a `using:` namespace.
    pub const fn included_prefixes(self) -> &'static [&'static str] {
        match self {
            PlatformProfile::SkiaDesktop => &[
                "not_android",
                "not_ios",
                "not_tvos",
                "desktop",
                "not_wasm",
                "not_winappsdk",
                "not_win",
            ],
            PlatformProfile::UnitTests => &[
                "not_android",
                "not_ios",
                "not_tvos",
                "desktop",
                "not_wasm",
                "not_winappsdk",
                "not_win",
                "unittests",
            ],
            PlatformProfile::WebAssembly => &[
                "not_android",
                "not_ios",
                "not_tvos",
                "not_desktop",
                "wasm",
                "not_winappsdk",
                "not_win",
            ],
        }
    }

    /// Uno's `ExcludeXamlNamespaces` for the target: prefixes always skipped.
    pub const fn excluded_prefixes(self) -> &'static [&'static str] {
        match self {
            PlatformProfile::SkiaDesktop | PlatformProfile::UnitTests => &[
                "android",
                "ios",
                "tvos",
                "not_desktop",
                "wasm",
                "winappsdk",
                "win",
            ],
            PlatformProfile::WebAssembly => &[
                "android",
                "ios",
                "tvos",
                "desktop",
                "not_wasm",
                "winappsdk",
                "win",
            ],
        }
    }
}

/// `<uri>?<predicate>` split at the first `?` (`CrackConditionalXmlns`).
pub fn crack_conditional_xmlns(uri: &str) -> (&str, Option<&str>) {
    match uri.split_once('?') {
        Some((base, predicate)) => (base, Some(predicate)),
        None => (uri, None),
    }
}

/// The built-in XAML predicates (`XamlPredicateService::m_knownXamlPredicates`).
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Predicate {
    IsApiContractPresent,
    IsApiContractNotPresent,
    IsPropertyPresent,
    IsPropertyNotPresent,
    IsTypePresent,
    IsTypeNotPresent,
}

impl Predicate {
    fn from_name(name: &str) -> Option<Predicate> {
        Some(match name {
            "IsApiContractPresent" => Predicate::IsApiContractPresent,
            "IsApiContractNotPresent" => Predicate::IsApiContractNotPresent,
            "IsPropertyPresent" => Predicate::IsPropertyPresent,
            "IsPropertyNotPresent" => Predicate::IsPropertyNotPresent,
            "IsTypePresent" => Predicate::IsTypePresent,
            "IsTypeNotPresent" => Predicate::IsTypeNotPresent,
            _ => return None,
        })
    }

    fn negated(self) -> bool {
        matches!(
            self,
            Predicate::IsApiContractNotPresent
                | Predicate::IsPropertyNotPresent
                | Predicate::IsTypeNotPresent
        )
    }

    /// Evaluates the predicate over its comma-separated arguments.
    pub fn evaluate(self, args: &[&str]) -> Result<bool, String> {
        let present = match self {
            Predicate::IsApiContractPresent | Predicate::IsApiContractNotPresent => {
                is_api_contract_present(args)?
            }
            Predicate::IsPropertyPresent | Predicate::IsPropertyNotPresent => match args {
                [ty, prop] if !ty.is_empty() && !prop.is_empty() => metadata_api::type_by_name(ty)
                    .and_then(|t| metadata_api::property_by_name(t, prop))
                    .is_some(),
                _ => {
                    return Err(format!(
                        "IsPropertyPresent takes a type name and a property name, got '{}'",
                        args.join(",")
                    ));
                }
            },
            // Present iff the API model declares the type (Uno's generator: the type exists).
            Predicate::IsTypePresent | Predicate::IsTypeNotPresent => match args {
                [ty] if !ty.is_empty() => metadata_api::type_by_name(ty).is_some(),
                _ => {
                    return Err(format!(
                        "IsTypePresent takes one type name, got '{}'",
                        args.join(",")
                    ));
                }
            },
        };
        Ok(present != self.negated())
    }
}

/// `IsApiContractPresent_Evaluate`: `(contract, major)` or `(contract, major, minor)`.
fn is_api_contract_present(args: &[&str]) -> Result<bool, String> {
    let (name, major) = match args {
        [name, major] | [name, major, _] => (*name, *major),
        _ => {
            return Err(format!(
                "IsApiContractPresent takes a contract name and a major version, got {} argument(s)",
                args.len()
            ));
        }
    };
    let parse = |v: &str| {
        v.parse::<u16>()
            .map_err(|_| format!("'{v}' is not a contract version"))
    };
    let major = parse(major)?;
    if let [_, _, minor] = args {
        parse(minor)?;
    }
    Ok(api_contract_major(name).is_some_and(|max| major <= max))
}

/// Highest major version of each known contract (Uno `ApiInformation.shared.cs`, SDK
/// 10.0.22000.0 / WinAppSDK 1.6). An unknown contract is absent.
fn api_contract_major(name: &str) -> Option<u16> {
    Some(match name {
        "Windows.Foundation.FoundationContract" => 4,
        "Windows.Foundation.UniversalApiContract" => UNIVERSAL_API_CONTRACT_LEVEL,
        "Windows.Phone.PhoneContract" => 1,
        "Windows.Networking.Connectivity.WwanContract" => 2,
        "Windows.ApplicationModel.Calls.CallsPhoneContract" => 6,
        "Windows.Services.Store.StoreContract" => 4,
        "Microsoft.UI.Xaml.Hosting.HostingContract" => 5,
        "Microsoft.Windows.ApplicationModel.Resources.MrtCoreContract" => 1,
        "Microsoft.Windows.AppLifecycle.AppLifecycleContract" => 1,
        "Uno.WinUI" => u16::MAX,
        _ => return None,
    })
}

/// Parses `<Predicate>(<arg>,...)` (`CrackConditionalPredicate`) and evaluates it.
pub fn evaluate_conditional_predicate(predicate: &str) -> Result<bool, String> {
    let malformed = || format!("malformed conditional predicate '{predicate}'");
    let (name, rest) = predicate.split_once('(').ok_or_else(malformed)?;
    let args = rest.strip_suffix(')').ok_or_else(malformed)?;
    let predicate_kind = Predicate::from_name(name.trim())
        .ok_or_else(|| format!("unknown conditional predicate '{}'", name.trim()))?;
    let args: Vec<&str> = args.split(',').map(str::trim).collect();
    predicate_kind.evaluate(&args)
}

/// Keep or skip, for one element or attribute.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Inclusion<'a> {
    /// Keep the node; resolve it in this namespace URI.
    Keep(Option<&'a str>),
    /// Drop the node (and, for an element, its whole subtree) before schema resolution.
    Skip,
}

/// Per-document conditional-XAML state: the root's `mc:Ignorable` URIs and evaluated
/// conditional namespaces. Plain data owned by one parse; nothing global.
#[derive(Debug, Default)]
pub struct ConditionalScope {
    pub profile: PlatformProfile,
    ignored_uris: HashSet<String>,
    evaluated: HashMap<String, bool>,
}

impl ConditionalScope {
    pub fn new(profile: PlatformProfile) -> ConditionalScope {
        ConditionalScope {
            profile,
            ..ConditionalScope::default()
        }
    }

    /// Records the root element's `mc:Ignorable` list (`AddIgnoredNamespaces`): each prefix
    /// declared on the root ignores its namespace URI. An undeclared prefix is not an error.
    pub fn ignore_prefixes(&mut self, ignorable: &str, root_decls: &[NamespaceDecl]) {
        for prefix in ignorable.split_ascii_whitespace() {
            if let Some(decl) = root_decls
                .iter()
                .rev()
                .find(|d| d.prefix.as_deref() == Some(prefix))
            {
                self.ignored_uris.insert(decl.uri.clone());
            }
        }
    }

    /// Evaluates a conditional namespace URI once per document. `None` when `uri` carries no
    /// predicate.
    pub fn evaluate_uri(&mut self, uri: &str) -> Result<Option<bool>, String> {
        let (_, Some(predicate)) = crack_conditional_xmlns(uri) else {
            return Ok(None);
        };
        if let Some(&present) = self.evaluated.get(uri) {
            return Ok(Some(present));
        }
        let present = evaluate_conditional_predicate(predicate)?;
        self.evaluated.insert(uri.to_owned(), present);
        Ok(Some(present))
    }

    /// Decides whether a node in `uri` (written with `prefix`) is kept. Precedence: the
    /// profile's platform prefixes (`not_win`, `wasm`, ...) as in Uno's `IsIncluded`; then a
    /// conditional namespace is decided by its predicate; then a `mc:Ignorable` namespace is
    /// skipped, unless XAML resolves it (presentation, `x:`, `using:` are never ignored, as in
    /// WinUI's `SkipNodesIfNamespaceIsIgnored`); anything else is kept, so an unknown prefix
    /// still reaches the unknown report.
    pub fn decide<'a>(
        &mut self,
        prefix: Option<&str>,
        uri: Option<&'a str>,
    ) -> Result<Inclusion<'a>, String> {
        if let Some(prefix) = prefix {
            if self.profile.included_prefixes().contains(&prefix) {
                return Ok(Inclusion::Keep(match uri {
                    Some(u) if u.starts_with("using:") => Some(u),
                    _ => Some(PRESENTATION_NAMESPACE),
                }));
            }
            if self.profile.excluded_prefixes().contains(&prefix) {
                return Ok(Inclusion::Skip);
            }
        }
        let Some(uri) = uri else {
            return Ok(Inclusion::Keep(None));
        };
        if let Some(present) = self.evaluate_uri(uri)? {
            return Ok(if present {
                Inclusion::Keep(Some(uri))
            } else {
                Inclusion::Skip
            });
        }
        if self.ignored_uris.contains(uri) && matches!(classify(Some(uri)), XamlNamespace::Other(_))
        {
            return Ok(Inclusion::Skip);
        }
        Ok(Inclusion::Keep(Some(uri)))
    }
}
