//! `Microsoft.UI.Xaml.Media.ImageSource` and `Microsoft.UI.Xaml.Media.Imaging.BitmapSource`:
//! the abstract image-source base classes and the URI normalization Uno applies to every
//! source string (LAYT-09).
//!
//! Port of:
//!   uno@2644c82a6f src/Uno.UI/UI/Xaml/Media/ImageSource.cs
//!   uno@2644c82a6f src/Uno.UI/UI/Xaml/Media/ImageSource.crossruntime.cs
//!   uno@2644c82a6f src/Uno.UI/UI/Xaml/XamlFilePathHelper.shared.cs
//!   winui@14364e6c src/dxaml/xcp/core/core/elements/imagesource.cpp
//! Implements: Microsoft.UI.Xaml.Media.ImageSource, Microsoft.UI.Xaml.Media.Imaging.BitmapSource
//! Tests: uno@2644c82a6f src/Uno.UI.UnitTests/BitmapImageTests/Given_BitmapImage.cs
//! Tests: uno@2644c82a6f src/Uno.UI.RuntimeTests/Microsoft/UI/Xaml/Media/Imaging/Given_BitmapImage.cs
//!
//! A source opens only while something subscribes to it (an `Image` in the live tree, an
//! `ImageBrush`), as WinUI decodes an image once its element is live. What it decoded is released
//! once nothing displays it and its wait ends (`pending_image_releases`); a subscriber keeps what
//! it still draws until it draws the replacement, so a changing source does not flicker
//! (Uno #25114, WinUI `CImageSource::ReloadImage`).

use std::cell::{Cell, RefCell};
use std::ffi::c_void;
use std::mem::ManuallyDrop;
use std::rc::Rc;

use uno_base::{Strong, Weak};
use uno_meta::metadata_api::TypeIndex;
use uno_meta::tables::{TYPE_BITMAPSOURCE, TYPE_DEPENDENCYOBJECT, TYPE_IMAGESOURCE};
use uno_props::handler_nesting::{self, Listener, Raised};
use uno_props::{ClassVTable, DependencyObject};
use uno_types::Uri;

use crate::image_data::{ImageData, ImageSurface};
use crate::pending_image_releases::{self, Entry, ReleaseAction};

static DEPENDENCY_OBJECT_VTABLE: ClassVTable = ClassVTable {
    type_index: TypeIndex(TYPE_DEPENDENCYOBJECT),
    ..ClassVTable::EMPTY
};

static IMAGE_SOURCE_VTABLE: ClassVTable = ClassVTable {
    type_index: TypeIndex(TYPE_IMAGESOURCE),
    base: Some(&DEPENDENCY_OBJECT_VTABLE),
    ..ClassVTable::EMPTY
};

pub(crate) static BITMAP_SOURCE_VTABLE: ClassVTable = ClassVTable {
    type_index: TypeIndex(TYPE_BITMAPSOURCE),
    base: Some(&IMAGE_SOURCE_VTABLE),
    ..ClassVTable::EMPTY
};

const MS_APPX_SCHEME: &str = "ms-appx";
const MS_RESOURCE_SCHEME: &str = "ms-resource";
const MS_RESOURCE_FILES_FOLDER: &str = "files/";

/// Entry points for `Microsoft.UI.Xaml.Media.ImageSource` (abstract in the API model).
pub struct ImageSource;

impl ImageSource {
    /// The class vtable, for base chaining (`BitmapSource` -> `ImageSource` -> `DependencyObject`).
    pub const fn class_vtable() -> &'static ClassVTable {
        &IMAGE_SOURCE_VTABLE
    }

    /// Uno `ImageSource.TryCreateUriFromString`: normalizes an app-relative or absolute source
    /// string to an absolute URI.
    ///
    /// A leading `/` or a relative string becomes `ms-appx:///…`; backslashes act as separators
    /// (as .NET's `Uri(..., UriKind.RelativeOrAbsolute)` accepts); an absolute URI is kept (with
    /// `ms-resource:///Files/…` rewritten to `ms-appx:///…`). Returns `None` for an empty or
    /// unparseable string.
    pub fn try_create_uri_from_string(url: &str) -> Option<Uri> {
        let trimmed = url.trim();
        if trimmed.is_empty() {
            return None;
        }
        // .NET's `Uri` constructor escapes spaces (`%20`) instead of rejecting them; the
        // `ms-appx` resolver percent-decodes the path again.
        let normalized = trimmed.replace('\\', "/").replace(' ', "%20");
        let prefixed = if normalized.starts_with('/') {
            format!("{MS_APPX_SCHEME}://{normalized}")
        } else {
            normalized
        };
        let parsed = Uri::parse(&prefixed).ok()?;
        let absolute = if parsed.scheme().is_empty() {
            let relative = parsed.to_string();
            let relative = relative.trim_start_matches('/');
            Uri::parse(&format!("{MS_APPX_SCHEME}:///{relative}")).ok()?
        } else {
            parsed
        };
        Some(normalize_ms_resource_files_uri(absolute))
    }
}

