use rkyv;




let file = File::open("graph.bin")?;
let map = unsafe { memmap2::Mmap::map(&file)? };
let targets: &[u32] = bytemuck::cast_slice(&map[start..end]);
