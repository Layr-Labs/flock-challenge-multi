//! Ownership of the exact witness producer's root-cache payload.
use flock_core::field::F128;
use rayon::prelude::*;

pub(super) enum RootBacking<G> {
    Disabled,
    Generated(G),
    Stored(Vec<F128>),
}

impl<G> RootBacking<G> {
    pub(super) fn select(
        enabled: bool,
        pipelined: bool,
        generator: Option<G>,
        allocate: impl FnOnce() -> Vec<F128>,
    ) -> Self {
        if !enabled {
            return Self::Disabled;
        }
        if pipelined && let Some(generator) = generator {
            return Self::Generated(generator);
        }
        Self::Stored(allocate())
    }

    pub(super) fn payload(&mut self) -> Option<&mut [F128]> {
        match self {
            Self::Stored(storage) => Some(aligned_payload(storage)),
            _ => None,
        }
    }
}

fn aligned_payload(storage: &mut [F128]) -> &mut [F128] {
    let fields = storage.len() - 3;
    let offset = storage.as_ptr().align_offset(64);
    assert!(offset <= 3);
    &mut storage[offset..offset + fields]
}

/// A disabled cache still schedules every witness group, including the tail.
pub(super) fn group_tiles(
    payload: Option<&mut [F128]>,
    groups: usize,
    tile_fields: usize,
) -> impl IndexedParallelIterator<Item = Option<&mut [F128]>> {
    match payload {
        Some(data) => rayon::iter::Either::Left(data.par_chunks_mut(tile_fields).map(Some)),
        None => rayon::iter::Either::Right((0..groups).into_par_iter().map(|_| None)),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn storage_is_taken_once_only_for_a_materialized_schedule() {
        for enabled in [false, true] {
            for pipelined in [false, true] {
                for generator in [None, Some(17)] {
                    let mut takes = 0;
                    let mut backing = RootBacking::select(enabled, pipelined, generator, || {
                        takes += 1;
                        vec![F128::ZERO; 19]
                    });
                    let stored = enabled && !(pipelined && generator.is_some());
                    assert_eq!(takes, usize::from(stored));
                    assert_eq!(backing.payload().map(|p| p.len()), stored.then_some(16));
                    match backing {
                        RootBacking::Generated(id) => {
                            assert!(enabled && pipelined);
                            assert_eq!(Some(id), generator);
                        }
                        RootBacking::Disabled => assert!(!enabled),
                        RootBacking::Stored(_) => assert!(stored),
                    }
                }
            }
        }
    }

    #[test]
    fn alignment_preserves_exact_extent_and_leaves_guard_fields_intact() {
        for start in 0..4 {
            let mut slots = [F128::ZERO; 25];
            let payload = aligned_payload(&mut slots[start..start + 20]);
            assert_eq!(payload.len(), 17);
            assert_eq!(payload.as_ptr() as usize % 64, 0);
            payload.fill(F128::ONE);
            assert_eq!(slots.iter().filter(|&&x| x == F128::ONE).count(), 17);
            assert!(
                slots[..start]
                    .iter()
                    .chain(&slots[start + 20..])
                    .all(|&x| x == F128::ZERO)
            );
        }
    }

    #[test]
    fn fallback_covers_empty_partial_and_multiple_groups_with_and_without_roots() {
        for fields in [0usize, 1, 8, 9, 24] {
            let groups = fields.div_ceil(8);
            let mut storage = vec![F128::ZERO; fields];
            (0..groups)
                .into_par_iter()
                .zip_eq(group_tiles(Some(&mut storage), groups, 8))
                .for_each(|(g, tile)| tile.unwrap().fill(F128::new(g as u64 + 1, 0)));
            for (i, value) in storage.iter().enumerate() {
                assert_eq!(*value, F128::new((i / 8) as u64 + 1, 0));
            }
            let scheduled: Vec<_> = (0..groups)
                .into_par_iter()
                .zip_eq(group_tiles(None, groups, 8))
                .map(|(g, tile)| {
                    assert!(tile.is_none());
                    g
                })
                .collect();
            assert_eq!(scheduled, (0..groups).collect::<Vec<_>>());
        }
    }
}
