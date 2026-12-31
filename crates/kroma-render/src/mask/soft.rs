//! Makes the edges of a mask soft, for shadows.

/// The shadow is this many times its spread wide. What lies farther out can't be seen.
pub(super) const REACH: f32 = 3.0;

/// Blurs a mask with a bell curve that is `spread` pixels wide on each side of its middle.
pub(super) fn soften(pixels: &[u8], width: usize, height: usize, spread: f32) -> Vec<u8> {
    let weights = weights(spread);
    let sharp: Vec<f32> = pixels.iter().map(|&covered| f32::from(covered)).collect();
    // A bell curve in two directions is the same as one after the other.
    let across = turned(&sharp, width, height, &weights);
    let down = turned(&across, height, width, &weights);
    down.into_iter()
        .map(|covered| covered.round() as u8)
        .collect()
}

/// How much of a pixel goes to itself, to the next one, and so on. All of it adds up to one.
fn weights(spread: f32) -> Vec<f32> {
    let reach = (spread * REACH).ceil() as usize;
    let weigh = |distance: usize| (-0.5 * (distance as f32 / spread).powi(2)).exp();
    let weights: Vec<f32> = (0..=reach).map(weigh).collect();
    let total = weights[0] + weights[1..].iter().sum::<f32>() * 2.0;
    weights.into_iter().map(|weight| weight / total).collect()
}

/// Blurs along the rows, and turns rows into columns on the way.
fn turned(pixels: &[f32], width: usize, height: usize, weights: &[f32]) -> Vec<f32> {
    let mut result = vec![0.0; pixels.len()];
    for (row, line) in pixels.chunks_exact(width).enumerate() {
        for (column, &covered) in line.iter().enumerate() {
            if covered == 0.0 {
                continue;
            }
            for (distance, weight) in weights.iter().enumerate() {
                let share = covered * weight;
                if let Some(left) = column.checked_sub(distance) {
                    result[left * height + row] += share;
                }
                if distance > 0 && column + distance < width {
                    result[(column + distance) * height + row] += share;
                }
            }
        }
    }
    result
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_soft_dot_keeps_its_weight_and_its_middle() {
        let side = 21;
        let mut dot = vec![0; side * side];
        let middle = side / 2 * side + side / 2;
        // Bytes are too coarse for a single pixel, so the dot is three by three.
        for row in 0..3 {
            for column in 0..3 {
                dot[(side / 2 - 1 + row) * side + side / 2 - 1 + column] = u8::MAX;
            }
        }
        let soft = soften(&dot, side, side, 2.0);
        let total = |pixels: &[u8]| pixels.iter().map(|&pixel| i32::from(pixel)).sum::<i32>();
        assert!((total(&soft) - total(&dot)).abs() < 60, "{}", total(&soft));
        assert_eq!(soft.iter().max(), Some(&soft[middle]));
        assert_eq!(soft[middle - 4], soft[middle + 4]);
        assert_eq!(soft[middle - 4], soft[middle + 4 * side]);
    }
}
