//! Spatial localisation from per-tile digests.

use sameframe_hash::TileDigests;

/// ASCII mask of differing tiles (`#` differs, `.` same). `None` if layouts differ.
#[must_use]
pub fn tile_mask(a: &TileDigests, b: &TileDigests) -> Option<String> {
    let diff = a.diff(b)?;
    let mut grid = vec![vec!['.'; a.tiles_x as usize]; a.tiles_y as usize];
    for (x, y) in diff {
        grid[y as usize][x as usize] = '#';
    }
    Some(
        grid.into_iter()
            .map(|r| r.into_iter().collect::<String>())
            .collect::<Vec<_>>()
            .join("\n"),
    )
}
