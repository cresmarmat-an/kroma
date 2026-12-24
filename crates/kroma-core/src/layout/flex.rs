//! Shares the space along one line between the children on it.

/// What one child brings to the line.
#[derive(Clone, Copy, Debug, Default)]
pub(super) struct Item {
    /// The length it wants before free space is shared out.
    pub base: f32,
    /// Its share of space left over. Zero keeps the base length.
    pub grow: f32,
    /// The part of its base length it can give up when the line is too long.
    pub spare: f32,
    /// Never shorter than this.
    pub min: f32,
    /// Never longer than this. The minimum wins when they disagree.
    pub max: f32,
    /// The answer.
    pub length: f32,
}

impl Item {
    fn clamp(&self, length: f32) -> f32 {
        length.min(self.max).max(self.min)
    }

    // A long child gives up more pixels than a short one, so both lose the same share.
    fn weight(&self, growing: bool) -> f32 {
        if growing { self.grow } else { self.spare }
    }
}

/**
    Fills in every item's `length` so that together they match `available`, as far as their limits
    allow. An item that hits a limit is settled there, and the rest share what remains.
*/
pub(super) fn share(items: &mut [Item], available: f32) {
    let wanted: f32 = items.iter().map(|item| item.clamp(item.base)).sum();
    let growing = wanted < available;
    let mut open: Vec<usize> = Vec::with_capacity(items.len());
    for (index, item) in items.iter_mut().enumerate() {
        let hypothetical = item.clamp(item.base);
        let wrong_way = if growing {
            item.base > hypothetical
        } else {
            item.base < hypothetical
        };
        item.length = hypothetical;
        if item.weight(growing) > 0.0 && !wrong_way {
            open.push(index);
        }
    }

    while !open.is_empty() {
        let settled: f32 = items
            .iter()
            .enumerate()
            .filter(|(index, _)| !open.contains(index))
            .map(|(_, item)| item.length)
            .sum();
        let base: f32 = open.iter().map(|&index| items[index].base).sum();
        let weight: f32 = open.iter().map(|&index| items[index].weight(growing)).sum();
        let mut free = available - settled - base;
        // Shares that add up to less than one only claim that part of the space.
        if growing && weight < 1.0 {
            free = free.min((available - settled - base) * weight);
        }

        let mut violation = 0.0;
        for &index in &open {
            let item = &mut items[index];
            let target = item.base + free * item.weight(growing) / weight;
            item.length = item.clamp(target);
            violation += item.length - target;
        }
        let before = open.len();
        open.retain(|&index| {
            let item = &items[index];
            let target = item.base + free * item.weight(growing) / weight;
            let moved = item.length - target;
            // Settle only the side that was wrong overall. The other side may recover.
            !(violation == 0.0
                || (violation > 0.0 && moved > 0.0)
                || (violation < 0.0 && moved < 0.0))
        });
        if open.len() == before {
            break;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn item(base: f32, grow: f32) -> Item {
        Item {
            base,
            grow,
            spare: base,
            min: 0.0,
            max: f32::INFINITY,
            length: 0.0,
        }
    }

    fn lengths(items: &[Item]) -> Vec<f32> {
        items.iter().map(|item| item.length).collect()
    }

    #[test]
    fn free_space_follows_the_shares() {
        let mut items = [item(20.0, 0.0), item(0.0, 1.0), item(0.0, 3.0)];
        share(&mut items, 100.0);
        assert_eq!(lengths(&items), [20.0, 20.0, 60.0]);
    }

    #[test]
    fn space_a_full_item_refuses_goes_to_the_others() {
        let mut items = [item(0.0, 1.0), item(0.0, 1.0)];
        items[0].max = 10.0;
        share(&mut items, 100.0);
        assert_eq!(lengths(&items), [10.0, 90.0]);
    }

    #[test]
    fn long_items_give_up_more() {
        let mut items = [item(100.0, 0.0), item(300.0, 0.0)];
        share(&mut items, 200.0);
        assert_eq!(lengths(&items), [50.0, 150.0]);
    }

    #[test]
    fn nothing_to_share_is_fine() {
        share(&mut [], 100.0);
        let mut items = [item(10.0, 0.0)];
        share(&mut items, 100.0);
        assert_eq!(lengths(&items), [10.0]);
    }
}
