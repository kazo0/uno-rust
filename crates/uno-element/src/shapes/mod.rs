//! `Microsoft.UI.Xaml.Shapes` (LAYT-07): the `Shape` base and the concrete shapes.

pub mod ellipse;
pub mod line;
pub mod path;
pub mod polygon;
pub mod polyline;
pub mod rectangle;
pub mod shape;

pub use ellipse::Ellipse;
pub use line::Line;
pub use path::{Path, PathDataError};
pub use polygon::Polygon;
pub use polyline::Polyline;
pub use rectangle::Rectangle;
pub use shape::Shape;
