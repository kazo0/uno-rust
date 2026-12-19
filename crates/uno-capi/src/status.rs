//! Unified status codes and the thread-local last-error message for the C ABI (ABI-01).
//!
//! The first five values keep SPIKE-08's published codes (`UNO_OK` and the four errors
//! already in `bindings/c/uno_generic.h`); new codes append in negative order so existing
//! bindings never change meaning (RESEARCH Pitfall 9).

use std::cell::RefCell;

use uno_appmodel::ApiError;
use uno_element::ActivationError;
use uno_meta::dynamic_metadata::MetaError;
use uno_props::PropertyError;

/// Success.
pub const UNO_OK: i32 = 0;
/// No type exists with the given ID or name.
pub const UNO_ERR_UNKNOWN_TYPE: i32 = -1;
/// No property exists with the given ID, or it is not declared on the object's type.
pub const UNO_ERR_UNKNOWN_PROPERTY: i32 = -2;
/// A caller-supplied output buffer is too small for the result.
pub const UNO_ERR_BUFFER_TOO_SMALL: i32 = -3;
/// A required pointer argument is null.
pub const UNO_ERR_NULL_POINTER: i32 = -4;
/// The handle was never issued or its object has been released.
pub const UNO_ERR_STALE_HANDLE: i32 = -5;
/// A panic occurred inside the core; it was caught at the boundary.
pub const UNO_ERR_PANIC: i32 = -6;
/// The call was made from a thread other than the UI thread.
pub const UNO_ERR_WRONG_THREAD: i32 = -7;
/// The value's kind does not match the property's declared kind.
pub const UNO_ERR_TYPE_MISMATCH: i32 = -8;
/// The type is abstract, static, or has no implementation yet.
pub const UNO_ERR_NOT_ACTIVATABLE: i32 = -9;
/// The property is read-only.
pub const UNO_ERR_READ_ONLY: i32 = -10;
/// An argument is malformed (for example, invalid UTF-8 or an unknown token).
pub const UNO_ERR_INVALID_ARGUMENT: i32 = -11;
/// `uno_init` has not been called on this thread.
pub const UNO_ERR_NOT_INITIALIZED: i32 = -12;
/// The member is in the unsupported list (D-08); `uno_last_error` names `Type.Member`.
pub const UNO_ERR_NOT_SUPPORTED: i32 = -13;
/// XAML text did not load; `uno_last_error` holds `file:line:column: message`.
pub const UNO_ERR_XAML_PARSE: i32 = -14;

/// First ID of the runtime-allocated type and property ranges (`uno_meta::DYNAMIC_BASE`).
pub const UNO_DYNAMIC_BASE: u32 = 0x4000_0000;
const _: () = assert!(UNO_DYNAMIC_BASE == uno_meta::dynamic_metadata::DYNAMIC_BASE);

thread_local! {
    static LAST_ERROR: RefCell<String> = const { RefCell::new(String::new()) };
}

/// Records the last failure message for this thread and returns `code`.
pub fn fail(code: i32, message: impl Into<String>) -> i32 {
    LAST_ERROR.with(|slot| *slot.borrow_mut() = message.into());
    code
}

/// The last failure message recorded on this thread (empty when none).
pub fn last_error() -> String {
    LAST_ERROR.with(|slot| slot.borrow().clone())
}

/// Maps an activation failure to its status code and records its message.
pub fn map_activation_error(error: ActivationError) -> i32 {
    let code = match error {
        ActivationError::UnknownType => UNO_ERR_UNKNOWN_TYPE,
        ActivationError::NotActivatable => UNO_ERR_NOT_ACTIVATABLE,
    };
    fail(code, error.to_string())
}

/// Maps a property-system failure to its status code and records its message.
pub fn map_property_error(error: PropertyError) -> i32 {
    let code = match error {
        PropertyError::TypeMismatch => UNO_ERR_TYPE_MISMATCH,
        PropertyError::ReadOnly => UNO_ERR_READ_ONLY,
        PropertyError::NotOnType | PropertyError::UnknownProperty => UNO_ERR_UNKNOWN_PROPERTY,
        PropertyError::Duplicate
        | PropertyError::Exhausted
        | PropertyError::InvalidSource
        | PropertyError::AlreadyParented
        | PropertyError::Cycle
        | PropertyError::InvalidValue => UNO_ERR_INVALID_ARGUMENT,
    };
    fail(code, error.to_string())
}

/// Maps a metadata registration failure to its status code and records its message.
pub fn map_meta_error(error: MetaError) -> i32 {
    let code = match error {
        MetaError::UnknownType => UNO_ERR_UNKNOWN_TYPE,
        MetaError::DuplicateName | MetaError::Exhausted => UNO_ERR_INVALID_ARGUMENT,
    };
    fail(code, error.to_string())
}

/// Maps an APP-05 member failure to its status code and records its message. A
/// `NotSupported` failure records `Type.Member is not supported`.
pub fn map_api_error(error: ApiError) -> i32 {
    let code = match error {
        ApiError::NotSupported(_) => UNO_ERR_NOT_SUPPORTED,
        ApiError::InvalidArgument(_) | ApiError::NotFound(_) | ApiError::AccessDenied(_) => {
            UNO_ERR_INVALID_ARGUMENT
        }
    };
    fail(code, error.to_string())
}

/// Whether the model member `member_id` (a property or method ID) is supported: `UNO_OK`, or
/// `UNO_ERR_NOT_SUPPORTED` with the last error naming `Type.Member` when the model flags it
/// unsupported (D-08), or `UNO_ERR_UNKNOWN_PROPERTY` when no member has that ID.
pub fn member_status(member_id: u32) -> i32 {
    use uno_meta::tables::{TYPES, UNSUPPORTED_MEMBERS};
    if let Ok(index) = UNSUPPORTED_MEMBERS.binary_search_by_key(&member_id, |&(id, _)| id) {
        let (_, name) = UNSUPPORTED_MEMBERS[index];
        return fail(UNO_ERR_NOT_SUPPORTED, format!("{name} is not supported"));
    }
    let known = TYPES.iter().any(|t| {
        t.properties.iter().any(|p| p.id == member_id) || t.methods.iter().any(|m| m.id == member_id)
    });
    if known {
        UNO_OK
    } else {
        fail(UNO_ERR_UNKNOWN_PROPERTY, format!("no member has ID {member_id}"))
    }
}
