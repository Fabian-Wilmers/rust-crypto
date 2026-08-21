use std::ops::Index;

pub struct ChunkView<'a> {
    buf: &'a [u8],
    chunk_len: usize,
}

pub struct ChunkViewIterator<'a, 'b> {
    chunk_view: &'a ChunkView<'b>,
    ctr: usize,
}

impl<'a, 'b> Iterator for ChunkViewIterator<'a, 'b>
where
    'a: 'b,
{
    type Item = &'b [u8];

    fn next(&mut self) -> Option<Self::Item> {
        let r = self.chunk_view.get(self.ctr)?;
        self.ctr += 1;
        Some(r)
    }
}

impl<'a, 'b> IntoIterator for &'a ChunkView<'b>
where
    'a: 'b,
{
    type Item = &'b [u8];
    type IntoIter = ChunkViewIterator<'a, 'b>;

    fn into_iter(self) -> Self::IntoIter {
        ChunkViewIterator {
            chunk_view: self,
            ctr: 0,
        }
    }
}

impl<'a> ChunkView<'a> {
    pub fn new(buf: &'a [u8], chunk_len: usize) -> Self {
        assert!(chunk_len > 0, "chunk_len is 0");
        assert!(
            buf.len() % chunk_len == 0,
            "buffer sized {} does not evenly divide into chunks of length {}",
            buf.len(),
            chunk_len
        );
        ChunkView { buf, chunk_len }
    }

    pub fn get(&self, index: usize) -> Option<&[u8]> {
        let a = index * self.chunk_len;
        let b = a + self.chunk_len;

        let good = b <= self.buf.len();
        good.then(|| &self.buf[a..b])
    }


    pub fn len(&self) -> usize {
        self.buf.len() / self.chunk_len
    }

    pub fn is_empty(&self) -> bool {
        self.buf.len() == 0
    }

    pub fn last(&self) -> Option<&[u8]> {
        self.get(self.len() - 1)
    }

    pub fn iter(&self) -> ChunkViewIterator<'_, 'a> {
        ChunkViewIterator {
            chunk_view: self,
            ctr: 0,
        }
    }

}

impl Index<usize> for ChunkView<'_> {
    type Output = [u8];

    fn index(&self, index: usize) -> &Self::Output {
        self.get(index).expect("Index out of bounds")
    }
}

#[test]
fn iterator_test(){
    let chunk_view = ChunkView::new(&[0, 1, 2, 3, 4, 5], 2);
    for chunk in &chunk_view {
        assert!(chunk.len() == 2)
    }
}