/// Entry points for `Microsoft.UI.Xaml.Media.Imaging.BitmapSource` (abstract in the API model).
pub struct BitmapSource;

impl BitmapSource {
    /// The class vtable, for base chaining (`BitmapImage` -> `BitmapSource` -> `ImageSource`).
    pub const fn class_vtable() -> &'static ClassVTable {
        &BITMAP_SOURCE_VTABLE
    }
}

/// Uno `XamlFilePathHelper.NormalizeMsResourceFilesUri`: rewrites the MRT local-file form
/// `ms-resource:///Files/logo.png` to `ms-appx:///logo.png`. Any other URI is returned as is;
/// an authority (another package) or a path outside `Files/` is left untouched.
pub fn normalize_ms_resource_files_uri(uri: Uri) -> Uri {
    if uri.scheme() != MS_RESOURCE_SCHEME || !uri.host().is_empty() {
        return uri;
    }
    let trimmed = uri.path().trim_start_matches('/');
    if trimmed.len() < MS_RESOURCE_FILES_FOLDER.len()
        || !trimmed[..MS_RESOURCE_FILES_FOLDER.len()].eq_ignore_ascii_case(MS_RESOURCE_FILES_FOLDER)
    {
        return uri;
    }
    let remainder = &trimmed[MS_RESOURCE_FILES_FOLDER.len()..];
    let mut rebuilt = format!("{MS_APPX_SCHEME}:///{remainder}");
    if let Some(query) = uri.query() {
        rebuilt.push('?');
        rebuilt.push_str(query);
    }
    if let Some(fragment) = uri.fragment() {
        rebuilt.push('#');
        rebuilt.push_str(fragment);
    }
    Uri::parse(&rebuilt).unwrap_or(uri)
}

// ---------------------------------------------------------------------------------------------
// Subscriptions and the decoded-data lifetime (Uno `ImageSource.crossruntime.cs`, #25114).
// ---------------------------------------------------------------------------------------------

/// What a subscriber is given each time the source opens: `(ctx, source, data)`.
pub type ImageDataHandlerFn =
    extern "C" fn(ctx: *mut c_void, source: &DependencyObject, data: &ImageData);

/// Frees a subscriber or handler context; called once when the subscription ends or the source
/// is freed.
pub type ContextReleaseFn = extern "C" fn(ctx: *mut c_void);

/// Called when the source changes what it shows (Uno `RegisterInvalidated`): `(ctx)`.
pub type InvalidatedHandlerFn = extern "C" fn(ctx: *mut c_void);

struct SubscriptionRecord {
    id: u64,
    handler: ImageDataHandlerFn,
    ctx: *mut c_void,
    release: Option<ContextReleaseFn>,
    applied_on_delivery: bool,
    /// What the subscriber draws: what it last applied, or still draws from an earlier
    /// subscription.
    shown: ImageData,
    /// What the subscriber was given and has yet to draw.
    pending: ImageData,
}

/// What the source keeps of a surface its subscriptions draw or were given, or that it replaced
/// while they did (Uno `Held`).
struct Held {
    data: ImageData,
    /// How many times the subscriptions' `shown` and `pending` refer to it.
    count: i32,
    /// How many Images drew it when they left: once nothing holds it, it waits the full delay.
    left_with: i32,
    /// Replaced, releasable and held by none: its wait to be released.
    wait: Option<Entry>,
}

struct InvalidatedRecord {
    token: u64,
    handler: InvalidatedHandlerFn,
    ctx: *mut c_void,
    release: Option<ContextReleaseFn>,
}

thread_local! {
    static NEXT_SUBSCRIPTION: Cell<u64> = const { Cell::new(1) };
}

fn next_id() -> u64 {
    NEXT_SUBSCRIPTION.with(|next| {
        let id = next.get();
        next.set(id + 1);
        id
    })
}

