//! Tegnelisten for algebraobjektene.

use crate::store::{Object, Shape, StoreEnv, check};
use crate::{DrawItem, Sampler, Style, Viewport};

const POINT_SIZE: f32 = 10.0;

fn style(object: &Object) -> Style {
    Style {
        color: object.color.clone(),
        width: object.line_width,
        dash: None,
        fill_opacity: 0.0,
        point_size: POINT_SIZE,
    }
}

/// Kurvene først, så punktene, slik at punktene ligger øverst.
pub(crate) fn objects(all: &[Object], sampler: &dyn Sampler, vp: &Viewport) -> Vec<DrawItem> {
    let env = StoreEnv::new(all);
    let mut curves = Vec::new();
    let mut points = Vec::new();
    for object in all.iter().filter(|o| o.visible && check(all, o).is_none()) {
        let id = Some(object.id);
        match object.shape() {
            Shape::Graph { param, body } => {
                for line in sampler.sample(&|x| env.at(param, body, x), vp) {
                    curves.push(DrawItem::Polyline {
                        points: line,
                        style: style(object),
                        object: id,
                    });
                }
            }
            Shape::Vertical { value } => {
                if let Ok(x) = env.eval(value)
                    && x.is_finite()
                {
                    curves.push(DrawItem::Polyline {
                        points: vec![[x, vp.ymin], [x, vp.ymax]],
                        style: style(object),
                        object: id,
                    });
                }
            }
            Shape::Points(list) => {
                let single = list.len() == 1;
                for (x, y) in list {
                    if let (Ok(x), Ok(y)) = (env.eval(x), env.eval(y))
                        && x.is_finite()
                        && y.is_finite()
                    {
                        points.push(DrawItem::Point {
                            pos: [x, y],
                            style: style(object),
                            label: object.name().filter(|_| single).map(str::to_owned),
                            object: id,
                            draggable: object.draggable(),
                        });
                    }
                }
            }
            Shape::None => {}
        }
    }
    curves.append(&mut points);
    curves
}
