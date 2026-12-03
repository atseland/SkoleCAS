//! 3D: flater, kurver og 3D-geometri med tegnelister for 3D-visningen.
//!
//! Alt regnes ut her; frontend får ferdige trekantnett, polylinjer, punkter og tekst i en
//! [`Scene3`]. Koordinatsystemet er høyrehendt med z oppover.
//!
//! ```
//! use skolecas_expr::EmptyEnv;
//! use skolecas_space::{Quality, Scene3, Style3, ViewBox, classify, tessellate};
//!
//! let view = ViewBox::default();
//! let input = classify(&skolecas_expr::parse("z = sin(x) cos(y)").unwrap(), &EmptyEnv).unwrap();
//! let mut scene = Scene3::new(view);
//! scene.items.extend(
//!     tessellate(&input.kind, &EmptyEnv, &view, &Quality::default(), &Style3::default(), Some(1))
//!         .unwrap(),
//! );
//! assert_eq!(scene.items.len(), 1);
//! ```

mod analytic;
mod env;
mod error;
mod geom;
mod implicit;
mod input;
mod mesh;
mod sample;
mod scene;
mod solid;
mod surface;
mod vec;
mod view;

pub use analytic::{
    LineLine, LinePlane, LineSphere, PlanePlane, PlaneSphere, angle_between, angle_line_line,
    angle_line_plane, angle_plane_plane, closest_points, distance_line_line, distance_line_plane,
    distance_plane_plane, distance_point_line, distance_point_plane, distance_point_segment,
    line_line, line_plane, line_sphere, plane_plane, plane_sphere, project_line_on_plane,
    project_on_line, project_on_plane, reflect_line, reflect_plane, reflect_point,
    reflect_point_in_line, reflect_sphere, reflect_vector, segment_plane, sphere_sphere,
};
pub use error::SpaceError;
pub use geom::{Circle3, EPS, Line3, Plane, Polygon3, Segment3, Sphere, parallel};
pub use implicit::implicit_surface;
pub use input::{Input3, Kind3, classify, eval_point};
pub use mesh::{
    Mesh3, cone_mesh, cylinder_mesh, plane_mesh, polygon_mesh, polyhedron_mesh, sphere_mesh,
};
pub use sample::parametric_curve;
pub use scene::{AxisOptions, Item3, Quality, Scene3, Style3, axes, tessellate, tick_step};
pub use solid::{Cone, Cylinder, Polyhedron, Regular};
pub use surface::{Grid, function_surface, parametric_surface};
pub use vec::{Point3, Vec3};
pub use view::ViewBox;
