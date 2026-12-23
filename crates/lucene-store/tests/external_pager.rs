//! A program's own pager is asked about its memory, and about no other. In a
//! process of its own: a pager is registered once.

use std::sync::{Arc, Mutex};

use lucene_store::{
    announce_in, is_prefetchable, is_resident, list_ahead, prefetch, prefetch_pinned, read_ahead,
    register_external_pager, ExternalPager,
};

/// Has the memory from `base` on, of which the first `there` bytes are read.
struct Recording {
    base: usize,
    len: usize,
    there: usize,
    announced: Arc<Mutex<Vec<(usize, usize)>>>,
}

impl Recording {
    fn offset(&self, bytes: &[u8]) -> Option<usize> {
        let offset = (bytes.as_ptr() as usize).checked_sub(self.base)?;
        (offset < self.len).then_some(offset)
    }
}

impl ExternalPager for Recording {
    fn resident(&self, bytes: &[u8]) -> Option<bool> {
        Some(self.offset(bytes)?.saturating_add(bytes.len()) <= self.there)
    }

    fn announce(&self, ranges: &[&[u8]]) {
        for bytes in ranges {
            if let Some(offset) = self.offset(bytes) {
                self.announced.lock().unwrap().push((offset, bytes.len()));
            }
        }
    }

    fn list_ahead(&self) -> usize {
        500
    }
}

#[test]
fn a_registered_pager_is_asked() {
    let memory = vec![1u8; 100];
    let elsewhere = vec![1u8; 100];
    // Without one, all memory is there.
    assert!(is_resident(&memory) && !is_prefetchable(&memory));
    prefetch(&[&memory]).unwrap();
    assert_eq!(list_ahead(&memory), 1);

    let announced = Arc::new(Mutex::new(Vec::new()));
    let pager = || Recording {
        base: memory.as_ptr() as usize,
        len: memory.len(),
        there: 40,
        announced: Arc::clone(&announced),
    };
    assert!(register_external_pager(Box::new(pager())));
    assert!(!register_external_pager(Box::new(pager())));

    assert!(is_resident(&memory[..40]) && !is_prefetchable(&memory[..40]));
    assert!(!is_resident(&memory[..41]) && is_prefetchable(&memory[..41]));
    assert!(is_resident(&elsewhere) && !is_prefetchable(&elsewhere));

    assert_eq!((list_ahead(&memory), list_ahead(&elsewhere)), (500, 1));

    prefetch(&[&memory[3..5], &elsewhere, &memory[50..90]]).unwrap();
    read_ahead(&memory[60..70]);
    read_ahead(&elsewhere);
    read_ahead(&memory[..0]);
    drop(prefetch_pinned(&[&memory[9..10]]).unwrap());
    let told = std::mem::take(&mut *announced.lock().unwrap());
    assert_eq!(told, [(3, 2), (50, 40), (60, 10), (9, 1)]);

    // Ranges of one file; past its end there is nothing to ask for.
    let file = &memory[10..60];
    let ranges = [(0, 5), (45, 5), (46, 5), (usize::MAX, 2)];
    assert_eq!(announce_in(file, &ranges), Some(false));
    assert_eq!(announce_in(&elsewhere, &ranges), None);
    assert_eq!(announce_in(&file[..0], &[(0, 0)]), None);
    assert_eq!(*announced.lock().unwrap(), [(10, 5), (55, 5)]);
}
