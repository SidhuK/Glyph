use std::{cmp::Reverse, ops::Range};

pub struct Covering<'a> {
    ranges: Vec<&'a Range<usize>>,
    by_start: Vec<usize>,
    active: Vec<usize>,
}

impl<'a> Covering<'a> {
    pub fn new(ranges: impl Iterator<Item = &'a Range<usize>>) -> Self {
        let ranges: Vec<_> = ranges.collect();
        let mut by_start: Vec<usize> = (0..ranges.len()).collect();
        by_start.sort_by_key(|index| Reverse(ranges[*index].start));
        Self {
            ranges,
            by_start,
            active: Vec::new(),
        }
    }

    pub fn at(&mut self, byte: usize) -> &[usize] {
        let ranges = &self.ranges;
        self.active.retain(|index| ranges[*index].end > byte);
        while let Some(index) = self.by_start.pop_if(|index| ranges[*index].start <= byte) {
            if ranges[index].end > byte {
                let place = self.active.partition_point(|other| *other < index);
                self.active.insert(place, index);
            }
        }
        &self.active
    }
}

#[cfg(test)]
mod tests {
    use super::Covering;

    #[test]
    fn the_ranges_over_a_byte_come_in_their_own_order() {
        let ranges = [4..6, 0..9, 2..2, 5..7, 1..3];
        let mut covering = Covering::new(ranges.iter());
        for byte in 0..10 {
            let over = (0..ranges.len()).filter(|index| ranges[*index].contains(&byte));
            assert_eq!(covering.at(byte), over.collect::<Vec<_>>(), "{byte}");
        }
    }
}
