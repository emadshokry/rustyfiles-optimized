// Normalized pad units. Re-anchor on each step, reversal or change of axis.
#[derive(Default)]
pub struct Motion {
    last: Option<(i32, i32)>,
    delta: [i32; 2],
    vertical: usize,
}

impl Motion {
    pub fn feed(&mut self, point: Option<(i32, i32)>) -> Option<usize> {
        let Some((x, y)) = point else {
            *self = Self::default();
            return None;
        };
        let (a, b) = self.last.replace((x, y))?;
        let step = [x - a, y - b];
        if step.iter().any(|v| v.abs() > 300) {
            self.delta = [0; 2];
            return None;
        }
        for (sum, d) in self.delta.iter_mut().zip(step) {
            if d.abs() > 3 && d.signum() != sum.signum() {
                *sum = 0;
            }
            *sum += d;
        }
        let [dx, dy] = self.delta;
        let id = if dx.abs() >= 75 && dx.abs() * 4 > dy.abs() * 5 {
            if dx > 0 { 1 } else { 2 }
        } else if dy.abs() >= 95 && dy.abs() * 4 > dx.abs() * 5 {
            if dy < 0 { 3 } else { 4 }
        } else {
            return None;
        };
        self.delta = [0; 2];
        if id == self.vertical {
            return None;
        }
        self.vertical = if id >= 3 { id } else { 0 };
        Some(id)
    }
}

#[test]
fn continuous_turns() {
    let mut m = Motion::default();
    let ids: Vec<_> = [
        (500, 500),
        (500, 390),
        (500, 280),
        (580, 280),
        (670, 280),
        (580, 280),
        (580, 400),
        (580, 520),
        (580, 400),
    ]
    .into_iter()
    .filter_map(|p| m.feed(Some(p)))
    .collect();
    assert_eq!(ids, [3, 1, 1, 2, 4, 3]);
    assert_eq!(m.feed(None), None);
    assert_eq!(m.feed(Some((150, 150))), None);
    assert_eq!(m.feed(Some((155, 260))), Some(4));
}

#[test]
fn small_drift_and_contact_changes() {
    let mut m = Motion::default();
    for p in [(500,500),(505,504),(510,510),(498,500),(550,550)] {
        assert_eq!(m.feed(Some(p)),None);
    }
    m.feed(None);
    assert_eq!(m.feed(Some((800,250))),None);
    assert_eq!(m.feed(Some((802,350))),Some(4));
    assert_eq!(m.feed(Some((805,470))),None);
    assert_eq!(m.feed(Some((807,360))),Some(3));
}
