//! Rebuild the omitted prefix of a compact Merkle multiproof, one height at a
//! time. Sibling indices follow the full tree's bottom-up storage order.
use crate::merkle::{Hash, HashKind, hash_pairs_level_serial};

pub(super) fn rebuild(
    block_len: usize,
    indices: &[usize],
    out: &mut [Hash],
    kind: HashKind,
    append_rows: impl Fn(&mut Vec<usize>, std::ops::Range<usize>),
    hash_rows: impl FnOnce(&[usize], &mut [Hash]),
) {
    assert_eq!(indices.len(), out.len());
    if indices.is_empty() {
        return;
    }

    // Count roots per height before expanding them, so even a deep cut needs
    // only one allocation for the physical row indices.
    let mut counts = [0usize; usize::BITS as usize];
    let mut levels = 0;
    let mut row_count = 0;
    let mut remaining = indices;
    let mut base = 0;
    let mut width = block_len;
    while !remaining.is_empty() {
        assert!(width != 0, "sibling outside the Merkle tree");
        let end = base + width;
        let count = remaining.partition_point(|&i| i < end);
        counts[levels] = count;
        row_count += count << levels;
        levels += 1;
        remaining = &remaining[count..];
        base = end;
        width /= 2;
    }

    let mut rows = Vec::with_capacity(row_count);
    let mut remaining = indices;
    let mut base = 0;
    for (height, &count) in counts[..levels].iter().enumerate() {
        let (group, tail) = remaining.split_at(count);
        let span = 1 << height;
        for &index in group {
            let first = (index - base) << height;
            append_rows(&mut rows, first..first + span);
        }
        base += block_len >> height;
        remaining = tail;
    }

    if levels == 1 {
        hash_rows(&rows, out);
        return;
    }
    let mut nodes = vec![[0; 32]; row_count];
    hash_rows(&rows, &mut nodes);
    drop(rows);

    let (leaf_roots, mut pending) = out.split_at_mut(counts[0]);
    leaf_roots.copy_from_slice(&nodes[..counts[0]]);
    let mut first = counts[0];
    for &count in &counts[1..levels] {
        let (roots, tail) = pending.split_at_mut(count);
        let end = first + 2 * count;
        if count != 0 {
            hash_pairs_level_serial(&nodes[first..end], roots, kind);
        }
        // All remaining subtrees are at least two levels high on entry. Each
        // contributes an even number of consecutive nodes; no pair can cross
        // from one root's descendants into the next.
        let parents = fold_tail(&mut nodes, end, kind);
        nodes.truncate(parents);
        first = 0;
        pending = tail;
    }
    debug_assert!(pending.is_empty() && nodes.is_empty());
}

// Compact the parent outputs into the consumed prefix of the same buffer.
// Once there are k free slots, hashing k more pairs frees another k slots.
fn fold_tail(nodes: &mut [Hash], mut read: usize, kind: HashKind) -> usize {
    const TILE: usize = 64;
    let parents = (nodes.len() - read) / 2;
    let mut written = 0;
    if read < TILE && parents != 0 {
        // Empty or short prefix (e.g. queries covering whole aligned blocks).
        let n = parents.min(TILE);
        let mut seed = [[0; 32]; TILE];
        hash_pairs_level_serial(&nodes[read..read + 2 * n], &mut seed[..n], kind);
        nodes[..n].copy_from_slice(&seed[..n]);
        written = n;
        read += 2 * n;
    }
    while written < parents {
        let n = (read - written).min(parents - written);
        let (consumed, children) = nodes.split_at_mut(read);
        hash_pairs_level_serial(
            &children[..2 * n],
            &mut consumed[written..written + n],
            kind,
        );
        written += n;
        read += 2 * n;
    }
    parents
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::merkle::{hash_leaf, hash_pair, merkle_multi_proof_sibling_indices};

    fn check(n: usize, kind: HashKind, mask: usize, sets: &[Vec<usize>]) {
        let leaves: Vec<Hash> = (0..n)
            .map(|i| hash_leaf(&(i as u64).to_le_bytes(), kind))
            .collect();
        let mut full: Vec<Hash> = (0..n).map(|i| leaves[i ^ mask]).collect();
        let mut base = 0;
        for h in 0..n.ilog2() {
            let width = n >> h;
            for i in (base..base + width).step_by(2) {
                full.push(hash_pair(&full[i], &full[i + 1], kind));
            }
            base += width;
        }
        for queries in sets {
            let indices = merkle_multi_proof_sibling_indices(n, queries);
            for cut in 1..=n.ilog2() {
                let end = 2 * (n - (n >> cut));
                let omitted = &indices[..indices.partition_point(|&i| i < end)];
                let mut out = vec![[0; 32]; omitted.len()];
                rebuild(
                    n,
                    omitted,
                    &mut out,
                    kind,
                    |rows, range| rows.extend(range.map(|i| i ^ mask)),
                    |rows, out| {
                        assert_eq!(rows.len(), out.len());
                        for (dst, &i) in out.iter_mut().zip(rows) {
                            *dst = leaves[i];
                        }
                    },
                );
                assert!(out.iter().zip(omitted).all(|(cv, &i)| cv == &full[i]));
            }
        }
    }

    #[test]
    fn all_small_query_sets_match_full_tree() {
        let sets: Vec<_> = (0..256)
            .map(|bits| (0..8).filter(|&i| bits & (1 << i) != 0).collect())
            .collect();
        for kind in [HashKind::Blake3, HashKind::Sha256] {
            for mask in [0, 5] {
                check(8, kind, mask, &sets);
            }
        }
    }

    #[test]
    fn gapped_levels_and_wide_batches_match_full_tree() {
        let n = 1 << 13;
        let sets = [
            vec![n - 1, 0, n / 2, 0],
            (0..218).map(|i| (i * 1777 + 17) % n).collect(),
            (0..n).filter(|i| i / 128 % 3 == 0).collect(),
            (0..n).step_by(2).collect(),
        ];
        for kind in [HashKind::Blake3, HashKind::Sha256] {
            check(n, kind, 0x95a, &sets);
        }
    }
}
