mod closed_domain;
pub(super) mod facts;
pub(super) mod store;

use rayon::iter::{FromParallelIterator, IntoParallelIterator, ParallelIterator};

pub const PARALLEL_THRESHOLD: usize = 4;

pub(crate) fn map_above_threshold<I, T, R, C>(
    work_size: usize,
    items: I,
    map: impl Fn(T) -> R + Sync + Send,
) -> C
where
    I: IntoIterator<Item = T> + IntoParallelIterator<Item = T>,
    T: Send,
    R: Send,
    C: FromIterator<R> + FromParallelIterator<R>,
{
    if work_size < PARALLEL_THRESHOLD {
        items.into_iter().map(map).collect()
    } else {
        items.into_par_iter().map(map).collect()
    }
}
