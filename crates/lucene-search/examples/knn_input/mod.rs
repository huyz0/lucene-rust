//! Dense row-major matrices used by the KNN examples (.fbin and .ibin).
pub fn read_bin<T>(path: &str, decode: fn([u8; 4]) -> T) -> (usize, usize, Vec<T>) {
    let bytes = std::fs::read(path).unwrap_or_else(|error| invalid(format!("{path}: {error}")));
    let (rows, columns) = shape(&bytes).unwrap_or_else(|error| invalid(format!("{path}: {error}")));
    let data = bytes[8..]
        .as_chunks::<4>()
        .0
        .iter()
        .map(|v| decode(*v))
        .collect();
    (rows, columns, data)
}

fn shape(bytes: &[u8]) -> Result<(usize, usize), String> {
    let Some(header) = bytes.get(..8) else {
        return Err("expected a row count and a dimension".into());
    };
    let rows = u32::from_le_bytes(header[..4].try_into().unwrap()) as usize;
    let columns = u32::from_le_bytes(header[4..].try_into().unwrap()) as usize;
    let size = rows.checked_mul(columns).and_then(|n| n.checked_mul(4));
    let actual = bytes.len() - 8;
    if rows == 0 || columns == 0 || size != Some(actual) {
        return Err(format!("expected a nonempty {rows} x {columns} matrix of 4-byte values, found {actual} data bytes"));
    }
    Ok((rows, columns))
}

pub fn invalid(message: String) -> ! {
    eprintln!("{message}");
    std::process::exit(2);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn validate_row_width_and_length_before_decoding() {
        let input = [1, 0, 0, 0, 2, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0];
        assert_eq!(shape(&input).unwrap(), (1, 2));
        assert!(shape(&input[..7]).is_err());
        assert!(shape(&input[..15]).is_err());
        assert!(shape(&[0; 8]).is_err());
        assert!(shape(&[255; 8]).is_err());
    }
}