/// The subscription state of an image source (Uno `ImageSource` fields), kept in the concrete
/// source's class data. No method calls out: subscriber callbacks run after the borrow ends.
#[derive(Default)]
pub(crate) struct SourceCore {
    pub(crate) image_data: ImageData,
    subscriptions: Vec<SubscriptionRecord>,
    /// Whether the open in flight has yet to deliver.
    pub(crate) is_opening: bool,
    /// The current open (Uno `_opening`); bumped to cancel it.
    opening: u64,
    held: Vec<Held>,
    /// Changes whenever `image_data` is replaced.
    data_version: u64,
    /// The wait of what this source decoded while nothing subscribes to it.
    pending_release: Option<Entry>,
    /// The pixel size of what the source released because nothing displayed it, until it opens
    /// again or changes (Uno `ReleasedPixelSize`).
    pub(crate) released_pixel_size: Option<(u32, u32)>,
    /// Changes when what the source shows changes (Uno `SourceVersion`).
    pub(crate) source_version: u64,
    invalidated: Vec<InvalidatedRecord>,
}

impl Drop for SourceCore {
    fn drop(&mut self) {
        if let Some(entry) = self.pending_release.take() {
            pending_image_releases::remove(entry);
        }
        // A freed source releases what it owns, even where a surface object outlives it.
        for held in std::mem::take(&mut self.held) {
            if let Some(entry) = held.wait {
                pending_image_releases::remove(entry);
            }
            held.data.release_surface();
        }
        self.image_data.release_surface();
        for record in std::mem::take(&mut self.subscriptions) {
            if let Some(release) = record.release {
                release(record.ctx);
            }
        }
        for record in std::mem::take(&mut self.invalidated) {
            if let Some(release) = record.release {
                release(record.ctx);
            }
        }
    }
}

impl SourceCore {
    fn index_of(&self, id: u64) -> Option<usize> {
        self.subscriptions.iter().position(|record| record.id == id)
    }

    /// Uno `IsFailed`: a failure stays until the source changes; it is not retried.
    fn is_failed(&self) -> bool {
        self.image_data.is_error()
    }

    fn held_index(&mut self, data: &ImageData) -> Option<usize> {
        let surface = data.surface()?;
        if let Some(index) = self
            .held
            .iter()
            .position(|held| held.data.same_surface(Some(surface)))
        {
            return Some(index);
        }
        self.held.push(Held {
            data: data.clone(),
            count: 0,
            left_with: 0,
            wait: None,
        });
        Some(self.held.len() - 1)
    }

    /// Uno `CountHold`.
    fn count_hold(&mut self, data: &ImageData, change: i32) {
        let Some(index) = self.held_index(data) else {
            return;
        };
        let held = &mut self.held[index];
        held.count += change;
        debug_assert!(held.count >= 0, "a subscription let go of a surface it did not hold");
        if change > 0 && held.wait.is_some() {
            // Held again: it no longer waits.
            if let Some(entry) = held.wait.take() {
                pending_image_releases::remove(entry);
            }
        } else if held.count == 0
            && held.left_with == 0
            && (self.image_data.same_surface(held.data.surface()) || !held.data.is_releasable())
        {
            // The current data, or data the cache shares: nothing to wait for.
            self.held.remove(index);
        }
    }

    /// Uno `Subscription.Set`: keeps the hold counts in step with `shown` and `pending`.
    fn set(&mut self, index: usize, shown: ImageData, pending: ImageData) {
        self.count_hold(&shown, 1);
        self.count_hold(&pending, 1);
        let old_shown = std::mem::take(&mut self.subscriptions[index].shown);
        let old_pending = std::mem::take(&mut self.subscriptions[index].pending);
        self.count_hold(&old_shown, -1);
        self.count_hold(&old_pending, -1);
        self.subscriptions[index].shown = shown;
        self.subscriptions[index].pending = pending;
    }

    /// Uno `ReleaseUnheld`: starts the wait of the replaced data nothing holds anymore, the full
    /// delay, or after the pass for what a subscriber stopped drawing because it drew the
    /// replacement, unless an Image left with it.
    fn release_unheld(&mut self, source: &Weak<DependencyObject>, after_pass: bool) {
        let current = self.image_data.surface().cloned();
        for held in &mut self.held {
            if held.count > 0
                || held.wait.is_some()
                || held.data.same_surface(current.as_ref())
                || !held.data.is_releasable()
            {
                continue;
            }
            let is_after_pass = after_pass && held.left_with == 0;
            // What goes after the pass is released then anyway: counting it would have older
            // waiting images go too.
            held.wait = Some(pending_image_releases::add(
                if is_after_pass { 0 } else { held.data.byte_count() },
                ReleaseAction::Replaced(source.clone(), held.data.clone()),
                is_after_pass,
            ));
        }
    }

