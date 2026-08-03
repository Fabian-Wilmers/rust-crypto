fn binary_search(list: &[u64], search_val: u64) -> Option<usize> {
    if list.len() < 32 {
        return linear_search(list, search_val);
    }

    let (a0, b0) = (0, list.len() / 2);
    let (a, b) = list.split_at(b0);
    
    let (l0, l) = match search_val < b[0] {
        true  => (a0, a),
        false => (b0, b),
    };

    let li = binary_search(l, search_val);

    Some(li? + l0)
}

fn linear_search(list: &[u64], search_val: u64) -> Option<usize> {
    for (i, element) in list.iter().enumerate() {
        if element == &search_val {
            return Some(i);
        }
    }
    None
}

#[test]
fn test() {
    let list: [u64; 35] = [0, 1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11, 12, 13, 14, 15, 16, 17, 18, 19, 20, 21, 22, 23, 24, 25, 26, 27, 28, 29, 30, 31, 32, 33, 34];
    let search_val = 21;
    assert_eq!(binary_search(&list, search_val).unwrap(), 21);
}