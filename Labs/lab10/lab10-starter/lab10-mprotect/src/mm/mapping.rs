use ostd::mm::{PageFlags, Segment, Vaddr};

#[derive(Debug)]
pub struct VmMapping {
    base_vaddr: Vaddr,
    /// Mapping page count with PAGE_SIZE as unit.
    pages: usize,
    frames: Option<Segment<()>>,
    perms: PageFlags,
}

impl VmMapping {
    pub fn new(base_vaddr: Vaddr, pages: usize, perms: PageFlags) -> Self {
        Self {
            base_vaddr,
            pages,
            frames: None,
            perms,
        }
    }

    pub fn set_frames(&mut self, frames: Segment<()>) {
        self.frames = Some(frames);
    }

    pub fn base_vaddr(&self) -> Vaddr {
        self.base_vaddr
    }

    pub fn pages(&self) -> usize {
        self.pages
    }

    pub fn perms(&self) -> PageFlags {
        self.perms
    }

    /// 只创建同一批物理页的子范围引用，不重新分配或复制文件内容。
    pub fn slice_with_permissions(&self, start: usize, end: usize, perms: PageFlags) -> Self {
        let offset = start - self.base_vaddr;
        let mut part = Self::new(start, (end - start) / ostd::mm::PAGE_SIZE, perms);
        part.set_frames(self.frames().slice(&(offset..offset + end - start)));
        part
    }

    pub fn frames(&self) -> &Segment<()> {
        self.frames.as_ref().unwrap()
    }
}