    /// Uno `KeepReplaced`: what a subscriber back with `surface` draws, taken back from its wait,
    /// as long as the subscriber will be given what replaced it.
    fn keep_replaced(&mut self, surface: Option<&Rc<ImageSurface>>) -> ImageData {
        let Some(surface) = surface else {
            return ImageData::Empty;
        };
        // A source that failed or was cleared gives nothing more. Without subscribers, Subscribe
        // opens the source, unless it failed.
        if !(self.is_opening
            || self.image_data.has_data()
            || (self.subscriptions.is_empty() && !self.is_failed()))
        {
            return ImageData::Empty;
        }
        if let Some(held) = self
            .held
            .iter_mut()
            .find(|held| held.data.same_surface(Some(surface)))
        {
            if held.left_with > 0 {
                held.left_with -= 1;
            }
            return held.data.clone();
        }
        if self.image_data.same_surface(Some(surface)) {
            self.image_data.clone()
        } else {
            ImageData::Empty
        }
    }

    /// Uno `ScheduleReleaseUnused`.
    fn schedule_release_unused(&mut self, source: &Weak<DependencyObject>) {
        if self.pending_release.is_none() && (self.image_data.is_releasable() || self.is_opening) {
            self.pending_release = Some(pending_image_releases::add(
                self.image_data.byte_count(),
                ReleaseAction::Unused(source.clone()),
                false,
            ));
        }
    }

    fn cancel_pending_release(&mut self) {
        if let Some(entry) = self.pending_release.take() {
            pending_image_releases::remove(entry);
        }
    }

    /// Uno `ReleaseReplaced`: nothing subscribes, so nothing holds what the source replaced.
    fn release_replaced(&mut self) {
        for held in std::mem::take(&mut self.held) {
            if let Some(entry) = held.wait {
                pending_image_releases::remove(entry);
            }
            if !self.image_data.same_surface(held.data.surface()) {
                held.data.release_surface();
            }
        }
    }

    /// Uno `ReleaseImageData`: cancels an open in flight and drops the decoded data. Data this
    /// source owns is released at once when nothing shows it, and otherwise once the subscribers
    /// have what replaces it.
    pub(crate) fn release_image_data(&mut self) {
        self.opening += 1;
        self.is_opening = false;
        if self.subscriptions.is_empty() {
            self.cancel_pending_release();
            self.release_replaced();
            self.image_data.release_surface();
        } else if self.image_data.is_releasable() {
            // The subscribers keep showing it until they have what replaces it, as WinUI keeps
            // the surface while it switches URIs (CImageSource::ReloadImage, imagesource.cpp).
            let data = self.image_data.clone();
            self.held_index(&data);
        }
        self.image_data = ImageData::Empty;
        self.data_version += 1;
    }

    /// Starts an open that takes the place of `surface`, a frame of which cannot be decoded, and
    /// returns its token. `None` when the source does not hold this surface any longer.
    ///
    /// The source is opening until [`complete`] stores the error. So a handler of `ImageFailed` that
    /// makes something subscribe does not find a source that is empty and could be loaded again.
    pub(crate) fn begin_failed_open(&mut self, surface: &Rc<ImageSurface>) -> Option<u64> {
        if self.is_opening || !self.image_data.same_surface(Some(surface)) {
            return None;
        }
        self.release_image_data();
        self.is_opening = true;
        Some(self.opening)
    }

    /// Whether `token` is still the source's open (Uno `!ct.IsCancellationRequested`).
    pub(crate) fn is_current_open(&self, token: u64) -> bool {
        self.opening == token
    }

