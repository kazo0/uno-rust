//! Image sources, `ms-appx:///` asset resolution and image decoding through the `uno-gfx`
//! seam (LAYT-09, D-10).
//!
//! Port of:
//!   uno@2644c82a6f src/Uno.UI/UI/Xaml/Media/ImageSource.cs
//!   uno@2644c82a6f src/Uno.UI/UI/Xaml/Media/ImageSource.crossruntime.cs
//!   uno@2644c82a6f src/Uno.UI/UI/Xaml/Media/Imaging/BitmapImage.cs
//!   uno@2644c82a6f src/Uno.WinRT/Helpers/PlatformImageHelpers.skia.cs
//!   winui@14364e6c src/dxaml/xcp/core/core/elements/imagesource.cpp
//!   winui@14364e6c src/dxaml/xcp/core/core/elements/imagebase.cpp
//! Implements: Microsoft.UI.Xaml.Media.ImageSource, Microsoft.UI.Xaml.Media.Imaging.BitmapSource,
//! Microsoft.UI.Xaml.Media.Imaging.BitmapImage
//!
//! The core never reads files, opens sockets or blocks to load an image or a font (D-18,
//! T-03-23): a host-installed [`AssetLoader`] receives the normalized package-relative path and
//! completes the request on the UI thread through [`complete_load`]. Decoding goes through the
//! `uno-gfx` [`ImageEncoderDecoder`] seam.

#![forbid(unsafe_code)]

pub mod animated_frames;
pub mod asset_loader;
pub mod bitmap_image;
mod exif_orientation;
pub mod image_data;
pub mod image_source;
pub mod ms_appdata;
pub mod ms_appx;
pub mod package_provider;
pub mod pending_image_releases;
pub mod wic_animated_gif_decoder;

pub use animated_frames::{AnimatedFrames, FrameClock, MAX_MISSED_FRAMES, MIN_FRAME_DURATION_MS};
pub use asset_loader::{
    AssetLoadFn, AssetLoader, LoadError, complete_load, display_scale, install_asset_loader,
    install_image_decoder, request_asset, request_path, set_display_scale, take_asset_result,
    uninstall_asset_loader, uninstall_image_decoder,
};
pub use bitmap_image::{
    BitmapImage, enable_bitmap_image_cache, set_enable_bitmap_image_cache, ImageFailedEventArgs, ImageFailedHandlerFn, ImageHandlerReleaseFn,
    ImageHandlerToken, ImageOpenedHandlerFn,
};
pub use image_data::{ImageData, ImageSurface};
pub use image_source::{
    BitmapSource, ContextReleaseFn, ImageDataHandlerFn, ImageSource, InvalidatedHandlerFn, Subscription,
    add_invalidated_handler, remove_invalidated_handler, subscribe,
};
pub use ms_appx::{
    AssetError, KNOWN_SCALES, PackagePath, ResolveError, resolve, resolve_package_asset,
    scale_candidates,
};
pub use package_provider::{
    PackageBytesFn, PackageLookupFn, install_package_bytes_provider, install_package_provider,
};
pub use wic_animated_gif_decoder::WicAnimatedGifDecoder;
