use glyph_core::connections::ConnectionsGraph;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum RouteEnd {
    From,
    To,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Route {
    pub is_picking: bool,
    from: Option<String>,
    to: Option<String>,
}

fn known<'a>(id: &'a Option<String>, graph: &ConnectionsGraph) -> Option<&'a str> {
    id.as_deref().filter(|id| graph.position(id).is_some())
}

impl Route {
    pub fn pick(&mut self, id: &str, end: RouteEnd) {
        self.is_picking = true;
        let id = id.to_owned();
        match end {
            RouteEnd::From => {
                self.to = self.to.take().filter(|to| *to != id);
                self.from = Some(id);
            }
            RouteEnd::To if self.from.as_ref() != Some(&id) => self.to = Some(id),
            RouteEnd::To => {}
        }
    }

    pub fn start(&mut self, id: &str) {
        *self = Self {
            is_picking: true,
            from: Some(id.to_owned()),
            to: None,
        };
    }

    pub fn clear(&mut self) {
        (self.from, self.to) = (None, None);
    }

    pub fn from<'a>(&'a self, graph: &ConnectionsGraph) -> Option<&'a str> {
        known(&self.from, graph)
    }

    pub fn to<'a>(&'a self, graph: &ConnectionsGraph) -> Option<&'a str> {
        known(&self.to, graph)
    }

    pub fn steps(&self, graph: &ConnectionsGraph) -> Option<Vec<usize>> {
        let from = graph.position(self.from.as_deref()?)?;
        let to = graph.position(self.to.as_deref()?)?;
        graph.shortest_path(from, to)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_two_ends_never_meet() {
        let mut route = Route::default();
        route.pick("a", RouteEnd::From);
        route.pick("a", RouteEnd::To);
        assert_eq!(route.to, None);
        route.pick("b", RouteEnd::To);
        route.pick("b", RouteEnd::From);
        assert_eq!((route.from.as_deref(), route.to), (Some("b"), None));
        assert!(route.is_picking);
    }
}