    /// Uno `Unsubscribe`; returns the context to release once the borrow ends.
    fn unsubscribe(
        &mut self,
        source: &Weak<DependencyObject>,
        id: u64,
    ) -> Option<(Option<ContextReleaseFn>, *mut c_void)> {
        let index = self.index_of(id)?;
        let record = self.subscriptions.remove(index);
        // An Image keeps drawing what it drew off the tree, and may come back with it.
        if !record.applied_on_delivery
            && record.shown.is_releasable()
            && let Some(held) = self.held_index(&record.shown)
        {
            self.held[held].left_with += 1;
        }
        self.count_hold(&record.shown, -1);
        self.count_hold(&record.pending, -1);
        self.release_unheld(source, false);
        if self.subscriptions.is_empty() {
            self.schedule_release_unused(source);
        }
        Some((record.release, record.ctx))
    }
}

/// A subscriber's link to its source (Uno `ImageSource.Subscription`). Dropping it ends the
/// subscription, so a subscriber that is freed (a brush nothing references) lets the source
/// release what it drew; the source never keeps the subscriber alive.
pub struct Subscription {
    source: Weak<DependencyObject>,
    id: u64,
}

impl Subscription {
    /// Uno `Subscription.Applied`: the subscriber now draws `data`, the data it was last given
    /// (or an empty image once it draws nothing), so what it drew before can be released.
    pub fn applied(&self, data: &ImageData) {
        let Some(source) = self.source.upgrade() else {
            return;
        };
        let weak = self.source.clone();
        crate::bitmap_image::with_core(&source, |core| {
            if let Some(index) = core.index_of(self.id) {
                core.set(index, data.clone(), ImageData::Empty);
                core.release_unheld(&weak, true);
            }
        });
    }

    /// Whether the subscription has not ended.
    pub fn is_active(&self) -> bool {
        self.source.upgrade().is_some_and(|source| {
            crate::bitmap_image::with_core(&source, |core| core.index_of(self.id).is_some())
                .unwrap_or(false)
        })
    }

    /// Ends the subscription (Uno `Dispose`); also run on drop.
    pub fn dispose(&self) {
        let Some(source) = self.source.upgrade() else {
            return;
        };
        let weak = self.source.clone();
        let released = crate::bitmap_image::with_core(&source, |core| core.unsubscribe(&weak, self.id))
            .flatten();
        if let Some((Some(release), ctx)) = released {
            release(ctx);
        }
    }
}

impl Drop for Subscription {
    fn drop(&mut self) {
        self.dispose();
    }
}

enum OnSubscribe {
    Nothing,
    Deliver(ImageData),
    Open,
}

/// Uno `ImageSource.Subscribe`: `handler(ctx, source, data)` runs each time the source opens.
///
/// `shown` is what the subscriber still draws from an earlier subscription (an `Image` back in
/// the tree): while the source has data or is opening it is kept until the subscriber draws what
/// replaced it; once the source failed or was cleared, the subscriber is given an empty image.
/// `applied_on_delivery` says whether the subscriber draws what it is given at once (a brush);
/// one that draws it later (an `Image`, when measured) calls [`Subscription::applied`] then.
pub fn subscribe(
    source: &Strong<DependencyObject>,
    handler: ImageDataHandlerFn,
    ctx: *mut c_void,
    release: Option<ContextReleaseFn>,
    shown: Option<&Rc<ImageSurface>>,
    applied_on_delivery: bool,
) -> Subscription {
    debug_assert!(
        shown.is_none() || !applied_on_delivery,
        "only a subscriber that draws later passes what it still draws"
    );
    let id = next_id();
    let subscription = Subscription {
        source: source.downgrade(),
        id,
    };
    let action = crate::bitmap_image::with_core(source, |core| {
        let kept = core.keep_replaced(shown);
        core.subscriptions.push(SubscriptionRecord {
            id,
            handler,
            ctx,
            release,
            applied_on_delivery,
            shown: ImageData::Empty,
            pending: ImageData::Empty,
        });
        let index = core.subscriptions.len() - 1;
        core.set(index, kept, ImageData::Empty);
        core.cancel_pending_release();
        if core.image_data.has_data() {
            OnSubscribe::Deliver(core.image_data.clone())
        } else if core.subscriptions.len() == 1 && !core.is_opening && !core.is_failed() {
            OnSubscribe::Open
        } else if shown.is_some() && !core.is_opening {
            // The source failed or was cleared while the subscriber was away: it gets an empty
            // image, not the error (attaching to a source that already failed raises nothing).
            OnSubscribe::Deliver(ImageData::Empty)
        } else {
            OnSubscribe::Nothing
        }
    });
    match action {
        Some(OnSubscribe::Deliver(data)) => deliver(source, id, &data),
        Some(OnSubscribe::Open) => open(source),
        _ => {
            if action.is_none() {
                // Not an image source with subscription state: nothing to deliver, ever.
                if let Some(release) = release {
                    release(ctx);
                }
            }
        }
    }
    subscription
}

/// Uno `Subscription.Deliver`.
fn deliver(source: &Strong<DependencyObject>, id: u64, data: &ImageData) {
    let call = crate::bitmap_image::with_core(source, |core| {
        let index = core.index_of(id)?;
        let record = &core.subscriptions[index];
        let (handler, ctx) = (record.handler, record.ctx);
        // Before the callback, which may change the source and so be given newer data.
        if record.applied_on_delivery {
            core.set(index, data.clone(), ImageData::Empty);
        } else {
            let shown = record.shown.clone();
            core.set(index, shown, data.clone());
        }
        Some((handler, ctx))
    })
    .flatten();
    if let Some((handler, ctx)) = call
        && let Some(_nested) = handler_nesting::enter(
            Raised::Text("The handlers of ImageSource.Subscribe keep calling each other."),
            handler as usize,
            ctx.addr(),
            Some(source),
            Listener::Framework,
        )
    {
        handler(ctx, source, data);
    }
}

/// Uno `ImageSource.Open`: starts an open of the source's current content.
pub(crate) fn open(source: &Strong<DependencyObject>) {
    let token = crate::bitmap_image::with_core(source, |core| {
        core.opening += 1;
        core.is_opening = true;
        core.opening
    });
    if let Some(token) = token {
        crate::bitmap_image::try_open(source, token);
    }
}

/// Uno `Open.Complete`: only an open still current updates the source; a superseded one releases
/// what it produced.
pub(crate) fn complete(source: &Strong<DependencyObject>, token: u64, data: ImageData) {
    let current = crate::bitmap_image::with_core(source, |core| {
        if core.is_current_open(token) {
            core.is_opening = false;
            true
        } else {
            if !data.same_surface(core.image_data.surface()) {
                data.release_surface();
            }
            false
        }
    })
    .unwrap_or(false);
    if current {
        on_opened(source, data);
    }
}

/// Uno `OnOpened`: listeners still subscribed get the data, and only while it is still the
/// source's; the ones a change skipped keep what they had.
fn on_opened(source: &Strong<DependencyObject>, data: ImageData) {
    let weak = source.downgrade();
    let Some((version, ids)) = crate::bitmap_image::with_core(source, |core| {
        core.image_data = data.clone();
        core.released_pixel_size = None;
        core.data_version += 1;
        (
            core.data_version,
            core.subscriptions.iter().map(|record| record.id).collect::<Vec<_>>(),
        )
    }) else {
        return;
    };
    for id in ids {
        let stale = crate::bitmap_image::with_core(source, |core| core.data_version != version)
            .unwrap_or(true);
        if stale {
            break;
        }
        deliver(source, id, &data);
    }
    crate::bitmap_image::with_core(source, |core| {
        core.release_unheld(&weak, true);
        // A decode that completed while nothing subscribes waits in place of the open.
        if let Some(entry) = core.pending_release {
            pending_image_releases::resize(entry, core.image_data.byte_count());
        } else if core.subscriptions.is_empty() {
            core.schedule_release_unused(&weak);
        }
    });
}

/// Uno `InvalidateSource`: drops the data and opens the new content for the subscribers.
pub(crate) fn invalidate_source(source: &Strong<DependencyObject>) {
    let reopen = crate::bitmap_image::with_core(source, |core| {
        core.release_image_data();
        core.released_pixel_size = None;
        core.source_version += 1;
        !core.subscriptions.is_empty()
    })
    .unwrap_or(false);
    if reopen {
        open(source);
    }
}

/// Uno `Dispose` (`UnloadImageData` + `ReopenForSubscribers`): drops what the source decoded;
/// what still displays it keeps its pixels until the source is opened again for it.
pub(crate) fn dispose(source: &Strong<DependencyObject>) {
    let reopen = crate::bitmap_image::with_core(source, |core| {
        core.release_image_data();
        !core.subscriptions.is_empty()
    })
    .unwrap_or(false);
    if reopen {
        open(source);
    }
}

/// Uno `ReleaseUnused`, run when the wait of an unused source ends.
pub(crate) fn release_unused(source: &Strong<DependencyObject>) {
    crate::bitmap_image::with_core(source, |core| {
        core.pending_release = None;
        // An open nothing waits for is stopped; data shared through the cache stays.
        if core.is_opening || core.image_data.is_releasable() {
            if let Some(surface) = core.image_data.surface() {
                core.released_pixel_size = Some(surface.size());
            }
            core.release_image_data();
        }
    });
}

/// The end of a replaced surface's wait: the source forgets it (Uno `_held?.Remove(surface)`).
pub(crate) fn forget_held(source: &Strong<DependencyObject>, data: &ImageData) {
    crate::bitmap_image::with_core(source, |core| {
        core.held.retain(|held| !held.data.same_surface(data.surface()));
    });
}

/// Uno `RegisterInvalidated`: `handler(ctx)` runs whenever the source changes what it shows.
pub fn add_invalidated_handler(
    source: &DependencyObject,
    handler: InvalidatedHandlerFn,
    ctx: *mut c_void,
    release: Option<ContextReleaseFn>,
) -> u64 {
    let token = next_id();
    let added = crate::bitmap_image::with_core(source, |core| {
        core.invalidated.push(InvalidatedRecord {
            token,
            handler,
            ctx,
            release,
        });
    });
    if added.is_none()
        && let Some(release) = release
    {
        release(ctx);
    }
    token
}

/// Removes an invalidated handler; its context is released.
pub fn remove_invalidated_handler(source: &DependencyObject, token: u64) {
    let removed = crate::bitmap_image::with_core(source, |core| {
        let index = core.invalidated.iter().position(|record| record.token == token)?;
        Some(core.invalidated.remove(index))
    })
    .flatten();
    if let Some(record) = removed
        && let Some(release) = record.release
    {
        release(record.ctx);
    }
}

/// Uno `InvalidateImageSource`.
pub(crate) fn raise_invalidated(source: &DependencyObject) {
    let snapshot: Vec<(u64, InvalidatedHandlerFn, *mut c_void)> =
        crate::bitmap_image::with_core(source, |core| {
            core.invalidated
                .iter()
                .map(|record| (record.token, record.handler, record.ctx))
                .collect()
        })
        .unwrap_or_default();
    for (token, handler, ctx) in snapshot {
        let registered = crate::bitmap_image::with_core(source, |core| {
            core.invalidated.iter().any(|record| record.token == token)
        })
        .unwrap_or(false);
        if registered
            && let Some(_nested) = handler_nesting::enter(
                Raised::Text("The handlers of ImageSource.Invalidated keep calling each other."),
                handler as usize,
                ctx.addr(),
                Some(source),
                Listener::Framework,
            )
        {
            handler(ctx);
        }
    }
}

thread_local! {
    /// The subscriptions `force_load` keeps until their first delivery.
    /// It is leaked when the thread ends, as `PENDING` in `event_manager.rs`.
    static FORCE_LOADS: ManuallyDrop<RefCell<Vec<(usize, Subscription)>>> =
        const { ManuallyDrop::new(RefCell::new(Vec::new())) };
    static NEXT_FORCE_LOAD: Cell<usize> = const { Cell::new(1) };
}

/// The first delivery completes the call's subscription (Uno `ForceLoad.OnChanged`).
extern "C" fn force_loaded(ctx: *mut c_void, _source: &DependencyObject, _data: &ImageData) {
    let id = ctx.addr();
    let done = FORCE_LOADS.with(|loads| {
        let mut loads = loads.borrow_mut();
        let index = loads.iter().position(|(key, _)| *key == id)?;
        Some(loads.remove(index))
    });
    drop(done);
}

/// Uno `BitmapSource.ForceLoad` after `SetSourceCore`: the new content is opened with a
/// subscription of the call's own, so it opens even when nothing displays the source. That
/// subscription ends at its first delivery: at once when the source already had data (Uno's
/// `SetSourceAsync` completes on the data the source already has), else once the new content
/// opened.
pub(crate) fn force_load(source: &Strong<DependencyObject>) {
    let had_data =
        crate::bitmap_image::with_core(source, |core| core.image_data.has_data()).unwrap_or(false);
    let id = NEXT_FORCE_LOAD.with(|next| {
        let id = next.get();
        next.set(id + 1);
        id
    });
    let own = subscribe(
        source,
        force_loaded,
        std::ptr::without_provenance_mut(id),
        None,
        None,
        true,
    );
    invalidate_source(source);
    if !had_data && own.is_active() {
        FORCE_LOADS.with(|loads| loads.borrow_mut().push((id, own)));
    }
}
